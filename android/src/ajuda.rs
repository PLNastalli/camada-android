//! Helper outside the sandbox: shows system notices and opens the Robux page or the captures folder. The sandboxed game can't reach D-Bus or start programs.
//! It only accepts the requests in the list below, with texts and addresses that live here: a compromised game can't show another message or open another place.
use crate::c::*;
use std::{io::{BufRead, Write}, os::fd::{FromRawFd, IntoRawFd}, path::Path, process::{Command, Stdio}, sync::{mpsc, Mutex}, time::{Duration, Instant}};
extern "C" { fn fcntl(fd: c_int, c: c_int, ...) -> c_int; }
/// Roblox's own store. The person does the buying, in their browser.
const ROBUX: &str = "https://www.roblox.com/upgrades/robux";
#[derive(Debug, PartialEq, Clone)] enum Pede { Aviso { titulo: &'static str, texto: String, pasta: bool }, Robux, Pasta }
/// One line: the request and, for captures, the file name.
fn entender(l: &str) -> Option<Pede> { let (k, a) = l.split_once('\t').unwrap_or((l, "")); let av = |titulo, texto: &str, pasta| Some(Pede::Aviso { titulo, texto: texto.into(), pasta });
    // only the name of a file like the ones a capture creates
    let nome = || (a.len() <= 80 && a.starts_with("Roblox ") && a.chars().all(|c| c.is_ascii_alphanumeric() || " .-()".contains(c))).then_some(a);
    match k { "foto" => av("Screenshot saved", nome()?, true), "video" => av("Recording saved", nome()?, true), "sem-gravar" => av("Couldn't record", "Install ffmpeg and try again.", false), "caiu" => av("Your internet dropped", "Roblox goes back to the game when the connection returns.", false), "voltou" => av("Your internet is back", "Joining the game again.", false),
        "copiado" => av("Link copied", "Paste it wherever you want to share it.", false), "robux" => Some(Pede::Robux), "pasta" => Some(Pede::Pasta), _ => None } }

// ---- on the game's side
static CANO: Mutex<Option<std::fs::File>> = Mutex::new(None);
/// Before the sandbox. The game only inherits the writing end.
pub fn iniciar() { let Ok(eu) = std::env::current_exe() else { return }; match Command::new(eu).arg("--helper").stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() { Ok(mut f) => { let fd = f.stdin.take().unwrap().into_raw_fd(); unsafe { fcntl(fd, 4, 0o4001 as c_int); } std::env::set_var("CAMADA_AJUDA_FD", fd.to_string()) } Err(e) => eprintln!("[notices] {e}") } }
/// Right before this process is replaced by the sandboxed one; until then plugins, which start earlier, don't receive it.
pub fn passar() { if let Some(fd) = std::env::var("CAMADA_AJUDA_FD").ok().and_then(|f| f.parse::<c_int>().ok()) { unsafe { fcntl(fd, 2, 0 as c_int); } } }
/// Inside the game: takes over the writing end and doesn't pass it on to ffmpeg or the web window.
pub fn ligar() { if std::env::var_os("CAMADA_AJUDA_FD").is_none() && std::env::var_os("CAMADA_SANDBOX").is_none() { iniciar() } let Some(fd) = std::env::var("CAMADA_AJUDA_FD").ok().and_then(|f| f.parse::<c_int>().ok()).filter(|f| *f > 2) else { return }; std::env::remove_var("CAMADA_AJUDA_FD"); unsafe { if fcntl(fd, 2, 1 as c_int) >= 0 { *CANO.lock().unwrap() = Some(std::fs::File::from_raw_fd(fd)) } } }
fn manda(l: &str) -> bool { CANO.lock().unwrap().as_mut().is_some_and(|f| f.write_all(format!("{l}\n").as_bytes()).is_ok()) }
/// Sandbox test: is anyone reading the other end of the pipe? It ignores a line it doesn't know.
pub fn responde() -> bool { ligar(); std::thread::sleep(Duration::from_millis(200)); manda("oi") }
/// Notices can be turned off in the settings; what the person asked for with a click (opening the store) doesn't depend on that.
pub fn avisar(k: &str, arquivo: &str) { if crate::ajustes::ligado("CAMADA_AVISOS", true) { let n = Path::new(arquivo).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(); manda(&if n.is_empty() { k.into() } else { format!("{k}\t{n}") }); } }
pub fn robux() -> bool { manda("robux") }

// ---- on the outside
/// At most one of each per interval: a misbehaving game can't fill the screen with notices or tabs.
#[derive(Default)] struct Freio(Vec<(u8, Instant)>);
impl Freio { fn passa(&mut self, p: &Pede, t: Instant) -> bool { let (k, ms) = match p { Pede::Aviso { .. } => (0, 800), Pede::Robux => (1, 3000), Pede::Pasta => (2, 1500) }; if self.0.iter().any(|x| x.0 == k && t.saturating_duration_since(x.1).as_millis() < ms) { return false } self.0.retain(|x| x.0 != k); self.0.push((k, t)); true } }
fn abrir(o: &str) { let _ = Command::new("xdg-open").arg(o).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map(|mut f| std::thread::spawn(move || f.wait())); }
fn pasta() { let d = std::env::var("CAMADA_CAPTURAS").map(Into::into).unwrap_or_else(|_| crate::ajustes::capturas()); let _ = std::fs::create_dir_all(&d); abrir(&d.to_string_lossy()) }
/// Notices through org.freedesktop.Notifications, with the GIO that GTK already brings. Clicking a capture's notice opens the folder.
struct Dbus { l: P, c: P }
static CLICADO: Mutex<Vec<u32>> = Mutex::new(vec![]);
unsafe extern "C" fn sinal(_: P, _: S, _: S, _: S, _: S, v: P, u: P) { let f: unsafe extern "C" fn(P, S, ...) = std::mem::transmute(u); let (mut id, mut a) = (0u32, std::ptr::null::<c_char>()); f(v, c"(u&s)".as_ptr(), &mut id, &mut a); if txt(a) == "default" { CLICADO.lock().unwrap().push(id) } }
macro_rules! g { ($l:expr, $n:literal, $t:ty) => {{ let p = dlsym($l, $n.as_ptr()); if p.is_null() { return None } std::mem::transmute::<P, $t>(p) }} }
impl Dbus {
    unsafe fn abrir() -> Option<Dbus> { let l = dlopen(c"libgio-2.0.so.0".as_ptr(), 2); if l.is_null() { return None } let z = std::ptr::null_mut(); let c = g!(l, c"g_bus_get_sync", unsafe extern "C" fn(c_int, P, P) -> P)(2, z, z); if c.is_null() { return None }
        g!(l, c"g_dbus_connection_set_exit_on_close", unsafe extern "C" fn(P, c_int))(c, 0); let ler = dlsym(l, c"g_variant_get".as_ptr()); if !ler.is_null() { g!(l, c"g_dbus_connection_signal_subscribe", unsafe extern "C" fn(P, S, S, S, S, S, c_int, unsafe extern "C" fn(P, S, S, S, S, P, P), P, P) -> u32)(c, c"org.freedesktop.Notifications".as_ptr(), c"org.freedesktop.Notifications".as_ptr(), c"ActionInvoked".as_ptr(), c"/org/freedesktop/Notifications".as_ptr(), std::ptr::null(), 0, sinal, ler, z); } Some(Dbus { l, c }) }
    unsafe fn avisar(&self, titulo: &str, texto: &str, acao: bool) -> Option<u32> { let l = self.l; let z = std::ptr::null_mut(); let q = |t: &str| format!("'{}'", t.replace('\\', "\\\\").replace('\'', "\\'")); let icone = std::env::var("FLATPAK_ID").unwrap_or("camada-android".into());
        // the body accepts markup: the texts are ours, or file names without < or &
        let v = std::ffi::CString::new(format!("({}, uint32 0, {}, {}, {}, {}, @a{{sv}} {{}}, 6000)", q("camada-android"), q(&icone), q(titulo), q(texto), if acao { "['default', 'Open the folder']" } else { "@as []" })).ok()?;
        let p = g!(l, c"g_variant_parse", unsafe extern "C" fn(P, S, S, P, P) -> P)(z, v.as_ptr(), std::ptr::null(), z, z); if p.is_null() { return None }
        let r = g!(l, c"g_dbus_connection_call_sync", unsafe extern "C" fn(P, S, S, S, S, P, P, c_int, c_int, P, P) -> P)(self.c, c"org.freedesktop.Notifications".as_ptr(), c"/org/freedesktop/Notifications".as_ptr(), c"org.freedesktop.Notifications".as_ptr(), c"Notify".as_ptr(), p, z, 0, 3000, z, z); if r.is_null() { return None }
        let mut id = 0u32; g!(l, c"g_variant_get", unsafe extern "C" fn(P, S, ...))(r, c"(u)".as_ptr(), &mut id); g!(l, c"g_variant_unref", unsafe extern "C" fn(P))(r); Some(id) }
    unsafe fn gira(&self) -> Option<()> { let f = g!(self.l, c"g_main_context_iteration", unsafe extern "C" fn(P, c_int) -> c_int); while f(std::ptr::null_mut(), 0) != 0 {} Some(()) }
}
/// The next request. None at the end. No request is this long: a longer line is thrown away as it arrives, and comes out empty.
fn proxima(r: &mut impl BufRead) -> Option<String> { const MAX: usize = 256; let (mut l, mut longa, mut leu) = (vec![], false, false);
    loop { let b = match r.fill_buf() { Ok(b) => b, Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue, Err(_) => return None }; if b.is_empty() { if !leu { return None } break } leu = true;
        let f = b.iter().position(|c| *c == b'\n'); let n = f.unwrap_or(b.len()); longa |= l.len() + n > MAX; if longa { l.clear() } else { l.extend(&b[..n]) } r.consume(n + f.is_some() as usize); if f.is_some() { break } }
    Some(String::from_utf8_lossy(&l).trim_end_matches('\r').into()) }
/// --helper: lives as long as the game holds the other end of the pipe.
pub fn processo() -> ! { unsafe { extern "C" { fn prctl(o: c_int, ...) -> c_int; } prctl(15, c"camada-ajuda".as_ptr()); } /* with a limit: while a notice is slow, the rest waits in the pipe instead of piling up here */ let (tx, rx) = mpsc::sync_channel(32); std::thread::spawn(move || { let mut r = std::io::BufReader::new(std::io::stdin()); while let Some(l) = proxima(&mut r) { if let Some(p) = entender(&l) { if tx.send(p).is_err() { break } } } });
    let mut d: Option<Dbus> = None; let mut freio = Freio::default(); let mut com_pasta: Vec<u32> = vec![];
    loop { match rx.recv_timeout(Duration::from_millis(if com_pasta.is_empty() { 60_000 } else { 200 })) { Err(mpsc::RecvTimeoutError::Disconnected) => std::process::exit(0), Err(_) => {}
            Ok(p) if !freio.passa(&p, Instant::now()) => {} Ok(Pede::Robux) => abrir(ROBUX), Ok(Pede::Pasta) => pasta(),
            Ok(Pede::Aviso { titulo, texto, pasta }) => unsafe { if d.is_none() { d = Dbus::abrir() } match d.as_ref().and_then(|d| d.avisar(titulo, &texto, pasta)) { Some(id) if pasta => { com_pasta.push(id); if com_pasta.len() > 8 { com_pasta.remove(0); } } Some(_) => {} None => d = None } } }
        if let Some(d) = &d { unsafe { d.gira(); } } for id in std::mem::take(&mut *CLICADO.lock().unwrap()) { if let Some(k) = com_pasta.iter().position(|x| *x == id) { com_pasta.remove(k); pasta() } } } }
#[cfg(test)] mod t { use super::*;
    /// The other end is the sandboxed game: a line without an end can't fill the memory of the helper outside.
    #[test] fn endless_line() { let t = [&vec![b'x'; 5 << 20][..], b"\nrobux\n\xff\xfe\npasta"].concat(); let mut r = std::io::BufReader::new(&t[..]); let mut v = vec![]; while let Some(l) = proxima(&mut r) { assert!(l.capacity() <= 4096, "kept {} bytes", l.capacity()); if let Some(p) = entender(&l) { v.push(p) } } assert_eq!(v, [Pede::Robux, Pede::Pasta]); }
    #[test] fn only_what_is_on_the_list() { assert_eq!(entender("robux"), Some(Pede::Robux)); assert_eq!(entender("robux\thttps://mal.com"), Some(Pede::Robux)); assert!(matches!(entender("foto\tRoblox 2026-12-27 10-00-00 (1).png"), Some(Pede::Aviso { pasta: true, .. })));
        for l in ["", "foto", "foto\t../../x", "foto\tRoblox <b>hi</b>.png", "foto\tYour account was banned", "abrir\thttps://x", "video\tRoblox /etc/passwd", "aviso\toi"] { assert_eq!(entender(l), None, "{l}") }
        let mut f = Freio::default(); let t = Instant::now(); assert!(f.passa(&Pede::Robux, t) && !f.passa(&Pede::Robux, t + Duration::from_millis(2900)) && f.passa(&Pede::Pasta, t) && f.passa(&Pede::Robux, t + Duration::from_millis(3000))); }
}
