//! Ponte EGL: liga o ANativeWindow à janela (X11 ou Wayland).
use crate::{android::WIN, c::*, janela};
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
pub static QUADROS: AtomicU64 = AtomicU64::new(0);
unsafe fn h(n: &std::ffi::CStr) -> usize { let l = dlopen(c"libEGL.so.1".as_ptr(), 2); dlsym(l, n.as_ptr()) as usize }
macro_rules! f { ($n:literal, ($($a:ty),*) -> $r:ty) => {{ static P: std::sync::OnceLock<usize> = std::sync::OnceLock::new(); std::mem::transmute::<usize, unsafe extern "C" fn($($a),*) -> $r>(*P.get_or_init(|| h($n))) }} }
unsafe extern "C" fn get_display(_: P) -> P { if let Some((d, _)) = janela::wayland() { return f!(c"eglGetPlatformDisplay", (u32, P, *const isize) -> P)(0x31d8, d, std::ptr::null()) } f!(c"eglGetPlatformDisplay", (u32, P, *const isize) -> P)(0x31d5, janela::dpy(), std::ptr::null()) } // X11 explícito: a detecção automática escolhe Wayland
unsafe fn visual() -> c_int { static V: std::sync::OnceLock<c_int> = std::sync::OnceLock::new(); *V.get_or_init(|| { let l = dlopen(c"libX11.so.6".as_ptr(), 2);
    let a: unsafe extern "C" fn(P, c_int) -> P = std::mem::transmute(dlsym(l, c"XDefaultVisual".as_ptr())); let b: unsafe extern "C" fn(P) -> c_long = std::mem::transmute(dlsym(l, c"XVisualIDFromVisual".as_ptr())); let s: unsafe extern "C" fn(P) -> c_int = std::mem::transmute(dlsym(l, c"XDefaultScreen".as_ptr()));
    let d = janela::dpy(); b(a(d, s(d))) as c_int }) }
/// Só devolve configurações com o mesmo visual da janela X11. O alfa sai do pedido: a janela é opaca.
unsafe extern "C" fn choose(d: P, at: *const c_int, out: *mut P, n: c_int, got: *mut c_int) -> u32 {
    let real = f!(c"eglChooseConfig", (P, *const c_int, *mut P, c_int, *mut c_int) -> u32); let attr = f!(c"eglGetConfigAttrib", (P, P, c_int, *mut c_int) -> u32);
    let (mut a, mut i, mut win) = (vec![], 0, true);
    while !at.is_null() && *at.add(i) != 0x3038 { let (k, v) = (*at.add(i), *at.add(i + 1)); if k == 0x3033 && v & 4 == 0 { win = false } if k != 0x3021 { a.extend([k, v]) } i += 2 } a.push(0x3038);
    if !win || janela::wayland().is_some() { return real(d, at, out, n, got) }
    let mut all = [std::ptr::null_mut(); 256]; let mut c = 0; let r = real(d, a.as_ptr(), all.as_mut_ptr(), 256, &mut c); if r == 0 { return 0 }
    let ok: Vec<P> = all[..c as usize].iter().copied().filter(|x| { let mut v = 0; attr(d, *x, 0x302e, &mut v); v == visual() }).collect();
    let k = if out.is_null() { ok.len() } else { let k = ok.len().min(n as usize); for (i, c) in ok[..k].iter().enumerate() { *out.add(i) = *c } k };
    *got = k as c_int; 1
}
unsafe extern "C" fn win_surface(d: P, c: P, _w: P, a: *const c_int) -> P {
    let s = f!(c"eglCreateWindowSurface", (P, P, usize, *const c_int) -> P)(d, c, match janela::wayland() { Some((_, s)) => janela_egl(s), None => WIN.xid.load(SeqCst) as usize }, a);
    if s.is_null() { eprintln!("[egl] eglCreateWindowSurface falhou: {:#x}", f!(c"eglGetError", () -> c_int)()) } else { println!("[egl] superfície criada") } s
}
/// Muda a cada contexto criado: os objetos do OpenGL de um contexto não existem no seguinte, mesmo que ele volte com o mesmo endereço.
static CTXS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1);
pub fn contexto() -> usize { CTXS.load(SeqCst) }
unsafe extern "C" fn contexto_novo(d: P, c: P, s: P, a: *const c_int) -> P { let r = f!(c"eglCreateContext", (P, P, P, *const c_int) -> P)(d, c, s, a); CTXS.fetch_add(1, SeqCst); r }
static JEGL: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
unsafe fn wegl(n: &std::ffi::CStr) -> usize { let l = dlopen(c"libwayland-egl.so.1".as_ptr(), 2); if l.is_null() { 0 } else { dlsym(l, n.as_ptr()) as usize } }
unsafe fn janela_egl(s: usize) -> usize { let j = JEGL.load(SeqCst); if j != 0 { return j } let f = wegl(c"wl_egl_window_create"); if f == 0 { return 0 } let (w, h) = crate::android::size(); let j = std::mem::transmute::<usize, unsafe extern "C" fn(usize, c_int, c_int) -> usize>(f)(s, w, h); JEGL.store(j, SeqCst); j }
pub unsafe fn redimensionar(w: i32, h: i32) { let j = JEGL.load(SeqCst); if j != 0 { let f = wegl(c"wl_egl_window_resize"); std::mem::transmute::<usize, unsafe extern "C" fn(usize, c_int, c_int, c_int, c_int)>(f)(j, w, h, 0, 0) } }
unsafe extern "C" fn swap(d: P, s: P) -> u32 {
    crate::quadro::gles(); crate::painel::quadro(); crate::jogo::ritmo(); let r = f!(c"eglSwapBuffers", (P, P) -> u32)(d, s); let n = QUADROS.fetch_add(1, SeqCst) + 1;
    if n == 1 { let l = dlopen(c"libGLESv2.so.2".as_ptr(), 2); let g: unsafe extern "C" fn(u32) -> S = std::mem::transmute(dlsym(l, c"glGetString".as_ptr())); println!("[egl] primeiro quadro; GPU: {} / {}", txt(g(0x1f01)), txt(g(0x1f02))) } r
}
/// O motor pede vsync sempre. Sem ele, quem marca o ritmo é o limite de FPS do próprio Roblox. CAMADA_VSYNC=1 devolve o vsync.
unsafe extern "C" fn interval(d: P, n: c_int) -> u32 { let v = std::env::var("CAMADA_VSYNC").is_ok_and(|v| v == "1"); f!(c"eglSwapInterval", (P, c_int) -> u32)(d, if v { n } else { 0 }) }
unsafe extern "C" fn proc_addr(n: S) -> P { let s = txt(n); match get(&s) { Some(p) => p as P, None => f!(c"eglGetProcAddress", (S) -> P)(n) } }
pub fn get(n: &str) -> Option<usize> { Some(match n { "eglGetDisplay" => get_display as *const () as usize, "eglChooseConfig" => choose as *const () as usize, "eglCreateWindowSurface" => win_surface as *const () as usize, "eglCreateContext" => contexto_novo as *const () as usize, "eglSwapBuffers" => swap as *const () as usize, "eglSwapInterval" => interval as *const () as usize, "eglGetProcAddress" => proc_addr as *const () as usize, _ => return None }) }
