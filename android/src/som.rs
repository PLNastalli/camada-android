//! Lista de saídas de som e microfones do PulseAudio/PipeWire, para a pessoa escolher nos ajustes.
use crate::c::*;
use std::sync::{atomic::{AtomicBool, AtomicU32, Ordering::SeqCst}, Mutex};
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
/// O escolhido de cada lado (saída, microfone), "" para o padrão do sistema. Começa pelos ajustes e pode mudar com o jogo aberto, pelo launcher. A lista do menu do Roblox é fixa no motor dele e não pode mostrar os aparelhos do Linux.
static ESCOLHA: Mutex<Option<[String; 2]>> = Mutex::new(None);
/// Muda a cada troca: quem está tocando ou gravando fecha e abre de novo no aparelho novo.
pub static VEZ: AtomicU32 = AtomicU32::new(0);
fn com<T>(f: impl FnOnce(&mut [String; 2]) -> T) -> T { f(ESCOLHA.lock().unwrap().get_or_insert_with(|| ["CAMADA_SAIDA", "CAMADA_ENTRADA"].map(|v| std::env::var(v).ok().filter(|v| v != "auto").unwrap_or_default()))) }
/// Nenhum quer dizer o padrão do sistema.
pub fn escolhido(mic: bool) -> Option<std::ffi::CString> { com(|e| e[mic as usize].clone()).split('\0').next().filter(|v| !v.is_empty()).and_then(|v| std::ffi::CString::new(v).ok()) }
pub fn trocar(mic: bool, n: &str) { let n = if n == "auto" { "" } else { n }; if com(|e| std::mem::replace(&mut e[mic as usize], n.into()) != n) { VEZ.fetch_add(1, SeqCst); } }
/// Com um aparelho escolhido, olha de 5 em 5 s se ele foi desligado e voltou. Enquanto falta, o som fica no do sistema: o próprio servidor de som muda, ou a abertura cai nele.
pub fn vigiar(mic: bool) { if cfg!(test) && std::env::var_os("CAMADA_TESTE_SOM").is_none() { return } static OLHANDO: [AtomicBool; 2] = [AtomicBool::new(false), AtomicBool::new(false)]; if OLHANDO[mic as usize].swap(true, SeqCst) { return }
    std::thread::spawn(move || { let mut tinha = (String::new(), true); loop { let q = com(|e| e[mic as usize].clone()); if q.is_empty() { break } let ha = unsafe { listar() }.unwrap_or_default().iter().any(|x| x.0 == mic && x.1 == q);
        if ha && tinha.0 == q && !tinha.1 { println!("[audio] {} voltou", if mic { "o microfone escolhido" } else { "a saída escolhida" }); VEZ.fetch_add(1, SeqCst); } tinha = (q, ha); std::thread::sleep(std::time::Duration::from_secs(5)) } OLHANDO[mic as usize].store(false, SeqCst) }); }
/// Pedido do launcher com o jogo aberto: "saida", "microfone" e "ouvir", com o valor dos ajustes.
pub fn pedido(t: &str) { match t.split_once('\t') { Some(("saida", n)) => trocar(false, n), Some(("microfone", n)) => trocar(true, n), Some(("ouvir", v)) => { crate::sles::MUDO.store(1 + (v == "0") as u8, SeqCst); VEZ.fetch_add(1, SeqCst); } _ => {} } }
#[cfg(test)] mod t { use super::*;
    #[test] fn troca_com_o_jogo_aberto() { let v = VEZ.load(SeqCst); trocar(false, "fone"); assert_eq!((escolhido(false).unwrap().to_str().unwrap(), VEZ.load(SeqCst)), ("fone", v + 1)); trocar(false, "fone"); assert_eq!(VEZ.load(SeqCst), v + 1); pedido("saida\tauto"); assert!(escolhido(false).is_none()); pedido("lixo"); pedido("x\ty"); assert_eq!(VEZ.load(SeqCst), v + 2); }
}
