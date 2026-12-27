//! Plugins: separate programs that receive notices (one JSON line each) on standard input. Each one runs in its own sandbox, with only the
//! permissions the user approved. No plugin enters Roblox's process, reads the session or sends commands to the game.
use crate::c::*;
use std::{io::Write, os::fd::{AsRawFd, FromRawFd, IntoRawFd}, path::{Path, PathBuf}, process::{Command, Stdio}, sync::Mutex};
extern "C" { fn fcntl(fd: c_int, c: c_int, ...) -> c_int; fn setrlimit(r: c_int, l: *const [u64; 2]) -> c_int; }
/// (name kept in the approvals, name shown, what it gives). Both names are accepted in plugin.conf.
const PERM: [(&str, &str, &str); 4] = [("fps", "fps", "receive the frames per second"), ("sessao", "session", "know when Roblox opens and closes"), ("rede", "network", "access the internet"), ("gravar", "write", "save files in a folder of its own")];
fn shown(p: &str) -> &str { PERM.iter().find(|x| x.0 == p).map_or(p, |x| x.1) }
#[derive(Debug, PartialEq, Clone)] pub struct Plugin { nome: String, exec: String, pede: Vec<String> }
pub fn nome_ok(n: &str) -> bool { !n.is_empty() && n.len() <= 32 && n.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') }
fn lista(t: &str) -> Vec<String> { t.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect() }
/// plugin.conf: key=value lines (run, permissions; the old names executar and permissoes still work).
fn ler(d: &Path, n: &str) -> Result<Plugin, String> {
    if !nome_ok(n) { return Err("invalid plugin name".into()) } let t = std::fs::read_to_string(d.join(n).join("plugin.conf")).map_err(|_| format!("{n}: plugin.conf is missing"))?;
    let v = |k: &str| t.lines().find_map(|l| l.split_once('=').filter(|x| x.0.trim() == k).map(|x| x.1.trim().to_string())).unwrap_or_default(); let either = |a: &str, b: &str| Some(v(a)).filter(|x| !x.is_empty()).unwrap_or_else(|| v(b)); let exec = either("run", "executar");
    let pede: Vec<String> = lista(&either("permissions", "permissoes")).into_iter().map(|p| PERM.iter().find(|x| x.1 == p).map_or(p, |x| x.0.into())).collect();
    if exec.is_empty() || exec.contains('/') || !d.join(n).join(&exec).is_file() { return Err(format!("{n}: \"run\" has to be a file in the plugin's folder")) }
    if let Some(p) = pede.iter().find(|p| !PERM.iter().any(|x| x.0 == *p)) { return Err(format!("{n}: unknown permission: {p}")) } Ok(Plugin { nome: n.into(), exec, pede })
}
/// The approval is kept outside the plugin's folder. If the plugin starts asking for more, it stops running until approved again.
fn aprovado(d: &Path, p: &Plugin) -> bool { std::fs::read_to_string(d.join(format!("{}.aprovado", p.nome))).is_ok_and(|t| { let a = lista(t.trim()); p.pede.iter().all(|x| a.contains(x)) }) }
fn nomes(d: &Path) -> Vec<String> { let mut v: Vec<String> = std::fs::read_dir(d).map(|r| r.flatten().filter(|e| e.path().is_dir()).map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| nome_ok(n) && n != "dados").collect()).unwrap_or_default(); v.sort(); v }
pub fn pasta(base: &Path) -> PathBuf { base.join("plugins") }
/// --plugins, --plugin-enable=NAME, --plugin-disable=NAME
pub fn comando(base: &Path, ativar: Option<&str>, desativar: Option<&str>) -> Result<(), String> {
    let d = pasta(base); if let Some(n) = desativar { if !nome_ok(n) { return Err("invalid plugin name".into()) } let _ = std::fs::remove_file(d.join(format!("{n}.aprovado"))); println!("{n}: disabled"); return Ok(()) }
    if let Some(n) = ativar { let p = ler(&d, n)?; println!("{n} will be able to:"); for x in &p.pede { println!("  - {}", PERM.iter().find(|y| y.0 == x).unwrap().2) } if p.pede.is_empty() { println!("  - do nothing beyond running in its sandbox") }
        std::fs::write(d.join(format!("{n}.aprovado")), p.pede.join(",")).map_err(|e| e.to_string())?; println!("Enabled. To undo it: camada-android --plugin-disable={n}"); return Ok(()) }
    let v = nomes(&d); if v.is_empty() { println!("No plugins in {}", d.display()) } for n in v { match ler(&d, &n) { Ok(p) => println!("{n}: {}; asks for: {}", if aprovado(&d, &p) { "active" } else { "disabled" }, if p.pede.is_empty() { "nothing".into() } else { p.pede.iter().map(|x| shown(x)).collect::<Vec<_>>().join(", ") }), Err(e) => println!("{e}") } } Ok(())
}
fn argumentos(d: &Path, p: &Plugin) -> Vec<String> {
    let mut a: Vec<String> = ["--unshare-all", "--die-with-parent", "--new-session", "--clearenv", "--setenv", "PATH", "/usr/bin:/bin", "--setenv", "LANG", "C.UTF-8", "--proc", "/proc", "--dev", "/dev", "--tmpfs", "/tmp", "--ro-bind", "/usr", "/usr"].map(String::from).to_vec();
    for x in ["/bin", "/lib", "/lib64", "/etc/alternatives", "/etc/ld.so.cache", "/nix/store"] { a.extend(["--ro-bind-try".into(), x.into(), x.into()]) }
    let tem = |x: &str| p.pede.iter().any(|y| y == x); if tem("rede") { a.push("--share-net".into()); for x in ["/etc/resolv.conf", "/etc/ssl", "/etc/ca-certificates", "/etc/pki", "/etc/nsswitch.conf", "/etc/hosts"] { a.extend(["--ro-bind-try".into(), x.into(), x.into()]) } }
    a.extend(["--ro-bind".into(), d.join(&p.nome).to_string_lossy().into_owned(), "/plugin".into()]);
    if tem("gravar") { let g = d.join("dados").join(&p.nome); let _ = std::fs::create_dir_all(&g); a.extend(["--bind".into(), g.to_string_lossy().into_owned(), "/dados".into(), "--symlink".into(), "dados".into(), "/data".into()]) } a.extend(["--chdir".into(), "/plugin".into(), format!("/plugin/{}", p.exec)]); a
}
/// What a plugin prints goes to a file outside its sandbox.
fn limitar(c: &mut Command, max: u64) { use std::os::unix::process::CommandExt; unsafe { c.pre_exec(move || if setrlimit(1, &[max, max]) == 0 { Ok(()) } else { Err(std::io::Error::last_os_error()) }); } }
/// Starts the approved plugins before the game's sandbox, which only inherits the writing end of each.
pub fn iniciar(base: &Path) { let d = pasta(base); let mut env = vec![]; for n in nomes(&d) { let p = match ler(&d, &n) { Ok(p) if aprovado(&d, &p) => p, Ok(_) => continue, Err(e) => { eprintln!("[plugins] {e}"); continue } };
        let saida = || std::fs::OpenOptions::new().create(true).append(true).open(d.join(format!("{n}.log"))).map_or(Stdio::null(), Stdio::from); let _ = std::fs::remove_file(d.join(format!("{n}.log")));
        let mut c = Command::new("bwrap"); if !p.pede.iter().any(|x| x == "gravar") { limitar(&mut c, 64 << 20) } // whoever may save files already chooses how much
        match c.args(argumentos(&d, &p)).stdin(Stdio::piped()).stdout(saida()).stderr(saida()).spawn() { Ok(mut f) => { let e = f.stdin.take().unwrap(); let fd = e.as_raw_fd(); unsafe { fcntl(fd, 4, 0o4001 as c_int); } let _ = e.into_raw_fd(); println!("[plugins] {n} started"); env.push(format!("{fd}:{}", p.pede.join(","))) } Err(e) => eprintln!("[plugins] {n}: {e}") } }
    std::env::set_var("CAMADA_PLUGINS", env.join(";")); }
/// Right before this process is replaced by the sandboxed one.
pub fn passar() { for x in std::env::var("CAMADA_PLUGINS").unwrap_or_default().split(';') { if let Some(fd) = x.split_once(':').and_then(|x| x.0.parse::<c_int>().ok()) { unsafe { fcntl(fd, 2, 0 as c_int); } } } }
static ABERTOS: Mutex<Vec<(std::fs::File, Vec<String>)>> = Mutex::new(vec![]);
/// Inside the game: takes over the writing ends and doesn't pass them on to the web window.
pub fn ligar() { let t = std::env::var("CAMADA_PLUGINS").unwrap_or_default(); std::env::remove_var("CAMADA_PLUGINS"); for x in t.split(';') { let Some((f, p)) = x.split_once(':') else { continue }; let Ok(fd) = f.parse::<c_int>() else { continue }; unsafe { if fd < 3 || fcntl(fd, 2, 1 as c_int) < 0 { continue } ABERTOS.lock().unwrap().push((std::fs::File::from_raw_fd(fd), lista(p))) } } }
/// Writing doesn't block: a stuck plugin loses notices, and the game goes on.
pub fn avisar(perm: &str, json: &str) { for (f, p) in ABERTOS.lock().unwrap().iter_mut() { if p.iter().any(|x| x == perm) { let _ = f.write_all(format!("{json}\n").as_bytes()); } } }
#[cfg(test)] mod t { use super::*;
    /// Each plugin only has its own pipe: one started later could otherwise write in the name of the game to the ones before it.
    #[test] fn pipes_arent_shared() { let b = std::env::temp_dir().join(format!("camada-cano-{}", std::process::id())); let d = pasta(&b); for n in ["a", "b"] { std::fs::create_dir_all(d.join(n)).unwrap(); std::fs::write(d.join(n).join("x"), "").unwrap(); std::fs::write(d.join(n).join("plugin.conf"), "run=x").unwrap(); std::fs::write(d.join(format!("{n}.aprovado")), "").unwrap(); }
        iniciar(&b); let v: Vec<c_int> = std::env::var("CAMADA_PLUGINS").unwrap().split(';').filter_map(|x| x.split_once(':')?.0.parse().ok()).collect(); if v.is_empty() { println!("no bwrap here") } for f in &v { assert_eq!(unsafe { fcntl(*f, 1) }, 1, "open to the next plugin") } passar(); for f in &v { assert_eq!(unsafe { fcntl(*f, 1) }, 0, "the game needs it") }
        for f in v { drop(unsafe { std::fs::File::from_raw_fd(f) }) } std::env::remove_var("CAMADA_PLUGINS"); std::fs::remove_dir_all(b).unwrap(); }
    #[test] fn log_has_a_limit() { let p = std::env::temp_dir().join(format!("camada-log-{}", std::process::id())); let mut c = Command::new("sh"); c.args(["-c", "head -c 300000 /dev/zero"]).stdout(std::fs::File::create(&p).unwrap()).stderr(Stdio::null()); limitar(&mut c, 100_000); let _ = c.status().unwrap(); let t = std::fs::metadata(&p).unwrap().len(); std::fs::remove_file(p).unwrap(); assert_eq!(t, 100_000); }
    #[test] fn permissions() { let b = std::env::temp_dir().join(format!("camada-plug-{}", std::process::id())); let d = pasta(&b); std::fs::create_dir_all(d.join("a")).unwrap(); let conf = |t: &str| std::fs::write(d.join("a/plugin.conf"), t).unwrap(); std::fs::write(d.join("a/x.sh"), "").unwrap();
        conf("executar=x.sh\npermissoes=fps"); let p = ler(&d, "a").unwrap(); assert!(!aprovado(&d, &p)); comando(&b, Some("a"), None).unwrap(); assert!(aprovado(&d, &p)); assert!(!argumentos(&d, &p).iter().any(|x| x == "--share-net" || x == "/dados"));
        conf("executar=x.sh\npermissoes=fps, rede"); let q = ler(&d, "a").unwrap(); assert!(!aprovado(&d, &q)); assert!(argumentos(&d, &q).iter().any(|x| x == "--share-net")); // now asks for more
        conf("run=x.sh\npermissions=network, session, fps"); let e = ler(&d, "a").unwrap(); assert_eq!((e.exec.as_str(), e.pede.join(",")), ("x.sh", "rede,sessao,fps".into()));
        for c in ["executar=../x.sh", "executar=/bin/sh", "executar=nada", "executar=x.sh\npermissoes=tudo", ""] { conf(c); assert!(ler(&d, "a").is_err(), "{c}") } assert!(ler(&d, "../a").is_err()); comando(&b, None, Some("a")).unwrap(); assert!(!aprovado(&d, &p)); std::fs::remove_dir_all(&b).unwrap(); } }
