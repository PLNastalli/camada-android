//! Medidor sobre o jogo (F8): FPS, quadro mais lento, CPU, GPU, memória e ping. Aqui só se calcula e pinta a imagem; quem a coloca no quadro é quadro.rs.
use crate::c::*;
use std::sync::{atomic::{AtomicBool, AtomicU64, Ordering::SeqCst}, Arc, Mutex};
static ABERTO: AtomicBool = AtomicBool::new(false);
pub static LENTO: AtomicU64 = AtomicU64::new(0);
#[derive(Clone)] pub struct Img { pub w: usize, pub h: usize, pub bgra: Arc<Vec<u8>>, pub ver: u64 }
static IMG: Mutex<Option<Img>> = Mutex::new(None);
pub fn aberto() -> bool { ABERTO.load(SeqCst) }
pub fn alternar() { ABERTO.fetch_xor(true, SeqCst); }
pub fn imagem() -> Option<Img> { if aberto() || crate::captura::gravando() { IMG.lock().unwrap().clone() } else { None } }
/// Chamado a cada quadro: guarda o maior intervalo.
pub fn quadro() { static U: Mutex<Option<std::time::Instant>> = Mutex::new(None); let mut u = U.lock().unwrap(); if let Some(t) = *u { LENTO.fetch_max(t.elapsed().as_micros() as u64, SeqCst); } *u = Some(std::time::Instant::now()); }
fn cpu() -> Option<u64> { let t = std::fs::read_to_string("/proc/self/stat").ok()?; let p: Vec<&str> = t.rsplit_once(')')?.1.split_whitespace().collect(); Some(p.get(11)?.parse::<u64>().ok()? + p.get(12)?.parse::<u64>().ok()?) }
fn ram() -> u64 { std::fs::read_to_string("/proc/self/statm").ok().and_then(|t| t.split(' ').nth(1)?.parse::<u64>().ok()).unwrap_or(0) * 4 / 1024 }
/// Uso da placa inteira: NVIDIA pela NVML, AMD pelo sysfs. Na Intel não há um número simples.
fn gpu() -> Option<u32> { unsafe { static N: std::sync::OnceLock<(usize, usize)> = std::sync::OnceLock::new();
    let (f, d) = *N.get_or_init(|| { let l = dlopen(c"libnvidia-ml.so.1".as_ptr(), 2); if l.is_null() { return (0, 0) } let g = |n: &std::ffi::CStr| dlsym(l, n.as_ptr()); let (i, h, u) = (g(c"nvmlInit_v2"), g(c"nvmlDeviceGetHandleByIndex_v2"), g(c"nvmlDeviceGetUtilizationRates")); if i.is_null() || h.is_null() || u.is_null() { return (0, 0) }
        let i: unsafe extern "C" fn() -> c_int = std::mem::transmute(i); let h: unsafe extern "C" fn(u32, *mut usize) -> c_int = std::mem::transmute(h); let mut d = 0; if i() != 0 || h(0, &mut d) != 0 { return (0, 0) } (u as usize, d) });
    if f != 0 { let f: unsafe extern "C" fn(usize, *mut [u32; 2]) -> c_int = std::mem::transmute(f); let mut r = [0; 2]; if f(d, &mut r) == 0 { return Some(r[0]) } }
    std::fs::read_dir("/sys/class/drm").ok()?.flatten().find_map(|e| std::fs::read_to_string(e.path().join("device/gpu_busy_percent")).ok()?.trim().parse().ok()) } }
fn pintar(l: &[(String, String)], z: f64) -> Option<Img> { unsafe { let (w, h) = ((196.0 * z) as usize, ((16 + 19 * l.len()) as f64 * z) as usize); let mut b = vec![0u8; w * h * 4]; let lb = dlopen(c"libcairo.so.2".as_ptr(), 2); if lb.is_null() { return None }
    macro_rules! g { ($n:literal, ($($t:ty),*) -> $r:ty) => {{ let p = dlsym(lb, $n.as_ptr()); if p.is_null() { return None } std::mem::transmute::<P, unsafe extern "C" fn($($t),*) -> $r>(p) }} }
    let s = g!(c"cairo_image_surface_create_for_data", (*mut u8, c_int, c_int, c_int, c_int) -> P)(b.as_mut_ptr(), 0, w as c_int, h as c_int, (w * 4) as c_int); let r = g!(c"cairo_create", (P) -> P)(s); let cor = g!(c"cairo_set_source_rgb", (P, f64, f64, f64) -> ()); cor(r, 0.09, 0.09, 0.11); g!(c"cairo_paint", (P) -> ())(r);
    g!(c"cairo_select_font_face", (P, S, c_int, c_int) -> ())(r, c"sans-serif".as_ptr(), 0, 1); g!(c"cairo_set_font_size", (P, f64) -> ())(r, 13.0 * z); let (mv, tx, ex) = (g!(c"cairo_move_to", (P, f64, f64) -> ()), g!(c"cairo_show_text", (P, S) -> ()), g!(c"cairo_text_extents", (P, S, *mut [f64; 6]) -> ()));
    for (i, (a, v)) in l.iter().enumerate() { let y = (21.0 + 19.0 * i as f64) * z; let (a, v) = (std::ffi::CString::new(a.as_str()).ok()?, std::ffi::CString::new(v.as_str()).ok()?); cor(r, 0.62, 0.62, 0.68); mv(r, 10.0 * z, y); tx(r, a.as_ptr()); let mut e = [0.0; 6]; ex(r, v.as_ptr(), &mut e); cor(r, 1.0, 1.0, 1.0); mv(r, w as f64 - 10.0 * z - e[4], y); tx(r, v.as_ptr()) }
    g!(c"cairo_destroy", (P) -> ())(r); g!(c"cairo_surface_flush", (P) -> ())(s); g!(c"cairo_surface_destroy", (P) -> ())(s); static V: AtomicU64 = AtomicU64::new(1); Some(Img { w, h, bgra: Arc::new(b), ver: V.fetch_add(1, SeqCst) }) } }
pub fn iniciar() { ABERTO.store(crate::ajustes::ligado("CAMADA_MEDIDOR", false), SeqCst); std::thread::spawn(|| { let nuc = std::thread::available_parallelism().map_or(1, |n| n.get()) as f64; let mut a = (std::time::Instant::now(), crate::egl::QUADROS.load(SeqCst), cpu().unwrap_or(0)); loop {
    std::thread::sleep(std::time::Duration::from_millis(500)); let (ab, gr) = (aberto(), crate::captura::gravando()); let s = a.0.elapsed().as_secs_f64(); if !ab && !gr { a = (std::time::Instant::now(), crate::egl::QUADROS.load(SeqCst), cpu().unwrap_or(0)); LENTO.store(0, SeqCst); *IMG.lock().unwrap() = None; continue }
    let (q, c) = (crate::egl::QUADROS.load(SeqCst), cpu().unwrap_or(0)); let mut l = vec![]; if ab { let p = crate::jogo::PING.load(SeqCst); l = vec![("FPS".into(), format!("{:.0}", (q - a.1) as f64 / s)), ("Quadro mais lento".into(), format!("{:.1} ms", LENTO.swap(0, SeqCst) as f64 / 1000.0)), ("CPU".into(), format!("{:.0}%", (c - a.2) as f64 / s / nuc)), ("GPU".to_string(), gpu().map_or("-".into(), |g| format!("{g}%"))), ("RAM".into(), format!("{} MB", ram())), ("Ping Roblox".into(), if p == !0 { "-".into() } else { format!("{p} ms") })] }
    if gr { l.push(("Gravando".into(), crate::captura::tempo())) } a = (std::time::Instant::now(), q, c); *IMG.lock().unwrap() = pintar(&l, crate::janela::escala() as f64); } }); }
#[cfg(test)] mod t { #[test] fn pinta() { if let Some(i) = super::pintar(&[("FPS".into(), "60".into())], 1.0) { assert_eq!((i.w, i.h, i.bgra.len()), (196, 35, 196 * 35 * 4)); assert!(i.bgra.iter().any(|b| *b > 200)); } assert!(super::ram() > 0 && super::cpu().is_some()); } }
