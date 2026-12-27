//! Janela X11 (funciona também no Wayland, pelo XWayland), carregada com dlopen.
use crate::{android::WIN, c::*};
use std::sync::{atomic::{AtomicUsize, Ordering::SeqCst}, OnceLock};
type D = P; type W = c_long;
macro_rules! x { ($($n:ident($($a:ty),*) -> $r:ty;)*) => {
    #[allow(non_snake_case)] pub struct X { $(pub $n: unsafe extern "C" fn($($a),*) -> $r,)* }
    unsafe fn load() -> Option<X> { let h = dlopen(c"libX11.so.6".as_ptr(), 2); if h.is_null() { return None }
        Some(X { $($n: { let p = dlsym(h, concat!(stringify!($n), "\0").as_ptr() as S); if p.is_null() { return None } std::mem::transmute(p) },)* }) } } }
x! { XInitThreads() -> c_int; XSetErrorHandler(P) -> P; XOpenDisplay(S) -> D; XDefaultRootWindow(D) -> W; XCreateSimpleWindow(D, W, c_int, c_int, u32, u32, u32, c_long, c_long) -> W;
    XStoreName(D, W, S) -> c_int; XSelectInput(D, W, c_long) -> c_int; XMapWindow(D, W) -> c_int; XFlush(D) -> c_int; XPending(D) -> c_int; XNextEvent(D, *mut [i64; 24]) -> c_int;
    XInternAtom(D, S, c_int) -> c_long; XSetWMProtocols(D, W, *mut c_long, c_int) -> c_int; XLookupString(*mut [i64; 24], *mut u8, c_int, *mut c_long, P) -> c_int;
    XWarpPointer(D, W, W, c_int, c_int, u32, u32, c_int, c_int) -> c_int; XGrabPointer(D, W, c_int, u32, c_int, c_int, W, c_long, c_long) -> c_int; XUngrabPointer(D, c_long) -> c_int;
    XDestroyWindow(D, W) -> c_int; XGetImage(D, W, c_int, c_int, u32, u32, c_long, c_int) -> P; XGetPixel(P, c_int, c_int) -> c_long; XDestroyImage(P) -> c_int; XDefaultVisual(D, c_int) -> P; XDefaultScreen(D) -> c_int;
    XkbSetDetectableAutoRepeat(D, c_int, P) -> c_int; XCreateBitmapFromData(D, W, *const u8, u32, u32) -> c_long; XCreatePixmapCursor(D, c_long, c_long, *mut [u64; 3], *mut [u64; 3], u32, u32) -> c_long; }
static LX: OnceLock<X> = OnceLock::new();
static DPY: AtomicUsize = AtomicUsize::new(0);
static DEL: AtomicUsize = AtomicUsize::new(0);
static CUR: AtomicUsize = AtomicUsize::new(0);
pub fn dpy() -> P { DPY.load(SeqCst) as P }
fn wid() -> W { WIN.xid.load(SeqCst) as W }
#[derive(Debug, Clone, PartialEq)]
pub enum Ev { Size(i32, i32), Key { down: bool, sym: u32, scan: i32, state: u32, rep: bool, text: String }, Button { down: bool, b: u32, x: i32, y: i32 }, Move(i32, i32), Focus(bool), Close }

/// Sem isto, qualquer erro do X11 (ex.: ler pixel de janela fora da tela) encerraria o jogo.
unsafe extern "C" fn erro_x(_: D, e: *const u8) -> c_int { eprintln!("[janela] erro X11 ignorado: código {} pedido {}", *e.add(32), *e.add(33)); 0 }

pub unsafe fn abrir(w: i32, h: i32) -> Result<(), String> {
    let x = load().ok_or("libX11.so.6 não encontrada")?; (x.XInitThreads)(); (x.XSetErrorHandler)(erro_x as *const () as P);
    let d = (x.XOpenDisplay)(std::ptr::null()); if d.is_null() { return Err("não consegui abrir o servidor gráfico (DISPLAY)".into()) }
    let win = (x.XCreateSimpleWindow)(d, (x.XDefaultRootWindow)(d), 0, 0, w as u32, h as u32, 0, 0, 0);
    (x.XStoreName)(d, win, c"Roblox (camada-android)".as_ptr());
    // teclas, botões, movimento, tamanho, foco
    (x.XSelectInput)(d, win, 1 | 2 | 4 | 8 | 64 | 1 << 17 | 1 << 21);
    let mut a = (x.XInternAtom)(d, c"WM_DELETE_WINDOW".as_ptr(), 0); (x.XSetWMProtocols)(d, win, &mut a, 1);
    (x.XkbSetDetectableAutoRepeat)(d, 1, std::ptr::null_mut());
    let pm = (x.XCreateBitmapFromData)(d, win, [0u8; 8].as_ptr(), 8, 8); let mut c = [0u64; 3]; let mut c2 = [0u64; 3];
    CUR.store((x.XCreatePixmapCursor)(d, pm, pm, &mut c, &mut c2, 0, 0) as usize, SeqCst);
    (x.XMapWindow)(d, win); (x.XFlush)(d);
    DPY.store(d as usize, SeqCst); DEL.store(a as usize, SeqCst); WIN.xid.store(win as i32, SeqCst); WIN.w.store(w, SeqCst); WIN.h.store(h, SeqCst);
    let _ = LX.set(x); Ok(())
}
/// Prende (ou solta) o ponteiro no centro da janela, para a câmera.
pub unsafe fn prender(on: bool) { let Some(x) = LX.get() else { return };
    if on { (x.XGrabPointer)(dpy(), wid(), 1, 4 | 8 | 64, 1, 1, wid(), CUR.load(SeqCst) as c_long, 0); } else { (x.XUngrabPointer)(dpy(), 0); } (x.XFlush)(dpy()); }
pub unsafe fn centro() { if let Some(x) = LX.get() { let (w, h) = crate::android::size(); (x.XWarpPointer)(dpy(), 0, wid(), 0, 0, 0, 0, w / 2, h / 2); } }
/// Caixa de texto em edição. O motor deixa de desenhar o texto enquanto ela tem foco (no Android quem desenha é um campo nativo por cima).
#[derive(Debug, Clone, Default, PartialEq)] pub struct Caixa { pub x: i32, pub y: i32, pub w: i32, pub h: i32, pub fonte: f64, pub cor: u32, pub senha: bool }
static SOBRE: std::sync::Mutex<Option<(W, usize)>> = std::sync::Mutex::new(None);
/// Taxa atual do monitor e as disponíveis na resolução atual, em Hz.
pub unsafe fn taxas() -> Option<(f32, Vec<f32>)> {
    if let Some(h) = std::env::var("CAMADA_HZ").ok().and_then(|h| h.parse::<f32>().ok()).filter(|h| (15.0..=1000.0).contains(h)) { return Some((h, vec![h])) }
    let l = dlopen(c"libXrandr.so.2".as_ptr(), 2); let x = dlopen(c"libX11.so.6".as_ptr(), 2); if l.is_null() || x.is_null() { return None }
    macro_rules! g { ($l:expr, $n:literal, ($($t:ty),*) -> $r:ty) => {{ let p = dlsym($l, $n.as_ptr()); if p.is_null() { return None } std::mem::transmute::<P, unsafe extern "C" fn($($t),*) -> $r>(p) }} }
    let d = dpy(); let raiz = g!(x, c"XDefaultRootWindow", (P) -> usize)(d); let c = g!(l, c"XRRGetScreenInfo", (P, usize) -> P)(d, raiz); if c.is_null() { return None }
    let hz = g!(l, c"XRRConfigCurrentRate", (P) -> i16)(c) as f32; let mut rot = 0u16; let t = g!(l, c"XRRConfigCurrentConfiguration", (P, *mut u16) -> u16)(c, &mut rot);
    let mut n = 0; let r = g!(l, c"XRRConfigRates", (P, c_int, *mut c_int) -> *const i16)(c, t as c_int, &mut n); let mut v: Vec<f32> = if r.is_null() { vec![] } else { (0..n as usize).map(|i| *r.add(i) as f32).filter(|h| *h >= 15.0).collect() };
    g!(l, c"XRRFreeScreenConfigInfo", (P) -> ())(c); if hz < 15.0 { return None } if v.is_empty() { v.push(hz) } Some((hz, v))
}
unsafe fn cairo<T: Copy>(n: &std::ffi::CStr) -> Option<T> { let l = dlopen(c"libcairo.so.2".as_ptr(), 2); if l.is_null() { return None } let p = dlsym(l, n.as_ptr()); (!p.is_null()).then(|| std::mem::transmute_copy(&p)) }
pub unsafe fn editar(c: Option<&Caixa>, texto: &str) {
    let Some(x) = LX.get() else { return }; let mut g = SOBRE.lock().unwrap(); let d = dpy();
    let Some(c) = c else { if let Some((w, _)) = g.take() { (x.XDestroyWindow)(d, w); (x.XFlush)(d); } return };
    let (jw, jh) = crate::android::size(); if c.w < 2 || c.h < 2 || c.x < 0 || c.y < 0 || c.x + c.w > jw || c.y + c.h > jh { return }
    if g.is_none() { // o fundo copia a cor do campo desenhado pelo motor
        let i = (x.XGetImage)(d, wid(), c.x, c.y, 1, 1, !0, 2); let f = if i.is_null() { 0x111214 } else { let p = (x.XGetPixel)(i, 0, 0); (x.XDestroyImage)(i); p } as usize & 0xff_ffff;
        let w = (x.XCreateSimpleWindow)(d, wid(), c.x, c.y, c.w as u32, c.h as u32, 0, 0, f as c_long); (x.XMapWindow)(d, w); *g = Some((w, f)); }
    let (w, f) = g.unwrap(); let t = if c.senha { "•".repeat(texto.chars().count()) } else { texto.replace('\n', " ") }; let t = std::ffi::CString::new(t.replace('\0', "")).unwrap();
    let desenho = || -> Option<()> { type C1 = unsafe extern "C" fn(P); type F2 = unsafe extern "C" fn(P, f64, f64); type F3 = unsafe extern "C" fn(P, f64, f64, f64);
        let s = cairo::<unsafe extern "C" fn(D, W, P, c_int, c_int) -> P>(c"cairo_xlib_surface_create")?(d, w, (x.XDefaultVisual)(d, (x.XDefaultScreen)(d)), c.w, c.h); let r = cairo::<unsafe extern "C" fn(P) -> P>(c"cairo_create")?(s);
        let cor = |v: usize| { let k = |n: usize| (v >> n & 255) as f64 / 255.0; if let Some(q) = cairo::<F3>(c"cairo_set_source_rgb") { q(r, k(16), k(8), k(0)) } };
        cairo::<C1>(c"cairo_push_group")?(r); cor(f); cairo::<C1>(c"cairo_paint")?(r); cor(c.cor as usize);
        cairo::<unsafe extern "C" fn(P, S, c_int, c_int)>(c"cairo_select_font_face")?(r, c"sans-serif".as_ptr(), 0, 0); cairo::<unsafe extern "C" fn(P, f64)>(c"cairo_set_font_size")?(r, c.fonte * 0.85);
        let mut e = [0f64; 6]; cairo::<unsafe extern "C" fn(P, S, *mut [f64; 6])>(c"cairo_text_extents")?(r, t.as_ptr(), &mut e);
        let x0 = (c.w as f64 - 3.0 - e[4]).min(0.0); let y0 = c.h as f64 / 2.0 + c.fonte * 0.3; cairo::<F2>(c"cairo_move_to")?(r, x0, y0); cairo::<unsafe extern "C" fn(P, S)>(c"cairo_show_text")?(r, t.as_ptr());
        cairo::<unsafe extern "C" fn(P, f64, f64, f64, f64)>(c"cairo_rectangle")?(r, x0 + e[4] + 1.0, 2.0, 1.0, c.h as f64 - 4.0); cairo::<C1>(c"cairo_fill")?(r);
        cairo::<C1>(c"cairo_pop_group_to_source")?(r); cairo::<C1>(c"cairo_paint")?(r); cairo::<C1>(c"cairo_destroy")?(r); cairo::<C1>(c"cairo_surface_destroy")?(s); Some(()) };
    let _ = desenho(); (x.XFlush)(d);
}
pub unsafe fn eventos() -> Vec<Ev> {
    let mut v = vec![]; let Some(x) = LX.get() else { return v };
    static mut HELD: [bool; 256] = [false; 256];
    while (x.XPending)(dpy()) > 0 {
        let mut e = [0i64; 24]; (x.XNextEvent)(dpy(), &mut e); let i = |o: usize| *(e.as_ptr() as *const i32).byte_add(o);
        match i(0) {
            t @ (2 | 3) => { let (scan, state) = (i(84), i(80) as u32); let mut b = [0u8; 32]; let mut sym = 0; let mut e2 = e;
                let n = (x.XLookupString)(&mut e2, b.as_mut_ptr(), 32, &mut sym, std::ptr::null_mut()).clamp(0, 32) as usize;
                // XLookupString devolve Latin-1
                let text: String = if t == 2 { b[..n].iter().map(|c| *c as char).filter(|c| !c.is_control()).collect() } else { String::new() };
                let k = (scan & 255) as usize; let rep = t == 2 && HELD[k]; HELD[k] = t == 2;
                v.push(Ev::Key { down: t == 2, sym: sym as u32, scan: scan - 8, state, rep, text }) }
            t @ (4 | 5) => v.push(Ev::Button { down: t == 4, b: i(84) as u32, x: i(64), y: i(68) }),
            6 => { if let Some(Ev::Move(a, b)) = v.last_mut() { *a = i(64); *b = i(68) } else { v.push(Ev::Move(i(64), i(68))) } }
            t @ (9 | 10) => { HELD = [false; 256]; v.push(Ev::Focus(t == 9)) }
            22 => { let (w, h) = (i(56), i(60)); if (w, h) != crate::android::size() { WIN.w.store(w, SeqCst); WIN.h.store(h, SeqCst); v.push(Ev::Size(w, h)) } }
            33 if e[7] as usize == DEL.load(SeqCst) => v.push(Ev::Close),
            _ => {}
        }
    }
    v
}
