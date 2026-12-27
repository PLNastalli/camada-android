//! List of PulseAudio/PipeWire sound outputs and microphones, for the person to choose in the settings.
use crate::c::*;
use std::sync::{atomic::{AtomicBool, AtomicU32, Ordering::SeqCst}, Mutex};
type Cb = unsafe extern "C" fn(P, *const u8, c_int, P);
/// (is a microphone, internal name, description)
type Lista = Vec<(bool, String, String)>;
/// The start of pa_sink_info and pa_source_info is the same: name, number and description. The ".monitor" ones record what is playing and aren't microphones.
unsafe extern "C" fn anota(_: P, i: *const u8, fim: c_int, l: P) { let (v, falta, mic) = &mut *(l as *mut (Lista, u32, bool)); if fim != 0 || i.is_null() { *falta -= 1; *mic = true; return } let n = txt(*(i as *const S)); if *mic && n.ends_with(".monitor") { return } v.push((*mic, n, txt(*(i.add(16) as *const S)))) }
pub unsafe fn listar() -> Option<Lista> { let l = dlopen(c"libpulse.so.0".as_ptr(), 2); if l.is_null() { return None }
    macro_rules! g { ($n:literal, ($($t:ty),*) -> $r:ty) => {{ let p = dlsym(l, $n.as_ptr()); if p.is_null() { return None } std::mem::transmute::<P, unsafe extern "C" fn($($t),*) -> $r>(p) }} }
    let m = g!(c"pa_mainloop_new", () -> P)(); let c = g!(c"pa_context_new", (P, S) -> P)(g!(c"pa_mainloop_get_api", (P) -> P)(m), c"camada-android".as_ptr()); if c.is_null() { return None }
    let (anda, estado) = (g!(c"pa_mainloop_iterate", (P, c_int, P) -> c_int), g!(c"pa_context_get_state", (P) -> c_int)); let z = std::ptr::null_mut(); let mut d: (Lista, u32, bool) = (vec![], 2, false);
    // 1: doesn't start a sound server that isn't running. The answers come in the order of the requests: outputs first
    if g!(c"pa_context_connect", (P, S, c_int, P) -> c_int)(c, std::ptr::null(), 1, z) >= 0 { let mut pediu = false; let t = std::time::Instant::now(); while d.1 > 0 && t.elapsed().as_secs() < 3 { if anda(m, 0, z) < 0 { break } match estado(c) { 5 | 6 => break, 4 if !pediu => { pediu = true; let p = &mut d as *mut _ as P; g!(c"pa_context_get_sink_info_list", (P, Cb, P) -> P)(c, anota, p); g!(c"pa_context_get_source_info_list", (P, Cb, P) -> P)(c, anota, p); } _ => std::thread::sleep(std::time::Duration::from_millis(2)) } } }
    g!(c"pa_context_disconnect", (P) -> ())(c); g!(c"pa_context_unref", (P) -> ())(c); g!(c"pa_mainloop_free", (P) -> ())(m); (d.1 == 0).then_some(d.0) }
/// --sounds: type, internal name and description separated by tabs.
/// `old`: asked for by the old name, as the launcher does, so the types keep the old words.
pub unsafe fn mostrar(old: bool) { let words = if old { ["saida", "microfone"] } else { ["output", "microphone"] }; for (mic, n, d) in listar().unwrap_or_default() { println!("{}\t{n}\t{}", words[mic as usize], d.replace(['\t', '\n'], " ")) } }
/// The choice on each side (output, microphone), "" for the system default. Starts from the settings and can change while the game is open, through the launcher. The list in Roblox's menu is fixed in its engine and can't show Linux's devices.
static ESCOLHA: Mutex<Option<[String; 2]>> = Mutex::new(None);
/// Changes with every switch: whatever is playing or recording closes and opens again on the new device.
pub static VEZ: AtomicU32 = AtomicU32::new(0);
fn com<T>(f: impl FnOnce(&mut [String; 2]) -> T) -> T { f(ESCOLHA.lock().unwrap().get_or_insert_with(|| ["CAMADA_SAIDA", "CAMADA_ENTRADA"].map(|v| std::env::var(v).ok().filter(|v| v != "auto").unwrap_or_default()))) }
/// None means the system default.
pub fn escolhido(mic: bool) -> Option<std::ffi::CString> { com(|e| e[mic as usize].clone()).split('\0').next().filter(|v| !v.is_empty()).and_then(|v| std::ffi::CString::new(v).ok()) }
pub fn trocar(mic: bool, n: &str) { let n = if n == "auto" { "" } else { n }; if com(|e| std::mem::replace(&mut e[mic as usize], n.into()) != n) { VEZ.fetch_add(1, SeqCst); } }
/// With a device chosen, checks every 5 s whether it was turned off and came back. While it is missing, sound stays on the system's: either the sound server moves it, or opening falls back to it.
pub fn vigiar(mic: bool) { if cfg!(test) && std::env::var_os("CAMADA_TESTE_SOM").is_none() { return } static OLHANDO: [AtomicBool; 2] = [AtomicBool::new(false), AtomicBool::new(false)]; if OLHANDO[mic as usize].swap(true, SeqCst) { return }
    std::thread::spawn(move || { let mut tinha = (String::new(), true); loop { let q = com(|e| e[mic as usize].clone()); if q.is_empty() { break } let ha = unsafe { listar() }.unwrap_or_default().iter().any(|x| x.0 == mic && x.1 == q);
        if ha && tinha.0 == q && !tinha.1 { println!("[audio] {} is back", if mic { "the chosen microphone" } else { "the chosen output" }); VEZ.fetch_add(1, SeqCst); } tinha = (q, ha); std::thread::sleep(std::time::Duration::from_secs(5)) } OLHANDO[mic as usize].store(false, SeqCst) }); }
/// Request from the launcher while the game is open: "saida", "microfone" and "ouvir", with the value from the settings.
pub fn pedido(t: &str) { match t.split_once('\t') { Some(("saida", n)) => trocar(false, n), Some(("microfone", n)) => trocar(true, n), Some(("ouvir", v)) => { crate::sles::MUDO.store(1 + (v == "0") as u8, SeqCst); VEZ.fetch_add(1, SeqCst); } _ => {} } }
#[cfg(test)] mod t { use super::*;
    #[test] fn change_with_the_game_open() { let v = VEZ.load(SeqCst); trocar(false, "fone"); assert_eq!((escolhido(false).unwrap().to_str().unwrap(), VEZ.load(SeqCst)), ("fone", v + 1)); trocar(false, "fone"); assert_eq!(VEZ.load(SeqCst), v + 1); pedido("saida\tauto"); assert!(escolhido(false).is_none()); pedido("lixo"); pedido("x\ty"); assert_eq!(VEZ.load(SeqCst), v + 2); }
}
