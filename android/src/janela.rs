//! Game window. This file has the X11 version (which also runs on XWayland), loaded with dlopen; the native Wayland one is in wayland.rs.
use crate::{android::WIN, c::*, wayland as wl};
use std::sync::{atomic::{AtomicUsize, Ordering::SeqCst}, OnceLock};
type D = P; type W = c_long;
macro_rules! x { ($($n:ident($($a:ty),*) -> $r:ty;)*) => {
    #[allow(non_snake_case)] pub struct X { $(pub $n: unsafe extern "C" fn($($a),*) -> $r,)* }
    unsafe fn load() -> Option<X> { let h = dlopen(c"libX11.so.6".as_ptr(), 2); if h.is_null() { return None }
        Some(X { $($n: { let p = dlsym(h, concat!(stringify!($n), "\0").as_ptr() as S); if p.is_null() { return None } std::mem::transmute(p) },)* }) } } }
x! { XInitThreads() -> c_int; XSetErrorHandler(P) -> P; XOpenDisplay(S) -> D; XDefaultRootWindow(D) -> W; XDefineCursor(D, W, c_long) -> c_int; XUndefineCursor(D, W) -> c_int; XCreateSimpleWindow(D, W, c_int, c_int, u32, u32, u32, c_long, c_long) -> W;
    XStoreName(D, W, S) -> c_int; XSetClassHint(D, W, *mut [S; 2]) -> c_int; XSelectInput(D, W, c_long) -> c_int; XMapWindow(D, W) -> c_int; XFlush(D) -> c_int; XPending(D) -> c_int; XNextEvent(D, *mut [i64; 24]) -> c_int;
    XInternAtom(D, S, c_int) -> c_long; XSetWMProtocols(D, W, *mut c_long, c_int) -> c_int; XLookupString(*mut [i64; 24], *mut u8, c_int, *mut c_long, P) -> c_int; XkbKeycodeToKeysym(D, u8, c_int, c_int) -> c_long;
    XWarpPointer(D, W, W, c_int, c_int, u32, u32, c_int, c_int) -> c_int; XGrabPointer(D, W, c_int, u32, c_int, c_int, W, c_long, c_long) -> c_int; XUngrabPointer(D, c_long) -> c_int;
    XDestroyWindow(D, W) -> c_int; XGetImage(D, W, c_int, c_int, u32, u32, c_long, c_int) -> P; XGetPixel(P, c_int, c_int) -> c_long; XDestroyImage(P) -> c_int; XDefaultVisual(D, c_int) -> P; XDefaultScreen(D) -> c_int;
    XConvertSelection(D, c_long, c_long, c_long, W, c_long) -> c_int; XGetWindowProperty(D, W, c_long, c_long, c_long, c_int, c_long, *mut c_long, *mut c_int, *mut u64, *mut u64, *mut *mut u8) -> c_int; XFree(P) -> c_int;
    XkbSetDetectableAutoRepeat(D, c_int, P) -> c_int; XCreateBitmapFromData(D, W, *const u8, u32, u32) -> c_long; XCreatePixmapCursor(D, c_long, c_long, *mut [u64; 3], *mut [u64; 3], u32, u32) -> c_long; }
static LX: OnceLock<X> = OnceLock::new();
static DPY: AtomicUsize = AtomicUsize::new(0);
static DEL: AtomicUsize = AtomicUsize::new(0);
static CUR: AtomicUsize = AtomicUsize::new(0);
/// Descriptor of the connection to the display server.
pub unsafe fn fd() -> c_int { if let Some(f) = wl::fd() { return f } let x = dlopen(c"libX11.so.6".as_ptr(), 2); if x.is_null() || dpy().is_null() { return -1 } let p = dlsym(x, c"XConnectionNumber".as_ptr()); if p.is_null() { return -1 } let f: unsafe extern "C" fn(P) -> c_int = std::mem::transmute(p); f(dpy()) }
pub fn dpy() -> P { DPY.load(SeqCst) as P }
/// (wl_display, wl_surface) when the window is native Wayland.
pub fn wayland() -> Option<(P, usize)> { wl::tela() }
fn wid() -> W { WIN.xid.load(SeqCst) as W }
#[derive(Debug, Clone, PartialEq)]
/// In Key, `sym` is the typed symbol and `base` the same key's without Shift or AltGr. Solta: the keyboard or mouse went away with something pressed.
pub enum Ev { Size(i32, i32), Key { down: bool, sym: u32, base: u32, scan: i32, state: u32, rep: bool, text: String }, Button { down: bool, b: u32, x: i32, y: i32 }, Move(i32, i32), Rel(f32, f32), /* id, x, y, 0 begin 1 move 2 end */ Toque(i32, f32, f32, i32), Focus(bool), Solta, /* clipboard text */ Cola(String), /* input method: finished text, text still being composed, and bytes to delete before the cursor */ Escreve(String), Compondo(String), Apaga(usize), Close }

/// X11 input method (XIM): fcitx, ibus and others show their own selection window. Only on while a text box is open; otherwise the keys belong to the game.
struct Im { ic: P, filtra: unsafe extern "C" fn(*mut [i64; 24], W) -> c_int, texto: unsafe extern "C" fn(P, *mut [i64; 24], *mut u8, c_int, *mut c_long, *mut c_int) -> c_int, foco: unsafe extern "C" fn(P), sem: unsafe extern "C" fn(P), on: bool }
static mut IM: Option<Im> = None;
unsafe fn abrir_ime() -> Option<Im> { // without one of these programs configured, the usual keyboard already combines accents
    if !crate::ajustes::ligado("CAMADA_IME", true) || !std::env::var("XMODIFIERS").is_ok_and(|v| v.strip_prefix("@im=").is_some_and(|n| !matches!(n, "" | "none" | "local"))) { return None } extern "C" { fn setlocale(c: c_int, l: S) -> S; } let x = dlopen(c"libX11.so.6".as_ptr(), 2);
    macro_rules! g { ($n:literal, $t:ty) => {{ let p = dlsym(x, $n.as_ptr()); if p.is_null() { return None } std::mem::transmute::<P, $t>(p) }} }
    // only the character class: the engine's numbers and dates don't change
    if setlocale(0, c"".as_ptr()).is_null() || g!(c"XSupportsLocale", unsafe extern "C" fn() -> c_int)() == 0 { return None } g!(c"XSetLocaleModifiers", unsafe extern "C" fn(S) -> S)(c"".as_ptr()); let z = std::ptr::null_mut::<c_void>();
    let im = g!(c"XOpenIM", unsafe extern "C" fn(D, P, P, P) -> P)(dpy(), z, z, z); if im.is_null() { return None } let ic = g!(c"XCreateIC", unsafe extern "C" fn(P, ...) -> P)(im, c"inputStyle".as_ptr(), 0x408 as c_long, c"clientWindow".as_ptr(), wid(), c"focusWindow".as_ptr(), wid(), z); if ic.is_null() { return None }
    let sem = g!(c"XUnsetICFocus", unsafe extern "C" fn(P)); sem(ic); Some(Im { ic, filtra: g!(c"XFilterEvent", unsafe extern "C" fn(*mut [i64; 24], W) -> c_int), texto: g!(c"Xutf8LookupString", unsafe extern "C" fn(P, *mut [i64; 24], *mut u8, c_int, *mut c_long, *mut c_int) -> c_int), foco: g!(c"XSetICFocus", unsafe extern "C" fn(P)), sem, on: false }) }
/// Turns the input method on for the open text box (or off). Called on every turn of the loop.
#[allow(static_mut_refs)] pub unsafe fn ime(c: Option<&Caixa>) { if wl::ativo() { return wl::ime(c) } if c.is_some() && IM.is_none() { static UMA: std::sync::Once = std::sync::Once::new(); UMA.call_once(|| IM = abrir_ime()) }
    // password: nothing goes through another program
    let q = c.is_some_and(|c| !c.senha); if let Some(m) = IM.as_mut().filter(|m| m.on != q) { m.on = q; if q { (m.foco)(m.ic) } else { (m.sem)(m.ic) } if let Some(x) = LX.get() { (x.XFlush)(dpy()); } } }
/// Without this, any X11 error (e.g. reading a pixel from an off-screen window) would end the game.
unsafe extern "C" fn erro_x(_: D, e: *const u8) -> c_int { eprintln!("[window] X11 error ignored: code {} request {}", *e.add(32), *e.add(33)); 0 }

/// CAMADA_JANELA=x11 or wayland forces one of them; without it, native Wayland is used when the desktop fully supports it.
pub unsafe fn abrir(w: i32, h: i32) -> Result<(), String> {
    let q = std::env::var("CAMADA_JANELA").unwrap_or_default();
    if q == "wayland" || (q != "x11" && std::env::var_os("WAYLAND_DISPLAY").is_some()) { match wl::abrir(w, h, q == "wayland") { Ok(()) => return Ok(()), Err(e) if q == "wayland" => return Err(e), Err(e) => println!("[window] using X11: {e}") } }
    let x = load().ok_or("libX11.so.6 not found")?; (x.XInitThreads)(); (x.XSetErrorHandler)(erro_x as *const () as P);
    let d = (x.XOpenDisplay)(std::ptr::null()); if d.is_null() { return Err("couldn't open the display server (DISPLAY)".into()) }
    let win = (x.XCreateSimpleWindow)(d, (x.XDefaultRootWindow)(d), 0, 0, w as u32, h as u32, 0, 0, 0);
    { let t = std::ffi::CString::new(titulo()).unwrap(); (x.XStoreName)(d, win, t.as_ptr()); let c = std::ffi::CString::new(classe()).unwrap(); (x.XSetClassHint)(d, win, &mut [c.as_ptr(), c.as_ptr()]); }
    // keys, buttons, movement, size, focus
    (x.XSelectInput)(d, win, 1 | 2 | 4 | 8 | 64 | 1 << 17 | 1 << 21);
    let mut a = (x.XInternAtom)(d, c"WM_DELETE_WINDOW".as_ptr(), 0); (x.XSetWMProtocols)(d, win, &mut a, 1);
    (x.XkbSetDetectableAutoRepeat)(d, 1, std::ptr::null_mut());
    let pm = (x.XCreateBitmapFromData)(d, win, [0u8; 8].as_ptr(), 8, 8); let mut c = [0u64; 3]; let mut c2 = [0u64; 3];
    CUR.store((x.XCreatePixmapCursor)(d, pm, pm, &mut c, &mut c2, 0, 0) as usize, SeqCst);
    (x.XMapWindow)(d, win); (x.XFlush)(d);
    DPY.store(d as usize, SeqCst); DEL.store(a as usize, SeqCst); WIN.xid.store(win as i32, SeqCst); WIN.w.store(w, SeqCst); WIN.h.store(h, SeqCst);
    let _ = LX.set(x); TOQUE = abrir_toque(); Ok(())
}
/// Roblox draws its own cursor: the system's disappears inside the window as soon as the engine starts drawing.
pub unsafe fn mostrar_cursor(on: bool) { if wl::ativo() { return wl::mostrar_cursor(on) } let Some(x) = LX.get() else { return }; if on { (x.XUndefineCursor)(dpy(), wid()); } else { (x.XDefineCursor)(dpy(), wid(), CUR.load(SeqCst) as c_long); } (x.XFlush)(dpy()); }
/// Mouse without the system's acceleration while the camera is locked. CAMADA_MOUSE_BRUTO=0 goes back to the system's pointer.
pub fn quer_bruto() -> bool { static B: std::sync::OnceLock<bool> = std::sync::OnceLock::new(); *B.get_or_init(|| std::env::var("CAMADA_MOUSE_BRUTO").map_or(true, |v| v != "0")) }
struct Xi { op: i32, pega: unsafe extern "C" fn(D, *mut i64) -> c_int, solta: unsafe extern "C" fn(D, *mut i64) }
/// XInput2: raw mouse movement (XI_RawMotion).
static XI: std::sync::OnceLock<Option<Xi>> = std::sync::OnceLock::new();
unsafe fn iniciar_bruto() -> Option<Xi> { if !quer_bruto() { return None } let (l, x) = (dlopen(c"libXi.so.6".as_ptr(), 2), dlopen(c"libX11.so.6".as_ptr(), 2)); if l.is_null() || x.is_null() { return None }
    macro_rules! g { ($l:expr, $n:literal, ($($t:ty),*) -> $r:ty) => {{ let p = dlsym($l, $n.as_ptr()); if p.is_null() { return None } std::mem::transmute::<P, unsafe extern "C" fn($($t),*) -> $r>(p) }} }
    let (mut op, mut a, mut b) = (0, 0, 0); if g!(x, c"XQueryExtension", (D, S, *mut i32, *mut i32, *mut i32) -> c_int)(dpy(), c"XInputExtension".as_ptr(), &mut op, &mut a, &mut b) == 0 { return None }
    // 2.0 on purpose: from 2.1 on, whoever grabs the pointer gets each raw event twice
    let (mut ma, mut mi) = (2, 0); if g!(l, c"XIQueryVersion", (D, *mut i32, *mut i32) -> c_int)(dpy(), &mut ma, &mut mi) != 0 { return None }
    #[repr(C)] struct M { dev: i32, n: i32, m: *const u8 } let m = [0u8, 0, 2, 0]; let raiz = g!(x, c"XDefaultRootWindow", (D) -> W)(dpy()); g!(l, c"XISelectEvents", (D, W, *const M, c_int) -> c_int)(dpy(), raiz, &M { dev: 1, n: 4, m: m.as_ptr() }, 1);
    Some(Xi { op, pega: g!(x, c"XGetEventData", (D, *mut i64) -> c_int), solta: g!(x, c"XFreeEventData", (D, *mut i64) -> ()) }) }
/// true: with the pointer locked, movement arrives through Ev::Rel.
pub fn bruto() -> bool { wl::ativo() || XI.get().is_some_and(|x| x.is_some()) }
/// Brings the window to the front (link opened by the browser). On Wayland the compositor doesn't allow it without a token.
pub unsafe fn chamar() { if wl::ativo() { return } let x = dlopen(c"libX11.so.6".as_ptr(), 2); if x.is_null() { return } let p = dlsym(x, c"XRaiseWindow".as_ptr()); if !p.is_null() { let f: unsafe extern "C" fn(D, W) -> c_int = std::mem::transmute(p); f(dpy(), wid()); } }
pub fn titulo() -> String { match std::env::var("CAMADA_PERFIL") { Ok(p) if !p.is_empty() => format!("Roblox (camada-android) - {p}"), _ => "Roblox (camada-android)".into() } }
/// The window's identity (app_id on Wayland, WM_CLASS on X11). Different from the launcher's, so that the taskbar doesn't group the two; it is also the name of the shortcut that provides the icon.
pub fn classe() -> String { match std::env::var("FLATPAK_ID") { Ok(i) if !i.is_empty() => format!("{i}.jogo"), _ => "camada-android-jogo".into() } }
/// Interface scale: CAMADA_ESCALA, Wayland's or X11's (Xft.dpi).
pub fn escala() -> f32 { static F: std::sync::OnceLock<Option<f32>> = std::sync::OnceLock::new(); let f = *F.get_or_init(|| std::env::var("CAMADA_ESCALA").ok()?.parse::<f32>().ok().filter(|e| (0.5..=4.0).contains(e))); if let Some(f) = f { return f } if wl::ativo() { return wl::escala() }
    static X: std::sync::OnceLock<f32> = std::sync::OnceLock::new(); if dpy().is_null() { return 1.0 } *X.get_or_init(|| unsafe { let x = dlopen(c"libX11.so.6".as_ptr(), 2); if x.is_null() { return 1.0 } let p = dlsym(x, c"XGetDefault".as_ptr()); if p.is_null() { return 1.0 } let f: unsafe extern "C" fn(P, S, S) -> S = std::mem::transmute(p); let r = f(dpy(), c"Xft".as_ptr(), c"dpi".as_ptr()); if r.is_null() { return 1.0 } txt(r).trim().parse::<f32>().map_or(1.0, |d| (d / 96.0).clamp(0.5, 4.0)) }) }
pub fn tem_toque() -> bool { if wl::ativo() { wl::toque() } else { #[allow(static_mut_refs)] unsafe { TOQUE.is_some() } } }
struct Tq { d: D, prox: unsafe extern "C" fn(D, *mut [i64; 24]) -> c_int, falta: unsafe extern "C" fn(D) -> c_int, xi: Xi }
/// Touchscreen on X11. Uses a connection of its own: fingers need XInput 2.2, and in that version the raw mouse movement would arrive twice. Main thread only.
static mut TOQUE: Option<Tq> = None;
unsafe fn abrir_toque() -> Option<Tq> { let (l, x) = (dlopen(c"libXi.so.6".as_ptr(), 2), dlopen(c"libX11.so.6".as_ptr(), 2)); if l.is_null() || x.is_null() { return None }
    macro_rules! g { ($l:expr, $n:literal, ($($t:ty),*) -> $r:ty) => {{ let p = dlsym($l, $n.as_ptr()); if p.is_null() { return None } std::mem::transmute::<P, unsafe extern "C" fn($($t),*) -> $r>(p) }} }
    let fecha = g!(x, c"XCloseDisplay", (D) -> c_int); let d = g!(x, c"XOpenDisplay", (S) -> D)(std::ptr::null()); if d.is_null() { return None } let sai = || { fecha(d); None };
    let (mut op, mut a, mut b) = (0, 0, 0); if g!(x, c"XQueryExtension", (D, S, *mut i32, *mut i32, *mut i32) -> c_int)(d, c"XInputExtension".as_ptr(), &mut op, &mut a, &mut b) == 0 { return sai() }
    let (mut ma, mut mi) = (2, 2); if g!(l, c"XIQueryVersion", (D, *mut i32, *mut i32) -> c_int)(d, &mut ma, &mut mi) != 0 || (ma, mi) < (2, 2) { return sai() }
    // any device with fingers (XITouchClass)? Without one, nothing changes for people who only have a mouse
    let mut n = 0; let v = g!(l, c"XIQueryDevice", (D, c_int, *mut c_int) -> *const u8)(d, 0, &mut n); if v.is_null() { return sai() } let tem = (0..n as usize).any(|i| { let p = v.add(i * 40); let (k, c) = (*(p.add(28) as *const i32), *(p.add(32) as *const *const *const i32)); (0..k as usize).any(|j| **c.add(j) == 8) }); g!(l, c"XIFreeDeviceInfo", (*const u8) -> ())(v); if !tem { return sai() }
    #[repr(C)] struct M { dev: i32, n: i32, m: *const u8 } let m = [0u8, 0, 0b1_1100, 0]; if g!(l, c"XISelectEvents", (D, W, *const M, c_int) -> c_int)(d, wid(), &M { dev: 1, n: 4, m: m.as_ptr() }, 1) != 0 { return sai() } g!(x, c"XFlush", (D) -> c_int)(d); println!("[window] touchscreen on X11");
    Some(Tq { d, prox: g!(x, c"XNextEvent", (D, *mut [i64; 24]) -> c_int), falta: g!(x, c"XPending", (D) -> c_int), xi: Xi { op, pega: g!(x, c"XGetEventData", (D, *mut i64) -> c_int), solta: g!(x, c"XFreeEventData", (D, *mut i64) -> ()) } }) }
#[allow(static_mut_refs)] unsafe fn dedos(v: &mut Vec<Ev>) { let Some(t) = &TOQUE else { return }; while (t.falta)(t.d) > 0 { let mut e = [0i64; 24]; (t.prox)(t.d, &mut e); let i = |o: usize| *(e.as_ptr() as *const i32).byte_add(o); if i(0) != 35 || i(32) != t.xi.op || (t.xi.pega)(t.d, e.as_mut_ptr()) == 0 { continue }
        let est = *(e.as_ptr() as *const i32).byte_add(36) - 18; let r = e[6] as *const u8; if (0..3).contains(&est) { v.push(Ev::Toque(*(r.add(56) as *const i32), *(r.add(104) as *const f64) as f32, *(r.add(112) as *const f64) as f32, est)) } (t.xi.solta)(t.d, e.as_mut_ptr()); } }
/// Toggles full screen (F11). Full screen is where G-Sync/FreeSync usually kicks in.
pub unsafe fn tela_cheia() { if wl::ativo() { return wl::tela_cheia() } static UMA: std::sync::Once = std::sync::Once::new(); UMA.call_once(|| ao_monitor()); let x = dlopen(c"libX11.so.6".as_ptr(), 2); if x.is_null() { return } macro_rules! g { ($n:literal, ($($t:ty),*) -> $r:ty) => {{ let p = dlsym(x, $n.as_ptr()); if p.is_null() { return } std::mem::transmute::<P, unsafe extern "C" fn($($t),*) -> $r>(p) }} }
    let at = |n: &std::ffi::CStr| -> Option<c_long> { let p = dlsym(x, c"XInternAtom".as_ptr()); if p.is_null() { return None } let f: unsafe extern "C" fn(D, S, c_int) -> c_long = std::mem::transmute(p); Some(f(dpy(), n.as_ptr(), 0)) }; let (Some(st), Some(fs)) = (at(c"_NET_WM_STATE"), at(c"_NET_WM_STATE_FULLSCREEN")) else { return };
    let mut e = [0i64; 24]; e[0] = 33; e[4] = wid() as i64; e[5] = st; *(e.as_mut_ptr() as *mut i32).add(12) = 32; e[7] = 2; e[8] = fs; e[10] = 1; let r = g!(c"XDefaultRootWindow", (D) -> W)(dpy()); g!(c"XSendEvent", (D, W, c_int, c_long, *mut i64) -> c_int)(dpy(), r, 0, 0x180000, e.as_mut_ptr()); g!(c"XFlush", (D) -> c_int)(dpy()); }
#[repr(C)] #[derive(Clone, Copy)] struct Mon { nome: c_long, prim: c_int, auto_: c_int, n: c_int, x: c_int, y: c_int, w: c_int, h: c_int, mw: c_int, mh: c_int, s: P }
/// (name, x, y, width, height) of each monitor, through XRandR.
unsafe fn monitores(d: D) -> Option<Vec<(String, i32, i32, i32, i32)>> { let (l, x) = (dlopen(c"libXrandr.so.2".as_ptr(), 2), dlopen(c"libX11.so.6".as_ptr(), 2)); if l.is_null() || x.is_null() { return None } macro_rules! g { ($l:expr, $n:literal, ($($t:ty),*) -> $r:ty) => {{ let p = dlsym($l, $n.as_ptr()); if p.is_null() { return None } std::mem::transmute::<P, unsafe extern "C" fn($($t),*) -> $r>(p) }} }
    let mut n = 0; let m = g!(l, c"XRRGetMonitors", (D, W, c_int, *mut c_int) -> *const Mon)(d, g!(x, c"XDefaultRootWindow", (D) -> W)(d), 1, &mut n); if m.is_null() { return None } let nome = g!(x, c"XGetAtomName", (D, c_long) -> S);
    Some((0..n as usize).map(|i| { let m = *m.add(i); (txt(nome(d, m.nome)), m.x, m.y, m.w, m.h) }).collect()) }
/// --monitors: name, position and size separated by tabs.
pub unsafe fn listar() { let x = dlopen(c"libX11.so.6".as_ptr(), 2); if x.is_null() { return } let p = dlsym(x, c"XOpenDisplay".as_ptr()); if p.is_null() { return } let d = std::mem::transmute::<P, unsafe extern "C" fn(S) -> D>(p)(std::ptr::null()); if d.is_null() { return } for m in monitores(d).unwrap_or_default() { println!("{}\t{}x{}", m.0, m.3, m.4) } }
/// Takes the window to the monitor in CAMADA_MONITOR; full screen applies to the monitor it is on.
unsafe fn ao_monitor() { let Ok(q) = std::env::var("CAMADA_MONITOR") else { return }; let Some(m) = monitores(dpy()).unwrap_or_default().into_iter().find(|m| m.0 == q) else { return }; let x = dlopen(c"libX11.so.6".as_ptr(), 2); let p = dlsym(x, c"XMoveWindow".as_ptr()); if !p.is_null() { let f: unsafe extern "C" fn(D, W, c_int, c_int) -> c_int = std::mem::transmute(p); f(dpy(), wid(), m.1 + 40, m.2 + 40); } }
/// Locks (or releases) the pointer at the center of the window, for the camera.
pub unsafe fn prender(on: bool) { if wl::ativo() { return wl::prender(on) } let Some(x) = LX.get() else { return }; if on { XI.get_or_init(|| iniciar_bruto()); }
    if on { (x.XGrabPointer)(dpy(), wid(), 1, 4 | 8 | 64, 1, 1, wid(), CUR.load(SeqCst) as c_long, 0); } else { (x.XUngrabPointer)(dpy(), 0); } (x.XFlush)(dpy()); }
pub unsafe fn levar(x: c_int, y: c_int) { if let Some(l) = LX.get() { (l.XWarpPointer)(dpy(), 0, wid(), 0, 0, 0, 0, x, y); } }
/// Text box being edited. The engine stops drawing the text while it has focus (on Android a native field on top draws it).
#[derive(Debug, Clone, Default, PartialEq)] pub struct Caixa { pub x: i32, pub y: i32, pub w: i32, pub h: i32, pub fonte: f64, pub cor: u32, pub senha: bool }
impl Caixa { /// Has a size and shows in the window at least partly.
    pub fn cabe(&self, jw: i32, jh: i32) -> bool { (2..=jw).contains(&self.w) && (2..=jh).contains(&self.h) && self.x < jw && self.y < jh && self.x + self.w > 0 && self.y + self.h > 0 } }
static SOBRE: std::sync::Mutex<Option<(W, usize)>> = std::sync::Mutex::new(None);
/// The monitor's current refresh rate and those available at the current resolution, in Hz.
pub unsafe fn taxas() -> Option<(f32, Vec<f32>)> {
    if let Some(h) = std::env::var("CAMADA_HZ").ok().and_then(|h| h.parse::<f32>().ok()).filter(|h| (15.0..=1000.0).contains(h)) { return Some((h, vec![h])) }
    if wl::ativo() { return wl::taxa().map(|h| (h, vec![h])) }
    let l = dlopen(c"libXrandr.so.2".as_ptr(), 2); let x = dlopen(c"libX11.so.6".as_ptr(), 2); if l.is_null() || x.is_null() { return None }
    macro_rules! g { ($l:expr, $n:literal, ($($t:ty),*) -> $r:ty) => {{ let p = dlsym($l, $n.as_ptr()); if p.is_null() { return None } std::mem::transmute::<P, unsafe extern "C" fn($($t),*) -> $r>(p) }} }
    let d = dpy(); let raiz = g!(x, c"XDefaultRootWindow", (P) -> usize)(d); let c = g!(l, c"XRRGetScreenInfo", (P, usize) -> P)(d, raiz); if c.is_null() { return None }
    let hz = g!(l, c"XRRConfigCurrentRate", (P) -> i16)(c) as f32; let mut rot = 0u16; let t = g!(l, c"XRRConfigCurrentConfiguration", (P, *mut u16) -> u16)(c, &mut rot);
    let mut n = 0; let r = g!(l, c"XRRConfigRates", (P, c_int, *mut c_int) -> *const i16)(c, t as c_int, &mut n); let mut v: Vec<f32> = if r.is_null() { vec![] } else { (0..n as usize).map(|i| *r.add(i) as f32).filter(|h| *h >= 15.0).collect() };
    g!(l, c"XRRFreeScreenConfigInfo", (P) -> ())(c); if hz < 15.0 { return None } if v.is_empty() { v.push(hz) } Some((hz, v))
}
unsafe fn cairo<T: Copy>(n: &std::ffi::CStr) -> Option<T> { let l = dlopen(c"libcairo.so.2".as_ptr(), 2); if l.is_null() { return None } let p = dlsym(l, n.as_ptr()); (!p.is_null()).then(|| std::mem::transmute_copy(&p)) }
/// Writes the box's text and cursor to `s`. Without `fundo`, only the text is painted.
unsafe fn desenha(s: P, c: &Caixa, t: &std::ffi::CStr, fundo: Option<usize>) -> Option<()> {
    type C1 = unsafe extern "C" fn(P); type F2 = unsafe extern "C" fn(P, f64, f64); type F3 = unsafe extern "C" fn(P, f64, f64, f64); let r = cairo::<unsafe extern "C" fn(P) -> P>(c"cairo_create")?(s);
    let cor = |v: usize| { let k = |n: usize| (v >> n & 255) as f64 / 255.0; if let Some(q) = cairo::<F3>(c"cairo_set_source_rgb") { q(r, k(16), k(8), k(0)) } };
    cairo::<C1>(c"cairo_push_group")?(r); if let Some(f) = fundo { cor(f); cairo::<C1>(c"cairo_paint")?(r); } cor(c.cor as usize);
    cairo::<unsafe extern "C" fn(P, S, c_int, c_int)>(c"cairo_select_font_face")?(r, c"sans-serif".as_ptr(), 0, 0); cairo::<unsafe extern "C" fn(P, f64)>(c"cairo_set_font_size")?(r, c.fonte * 0.85);
    let mut e = [0f64; 6]; cairo::<unsafe extern "C" fn(P, S, *mut [f64; 6])>(c"cairo_text_extents")?(r, t.as_ptr(), &mut e);
    let x0 = (c.w as f64 - 3.0 - e[4]).min(0.0); let y0 = c.h as f64 / 2.0 + c.fonte * 0.3; cairo::<F2>(c"cairo_move_to")?(r, x0, y0); cairo::<unsafe extern "C" fn(P, S)>(c"cairo_show_text")?(r, t.as_ptr());
    cairo::<unsafe extern "C" fn(P, f64, f64, f64, f64)>(c"cairo_rectangle")?(r, x0 + e[4] + 1.0, 2.0, 1.0, c.h as f64 - 4.0); cairo::<C1>(c"cairo_fill")?(r);
    cairo::<C1>(c"cairo_pop_group_to_source")?(r); cairo::<C1>(c"cairo_paint")?(r); cairo::<C1>(c"cairo_destroy")?(r); cairo::<C1>(c"cairo_surface_flush")?(s); cairo::<C1>(c"cairo_surface_destroy")?(s); Some(())
}
/// ARGB image of c.w x c.h, already zeroed (transparent).
pub unsafe fn desenhar_memoria(m: P, c: &Caixa, t: &std::ffi::CStr) { if let Some(f) = cairo::<unsafe extern "C" fn(P, c_int, c_int, c_int, c_int) -> P>(c"cairo_image_surface_create_for_data") { desenha(f(m, 0, c.w, c.h, c.w * 4), c, t, None); } }
pub unsafe fn editar(c: Option<&Caixa>, texto: &str) {
    if wl::ativo() { let (jw, jh) = crate::android::size(); let c = c.filter(|c| c.cabe(jw, jh)); return wl::editar(c, &mostra(c, texto)) }
    let Some(x) = LX.get() else { return }; let mut g = SOBRE.lock().unwrap(); let d = dpy();
    let Some(c) = c else { if let Some((w, _)) = g.take() { (x.XDestroyWindow)(d, w); (x.XFlush)(d); } return };
    let (jw, jh) = crate::android::size(); if !c.cabe(jw, jh) { return }
    if g.is_none() { // the background copies the color of the field drawn by the engine
        let i = (x.XGetImage)(d, wid(), c.x.clamp(0, jw - 1), c.y.clamp(0, jh - 1), 1, 1, !0, 2); let f = if i.is_null() { 0x111214 } else { let p = (x.XGetPixel)(i, 0, 0); (x.XDestroyImage)(i); p } as usize & 0xff_ffff;
        let w = (x.XCreateSimpleWindow)(d, wid(), c.x, c.y, c.w as u32, c.h as u32, 0, 0, f as c_long); (x.XMapWindow)(d, w); *g = Some((w, f)); }
    let (w, f) = g.unwrap(); let t = mostra(Some(c), texto);
    if let Some(n) = cairo::<unsafe extern "C" fn(D, W, P, c_int, c_int) -> P>(c"cairo_xlib_surface_create") { desenha(n(d, w, (x.XDefaultVisual)(d, (x.XDefaultScreen)(d)), c.w, c.h), c, &t, Some(f)); } (x.XFlush)(d);
}
fn mostra(c: Option<&Caixa>, t: &str) -> std::ffi::CString { let t = if c.is_some_and(|c| c.senha) { "•".repeat(t.chars().count()) } else { t.replace('\n', " ") }; std::ffi::CString::new(t.replace('\0', "")).unwrap() }
/// A single line, without control characters and of reasonable size.
pub fn de_colar(t: &str) -> String { t.trim_end_matches(['\n', '\r']).replace("\r\n", " ").chars().map(|c| if matches!(c, '\n' | '\t') { ' ' } else { c }).filter(|c| !c.is_control()).take(4000).collect() }
/// Asks for the copied text; it arrives later, through Ev::Cola. Only when the person pastes into a box in the game.
pub unsafe fn colar() { if wl::ativo() { return wl::colar() } let Some(x) = LX.get() else { return }; let d = dpy(); let a = |n: &std::ffi::CStr| (x.XInternAtom)(d, n.as_ptr(), 0); (x.XConvertSelection)(d, a(c"CLIPBOARD"), a(c"UTF8_STRING"), a(c"CAMADA_COLAR"), wid(), 0); (x.XFlush)(d); }
/// Puts a text on the clipboard. On X11 (and on Wayland) whoever copied is the one who delivers the text, so it is kept here until another program copies something.
static COPIADO: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
pub fn copiado() -> String { COPIADO.lock().unwrap().clone() }
pub unsafe fn copiar(t: &str) { *COPIADO.lock().unwrap() = t.into(); if wl::ativo() { return wl::copiar() } let Some(x) = LX.get() else { return }; let f = dlsym(dlopen(c"libX11.so.6".as_ptr(), 2), c"XSetSelectionOwner".as_ptr()); if f.is_null() { return } let f: unsafe extern "C" fn(D, c_long, W, u64) -> c_int = std::mem::transmute(f); f(dpy(), (x.XInternAtom)(dpy(), c"CLIPBOARD".as_ptr(), 0), wid(), 0); (x.XFlush)(dpy()); }
/// Another program is pasting: SelectionRequest asks for the text in some format, and the answer goes in a property of its window.
unsafe fn entregar_copia(x: &X, e: &[i64; 24]) { let l = dlopen(c"libX11.so.6".as_ptr(), 2); let (p, m) = (dlsym(l, c"XChangeProperty".as_ptr()), dlsym(l, c"XSendEvent".as_ptr())); if p.is_null() || m.is_null() { return } let p: unsafe extern "C" fn(D, W, c_long, c_long, c_int, c_int, *const u8, c_int) -> c_int = std::mem::transmute(p); let m: unsafe extern "C" fn(D, W, c_int, c_long, *mut [i64; 24]) -> c_int = std::mem::transmute(m);
    let d = dpy(); let a = |n: &std::ffi::CStr| (x.XInternAtom)(d, n.as_ptr(), 0); let (jan, alvo, prop) = (e[5], e[7], if e[8] != 0 { e[8] } else { e[7] }); let (alvos, u8s, mime) = (a(c"TARGETS"), a(c"UTF8_STRING"), a(c"text/plain;charset=utf-8")); let t = copiado(); let mut foi = prop;
    if alvo == alvos { let v = [alvos, u8s, mime]; p(d, jan, prop, 4, 32, 0, v.as_ptr() as _, 3); } else if alvo == u8s || alvo == mime { p(d, jan, prop, alvo, 8, 0, t.as_ptr(), t.len() as c_int); } else { foi = 0 }
    let mut r = [0i64; 24]; (r[0], r[4], r[5], r[6], r[7], r[8]) = (31, jan, e[6], alvo, foi, e[9]); m(d, jan, 0, 0, &mut r); (x.XFlush)(d); }
pub unsafe fn eventos() -> Vec<Ev> {
    if wl::ativo() { return wl::eventos() }
    let mut v = vec![]; let Some(x) = LX.get() else { return v }; dedos(&mut v);
    static mut HELD: [bool; 256] = [false; 256];
    while (x.XPending)(dpy()) > 0 {
        let mut e = [0i64; 24]; (x.XNextEvent)(dpy(), &mut e); #[allow(static_mut_refs)] let im = IM.as_ref().filter(|m| m.on); if im.is_some_and(|m| (m.filtra)(&mut e, 0) != 0) { continue } let i = |o: usize| *(e.as_ptr() as *const i32).byte_add(o);
        match i(0) {
            t @ (2 | 3) => { let (scan, state) = (i(84), i(80) as u32); let mut b = [0u8; 32]; let mut sym = 0; let mut e2 = e;
                let n = (x.XLookupString)(&mut e2, b.as_mut_ptr(), 32, &mut sym, std::ptr::null_mut()).clamp(0, 32) as usize;
                let base = match (x.XkbKeycodeToKeysym)(dpy(), scan as u8, (state >> 13 & 3) as c_int, 0) { 0 => sym, k => k } as u32;
                // XLookupString returns Latin-1 and doesn't combine accents: only good when libxkbcommon is missing
                let text: String = if t == 2 && state & 4 == 0 { if let Some(m) = im { let mut b = [0u8; 1024]; let (mut k, mut st) = (0, 0); let n = (m.texto)(m.ic, &mut e2, b.as_mut_ptr(), 1024, &mut k, &mut st); let t: String = String::from_utf8_lossy(if matches!(st, 2 | 4) { &b[..n.clamp(0, 1024) as usize] } else { &[] }).chars().filter(|c| !c.is_control()).collect();
                    // key 0: not a key, but the text the input method finished
                    if i(84) == 0 { if !t.is_empty() { v.push(Ev::Escreve(t)) } continue } t } else if let Some(t) = wl::escrever(sym as u32) { t } else { b[..n].iter().map(|c| *c as char).filter(|c| !c.is_control()).collect() } } else { String::new() };
                let k = (scan & 255) as usize; let rep = t == 2 && HELD[k]; HELD[k] = t == 2;
                v.push(Ev::Key { down: t == 2, sym: sym as u32, base, scan: scan - 8, state, rep, text }) }
            t @ (4 | 5) => v.push(Ev::Button { down: t == 4, b: i(84) as u32, x: i(64), y: i(68) }),
            6 => { if let Some(Ev::Move(a, b)) = v.last_mut() { *a = i(64); *b = i(68) } else { v.push(Ev::Move(i(64), i(68))) } }
            35 => if let Some(Some(xi)) = XI.get() { if i(32) == xi.op && (xi.pega)(dpy(), e.as_mut_ptr()) != 0 { if *(e.as_ptr() as *const i32).byte_add(36) == 17 {
                let r = e[6] as *const u8; let (nm, mk, val) = (*(r.add(64) as *const i32), *(r.add(72) as *const *const u8), *(r.add(88) as *const *const f64)); let tem = |b: i32| b / 8 < nm && *mk.add((b / 8) as usize) >> (b % 8) & 1 != 0;
                let (a, b) = (if tem(0) { *val } else { 0.0 }, if tem(1) { *val.add(tem(0) as usize) } else { 0.0 }); if let Some(Ev::Rel(x, y)) = v.last_mut() { *x += a as f32; *y += b as f32 } else { v.push(Ev::Rel(a as f32, b as f32)) } } (xi.solta)(dpy(), e.as_mut_ptr()) } },
            t @ (9 | 10) => { HELD = [false; 256]; v.push(Ev::Focus(t == 9)) }
            22 => { let (w, h) = (i(56), i(60)); if (w, h) != crate::android::size() { WIN.w.store(w, SeqCst); WIN.h.store(h, SeqCst); v.push(Ev::Size(w, h)) } }
            31 if e[7] != 0 => { let (mut t, mut f, mut n, mut r, mut p) = (0, 0, 0u64, 0u64, std::ptr::null_mut()); let u8s = (x.XInternAtom)(dpy(), c"UTF8_STRING".as_ptr(), 0);
                if (x.XGetWindowProperty)(dpy(), wid(), e[7], 0, 16384, 1, 0, &mut t, &mut f, &mut n, &mut r, &mut p) == 0 && !p.is_null() { if t == u8s && f == 8 { v.push(Ev::Cola(de_colar(&String::from_utf8_lossy(std::slice::from_raw_parts(p, n as usize))))) } (x.XFree)(p as P); } }
            30 => entregar_copia(x, &e),
            33 if e[7] as usize == DEL.load(SeqCst) => v.push(Ev::Close),
            _ => {}
        }
    }
    v
}
#[cfg(test)] mod t { use super::*;
    #[test] fn pasted_text() { assert_eq!(de_colar("olá\r\nworld\tç\u{7}\n"), "olá world ç"); assert_eq!(de_colar(&"é".repeat(9000)).chars().count(), 4000); }
    /// Copies a text and waits for Esc (CAMADA_TESTE_COPIA=1): check it with xclip or wl-paste. On Wayland a key has to be pressed first.
    #[test] fn clipboard() { if std::env::var_os("CAMADA_TESTE_COPIA").is_none() { return } unsafe { abrir(320, 240).unwrap(); if wl::ativo() { wl::quadro_de_teste() } let t = std::time::Instant::now(); let mut v = vec![]; let mut fez = false; while t.elapsed().as_secs() < 8 { for e in eventos() { println!("{e:?}"); v.push(e) } if !fez && v.iter().any(|e| matches!(e, Ev::Key { .. })) || !wl::ativo() && !fez && t.elapsed().as_millis() > 300 { fez = true; copiar("invite ção 日本"); println!("copiado"); } std::thread::sleep(std::time::Duration::from_millis(10)); if v.iter().any(|e| matches!(e, Ev::Key { sym: 0xff1b, .. })) { break } } assert!(fez); } }
    /// With a real input method open on the same display and someone typing (CAMADA_TESTE_IME=expected text): the composed text arrives finished, and the composition shows before it.
    #[test] fn input_method() { let Ok(quer) = std::env::var("CAMADA_TESTE_IME") else { return }; unsafe { abrir(640, 480).unwrap(); if wl::ativo() { wl::quadro_de_teste() } let c = Caixa { x: 20, y: 20, w: 300, h: 40, fonte: 20.0, ..Default::default() }; let t = std::time::Instant::now(); let (mut feito, mut comp) = (String::new(), vec![]); while t.elapsed().as_secs() < 15 && feito != quer { ime(Some(&c)); for e in eventos() { println!("{e:?}"); match e { Ev::Escreve(t) => feito += &t, Ev::Compondo(t) => comp.push(t), _ => {} } } std::thread::sleep(std::time::Duration::from_millis(10)) }
        ime(None); assert_eq!(feito, quer); assert!(!wl::ativo() || comp.iter().any(|t| !t.is_empty())); } }
    /// On a virtual display (CAMADA_TESTE_TELA=1): with the pointer locked, the raw mouse movement arrives as an offset.
    #[test] fn raw_mouse() { if std::env::var_os("CAMADA_TESTE_TELA").is_none() { return } unsafe { std::env::set_var("CAMADA_JANELA", "x11"); abrir(640, 480).unwrap();
        let lx = dlopen(c"libX11.so.6".as_ptr(), 2); let pega: unsafe extern "C" fn(D, W, *mut [S; 2]) -> c_int = std::mem::transmute(dlsym(lx, c"XGetClassHint".as_ptr())); let mut c = [std::ptr::null(); 2]; assert!(pega(dpy(), wid(), &mut c) != 0); assert_eq!((txt(c[0]), txt(c[1])), (classe(), classe()));
        let esp = || std::thread::sleep(std::time::Duration::from_millis(150)); esp(); eventos(); assert!(!bruto()); prender(true); assert!(bruto()); levar(320, 240); esp(); eventos();
        let l = dlopen(c"libXtst.so.6".as_ptr(), 2); assert!(!l.is_null()); let f: unsafe extern "C" fn(D, c_int, c_int, u64) -> c_int = std::mem::transmute(dlsym(l, c"XTestFakeRelativeMotionEvent".as_ptr()));
        for _ in 0..3 { f(dpy(), 7, -4, 0); } (LX.get().unwrap().XFlush)(dpy()); esp(); let (mut x, mut y) = (0.0, 0.0); for e in eventos() { if let Ev::Rel(a, b) = e { x += a; y += b } } assert_eq!((x, y), (21.0, -12.0)); prender(false); } } }
