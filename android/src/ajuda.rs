//! Ajudante fora do isolamento: mostra avisos do sistema e abre a página de Robux ou a pasta de capturas. O jogo isolado não alcança o D-Bus nem abre programas.
//! Ele aceita só os pedidos da lista abaixo, com textos e endereços que moram aqui: um jogo comprometido não consegue mostrar outra mensagem nem abrir outro lugar.
use crate::c::*;
use std::{io::{BufRead, Write}, os::fd::{FromRawFd, IntoRawFd}, path::Path, process::{Command, Stdio}, sync::{mpsc, Mutex}, time::{Duration, Instant}};
extern "C" { fn fcntl(fd: c_int, c: c_int, ...) -> c_int; }
/// A loja do próprio Roblox. É a pessoa quem compra, no navegador dela.
const ROBUX: &str = "https://www.roblox.com/upgrades/robux";
#[derive(Debug, PartialEq, Clone)] enum Pede { Aviso { titulo: &'static str, texto: String, pasta: bool }, Robux, Pasta }
/// Uma linha: o pedido e, nas capturas, o nome do arquivo.
fn entender(l: &str) -> Option<Pede> { let (k, a) = l.split_once('\t').unwrap_or((l, "")); let av = |titulo, texto: &str, pasta| Some(Pede::Aviso { titulo, texto: texto.into(), pasta });
    // só o nome de um arquivo como os que a captura cria
    let nome = || (a.len() <= 80 && a.starts_with("Roblox ") && a.chars().all(|c| c.is_ascii_alphanumeric() || " .-()".contains(c))).then_some(a);
    match k { "foto" => av("Captura salva", nome()?, true), "video" => av("Gravação salva", nome()?, true), "sem-gravar" => av("Não consegui gravar", "Instale o ffmpeg e tente de novo.", false), "caiu" => av("A internet caiu", "O Roblox volta para o jogo quando a conexão voltar.", false), "voltou" => av("A internet voltou", "Entrando de novo no jogo.", false),
        "copiado" => av("Link copiado", "Cole onde quiser compartilhar.", false), "robux" => Some(Pede::Robux), "pasta" => Some(Pede::Pasta), _ => None } }

// ---- do lado do jogo
static CANO: Mutex<Option<std::fs::File>> = Mutex::new(None);
/// Antes do isolamento. O jogo herda só a ponta de escrita.
pub fn iniciar() { let Ok(eu) = std::env::current_exe() else { return }; match Command::new(eu).arg("--ajudante").stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() { Ok(mut f) => { let fd = f.stdin.take().unwrap().into_raw_fd(); unsafe { fcntl(fd, 4, 0o4001 as c_int); } std::env::set_var("CAMADA_AJUDA_FD", fd.to_string()) } Err(e) => eprintln!("[avisos] {e}") } }
/// Logo antes de trocar este processo pelo do isolamento; até aí os plugins, que nascem antes, não a recebem.
pub fn passar() { if let Some(fd) = std::env::var("CAMADA_AJUDA_FD").ok().and_then(|f| f.parse::<c_int>().ok()) { unsafe { fcntl(fd, 2, 0 as c_int); } } }
/// Dentro do jogo: assume a ponta de escrita e não a passa para o ffmpeg nem para a janela web.
pub fn ligar() { if std::env::var_os("CAMADA_AJUDA_FD").is_none() && std::env::var_os("CAMADA_SANDBOX").is_none() { iniciar() } let Some(fd) = std::env::var("CAMADA_AJUDA_FD").ok().and_then(|f| f.parse::<c_int>().ok()).filter(|f| *f > 2) else { return }; std::env::remove_var("CAMADA_AJUDA_FD"); unsafe { if fcntl(fd, 2, 1 as c_int) >= 0 { *CANO.lock().unwrap() = Some(std::fs::File::from_raw_fd(fd)) } } }
fn manda(l: &str) -> bool { CANO.lock().unwrap().as_mut().is_some_and(|f| f.write_all(format!("{l}\n").as_bytes()).is_ok()) }
/// Teste do isolamento: há alguém lendo do outro lado do cano? Uma linha desconhecida é ignorada por ele.
pub fn responde() -> bool { ligar(); std::thread::sleep(Duration::from_millis(200)); manda("oi") }
/// Avisos podem ser desligados nos ajustes; o que a pessoa pediu com um clique (abrir a loja) não depende disso.
pub fn avisar(k: &str, arquivo: &str) { if crate::ajustes::ligado("CAMADA_AVISOS", true) { let n = Path::new(arquivo).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(); manda(&if n.is_empty() { k.into() } else { format!("{k}\t{n}") }); } }
pub fn robux() -> bool { manda("robux") }

// ---- do lado de fora
/// No máximo um de cada por intervalo: um jogo com defeito não enche a tela de avisos nem de abas.
#[derive(Default)] struct Freio(Vec<(u8, Instant)>);
impl Freio { fn passa(&mut self, p: &Pede, t: Instant) -> bool { let (k, ms) = match p { Pede::Aviso { .. } => (0, 800), Pede::Robux => (1, 3000), Pede::Pasta => (2, 1500) }; if self.0.iter().any(|x| x.0 == k && t.saturating_duration_since(x.1).as_millis() < ms) { return false } self.0.retain(|x| x.0 != k); self.0.push((k, t)); true } }
fn abrir(o: &str) { let _ = Command::new("xdg-open").arg(o).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map(|mut f| std::thread::spawn(move || f.wait())); }
fn pasta() { let d = std::env::var("CAMADA_CAPTURAS").map(Into::into).unwrap_or_else(|_| crate::ajustes::capturas()); let _ = std::fs::create_dir_all(&d); abrir(&d.to_string_lossy()) }
/// Avisos pelo org.freedesktop.Notifications, com o GIO que o GTK já traz. Um clique no aviso de uma captura abre a pasta.
struct Dbus { l: P, c: P }
static CLICADO: Mutex<Vec<u32>> = Mutex::new(vec![]);
unsafe extern "C" fn sinal(_: P, _: S, _: S, _: S, _: S, v: P, u: P) { let f: unsafe extern "C" fn(P, S, ...) = std::mem::transmute(u); let (mut id, mut a) = (0u32, std::ptr::null::<c_char>()); f(v, c"(u&s)".as_ptr(), &mut id, &mut a); if txt(a) == "default" { CLICADO.lock().unwrap().push(id) } }
macro_rules! g { ($l:expr, $n:literal, $t:ty) => {{ let p = dlsym($l, $n.as_ptr()); if p.is_null() { return None } std::mem::transmute::<P, $t>(p) }} }
impl Dbus {
    unsafe fn abrir() -> Option<Dbus> { let l = dlopen(c"libgio-2.0.so.0".as_ptr(), 2); if l.is_null() { return None } let z = std::ptr::null_mut(); let c = g!(l, c"g_bus_get_sync", unsafe extern "C" fn(c_int, P, P) -> P)(2, z, z); if c.is_null() { return None }
        g!(l, c"g_dbus_connection_set_exit_on_close", unsafe extern "C" fn(P, c_int))(c, 0); let ler = dlsym(l, c"g_variant_get".as_ptr()); if !ler.is_null() { g!(l, c"g_dbus_connection_signal_subscribe", unsafe extern "C" fn(P, S, S, S, S, S, c_int, unsafe extern "C" fn(P, S, S, S, S, P, P), P, P) -> u32)(c, c"org.freedesktop.Notifications".as_ptr(), c"org.freedesktop.Notifications".as_ptr(), c"ActionInvoked".as_ptr(), c"/org/freedesktop/Notifications".as_ptr(), std::ptr::null(), 0, sinal, ler, z); } Some(Dbus { l, c }) }
    unsafe fn avisar(&self, titulo: &str, texto: &str, acao: bool) -> Option<u32> { let l = self.l; let z = std::ptr::null_mut(); let q = |t: &str| format!("'{}'", t.replace('\\', "\\\\").replace('\'', "\\'")); let icone = std::env::var("FLATPAK_ID").unwrap_or("camada-android".into());
        // o corpo aceita marcação: os textos são daqui ou nomes de arquivo sem < nem &
        let v = std::ffi::CString::new(format!("({}, uint32 0, {}, {}, {}, {}, @a{{sv}} {{}}, 6000)", q("camada-android"), q(&icone), q(titulo), q(texto), if acao { "['default', 'Abrir a pasta']" } else { "@as []" })).ok()?;
        let p = g!(l, c"g_variant_parse", unsafe extern "C" fn(P, S, S, P, P) -> P)(z, v.as_ptr(), std::ptr::null(), z, z); if p.is_null() { return None }
        let r = g!(l, c"g_dbus_connection_call_sync", unsafe extern "C" fn(P, S, S, S, S, P, P, c_int, c_int, P, P) -> P)(self.c, c"org.freedesktop.Notifications".as_ptr(), c"/org/freedesktop/Notifications".as_ptr(), c"org.freedesktop.Notifications".as_ptr(), c"Notify".as_ptr(), p, z, 0, 3000, z, z); if r.is_null() { return None }
        let mut id = 0u32; g!(l, c"g_variant_get", unsafe extern "C" fn(P, S, ...))(r, c"(u)".as_ptr(), &mut id); g!(l, c"g_variant_unref", unsafe extern "C" fn(P))(r); Some(id) }
    unsafe fn gira(&self) -> Option<()> { let f = g!(self.l, c"g_main_context_iteration", unsafe extern "C" fn(P, c_int) -> c_int); while f(std::ptr::null_mut(), 0) != 0 {} Some(()) }
}
/// --ajudante: vive enquanto o jogo segura a outra ponta do cano.
pub fn processo() -> ! { unsafe { extern "C" { fn prctl(o: c_int, ...) -> c_int; } prctl(15, c"camada-ajuda".as_ptr()); } let (tx, rx) = mpsc::channel(); std::thread::spawn(move || { for l in std::io::BufReader::new(std::io::stdin()).lines() { let Ok(l) = l else { break }; if let Some(p) = entender(&l) { if tx.send(p).is_err() { break } } } });
    let mut d: Option<Dbus> = None; let mut freio = Freio::default(); let mut com_pasta: Vec<u32> = vec![];
    loop { match rx.recv_timeout(Duration::from_millis(if com_pasta.is_empty() { 60_000 } else { 200 })) { Err(mpsc::RecvTimeoutError::Disconnected) => std::process::exit(0), Err(_) => {}
            Ok(p) if !freio.passa(&p, Instant::now()) => {} Ok(Pede::Robux) => abrir(ROBUX), Ok(Pede::Pasta) => pasta(),
            Ok(Pede::Aviso { titulo, texto, pasta }) => unsafe { if d.is_none() { d = Dbus::abrir() } match d.as_ref().and_then(|d| d.avisar(titulo, &texto, pasta)) { Some(id) if pasta => { com_pasta.push(id); if com_pasta.len() > 8 { com_pasta.remove(0); } } Some(_) => {} None => d = None } } }
        if let Some(d) = &d { unsafe { d.gira(); } } for id in std::mem::take(&mut *CLICADO.lock().unwrap()) { if let Some(k) = com_pasta.iter().position(|x| *x == id) { com_pasta.remove(k); pasta() } } } }
#[cfg(test)] mod t { use super::*;
    #[test] fn so_o_que_esta_na_lista() { assert_eq!(entender("robux"), Some(Pede::Robux)); assert_eq!(entender("robux\thttps://mal.com"), Some(Pede::Robux)); assert!(matches!(entender("foto\tRoblox 2026-12-27 10-00-00 (1).png"), Some(Pede::Aviso { pasta: true, .. })));
        for l in ["", "foto", "foto\t../../x", "foto\tRoblox <b>oi</b>.png", "foto\tSua conta foi banida", "abrir\thttps://x", "video\tRoblox /etc/passwd", "aviso\toi"] { assert_eq!(entender(l), None, "{l}") }
        let mut f = Freio::default(); let t = Instant::now(); assert!(f.passa(&Pede::Robux, t) && !f.passa(&Pede::Robux, t + Duration::from_millis(2900)) && f.passa(&Pede::Pasta, t) && f.passa(&Pede::Robux, t + Duration::from_millis(3000))); }
}
