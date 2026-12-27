//! libandroid: ALooper, AAsset, AConfiguration e ANativeWindow.
use crate::c::*;
use std::sync::{atomic::{AtomicI32, Ordering::*}, Mutex, OnceLock};
use std::collections::HashMap;
extern "C" {
    fn epoll_create1(f: c_int) -> c_int;
    fn epoll_ctl(e: c_int, op: c_int, fd: c_int, ev: *const EpEv) -> c_int;
    fn epoll_wait(e: c_int, ev: *mut EpEv, n: c_int, t: c_int) -> c_int;
    fn eventfd(v: u32, f: c_int) -> c_int;
    fn read(fd: c_int, b: P, n: usize) -> isize;
    fn open(p: S, f: c_int, ...) -> c_int;
}
#[repr(C, packed)] #[derive(Clone, Copy)] struct EpEv { ev: u32, data: u64 }

// ---------------- ALooper
type Cb = unsafe extern "C" fn(c_int, c_int, P) -> c_int;
#[derive(Clone, Copy)] struct Req { ident: c_int, cb: Option<Cb>, data: usize }
pub struct Looper { ep: c_int, wake: c_int, reqs: Mutex<HashMap<c_int, Req>>, pend: Mutex<Vec<(c_int, c_int, Req)>>, refs: AtomicI32 }
thread_local! { static CUR: std::cell::Cell<*const Looper> = const { std::cell::Cell::new(std::ptr::null()) }; }
pub unsafe extern "C" fn prepare(_: c_int) -> *const Looper {
    CUR.with(|c| { if c.get().is_null() {
        let l = Looper { ep: epoll_create1(0x80000), wake: eventfd(0, 0x80800), reqs: Default::default(), pend: Default::default(), refs: AtomicI32::new(1) };
        epoll_ctl(l.ep, 1, l.wake, &EpEv { ev: 1, data: l.wake as u64 });
        c.set(Box::leak(Box::new(l)));
    } c.get() })
}
unsafe extern "C" fn for_thread() -> *const Looper { CUR.with(|c| c.get()) }
unsafe extern "C" fn acquire(l: *const Looper) { (*l).refs.fetch_add(1, SeqCst); }
unsafe extern "C" fn release(l: *const Looper) { (*l).refs.fetch_sub(1, SeqCst); } // nunca liberado: vive com a thread
pub unsafe extern "C" fn wake(l: *const Looper) { let v = 1u64; write((*l).wake, &v as *const u64 as _, 8); }
fn to_ep(e: c_int) -> u32 { (if e & 1 != 0 { 1 } else { 0 }) | (if e & 2 != 0 { 4 } else { 0 }) }
unsafe extern "C" fn add_fd(l: *const Looper, fd: c_int, ident: c_int, ev: c_int, cb: Option<Cb>, data: P) -> c_int {
    let e = EpEv { ev: to_ep(ev), data: fd as u64 };
    let old = (*l).reqs.lock().unwrap().insert(fd, Req { ident: if cb.is_some() { -2 } else { ident }, cb, data: data as usize });
    if old.is_some() && epoll_ctl((*l).ep, 3, fd, &e) == 0 { return 1 }
    if epoll_ctl((*l).ep, 1, fd, &e) == 0 { 1 } else { (*l).reqs.lock().unwrap().remove(&fd); -1 }
}
/// Acorda o laço principal assim que chega entrada na conexão com a tela, sem esperar o fim da pausa.
pub unsafe fn vigiar(fd: c_int) { if fd >= 0 { add_fd(for_thread(), fd, 99, 1, None, std::ptr::null_mut()); } }
unsafe extern "C" fn remove_fd(l: *const Looper, fd: c_int) -> c_int {
    if (*l).reqs.lock().unwrap().remove(&fd).is_none() { return 0 }
    epoll_ctl((*l).ep, 2, fd, &EpEv { ev: 0, data: 0 }); 1
}
pub unsafe extern "C" fn poll_once(t: c_int, ofd: *mut c_int, oev: *mut c_int, od: *mut P) -> c_int {
    let l = for_thread(); if l.is_null() { return -4 } let l = &*l;
    let out = |fd: c_int, ev: c_int, r: Req| { if !ofd.is_null() { *ofd = fd } if !oev.is_null() { *oev = ev } if !od.is_null() { *od = r.data as P } r.ident };
    if let Some((fd, ev, r)) = l.pend.lock().unwrap().pop() { return out(fd, ev, r) }
    let mut ev = [EpEv { ev: 0, data: 0 }; 16];
    // o laço de entrada do motor pergunta sem esperar e sem descanso: depois de 50 respostas vazias seguidas, cada pergunta espera até 1 ms (um evento acorda na hora)
    thread_local!(static VAZIAS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) }); let calmo = t == 0 && VAZIAS.get() >= 50;
    let n = epoll_wait(l.ep, ev.as_mut_ptr(), 16, if calmo { 1 } else { t }); VAZIAS.set(if n == 0 && t == 0 { VAZIAS.get().saturating_add(1) } else { 0 });
    if n == 0 { return -3 } if n < 0 { return if *__errno_location() == 4 { -1 } else { -4 } }
    let mut res = -1;
    for e in &ev[..n as usize] {
        let (f, fd) = (e.ev, e.data as c_int);
        if fd == l.wake { let mut v = 0u64; read(fd, &mut v as *mut u64 as P, 8); continue }
        let Some(r) = l.reqs.lock().unwrap().get(&fd).copied() else { continue };
        let a = (f & 1) as c_int | ((f >> 2 & 1) << 1) as c_int | ((f >> 3 & 1) << 2) as c_int | ((f >> 4 & 1) << 3) as c_int;
        match r.cb { Some(cb) => { if cb(fd, a, r.data as P) == 0 { remove_fd(l, fd); } if res == -1 { res = -2 } }
            None => l.pend.lock().unwrap().push((fd, a, r)) }
    }
    if let Some((fd, ev, r)) = l.pend.lock().unwrap().pop() { return out(fd, ev, r) }
    res
}

// ---------------- AAsset: lê a pasta assets/ extraída do APK
pub static ASSETS: OnceLock<std::path::PathBuf> = OnceLock::new();
pub struct Asset { path: std::ffi::CString, data: OnceLock<Vec<u8>>, len: usize }
static MGR: u64 = 0x5452455353; // só o endereço importa
pub fn mgr() -> usize { &MGR as *const u64 as usize }
unsafe extern "C" fn from_java(_: P, _: P) -> usize { mgr() }
fn safe(n: &str) -> Option<std::path::PathBuf> {
    let p = std::path::Path::new(n.trim_start_matches('/')); 
    if p.components().any(|c| !matches!(c, std::path::Component::Normal(_) | std::path::Component::CurDir)) { return None }
    Some(ASSETS.get()?.join(p))
}
unsafe extern "C" fn a_open(_: P, n: S, _: c_int) -> *mut Asset {
    let n = txt(n);
    match safe(&n).and_then(|p| { let m = std::fs::metadata(&p).ok()?; m.is_file().then_some((p, m.len())) }) {
        Some((p, len)) => { if crate::verbose() { eprintln!("[asset] {n} ({len} bytes)") }
            Box::into_raw(Box::new(Asset { path: std::ffi::CString::new(p.to_string_lossy().as_bytes()).unwrap(), data: OnceLock::new(), len: len as usize })) }
        None => { if crate::verbose() { eprintln!("[asset] {n} -> ausente") } std::ptr::null_mut() }
    }
}
unsafe extern "C" fn a_len(a: *const Asset) -> i64 { (*a).len as i64 }
unsafe extern "C" fn a_buf(a: *const Asset) -> P { (*a).data.get_or_init(|| std::fs::read((*a).path.to_str().unwrap()).unwrap_or_default()).as_ptr() as P }
unsafe extern "C" fn a_close(a: *mut Asset) { if !a.is_null() { drop(Box::from_raw(a)) } }
unsafe extern "C" fn a_fd(a: *const Asset, start: *mut i64, len: *mut i64) -> c_int {
    let f = open((*a).path.as_ptr(), 0x80000); if f >= 0 { *start = 0; *len = (*a).len as i64; } f
}

// ---------------- AConfiguration
unsafe extern "C" fn cfg_new() -> P { Box::into_raw(Box::new(0u64)) as P }
unsafe extern "C" fn cfg_del(c: P) { drop(Box::from_raw(c as *mut u64)) }
unsafe extern "C" fn nada() {}
pub fn locale() -> (String, String) {
    let l = std::env::var("LC_ALL").or_else(|_| std::env::var("LANG")).unwrap_or_default(); let l = l.split('.').next().unwrap();
    let mut p = l.split('_'); let a = p.next().filter(|x| x.len() == 2).unwrap_or("en"); let b = p.next().filter(|x| x.len() == 2).unwrap_or("US"); (a.into(), b.into())
}
unsafe extern "C" fn cfg_lang(_: P, o: *mut u8) { let l = locale().0; std::ptr::copy_nonoverlapping(l.as_ptr(), o, 2) }
unsafe extern "C" fn cfg_country(_: P, o: *mut u8) { let l = locale().1; std::ptr::copy_nonoverlapping(l.as_ptr(), o, 2) }
// em dp, como na Configuration do lado Java
fn dp(v: c_int) -> c_int { (v as f32 / crate::janela::escala()) as c_int }
unsafe extern "C" fn cfg_w() -> c_int { dp(size().0) } unsafe extern "C" fn cfg_h() -> c_int { dp(size().1) }
unsafe extern "C" fn cfg_size() -> c_int { 4 } // XLARGE
unsafe extern "C" fn cfg_nav() -> c_int { 2 } // sem botões físicos de navegação

// ---------------- ANativeWindow
#[repr(C)] pub struct Win { pub xid: AtomicI32, pub w: AtomicI32, pub h: AtomicI32 }
pub static WIN: Win = Win { xid: AtomicI32::new(0), w: AtomicI32::new(1280), h: AtomicI32::new(720) };
pub fn size() -> (c_int, c_int) { (WIN.w.load(SeqCst), WIN.h.load(SeqCst)) }
unsafe extern "C" fn w_from(_: P, s: P) -> *const Win { if s.is_null() { std::ptr::null() } else { &WIN } }
unsafe extern "C" fn w_w(w: *const Win) -> c_int { (*w).w.load(SeqCst) }
unsafe extern "C" fn w_h(w: *const Win) -> c_int { (*w).h.load(SeqCst) }

// Vídeo e câmera não existem aqui: criar devolve nulo, e o resto devolve erro.
unsafe extern "C" fn nulo() -> usize { 0 }
unsafe extern "C" fn erro() -> isize { -10000 }

pub fn get(n: &str) -> Option<usize> {
    macro_rules! t { ($($k:literal => $v:expr),* $(,)?) => { match n { $($k => $v as *const () as usize,)* _ => {
        if n.starts_with("AMedia") || n.starts_with("AImage") || n.starts_with("AHardwareBuffer") {
            let null = ["_new", "create", "getBuffer", "getInputBuffer", "getOutputBuffer", "getOutputFormat", "toString", "_getInt32"].iter().any(|x| n.contains(x)) && !n.starts_with("AImage");
            return Some(if null { nulo as *const () as usize } else { erro as *const () as usize }) }
        return None } } } }
    Some(t! {
        "ALooper_prepare" => prepare, "ALooper_forThread" => for_thread, "ALooper_acquire" => acquire, "ALooper_release" => release, "ALooper_wake" => wake,
        "ALooper_addFd" => add_fd, "ALooper_removeFd" => remove_fd, "ALooper_pollOnce" => poll_once,
        "AAssetManager_fromJava" => from_java, "AAssetManager_open" => a_open, "AAsset_getLength" => a_len, "AAsset_getBuffer" => a_buf, "AAsset_close" => a_close, "AAsset_openFileDescriptor" => a_fd,
        "AConfiguration_new" => cfg_new, "AConfiguration_delete" => cfg_del, "AConfiguration_fromAssetManager" => nada, "AConfiguration_getLanguage" => cfg_lang, "AConfiguration_getCountry" => cfg_country,
        "AConfiguration_getNavHidden" => cfg_nav, "AConfiguration_getScreenSize" => cfg_size, "AConfiguration_getScreenWidthDp" => cfg_w, "AConfiguration_getScreenHeightDp" => cfg_h,
        "ANativeWindow_fromSurface" => w_from, "ANativeWindow_getWidth" => w_w, "ANativeWindow_getHeight" => w_h, "ANativeWindow_acquire" => nada, "ANativeWindow_release" => nada,
    })
}
#[cfg(test)]
mod t { use super::*;
    extern "C" { fn pipe(f: *mut c_int) -> c_int; }
    unsafe extern "C" fn cb(fd: c_int, ev: c_int, d: P) -> c_int { let mut b = [0u8; 8]; read(fd, b.as_mut_ptr() as P, 8); *(d as *mut c_int) = ev; 0 }
    #[test] fn looper() { unsafe {
        let l = prepare(0); let mut f = [0; 2]; pipe(f.as_mut_ptr());
        assert_eq!(poll_once(0, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()), -3);
        wake(l); assert_eq!(poll_once(-1, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()), -1);
        assert_eq!(add_fd(l, f[0], 7, 1, None, 42 as P), 1);
        write(f[1], b"x".as_ptr() as _, 1);
        let (mut a, mut b, mut d) = (0, 0, std::ptr::null_mut());
        assert_eq!(poll_once(-1, &mut a, &mut b, &mut d), 7); assert_eq!((a, b, d as usize), (f[0], 1, 42));
        let mut got = 0; add_fd(l, f[0], 0, 1, Some(cb), &mut got as *mut c_int as P);
        assert_eq!(poll_once(-1, &mut a, &mut b, &mut d), -2); assert_eq!(got, 1);
        assert_eq!(remove_fd(l, f[0]), 0); // o callback devolveu 0: já foi removido
    } }
    #[test] fn caminho() { ASSETS.set("/x".into()).ok(); assert!(safe("../etc/passwd").is_none()); assert_eq!(safe("content/a").unwrap().to_str(), Some("/x/content/a")); }
}
