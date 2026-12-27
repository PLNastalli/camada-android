//! This layer's files and Roblox's public web services. Nothing here reads cookies, and no request carries your session.
use serde_json::Value;
use std::{collections::BTreeMap, path::{Path, PathBuf}, process::{Command, Stdio}, time::{SystemTime, UNIX_EPOCH}};

pub fn base() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute())
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share")).join("camada-android")
}
/// The program that runs the game: next to the launcher or on the PATH.
pub fn motor() -> PathBuf {
    if let Some(p) = std::env::var_os("CAMADA_MOTOR") { return p.into() }
    let lado = std::env::current_exe().map(|e| e.with_file_name("camada-android")).unwrap_or_default();
    if lado.exists() { lado } else { "camada-android".into() }
}
/// Runs the engine for a short task. The options go by their old names: after a rollback the engine next to this launcher may be one that only knows those, and would open the game on seeing another.
/// Ok: what it wrote; Err: the error message.
pub fn pedir(args: &[&str]) -> Result<String, String> {
    // an old camada-android doesn't know these options and would open the game: only the one that came with the launcher will do
    let m = motor(); if m.is_relative() { return Err("Couldn't find camada-android next to the launcher.".into()) }
    let o = Command::new(m).args(args).stdin(Stdio::null()).output().map_err(|e| format!("Couldn't find camada-android: {e}"))?;
    let t = |b: &[u8]| String::from_utf8_lossy(b).trim().to_string();
    if o.status.success() { Ok(t(&o.stdout)) } else { Err(t(&o.stderr).lines().last().unwrap_or("failed").trim_start_matches("error: ").trim_start_matches("erro: ").to_string()) }
}

// ---- new version of camada-android
#[derive(Clone, PartialEq, Debug)] pub enum Novidade { /// Waits for a click.
    Saiu(String), /// Downloaded; goes in when Roblox closes.
    Espera(String), /// Already swapped; takes effect when the launcher opens again.
    Pronta(String) }
/// `sozinho`: the engine also downloads and swaps. Both options go together because an old engine only knows the first, and then answers with just the version.
pub fn versao_nova(sozinho: bool) -> Result<Option<Novidade>, String> { pedir(if sozinho { &["--ha-versao-nova", "--sozinho"] } else { &["--ha-versao-nova"] }).map(|t| novidade(&t)) }
fn novidade(t: &str) -> Option<Novidade> { let t = t.lines().last()?.trim(); if t.is_empty() { return None } Some(match t.split_once(' ') { Some(("trocado", v)) => Novidade::Pronta(v.into()), Some(("espera", v)) => Novidade::Espera(v.into()), _ => Novidade::Saiu(t.into()) }) }
/// Opens another launcher, already the new version. The name comes from the folder because this process's file was replaced.
pub fn reabrir() -> Result<(), String> { let v = |k: &str| std::env::var_os(k).map(PathBuf::from); let eu = std::env::current_exe().map_err(|e| e.to_string())?;
    let p = v("APPIMAGE").filter(|_| v("APPDIR").is_some_and(|d| eu.starts_with(d))).unwrap_or(eu.with_file_name("camada-launcher")); Command::new(p).env_remove("XDG_ACTIVATION_TOKEN").stdin(Stdio::null()).spawn().map(|_| ()).map_err(|e| format!("Couldn't open the new launcher: {e}")) }

/// Answer of --sons: (is a microphone, internal name, description).
pub fn sons(t: &str) -> Vec<(bool, String, String)> { t.lines().filter_map(|l| { let mut p = l.splitn(3, '\t'); let (a, b, c) = (p.next()?, p.next()?, p.next()?); (!b.is_empty() && matches!(a, "saida" | "microfone")).then(|| (a == "microfone", b.into(), if c.is_empty() { b.into() } else { c.into() })) }).collect() }

// ---- ajustes.conf
#[derive(Clone, Default)]
pub struct Ajustes(pub BTreeMap<String, String>);
impl Ajustes {
    pub fn de(t: &str) -> Self { Ajustes(t.lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim().into(), v.trim().into())).collect()) }
    pub fn ler() -> Self { Self::de(&std::fs::read_to_string(base().join("ajustes.conf")).unwrap_or_default()) }
    pub fn texto(&self) -> String { self.0.iter().map(|(k, v)| format!("{k}={v}\n")).collect() }
    pub fn gravar(&self) -> std::io::Result<()> {
        let b = base(); std::fs::create_dir_all(&b)?; let n = b.join("ajustes.conf.novo");
        std::fs::write(&n, self.texto())?; std::fs::rename(n, b.join("ajustes.conf"))
    }
    pub fn valor(&self, k: &str, padrao: &str) -> String { self.0.get(k).filter(|v| !v.is_empty()).cloned().unwrap_or(padrao.into()) }
}

// ---- accounts
#[derive(Clone, PartialEq, Debug)]
pub struct Conta { pub perfil: String, pub nome: String, pub usuario: String, pub id: u64 }
impl Conta {
    pub fn pasta(&self) -> PathBuf { if self.perfil == "principal" { base().join("dados") } else { base().join("perfis").join(&self.perfil) } }
    /// The first account is kept as "principal".
    pub fn profile(&self) -> &str { if self.perfil == "principal" { "main" } else { &self.perfil } }
    pub fn rotulo(&self) -> String { if self.nome.is_empty() { if self.perfil == "principal" { "Main account".into() } else { self.perfil.clone() } } else { self.nome.clone() } }
}
fn conta(perfil: &str) -> Conta {
    let mut c = Conta { perfil: perfil.into(), nome: String::new(), usuario: String::new(), id: 0 };
    // without cookies there is no session, even if the name was kept
    let p = c.pasta(); if std::fs::metadata(p.join("cookies")).map_or(0, |m| m.len()) == 0 { return c }
    let j: Value = std::fs::read(p.join("usuario.json")).ok().and_then(|t| serde_json::from_slice(&t).ok()).unwrap_or_default();
    let t = |k: &str| j[k].as_str().unwrap_or_default().to_string();
    c.usuario = t("username"); c.nome = t("displayName"); if c.nome.is_empty() { c.nome = c.usuario.clone() }
    c.id = j["userId"].as_u64().or_else(|| j["userId"].as_str()?.parse().ok()).unwrap_or(0); c
}
pub fn contas() -> Vec<Conta> {
    let mut v = vec![conta("principal")];
    let mut n: Vec<String> = std::fs::read_dir(base().join("perfis")).map(|d| d.flatten().filter(|e| e.path().is_dir()).map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| nome_ok(n)).collect()).unwrap_or_default();
    n.sort(); v.extend(n.iter().map(|n| conta(n))); v
}
pub fn nome_ok(n: &str) -> bool { !n.is_empty() && n.len() <= 32 && n != "principal" && n.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') }
/// The engine gave up on a version that didn't open: tells it only once.
pub fn voltou() -> Option<String> { let p = base().join("roblox/voltou"); let t = std::fs::read_to_string(&p).ok()?; let _ = std::fs::remove_file(p); let (a, v) = t.trim().split_once(' ')?; Some(format!("Roblox {a} failed to open twice, so it went back to {v}. To try again: Settings, Tools, Previous version.")) }
/// The version the engine opens. After "Previous version" it isn't the newest one installed.
pub fn roblox() -> Option<String> { roblox_em(&base().join("roblox")) }
fn roblox_em(r: &Path) -> Option<String> {
    let tem = |v: &str| r.join(v).join("libroblox.so").exists(); if let Some(v) = std::fs::read_to_string(r.join("atual")).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty() && !v.contains('/') && tem(v)) { return Some(v) }
    let num = |v: &str| v.split('.').map(|x| x.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>();
    let mut v: Vec<String> = std::fs::read_dir(r).ok()?.flatten().filter(|e| e.path().join("libroblox.so").exists()).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    v.sort_by_key(|x| num(x)); v.pop()
}

// ---- games
#[derive(Clone, Default, Debug)]
pub struct Jogo { pub lugar: u64, pub universo: u64, pub nome: String, pub jogando: u64, pub capa: Option<PathBuf>, pub ultima: u64, pub segundos: u64 }
pub fn agora() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }
/// "place last-time seconds", written by the engine.
pub fn recentes(t: &str) -> Vec<Jogo> {
    t.lines().filter_map(|l| { let v: Vec<u64> = l.split(' ').map_while(|x| x.parse().ok()).collect(); (v.len() == 3).then(|| Jogo { lugar: v[0], ultima: v[1], segundos: v[2], ..Default::default() }) }).collect()
}
fn curl(url: &str) -> Option<Vec<u8>> {
    let o = Command::new("curl").args(["-q", "-sfL", "--proto", "=https", "--proto-redir", "=https", "-m", "12", "--max-filesize", "8000000", url]).stdin(Stdio::null()).output().ok()?;
    o.status.success().then_some(o.stdout)
}
fn json(url: &str) -> Value { curl(url).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
fn guardados() -> PathBuf { let p = base().join("launcher"); let _ = std::fs::create_dir_all(&p); p }
/// Downloads the image once; the file name comes from the part of the address that changes with the content.
fn imagem(url: &str) -> Option<PathBuf> {
    if !url.starts_with("https://tr.rbxcdn.com/") { return None }
    let n: String = url.split('/').nth(3)?.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect(); let p = guardados().join(format!("{n}.png"));
    if !p.exists() { let b = curl(url)?; if !b.starts_with(b"\x89PNG") && !b.starts_with(b"\xff\xd8") { return None } std::fs::write(&p, b).ok()? } else if std::fs::metadata(&p).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e.as_secs() > 7 * 86400)) { let _ = std::fs::File::options().append(true).open(&p).and_then(|f| f.set_modified(SystemTime::now())); } Some(p)
}
/// Deletes images that haven't been shown for 30 days.
pub fn limpar() { limpar_em(&guardados()) }
fn limpar_em(p: &Path) { for e in std::fs::read_dir(p).into_iter().flatten().flatten() { let p = e.path(); if p.extension().is_some_and(|x| x == "png") && e.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e.as_secs() > 30 * 86400)) { let _ = std::fs::remove_file(p); } } }
pub fn avatar(id: u64) -> Option<PathBuf> {
    if id == 0 { return None }
    imagem(json(&format!("https://thumbnails.roblox.com/v1/users/avatar?userIds={id}&size=420x420&format=Png&isCircular=false"))["data"][0]["imageUrl"].as_str()?)
}
/// Fills in name, players and picture. Whatever doesn't come stays blank.
pub fn completar(mut v: Vec<Jogo>) -> Vec<Jogo> {
    let u: Vec<_> = v.iter().map(|j| (j.universo, j.lugar)).map(|(u, l)| std::thread::spawn(move || if u != 0 { u } else { json(&format!("https://apis.roblox.com/universes/v1/places/{l}/universe"))["universeId"].as_u64().unwrap_or(0) })).collect();
    for (j, u) in v.iter_mut().zip(u) { j.universo = u.join().unwrap_or(0) }
    let ids = v.iter().filter(|j| j.universo != 0).map(|j| j.universo.to_string()).collect::<Vec<_>>().join(","); if ids.is_empty() { return v }
    let (a, b) = (ids.clone(), ids); let info = std::thread::spawn(move || json(&format!("https://games.roblox.com/v1/games?universeIds={a}")));
    let capas = json(&format!("https://thumbnails.roblox.com/v1/games/multiget/thumbnails?universeIds={b}&countPerUniverse=1&defaults=true&size=768x432&format=Png&isCircular=false")); let info = info.join().unwrap_or_default();
    let vazio = vec![]; let lista = |x: &Value| x["data"].as_array().cloned().unwrap_or(vazio.clone()); let (info, capas) = (lista(&info), lista(&capas));
    let t: Vec<_> = v.into_iter().map(|mut j| {
        if let Some(i) = info.iter().find(|i| i["id"].as_u64() == Some(j.universo)) { j.nome = i["name"].as_str().unwrap_or_default().trim().into(); j.jogando = i["playing"].as_u64().unwrap_or(0); if j.lugar == 0 { j.lugar = i["rootPlaceId"].as_u64().unwrap_or(0) } }
        let url = capas.iter().find(|c| c["universeId"].as_u64() == Some(j.universo)).and_then(|c| c["thumbnails"][0]["imageUrl"].as_str()).map(String::from);
        std::thread::spawn(move || { j.capa = url.and_then(|u| imagem(&u)); j })
    }).collect();
    t.into_iter().filter_map(|t| t.join().ok()).collect()
}
fn sessao() -> String { format!("{:x}{:x}", agora(), std::process::id()) }
pub fn populares() -> Vec<Jogo> {
    let j = json(&format!("https://apis.roblox.com/explore-api/v1/get-sort-content?sessionId={}&sortId=top-playing-now&country=all&device=computer", sessao()));
    completar(j["games"].as_array().into_iter().flatten().take(8).map(|g| Jogo { universo: g["universeId"].as_u64().unwrap_or(0), lugar: g["rootPlaceId"].as_u64().unwrap_or(0), ..Default::default() }).filter(|j| j.universo != 0).collect())
}
pub fn buscar(q: &str) -> Vec<Jogo> {
    let e: String = q.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    let j = json(&format!("https://apis.roblox.com/search-api/omni-search?searchQuery={e}&sessionId={}&pageType=all", sessao()));
    completar(j["searchResults"].as_array().into_iter().flatten().filter(|g| g["contentGroupType"] == "Game").filter_map(|g| { let c = &g["contents"][0]; Some(Jogo { universo: c["universeId"].as_u64()?, lugar: c["rootPlaceId"].as_u64().unwrap_or(0), ..Default::default() }) }).take(8).collect())
}
/// What the person pasted: a Roblox link or a place's number. None: it is a search.
pub fn link(t: &str) -> Option<String> {
    let t = t.trim(); let abrir = |l: &str, extra: String| format!("roblox://experiences/start?placeId={l}{extra}");
    if t.len() > 5 && t.bytes().all(|b| b.is_ascii_digit()) { return Some(abrir(t, String::new())) }
    if t.starts_with("roblox:") || t.starts_with("roblox-player:") { return Some(t.into()) }
    let r = t.strip_prefix("https://").or(t.strip_prefix("http://")).unwrap_or(t); let (host, r) = r.split_once('/')?; if !matches!(host, "roblox.com" | "www.roblox.com" | "web.roblox.com") { return None }
    let (cam, q) = r.split_once('?').unwrap_or((r, "")); let par = |k: &str| q.split('&').filter_map(|p| p.split_once('=')).find(|p| p.0 == k).map(|p| p.1).filter(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'));
    // new format of invites and private servers: Roblox itself works out the place
    if cam.trim_end_matches('/').rsplit('/').next().is_some_and(|x| matches!(x, "share" | "share-links")) { return Some(format!("roblox://navigation/share_links?code={}&type={}", par("code")?, par("type")?)) }
    let mut s = cam.split('/').skip_while(|x| *x != "games"); s.next()?; let l = s.next()?.split('#').next()?; if l.is_empty() || !l.bytes().all(|b| b.is_ascii_digit()) { return None }
    let extra = par("privateServerLinkCode").map(|c| format!("&linkCode={c}")).or(par("gameInstanceId").map(|c| format!("&gameInstanceId={c}"))).unwrap_or_default(); Some(abrir(l, extra))
}
// ---- captures
#[derive(Clone, PartialEq, Debug)] pub struct Captura { pub arq: PathBuf, pub video: bool, pub quando: String, pub mini: Option<PathBuf> }
/// "Roblox 2026-12-27 21-03-05 (1).png" -> "Dec 27 at 21:03"
fn quando_foi(n: &str) -> Option<String> { let r = n.strip_prefix("Roblox ")?; let p: Vec<&str> = r.get(..19)?.split([' ', '-']).collect(); (p.len() == 6 && p.iter().all(|x| x.bytes().all(|b| b.is_ascii_digit()))).then(|| ()).and_then(|_| { let m = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"].get(p[1].parse::<usize>().ok()?.checked_sub(1)?)?; Some(format!("{m} {} at {}:{}", p[2].trim_start_matches('0'), p[3], p[4])) }) }
/// Newest first; only files named like captures made here.
pub fn capturas(d: &Path) -> Vec<Captura> { let mut v: Vec<(String, PathBuf)> = std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| (e.file_name().to_string_lossy().into_owned(), e.path())).collect(); v.sort_by(|a, b| b.0.cmp(&a.0));
    v.into_iter().filter_map(|(n, arq)| { let ext = n.rsplit('.').next()?.to_lowercase(); let video = matches!(&*ext, "mp4" | "webm"); if !video && !matches!(&*ext, "png" | "jpg" | "webp") { return None } Some(Captura { video, quando: quando_foi(&n)?, arq, mini: None }) }).take(24).collect() }
/// Small image made by ffmpeg, kept for next time. Without it, screenshots show at full size and videos without a picture.
pub fn miniatura(c: &Captura) -> Option<PathBuf> { let n = c.arq.file_stem()?.to_string_lossy().replace(' ', "_"); let p = guardados().join(format!("mini-{n}{}.png", if c.video { "-v" } else { "" })); if p.exists() { return Some(p) }
    let foi = Command::new("ffmpeg").args(["-v", "quiet", "-y", "-i"]).arg(&c.arq).args(["-vf", "scale=400:-2", "-frames:v", "1"]).arg(&p).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success()); if foi && p.exists() { Some(p) } else { (!c.video).then(|| c.arq.clone()) } }
/// Sends a line to every Roblox opened here (sound changed in the settings).
pub fn avisar_abertos(contas: &[Conta], t: &str) { for c in contas { let _ = aberto(&c.pasta(), t); } }
pub fn milhar(n: u64) -> String { match n { 0..=999 => n.to_string(), 1000..=999_999 => format!("{:.1}K", n as f64 / 1e3), _ => format!("{:.1}M", n as f64 / 1e6) } }
pub fn quando(ultima: u64, agora: u64) -> String { match agora.saturating_sub(ultima) / 86400 { 0 => "today".into(), 1 => "yesterday".into(), d @ 2..=30 => format!("{d} days ago"), _ => "over a month ago".into() } }
pub fn duracao(s: u64) -> String { match s { 0..=59 => "under 1 min".into(), 60..=3599 => format!("{} min", s / 60), _ => format!("{} h {:02} min", s / 3600, s / 60 % 60) } }

/// Opens the game and returns the process; what it writes goes to launcher/ultimo.log.
pub fn jogar(perfil: &str, link: Option<&str>) -> Result<std::process::Child, String> {
    let l = std::fs::File::create(guardados().join("ultimo.log")).map_err(|e| e.to_string())?; let l2 = l.try_clone().map_err(|e| e.to_string())?; let mut c = Command::new(motor()); c.arg("--jogar");
    if perfil != "principal" { c.arg(format!("--perfil={perfil}")); } if let Some(u) = link { c.arg(u); }
    // an activation token meant for the launcher is no use to the game
    c.env_remove("XDG_ACTIVATION_TOKEN").stdin(Stdio::null()).stdout(l).stderr(l2).spawn().map_err(|e| format!("Couldn't open camada-android: {e}"))
}
/// A socket address has at most 107 letters: in a folder with a longer path, it goes through the folder's descriptor.
fn ligar(pasta: &Path) -> std::io::Result<std::os::unix::net::UnixStream> { use std::os::unix::{ffi::OsStrExt, net::UnixStream}; let p = pasta.join("camada.sock"); if p.as_os_str().as_bytes().len() < 108 { return UnixStream::connect(p) } let d = std::fs::File::open(pasta)?; UnixStream::connect(format!("/proc/self/fd/{}/camada.sock", std::os::fd::AsRawFd::as_raw_fd(&d))) }
/// Talks to the Roblox already open in this account (empty: calls the window; "fechar": quits it). false: there is none.
pub fn aberto(pasta: &Path, pedido: &str) -> bool { use std::io::Write; ligar(pasta).is_ok_and(|mut s| { let _ = s.write_all(pedido.as_bytes()); true }) }
/// Asks it to close and waits for the window to go (it saves Roblox's options first).
pub fn fechar(pasta: &Path) -> bool { if !aberto(pasta, "fechar") { return true } for _ in 0..80 { std::thread::sleep(std::time::Duration::from_millis(100)); if ligar(pasta).is_err() { return true } } false }
pub fn motivo() -> String {
    let t = std::fs::read(guardados().join("ultimo.log")).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    t.lines().rev().find_map(|l| l.strip_prefix("error: ").or(l.strip_prefix("erro: "))).map(String::from).unwrap_or("Roblox closed with an error. See the report in Settings, Tools.".into())
}
pub fn existe(p: &Path) -> bool { p.exists() }

#[cfg(test)]
mod t {
    use super::*;
    #[test] fn links() {
        assert_eq!(link("https://www.roblox.com/games/6884319169/MIC-UP").unwrap(), "roblox://experiences/start?placeId=6884319169");
        assert_eq!(link("https://www.roblox.com/pt/games/123?privateServerLinkCode=ab-9").unwrap(), "roblox://experiences/start?placeId=123&linkCode=ab-9");
        assert_eq!(link("https://www.roblox.com/share?code=a1b2&type=Server").unwrap(), "roblox://navigation/share_links?code=a1b2&type=Server"); assert!(link("https://www.roblox.com/share?type=Server").is_none());
        assert_eq!(link("6884319169").unwrap(), "roblox://experiences/start?placeId=6884319169"); assert!(link("brookhaven").is_none()); assert!(link("https://evil.com/games/1").is_none()); assert!(link("https://www.roblox.com/games/1;x").is_none());
    }
    #[test] fn gallery() { let d = std::env::temp_dir().join(format!("camada-g{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); for n in ["Roblox 2026-12-27 21-03-05.png", "Roblox 2026-12-28 09-00-00 (1).mp4", "Roblox old.png", "other.png", "Roblox 2026-12-27 21-03-05.txt"] { std::fs::write(d.join(n), "").unwrap() } let v = capturas(&d); std::fs::remove_dir_all(&d).unwrap();
        assert_eq!(v.iter().map(|c| (c.quando.as_str(), c.video)).collect::<Vec<_>>(), [("Dec 28 at 09:00", true), ("Dec 27 at 21:03", false)]); assert!(capturas(&d).is_empty()); }
    #[test] fn sound_devices() { assert_eq!(sons("saida\tfone\tBlue headset\nmicrofone\tusb\t\njunk\nsaida\t\tx\nother\ta\tb"), [(false, "fone".to_string(), "Blue headset".to_string()), (true, "usb".into(), "usb".into())]); }
    #[test] fn new_versions() { for (t, n) in [("", None), ("v0.4.0", Some(Novidade::Saiu("v0.4.0".into()))), ("trocado v0.4.0", Some(Novidade::Pronta("v0.4.0".into()))), ("espera v0.4.0\n", Some(Novidade::Espera("v0.4.0".into())))] { assert_eq!(novidade(t), n, "{t}") } }
    #[test] fn roblox_version() { let d = std::env::temp_dir().join(format!("camada-v{}", std::process::id())); for v in ["2.749.1427", "2.750.2046"] { std::fs::create_dir_all(d.join(v)).unwrap(); std::fs::write(d.join(v).join("libroblox.so"), "").unwrap() }
        assert_eq!(roblox_em(&d).as_deref(), Some("2.750.2046")); std::fs::write(d.join("atual"), "2.749.1427").unwrap(); assert_eq!(roblox_em(&d).as_deref(), Some("2.749.1427")); std::fs::write(d.join("atual"), "2.1").unwrap(); assert_eq!(roblox_em(&d).as_deref(), Some("2.750.2046")); std::fs::remove_dir_all(d).unwrap(); }
    #[test] fn keeps_only_recent_ones() { let d = std::env::temp_dir().join(format!("camada-i{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); for (n, dias) in [("a.png", 90), ("b.png", 1), ("ultimo.log", 90)] { let f = std::fs::File::create(d.join(n)).unwrap(); f.set_modified(SystemTime::now() - std::time::Duration::from_secs(dias * 86400)).unwrap() }
        limpar_em(&d); assert!(!d.join("a.png").exists() && d.join("b.png").exists() && d.join("ultimo.log").exists()); std::fs::remove_dir_all(d).unwrap(); }
    #[test] fn texts() { assert_eq!((milhar(999), milhar(1500), milhar(1_321_807)), ("999".into(), "1.5K".into(), "1.3M".into())); assert_eq!(quando(100, 100 + 86400), "yesterday"); assert_eq!(duracao(9000), "2 h 30 min"); }
    #[test] fn files() { let r = recentes("12 34 56\njunk\n1 2\n"); assert_eq!((r.len(), r[0].lugar, r[0].segundos), (1, 12, 56)); let mut a = Ajustes::de("b=2\na = 1\nbad\n"); a.0.insert("c".into(), "3".into()); assert_eq!(a.texto(), "a=1\nb=2\nc=3\n"); assert!(!nome_ok("../x") && !nome_ok("principal") && nome_ok("alt-2")); }
}
