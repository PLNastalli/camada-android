//! Input surface of the video encoder. For the clips the engine records itself, it doesn't hand the frames over in memory: it asks the encoder for a window (AMediaCodec_createInputSurface), draws on it with Vulkan and presents.
//! That window is an off-screen surface here (VK_EXT_headless_surface). Each presented image is copied to memory on the card's own time and goes to the encoder in `midia`, stamped with the time it was presented, as Android does.
use crate::{c::*, midia, quadro::{buf, livrar, serve, familia, Barreira, Buf, Copia, Envio, Info2, InfoCmd, Pres}};
use std::{collections::VecDeque, sync::{atomic::{AtomicBool, Ordering::SeqCst}, Mutex}};
type U = u32; type H = u64;
struct Vaga { cmd: usize, cerca: H, sem: H, tira: Option<Buf>, pts: i64 }
/// `ordem`: images already sent to be copied and not collected yet, oldest first.
struct Cad { dev: usize, sw: H, jan: usize, imgs: Vec<H>, w: U, h: U, bgr: bool, pool: H, v: Vec<Vaga>, ordem: VecDeque<usize> }
static C: Mutex<Vec<Cad>> = Mutex::new(vec![]);
/// (surface, encoder window, width, height)
static SUPS: Mutex<Vec<(H, usize, U, U)>> = Mutex::new(vec![]);
/// A surface was created: `jan` when it belongs to an encoder. The driver may reuse the number of one that is gone.
pub fn anotar(s: H, jan: Option<(usize, U, U)>) { let mut v = SUPS.lock().unwrap(); v.retain(|x| x.0 != s); if let Some((j, w, h)) = jan { v.push((s, j, w, h)) } }
pub fn sup(s: H) -> Option<(usize, U, U)> { SUPS.lock().unwrap().iter().find(|x| x.0 == s).map(|x| (x.1, x.2, x.3)) }
macro_rules! d { ($d:expr, $n:literal, ($($a:ty),*) -> $r:ty) => {{ let p = crate::vulkan::do_dev($n, $d)?; std::mem::transmute::<usize, unsafe extern "C" fn($($a),*) -> $r>(p) }} }
fn z() -> P { std::ptr::null_mut() }

pub unsafe fn cadeia(dev: usize, sw: H, jan: usize, fmt: U, w: U, h: U, copia: bool) {
    if !copia || !serve(fmt) { eprintln!("[video] the card's format {fmt} can't be recorded"); return }
    if let Some(c) = montar(dev, sw, jan, fmt, w, h) { C.lock().unwrap().push(c) }
}
unsafe fn montar(dev: usize, sw: H, jan: usize, fmt: U, w: U, h: U) -> Option<Cad> {
    let f = d!(dev, c"vkGetSwapchainImagesKHR", (usize, H, *mut U, *mut H) -> c_int); let mut n = 0; f(dev, sw, &mut n, std::ptr::null_mut());
    let mut imgs = vec![0; n as usize]; if f(dev, sw, &mut n, imgs.as_mut_ptr()) != 0 { return None }
    Some(Cad { dev, sw, jan, imgs, w, h, bgr: matches!(fmt, 44 | 50), pool: 0, v: vec![], ordem: VecDeque::new() })
}
/// The swapchain is about to go away.
pub unsafe fn destruir(sw: H) { let mut g = C.lock().unwrap(); if let Some(k) = g.iter().position(|c| c.sw == sw) { soltar(g.remove(k)); } }
/// The device is about to go away.
pub unsafe fn esquecer(dev: usize) { let mut g = C.lock().unwrap(); while let Some(k) = g.iter().position(|c| c.dev == dev) { soltar(g.remove(k)); } }
unsafe fn soltar(mut c: Cad) -> Option<()> {
    colher(&mut c, None, true); if c.pool == 0 { return None }
    for v in c.v { if let Some(b) = v.tira { livrar(c.dev, b); } d!(c.dev, c"vkDestroyFence", (usize, H, P) -> ())(c.dev, v.cerca, z()); }
    // the semaphores may still be with the presenter: they are a few bytes, and stay
    d!(c.dev, c"vkDestroyCommandPool", (usize, H, P) -> ())(c.dev, c.pool, z()); Some(())
}
/// The encoder won't get any more frames: hands over the ones still being copied.
pub unsafe fn terminar(jan: usize) { for c in C.lock().unwrap().iter_mut().filter(|c| c.jan == jan) { colher(c, None, true); } }
/// Hands finished copies to the encoder, in order. Waits for all of them, for the ones up to image `ate`, or for none.
unsafe fn colher(c: &mut Cad, ate: Option<usize>, todas: bool) -> Option<()> {
    let espera = d!(c.dev, c"vkWaitForFences", (usize, U, *const H, U, u64) -> c_int);
    while let Some(&k) = c.ordem.front() {
        let preciso = todas || ate.is_some_and(|a| c.ordem.contains(&a)); let v = &c.v[k];
        let r = espera(c.dev, 1, &v.cerca, 1, if preciso { 1_000_000_000 } else { 0 }); if r != 0 && !preciso { return Some(()) }
        c.ordem.pop_front();
        if let (0, Some(b)) = (r, &v.tira) { midia::quadro(c.jan, c.bgr, std::slice::from_raw_parts(b.p as *const u8, (c.w * c.h * 4) as usize), v.pts) }
    } Some(())
}
/// Called before vkQueuePresentKHR. The semaphore to wait for in place of the engine's, if anything was copied, and whether the call only presents encoder images.
pub unsafe fn vulkan(q: usize, i: P) -> (Option<H>, bool) {
    let pi = &*(i as *const Pres); let mut g = C.lock().unwrap(); if g.is_empty() || pi.ns == 0 { return (None, false) }
    let (mut sem, mut quantas) = (None, 0); let sws = std::slice::from_raw_parts(pi.sw, pi.ns as usize);
    for (n, sw) in sws.iter().enumerate() { let Some(c) = g.iter_mut().find(|c| c.sw == *sw) else { continue }; quantas += 1;
        let esperar: Vec<H> = match sem { Some(s) => vec![s], None if pi.nw == 0 => vec![], None => std::slice::from_raw_parts(pi.w, pi.nw as usize).to_vec() };
        match copiar(c, q, *pi.idx.add(n) as usize, &esperar) { Some(s) => sem = Some(s), None => { static A: AtomicBool = AtomicBool::new(false); if !A.swap(true, SeqCst) { eprintln!("[video] couldn't copy a frame for the encoder") } } } }
    (sem, quantas == sws.len())
}
unsafe fn copiar(c: &mut Cad, q: usize, k: usize, esperar: &[H]) -> Option<H> {
    let dev = c.dev; let im = *c.imgs.get(k)?;
    if c.pool == 0 { let mut pool = 0; if d!(dev, c"vkCreateCommandPool", (usize, *const Info2, P, *mut H) -> c_int)(dev, &Info2 { t: 39, next: z(), a: 2, b: familia(q)? }, z(), &mut pool) != 0 { return None } c.pool = pool }
    while c.v.len() < c.imgs.len() { let (mut cmd, mut cerca, mut sem) = (0, 0, 0);
        if d!(dev, c"vkAllocateCommandBuffers", (usize, *const InfoCmd, *mut usize) -> c_int)(dev, &InfoCmd { t: 40, next: z(), pool: c.pool, nivel: 0, n: 1 }, &mut cmd) != 0 { return None }
        if d!(dev, c"vkCreateFence", (usize, *const Info2, P, *mut H) -> c_int)(dev, &Info2 { t: 8, next: z(), a: 1, b: 0 }, z(), &mut cerca) != 0 { return None }
        if d!(dev, c"vkCreateSemaphore", (usize, *const Info2, P, *mut H) -> c_int)(dev, &Info2 { t: 9, next: z(), a: 0, b: 0 }, z(), &mut sem) != 0 { return None }
        c.v.push(Vaga { cmd, cerca, sem, tira: None, pts: 0 }) }
    colher(c, Some(k), false); let v = &mut c.v[k]; if v.tira.is_none() { v.tira = Some(buf(dev, (c.w * c.h * 4) as usize, 2, true)?) } let cmd = v.cmd;
    if d!(dev, c"vkBeginCommandBuffer", (usize, *const Info2) -> c_int)(cmd, &Info2 { t: 42, next: z(), a: 1, b: 0 }) != 0 { return None }
    let bar = d!(dev, c"vkCmdPipelineBarrier", (usize, U, U, U, U, P, U, P, U, *const Barreira) -> ()); const TELA: U = 1000001002;
    let muda = |a0, a1, l0, l1| bar(cmd, 0x1000, 0x1000, 0, 0, z(), 0, z(), 1, &Barreira { t: 45, next: z(), a0, a1, l0, l1, q0: !0, q1: !0, img: im, sub: [1, 0, 1, 0, 1] });
    muda(0, 0x800, TELA, 6);
    d!(dev, c"vkCmdCopyImageToBuffer", (usize, H, U, H, U, *const Copia) -> ())(cmd, im, 6, v.tira.as_ref()?.b, 1, &Copia { off: 0, linha: 0, alt: 0, sub: [1, 0, 0, 1], pos: [0; 3], ext: [c.w, c.h, 1] });
    muda(0x800, 0, 6, TELA); if d!(dev, c"vkEndCommandBuffer", (usize) -> c_int)(cmd) != 0 { return None }
    d!(dev, c"vkResetFences", (usize, U, *const H) -> c_int)(dev, 1, &v.cerca); let est = vec![0x1000; esperar.len()];
    let e = Envio { t: 4, next: z(), nw: esperar.len() as U, w: esperar.as_ptr(), est: est.as_ptr(), nc: 1, c: &cmd, ns: 1, s: &v.sem };
    if d!(dev, c"vkQueueSubmit", (usize, U, *const Envio, H) -> c_int)(q, 1, &e, v.cerca) != 0 { return None }
    v.pts = agora(); c.ordem.push_back(k); Some(c.v[k].sem)
}
/// Android's clock for frames without a time of their own: microseconds since boot, not counting sleep.
fn agora() -> i64 { extern "C" { fn clock_gettime(c: c_int, t: *mut [i64; 2]) -> c_int; } let mut t = [0; 2]; unsafe { clock_gettime(1, &mut t) }; t[0] * 1_000_000 + t[1] / 1000 }

/// Does what the engine does to record a clip, with the computer's Vulkan and ffmpeg. Needs no display; without a driver or an encoder there is nothing to test.
#[cfg(test)] mod t { use super::*; use std::{io::Write, process::{Command, Stdio}};
    macro_rules! v { ($p:expr, ($($a:ty),*) -> $r:ty) => {{ let p: usize = $p; assert!(p != 0, "missing function: {}", stringify!($p)); std::mem::transmute::<usize, unsafe extern "C" fn($($a),*) -> $r>(p) }} }
    #[repr(C)] struct Inst { t: U, next: P, flags: U, app: P, nl: U, l: P, ne: U, e: *const S }
    #[repr(C)] struct Fila { t: U, next: P, flags: U, fam: U, n: U, p: *const f32 }
    #[repr(C)] struct Disp { t: U, next: P, flags: U, nq: U, q: *const Fila, nl: U, l: P, ne: U, e: *const S, rec: P }
    #[repr(C)] struct SupA { t: U, next: P, flags: U, jan: usize }
    #[repr(C)] struct Cadeia { t: U, next: P, flags: U, sup: H, min: U, fmt: U, cor: U, w: U, h: U, cam: U, uso: U, modo: U, nq: U, q: P, giro: U, alfa: U, apres: U, corta: U, velha: H }
    #[repr(C)] #[derive(Default)] struct Info { ini: i32, n: i32, pts: i64, marcas: u32 }
    fn m(n: &str) -> usize { midia::get(n).unwrap() }
    unsafe fn grava(fmt: U) -> bool { let (w, h) = (320u32, 180u32); const QUADROS: usize = 45; let vk = |n: &str| crate::vulkan::get(n).unwrap_or(0);
        let e = [c"VK_KHR_surface".as_ptr(), c"VK_KHR_android_surface".as_ptr()]; let mut i = 0usize; if vk("vkCreateInstance") == 0 { println!("no Vulkan here"); return false }
        if v!(vk("vkCreateInstance"), (*const Inst, P, *mut usize) -> c_int)(&Inst { t: 1, next: z(), flags: 0, app: z(), nl: 0, l: z(), ne: 2, e: e.as_ptr() }, z(), &mut i) != 0 || !crate::vulkan::fora() { println!("no Vulkan here"); return false }
        let gi = |n: &std::ffi::CStr| v!(vk("vkGetInstanceProcAddr"), (usize, S) -> usize)(i, n.as_ptr()); let mut g = [0usize; 16]; let mut n = 16; v!(gi(c"vkEnumeratePhysicalDevices"), (usize, *mut U, *mut usize) -> c_int)(i, &mut n, g.as_mut_ptr()); if n == 0 { println!("no Vulkan driver here"); return false } let g = g[0];
        let mut b = [0u8; 2048]; v!(gi(c"vkGetPhysicalDeviceProperties"), (usize, *mut u8) -> ())(g, b.as_mut_ptr()); println!("card: {}", txt(b[20..].as_ptr() as S));
        // the encoder and its window
        let c = v!(m("AMediaCodec_createEncoderByType"), (S) -> P)(c"video/avc".as_ptr()); if c.is_null() { println!("no H.264 encoder here"); return false }
        let f = v!(m("AMediaFormat_new"), () -> P)(); for (k, x) in [(c"width", w as i32), (c"height", h as i32), (c"frame-rate", 30), (c"bitrate", 4_000_000), (c"i-frame-interval", 1), (c"color-format", 0x7f000789)] { v!(m("AMediaFormat_setInt32"), (P, S, i32) -> ())(f, k.as_ptr(), x) }
        let sup = v!(m("AMediaCodec_createInputSurface"), (P, *mut usize) -> c_int); let mut jan = 0usize; assert_ne!(sup(c, &mut jan), 0, "before being configured"); assert_eq!(v!(m("AMediaCodec_configure"), (P, P, P, P, u32) -> c_int)(c, f, z(), z(), 1), 0);
        assert_eq!(sup(c, &mut jan), 0); assert_ne!(sup(c, &mut 0), 0, "only one window"); assert_eq!(midia::janela(jan), Some((w, h))); assert_eq!(v!(m("AMediaCodec_start"), (P) -> c_int)(c), 0);
        // the engine's side: surface, device and swapchain
        let mut s = 0; assert_eq!(v!(gi(c"vkCreateAndroidSurfaceKHR"), (usize, *const SupA, P, *mut H) -> c_int)(i, &SupA { t: 1000008000, next: z(), flags: 0, jan }, z(), &mut s), 0);
        let mut k = [0u32; 13]; assert_eq!(v!(gi(c"vkGetPhysicalDeviceSurfaceCapabilitiesKHR"), (usize, H, *mut [U; 13]) -> c_int)(g, s, &mut k), 0); assert_eq!((k[2], k[3]), (w, h), "size of the encoder, not of the screen");
        let mut nf = 32; let mut fs = [[0u32; 2]; 32]; v!(gi(c"vkGetPhysicalDeviceSurfaceFormatsKHR"), (usize, H, *mut U, *mut [U; 2]) -> c_int)(g, s, &mut nf, fs.as_mut_ptr()); if !fs[..nf as usize].iter().any(|x| x[0] == fmt) { println!("format {fmt} isn't offered: {:?}", &fs[..nf as usize]); return false }
        let mut ok = 0; v!(gi(c"vkGetPhysicalDeviceSurfaceSupportKHR"), (usize, U, H, *mut U) -> c_int)(g, 0, s, &mut ok); assert_eq!(ok, 1);
        let x = [c"VK_KHR_swapchain".as_ptr()]; let q = Fila { t: 2, next: z(), flags: 0, fam: 0, n: 1, p: &1.0 }; let mut d = 0usize; assert_eq!(v!(gi(c"vkCreateDevice"), (usize, *const Disp, P, *mut usize) -> c_int)(g, &Disp { t: 3, next: z(), flags: 0, nq: 1, q: &q, nl: 0, l: z(), ne: 1, e: x.as_ptr(), rec: z() }, z(), &mut d), 0);
        let gd = |n: &std::ffi::CStr| v!(gi(c"vkGetDeviceProcAddr"), (usize, S) -> usize)(d, n.as_ptr()); let mut fila = 0usize; v!(gd(c"vkGetDeviceQueue"), (usize, U, U, *mut usize) -> ())(d, 0, 0, &mut fila);
        let mut sw = 0; assert_eq!(v!(gd(c"vkCreateSwapchainKHR"), (usize, *const Cadeia, P, *mut H) -> c_int)(d, &Cadeia { t: 1000001000, next: z(), flags: 0, sup: s, min: k[0].max(3), fmt, cor: 0, w, h, cam: 1, uso: 16 | 2, modo: 0, nq: 0, q: z(), giro: 1, alfa: k[11] & k[11].wrapping_neg(), apres: 2, corta: 1, velha: 0 }, z(), &mut sw), 0);
        assert_eq!(crate::vulkan::cadeia(), None, "the game's window is another one"); let mut n = 0; let pegar = v!(gd(c"vkGetSwapchainImagesKHR"), (usize, H, *mut U, *mut H) -> c_int); pegar(d, sw, &mut n, std::ptr::null_mut()); let mut imgs = vec![0; n as usize]; pegar(d, sw, &mut n, imgs.as_mut_ptr());
        let mut pool = 0; v!(gd(c"vkCreateCommandPool"), (usize, *const Info2, P, *mut H) -> c_int)(d, &Info2 { t: 39, next: z(), a: 2, b: 0 }, z(), &mut pool); let mut cmd = 0usize; v!(gd(c"vkAllocateCommandBuffers"), (usize, *const InfoCmd, *mut usize) -> c_int)(d, &InfoCmd { t: 40, next: z(), pool, nivel: 0, n: 1 }, &mut cmd);
        let semaforo = || { let mut o = 0; v!(gd(c"vkCreateSemaphore"), (usize, *const Info2, P, *mut H) -> c_int)(d, &Info2 { t: 9, next: z(), a: 0, b: 0 }, z(), &mut o); o }; let (pega, pronto) = ((0..=n).map(|_| semaforo()).collect::<Vec<_>>(), (0..n).map(|_| semaforo()).collect::<Vec<_>>()); let mut cerca = 0; v!(gd(c"vkCreateFence"), (usize, *const Info2, P, *mut H) -> c_int)(d, &Info2 { t: 8, next: z(), a: 0, b: 0 }, z(), &mut cerca);
        // the engine empties the encoder on another thread while it draws
        let cc = c as usize; let le = std::thread::spawn(move || { let c = cc as P; let (mut v264, mut pts) = (vec![], vec![]); let t = std::time::Instant::now(); loop { assert!(t.elapsed().as_secs() < 30, "the encoder never ended"); let mut o = Info::default();
            match v!(m("AMediaCodec_dequeueOutputBuffer"), (P, *mut Info, i64) -> isize)(c, &mut o, 5000) { k if k >= 0 => { let mut n = 0; let p = v!(m("AMediaCodec_getOutputBuffer"), (P, usize, *mut usize) -> *const u8)(c, k as usize, &mut n); v264.extend_from_slice(std::slice::from_raw_parts(p, n)); if n > 0 && o.marcas & 2 == 0 { pts.push(o.pts) } v!(m("AMediaCodec_releaseOutputBuffer"), (P, usize, u8) -> c_int)(c, k as usize, 0); if o.marcas & 4 != 0 { return (v264, pts) } } _ => {} } } });
        let antes = agora(); let cores = [[1.0f32, 0.0, 0.0, 1.0], [0.0, 1.0, 0.0, 1.0], [0.0, 0.0, 1.0, 1.0]];
        for k in 0..QUADROS { let ps = pega[k % pega.len()]; let mut im = 0; assert_eq!(v!(gd(c"vkAcquireNextImageKHR"), (usize, H, u64, H, H, *mut U) -> c_int)(d, sw, !0, ps, 0, &mut im), 0); let (img, pr) = (imgs[im as usize], pronto[im as usize]);
            v!(gd(c"vkBeginCommandBuffer"), (usize, *const Info2) -> c_int)(cmd, &Info2 { t: 42, next: z(), a: 1, b: 0 }); let bar = v!(gd(c"vkCmdPipelineBarrier"), (usize, U, U, U, U, P, U, P, U, *const Barreira) -> ()); let muda = |a0, a1, l0, l1| bar(cmd, 0x1000, 0x1000, 0, 0, z(), 0, z(), 1, &Barreira { t: 45, next: z(), a0, a1, l0, l1, q0: !0, q1: !0, img, sub: [1, 0, 1, 0, 1] });
            muda(0, 0x1000, 0, 7); v!(gd(c"vkCmdClearColorImage"), (usize, H, U, *const [f32; 4], U, *const [U; 5]) -> ())(cmd, img, 7, &cores[k * 3 / QUADROS], 1, &[1, 0, 1, 0, 1]); muda(0x1000, 0, 7, 1000001002); v!(gd(c"vkEndCommandBuffer"), (usize) -> c_int)(cmd);
            assert_eq!(v!(gd(c"vkQueueSubmit"), (usize, U, *const Envio, H) -> c_int)(fila, 1, &Envio { t: 4, next: z(), nw: 1, w: &ps, est: &0x1000, nc: 1, c: &cmd, ns: 1, s: &pr }, cerca), 0);
            assert_eq!(v!(gd(c"vkQueuePresentKHR"), (usize, *const Pres) -> c_int)(fila, &Pres { t: 1000001001, next: z(), nw: 1, w: &pr, ns: 1, sw: &sw, idx: &im, res: z() }), 0);
            v!(gd(c"vkWaitForFences"), (usize, U, *const H, U, u64) -> c_int)(d, 1, &cerca, 1, !0); v!(gd(c"vkResetFences"), (usize, U, *const H) -> c_int)(d, 1, &cerca); std::thread::sleep(std::time::Duration::from_millis(33)); }
        assert_eq!(v!(m("AMediaCodec_signalEndOfInputStream"), (P) -> c_int)(c), 0); let (v264, pts) = le.join().unwrap();
        assert_eq!(pts.len(), QUADROS, "one picture out for each one drawn, the last ones included"); assert!(pts.windows(2).all(|p| p[1] > p[0]) && pts[0] >= antes && pts[QUADROS - 1] <= agora()); let dura = pts[QUADROS - 1] - pts[0]; assert!((1_400_000..4_000_000).contains(&dura), "{dura}");
        // the codec may go before the window does
        assert_eq!(v!(m("AMediaCodec_stop"), (P) -> c_int)(c), 0); assert_eq!(v!(m("AMediaCodec_delete"), (P) -> c_int)(c), 0); assert_eq!(midia::janela(jan), None); midia::quadro(jan, true, &[0; 4], 0);
        v!(gd(c"vkDeviceWaitIdle"), (usize) -> c_int)(d); v!(gd(c"vkDestroySwapchainKHR"), (usize, H, P) -> ())(d, sw, z()); assert!(C.lock().unwrap().is_empty());
        for s in pega.iter().chain(&pronto) { v!(gd(c"vkDestroySemaphore"), (usize, H, P) -> ())(d, *s, z()) } v!(gd(c"vkDestroyFence"), (usize, H, P) -> ())(d, cerca, z()); v!(gd(c"vkDestroyCommandPool"), (usize, H, P) -> ())(d, pool, z()); v!(gd(c"vkDestroyDevice"), (usize, P) -> ())(d, z()); v!(gi(c"vkDestroySurfaceKHR"), (usize, H, P) -> ())(i, s, z()); v!(gi(c"vkDestroyInstance"), (usize, P) -> ())(i, z());
        // the clip, seen by another program
        let mut p = Command::new("ffmpeg").args(["-v", "error", "-f", "h264", "-i", "pipe:0", midia::ritmo(), "passthrough", "-f", "rawvideo", "-pix_fmt", "rgb24", "pipe:1"]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap(); let mut ent = p.stdin.take().unwrap(); let th = std::thread::spawn(move || { let _ = ent.write_all(&v264); }); let o = p.wait_with_output().unwrap(); th.join().unwrap();
        let t = (w * h * 3) as usize; assert_eq!(o.stdout.len(), t * QUADROS); for (k, cor) in [(5, 0), (22, 1), (40, 2)] { let meio = t * k + ((h / 2 * w + w / 2) * 3) as usize; let px = &o.stdout[meio..meio + 3]; println!("picture {k}: {px:?}"); assert!((0..3).all(|c| if c == cor { px[c] > 200 } else { px[c] < 60 }), "picture {k}: {px:?}") }
        true }
    #[test] fn clip_from_the_window() { unsafe { let dl = v!(crate::bionic::get("dlopen").unwrap(), (S, c_int) -> P); assert!(!dl(c"libmediandk.so".as_ptr(), 2).is_null()); assert!(dl(c"libcamera2ndk.so".as_ptr(), 1).is_null(), "there is no Android camera here");
        for fmt in [37, 44] { println!("format {fmt}: {}", grava(fmt)) } } }
}
