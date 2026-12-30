//! Works on the finished frame before it goes to the screen: copies the image (screenshots and recording) and puts the overlay in the corner. Has one version for Vulkan and another for OpenGL ES.
//! With nothing turned on, the frame goes straight through.
use crate::{c::*, captura, painel};
use std::sync::{atomic::{AtomicU32, Ordering::SeqCst}, Mutex};
type U = u32; type H = u64;
#[repr(C)] pub struct Pres { pub t: U, pub next: P, pub nw: U, pub w: *const H, pub ns: U, pub sw: *const H, pub idx: *const U, pub res: P }
#[repr(C)] pub struct Barreira { pub t: U, pub next: P, pub a0: U, pub a1: U, pub l0: U, pub l1: U, pub q0: U, pub q1: U, pub img: H, pub sub: [U; 5] }
#[repr(C)] pub struct Copia { pub off: H, pub linha: U, pub alt: U, pub sub: [U; 4], pub pos: [i32; 3], pub ext: [U; 3] }
#[repr(C)] pub struct Envio { pub t: U, pub next: P, pub nw: U, pub w: *const H, pub est: *const U, pub nc: U, pub c: *const usize, pub ns: U, pub s: *const H }
#[repr(C)] pub struct Info2 { pub t: U, pub next: P, pub a: U, pub b: U }
#[repr(C)] pub struct InfoCmd { pub t: U, pub next: P, pub pool: H, pub nivel: U, pub n: U }
#[repr(C)] struct InfoBuf { t: U, next: P, flags: U, tam: H, uso: U, modo: U, nq: U, q: P }
#[repr(C)] struct InfoMem { t: U, next: P, tam: H, tipo: U }
pub struct Buf { pub b: H, m: H, pub p: usize, tam: usize }
struct Vaga { cmd: usize, cerca: H, sem: H, poe: Option<Buf>, ver: H, tira: Option<Buf>, pend: Option<(bool, bool)> }
struct Cad { dev: usize, sw: H, imgs: Vec<H>, w: U, h: U, bgr: bool, pool: H, v: Vec<Vaga> }
static C: Mutex<Option<Cad>> = Mutex::new(None);
/// Each queue the engine got, with its family and device.
static FILAS: Mutex<Vec<(usize, U, usize)>> = Mutex::new(vec![]);
pub fn fila(q: usize, f: U, d: usize) { let mut v = FILAS.lock().unwrap(); v.retain(|x| x.0 != q); v.push((q, f, d)) }
/// A queue's device.
pub fn dono(q: usize) -> Option<usize> { FILAS.lock().unwrap().iter().find(|x| x.0 == q).map(|x| x.2) }
/// A queue's family.
pub fn familia(q: usize) -> Option<U> { FILAS.lock().unwrap().iter().find(|x| x.0 == q).map(|x| x.1) }
/// The device is about to go away: releases what belonged to it.
pub unsafe fn esquecer(d: usize) { let mut g = C.lock().unwrap(); if g.as_ref().is_some_and(|c| c.dev == d) { soltar(g.take().unwrap()); } FILAS.lock().unwrap().retain(|x| x.2 != d) }
macro_rules! d { ($d:expr, $n:literal, ($($a:ty),*) -> $r:ty) => {{ let p = crate::vulkan::do_dev($n, $d)?; std::mem::transmute::<usize, unsafe extern "C" fn($($a),*) -> $r>(p) }} }
/// 4-byte formats: RGBA (37, 43) and BGRA (44, 50).
pub fn serve(fmt: U) -> bool { matches!(fmt, 37 | 43 | 44 | 50) }
/// A new swapchain: releases what belonged to the previous one and keeps this one's data. `uso` says whether it can be copied from and to.
pub unsafe fn cadeia(dev: usize, sw: H, fmt: U, w: U, h: U, uso: bool) { let mut g = C.lock().unwrap(); if let Some(a) = g.take() { soltar(a); } if uso && serve(fmt) { *g = montar(dev, sw, fmt, w, h) } }
unsafe fn montar(dev: usize, sw: H, fmt: U, w: U, h: U) -> Option<Cad> { let f = d!(dev, c"vkGetSwapchainImagesKHR", (usize, H, *mut U, *mut H) -> c_int); let mut n = 0; f(dev, sw, &mut n, std::ptr::null_mut()); let mut imgs = vec![0; n as usize]; if f(dev, sw, &mut n, imgs.as_mut_ptr()) != 0 { return None } Some(Cad { dev, sw, imgs, w, h, bgr: matches!(fmt, 44 | 50), pool: 0, v: vec![] }) }
unsafe fn soltar(c: Cad) -> Option<()> { if c.pool == 0 { return None } let z = std::ptr::null_mut::<c_void>(); for v in c.v { d!(c.dev, c"vkWaitForFences", (usize, U, *const H, U, u64) -> c_int)(c.dev, 1, &v.cerca, 1, 1_000_000_000); for b in [v.poe, v.tira].into_iter().flatten() { livrar(c.dev, b); } d!(c.dev, c"vkDestroyFence", (usize, H, P) -> ())(c.dev, v.cerca, z); }
    // the semaphores may still be with the presenter: they are a few bytes, and stay
    d!(c.dev, c"vkDestroyCommandPool", (usize, H, P) -> ())(c.dev, c.pool, z); Some(()) }
pub unsafe fn livrar(dev: usize, b: Buf) -> Option<()> { let z = std::ptr::null_mut::<c_void>(); d!(dev, c"vkDestroyBuffer", (usize, H, P) -> ())(dev, b.b, z); d!(dev, c"vkFreeMemory", (usize, H, P) -> ())(dev, b.m, z); Some(()) }
pub unsafe fn buf(dev: usize, tam: usize, uso: U, cache: bool) -> Option<Buf> { let z = std::ptr::null_mut::<c_void>(); let i = InfoBuf { t: 12, next: z, flags: 0, tam: tam as H, uso, modo: 0, nq: 0, q: z }; let mut b = 0; if d!(dev, c"vkCreateBuffer", (usize, *const InfoBuf, P, *mut H) -> c_int)(dev, &i, z, &mut b) != 0 { return None }
    let mut r = [0u64; 3]; d!(dev, c"vkGetBufferMemoryRequirements", (usize, H, *mut [u64; 3]) -> ())(dev, b, &mut r); let tipos = crate::vulkan::memoria(dev); let bits = r[2] as U; let acha = |q: U| (0..tipos.len()).find(|k| bits >> k & 1 != 0 && tipos[*k] & q == q); let t = if cache { acha(2 | 4 | 8).or(acha(2 | 4)) } else { acha(2 | 4) }?;
    let mi = InfoMem { t: 5, next: z, tam: r[0], tipo: t as U }; let mut m = 0; if d!(dev, c"vkAllocateMemory", (usize, *const InfoMem, P, *mut H) -> c_int)(dev, &mi, z, &mut m) != 0 { d!(dev, c"vkDestroyBuffer", (usize, H, P) -> ())(dev, b, z); return None }
    d!(dev, c"vkBindBufferMemory", (usize, H, H, H) -> c_int)(dev, b, m, 0); let mut p = z; if d!(dev, c"vkMapMemory", (usize, H, H, H, U, *mut P) -> c_int)(dev, m, 0, !0, 0, &mut p) != 0 { livrar(dev, Buf { b, m, p: 0, tam }); return None } Some(Buf { b, m, p: p as usize, tam }) }
/// Called right before vkQueuePresentKHR. Some: present waiting for this semaphore instead of the engine's.
pub unsafe fn vulkan(q: usize, pi: P) -> Option<H> { let (foto, video) = captura::quer(); let img = painel::imagem(); if !foto && !video && img.is_none() { return None } let r = compor(q, pi as *const Pres, foto, video, img); if r.is_none() { static N: AtomicU32 = AtomicU32::new(0); if N.fetch_add(1, SeqCst) == 0 { eprintln!("[frame] the overlay and captures don't work on this card or format") } } r }
unsafe fn compor(q: usize, pi: *const Pres, foto: bool, video: bool, img: Option<painel::Img>) -> Option<H> { let pi = &*pi; if pi.ns != 1 { return None } let mut g = C.lock().unwrap(); let c = g.as_mut().filter(|c| c.sw == *pi.sw)?; let (dev, z) = (c.dev, std::ptr::null_mut::<c_void>()); let k = *pi.idx as usize;
    if c.pool == 0 { let fam = FILAS.lock().unwrap().iter().find(|x| x.0 == q)?.1; let i = Info2 { t: 39, next: z, a: 2, b: fam }; if d!(dev, c"vkCreateCommandPool", (usize, *const Info2, P, *mut H) -> c_int)(dev, &i, z, &mut c.pool) != 0 { c.pool = 0; return None }
        for _ in 0..c.imgs.len() { let (mut cmd, mut cerca, mut sem) = (0, 0, 0); let ic = InfoCmd { t: 40, next: z, pool: c.pool, nivel: 0, n: 1 }; let r = d!(dev, c"vkAllocateCommandBuffers", (usize, *const InfoCmd, *mut usize) -> c_int)(dev, &ic, &mut cmd) | d!(dev, c"vkCreateFence", (usize, *const Info2, P, *mut H) -> c_int)(dev, &Info2 { t: 8, next: z, a: 1, b: 0 }, z, &mut cerca) | d!(dev, c"vkCreateSemaphore", (usize, *const Info2, P, *mut H) -> c_int)(dev, &Info2 { t: 9, next: z, a: 0, b: 0 }, z, &mut sem); if r != 0 { return None } c.v.push(Vaga { cmd, cerca, sem, poe: None, ver: 0, tira: None, pend: None }) } }
    let (w, h, bgr) = (c.w, c.h, c.bgr); let im = *c.imgs.get(k)?; let espera = d!(dev, c"vkWaitForFences", (usize, U, *const H, U, u64) -> c_int); let v = c.v.get_mut(k)?; if espera(dev, 1, &v.cerca, 1, 1_000_000_000) != 0 { return None } colher(v, w, h, bgr);
    let tira = foto || video; let tam = (w * h * 4) as usize; if tira && v.tira.as_ref().is_none_or(|b| b.tam < tam) { if let Some(b) = v.tira.take() { livrar(dev, b); } v.tira = Some(buf(dev, tam, 2, true)?) }
    let img = img.filter(|i| i.w + 24 < w as usize && i.h + 24 < h as usize); if let Some(i) = &img { if v.poe.as_ref().is_none_or(|b| b.tam != i.bgra.len()) { if let Some(b) = v.poe.take() { livrar(dev, b); } v.poe = Some(buf(dev, i.bgra.len(), 1, false)?); v.ver = 0 }
        if v.ver != i.ver { v.ver = i.ver; let o = std::slice::from_raw_parts_mut(v.poe.as_ref()?.p as *mut u8, i.bgra.len()); o.copy_from_slice(&i.bgra); if !bgr { for p in o.chunks_exact_mut(4) { p.swap(0, 2) } } } }
    let cmd = v.cmd; if d!(dev, c"vkBeginCommandBuffer", (usize, *const Info2) -> c_int)(cmd, &Info2 { t: 42, next: z, a: 1, b: 0 }) != 0 { return None } let bar = d!(dev, c"vkCmdPipelineBarrier", (usize, U, U, U, U, P, U, P, U, *const Barreira) -> ());
    let muda = |a0, a1, l0, l1| { let b = Barreira { t: 45, next: z, a0, a1, l0, l1, q0: !0, q1: !0, img: im, sub: [1, 0, 1, 0, 1] }; bar(cmd, 0x1000, 0x1000, 0, 0, z, 0, z, 1, &b) }; const TELA: U = 1000001002; let mut l = TELA; let reg = |pos: i32, w, h| Copia { off: 0, linha: 0, alt: 0, sub: [1, 0, 0, 1], pos: [pos, pos, 0], ext: [w, h, 1] };
    if tira { muda(0, 0x800, l, 6); l = 6; d!(dev, c"vkCmdCopyImageToBuffer", (usize, H, U, H, U, *const Copia) -> ())(cmd, im, 6, v.tira.as_ref()?.b, 1, &reg(0, w, h)) }
    if let Some(i) = &img { muda(0x800, 0x1000, l, 7); l = 7; d!(dev, c"vkCmdCopyBufferToImage", (usize, H, H, U, U, *const Copia) -> ())(cmd, v.poe.as_ref()?.b, im, 7, 1, &reg(12, i.w as U, i.h as U)) } if l != TELA { muda(0x1800, 0, l, TELA) }
    if d!(dev, c"vkEndCommandBuffer", (usize) -> c_int)(cmd) != 0 { return None } d!(dev, c"vkResetFences", (usize, U, *const H) -> c_int)(dev, 1, &v.cerca); let est = vec![0x1000; pi.nw as usize]; let e = Envio { t: 4, next: z, nw: pi.nw, w: pi.w, est: est.as_ptr(), nc: 1, c: &cmd, ns: 1, s: &v.sem };
    if d!(dev, c"vkQueueSubmit", (usize, U, *const Envio, H) -> c_int)(q, 1, &e, v.cerca) != 0 { eprintln!("[frame] vkQueueSubmit failed"); return None } if tira { v.pend = Some((foto, video)); if foto { espera(dev, 1, &v.cerca, 1, 1_000_000_000); colher(v, w, h, bgr) } } Some(v.sem) }
/// The video frame is collected when the same image is used again: that way the game doesn't wait for the copy.
unsafe fn colher(v: &mut Vaga, w: U, h: U, bgr: bool) { if let (Some((f, g)), Some(b)) = (v.pend.take(), &v.tira) { let d = std::slice::from_raw_parts(b.p as *const u8, (w * h * 4) as usize); let d = captura::copia(d); captura::entregar(f, g, w as usize, h as usize, bgr, d) } }
/// Presents with our semaphore in place of the ones to wait for.
pub unsafe fn apresentar(p: usize, q: usize, i: P, sem: H) -> c_int { let o = &*(i as *const Pres); let n = Pres { t: o.t, next: o.next, nw: 1, w: &sem, ns: o.ns, sw: o.sw, idx: o.idx, res: o.res }; std::mem::transmute::<usize, unsafe extern "C" fn(usize, *const Pres) -> c_int>(p)(q, &n) }

// ---- OpenGL ES: before eglSwapBuffers, giving the engine back the same state
pub unsafe fn gles() { let (foto, video) = captura::quer(); let img = painel::imagem(); if !foto && !video && img.is_none() { return } let _ = gles2(foto, video, img); }
unsafe fn gles2(foto: bool, video: bool, img: Option<painel::Img>) -> Option<()> { let l = dlopen(c"libGLESv2.so.2".as_ptr(), 2); if l.is_null() { return None } macro_rules! g { ($n:literal, ($($t:ty),*) -> $r:ty) => {{ let p = dlsym(l, $n.as_ptr()); if p.is_null() { return None } std::mem::transmute::<P, unsafe extern "C" fn($($t),*) -> $r>(p) }} }
    let (w, h) = crate::android::size(); let get = g!(c"glGetIntegerv", (U, *mut c_int) -> ()); let v = |k: U| { let mut o = [0; 4]; get(k, o.as_mut_ptr()); o[0] }; let (le, de) = (v(0x8caa), v(0x8ca6)); let fb = g!(c"glBindFramebuffer", (U, U) -> ()); let pi = g!(c"glPixelStorei", (U, c_int) -> ()); let bb = g!(c"glBindBuffer", (U, U) -> ());
    if foto || video { let k = [0x0d05, 0x0d02, 0x0d03, 0x0d04]; let a = k.map(v); let pb = v(0x88ed); bb(0x88eb, 0); for (x, y) in k.iter().zip([4, 0, 0, 0]) { pi(*x, y) } fb(0x8ca8, 0); let t = (w * 4) as usize; let mut d = vec![0u8; t * h as usize]; g!(c"glReadPixels", (c_int, c_int, c_int, c_int, U, U, *mut u8) -> ())(0, 0, w, h, 0x1908, 0x1401, d.as_mut_ptr());
        for (x, y) in k.iter().zip(a) { pi(*x, y) } bb(0x88eb, pb as U); let d: Vec<u8> = d.chunks_exact(t).rev().flatten().copied().collect(); captura::entregar(foto, video, w as usize, h as usize, false, d) }
    if let Some(i) = img.filter(|i| i.w as i32 + 24 < w && i.h as i32 + 24 < h) { static mut T: [U; 2] = [0; 2]; static mut VER: (u64, usize) = (0, 0); static mut CTX: usize = 0;
        // new context: the old numbers now belong to the engine's textures
        let ctx = crate::egl::contexto(); if CTX != ctx { CTX = ctx; T = [0; 2]; VER = (0, 0) } let (iw, ih) = (i.w as c_int, i.h as c_int); let tx = v(0x8069); let bt = g!(c"glBindTexture", (U, U) -> ()); if T[0] == 0 { g!(c"glGenTextures", (c_int, *mut U) -> ())(1, &raw mut T as *mut U); g!(c"glGenFramebuffers", (c_int, *mut U) -> ())(1, (&raw mut T as *mut U).add(1)) }
        if VER.0 != i.ver { let k = [0x0cf5, 0x0cf2, 0x0cf3, 0x0cf4]; let a = k.map(v); let pb = v(0x88ef); bb(0x88ec, 0); for (x, y) in k.iter().zip([4, 0, 0, 0]) { pi(*x, y) } let mut d = i.bgra.to_vec(); for p in d.chunks_exact_mut(4) { p.swap(0, 2) } bt(0x0de1, T[0]); g!(c"glTexImage2D", (U, c_int, c_int, c_int, c_int, c_int, U, U, *const u8) -> ())(0x0de1, 0, 0x8058, iw, ih, 0, 0x1908, 0x1401, d.as_ptr());
            for (x, y) in k.iter().zip(a) { pi(*x, y) } bb(0x88ec, pb as U); bt(0x0de1, tx as U); VER.0 = i.ver; fb(0x8ca8, T[1]); g!(c"glFramebufferTexture2D", (U, U, U, U, c_int) -> ())(0x8ca8, 0x8ce0, 0x0de1, T[0], 0) }
        let cor = v(0x0c11); let des = g!(c"glDisable", (U) -> ()); des(0x0c11); fb(0x8ca8, T[1]); fb(0x8ca9, 0); g!(c"glBlitFramebuffer", (c_int, c_int, c_int, c_int, c_int, c_int, c_int, c_int, U, U) -> ())(0, 0, iw, ih, 12, h - 12, 12 + iw, h - 12 - ih, 0x4000, 0x2600); if cor != 0 { g!(c"glEnable", (U) -> ())(0x0c11) } }
    fb(0x8ca8, le as U); fb(0x8ca9, de as U); Some(()) }
#[cfg(test)] mod t { use super::*; use std::mem::size_of; #[test] fn structures() { assert_eq!((size_of::<Pres>(), size_of::<Barreira>(), size_of::<Copia>(), size_of::<Envio>(), size_of::<InfoCmd>(), size_of::<InfoBuf>(), size_of::<InfoMem>()), (64, 72, 56, 72, 32, 56, 32)); assert!(serve(44) && !serve(64)); } }
