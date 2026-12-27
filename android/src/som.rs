//! Lista de saídas de som e microfones do PulseAudio/PipeWire, para a pessoa escolher nos ajustes.
use crate::c::*;
type Cb = unsafe extern "C" fn(P, *const u8, c_int, P);
/// (é microfone, nome interno, descrição)
type Lista = Vec<(bool, String, String)>;
/// O começo de pa_sink_info e pa_source_info é igual: nome, número e descrição. Os ".monitor" gravam o que está tocando e não são microfones.
unsafe extern "C" fn anota(_: P, i: *const u8, fim: c_int, l: P) { let (v, falta, mic) = &mut *(l as *mut (Lista, u32, bool)); if fim != 0 || i.is_null() { *falta -= 1; *mic = true; return } let n = txt(*(i as *const S)); if *mic && n.ends_with(".monitor") { return } v.push((*mic, n, txt(*(i.add(16) as *const S)))) }
pub unsafe fn listar() -> Option<Lista> { let l = dlopen(c"libpulse.so.0".as_ptr(), 2); if l.is_null() { return None }
    macro_rules! g { ($n:literal, ($($t:ty),*) -> $r:ty) => {{ let p = dlsym(l, $n.as_ptr()); if p.is_null() { return None } std::mem::transmute::<P, unsafe extern "C" fn($($t),*) -> $r>(p) }} }
    let m = g!(c"pa_mainloop_new", () -> P)(); let c = g!(c"pa_context_new", (P, S) -> P)(g!(c"pa_mainloop_get_api", (P) -> P)(m), c"camada-android".as_ptr()); if c.is_null() { return None }
    let (anda, estado) = (g!(c"pa_mainloop_iterate", (P, c_int, P) -> c_int), g!(c"pa_context_get_state", (P) -> c_int)); let z = std::ptr::null_mut(); let mut d: (Lista, u32, bool) = (vec![], 2, false);
    // 1: não abre um servidor de som que não está aberto. As respostas vêm na ordem dos pedidos: primeiro as saídas
    if g!(c"pa_context_connect", (P, S, c_int, P) -> c_int)(c, std::ptr::null(), 1, z) >= 0 { let mut pediu = false; let t = std::time::Instant::now(); while d.1 > 0 && t.elapsed().as_secs() < 3 { if anda(m, 0, z) < 0 { break } match estado(c) { 5 | 6 => break, 4 if !pediu => { pediu = true; let p = &mut d as *mut _ as P; g!(c"pa_context_get_sink_info_list", (P, Cb, P) -> P)(c, anota, p); g!(c"pa_context_get_source_info_list", (P, Cb, P) -> P)(c, anota, p); } _ => std::thread::sleep(std::time::Duration::from_millis(2)) } } }
    g!(c"pa_context_disconnect", (P) -> ())(c); g!(c"pa_context_unref", (P) -> ())(c); g!(c"pa_mainloop_free", (P) -> ())(m); (d.1 == 0).then_some(d.0) }
/// --sons: tipo, nome interno e descrição separados por tabulação.
pub unsafe fn mostrar() { for (mic, n, d) in listar().unwrap_or_default() { println!("{}\t{n}\t{}", if mic { "microfone" } else { "saida" }, d.replace(['\t', '\n'], " ")) } }
/// O aparelho escolhido nos ajustes; nenhum quer dizer o padrão do sistema.
pub fn escolhido(mic: bool) -> Option<std::ffi::CString> { std::env::var(if mic { "CAMADA_ENTRADA" } else { "CAMADA_SAIDA" }).ok().filter(|v| !v.is_empty() && v != "auto").and_then(|v| std::ffi::CString::new(v).ok()) }
