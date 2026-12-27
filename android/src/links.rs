//! roblox:// links, single instance and Discord presence.
use std::{io::{Read, Write}, os::unix::net::{UnixListener, UnixStream}, time::Duration};
const MAX_LINK: usize = 4096;
/// Accepts roblox:// and the roblox-player: of the website's Play button, which becomes roblox://. The website's login ticket is thrown away: the session already open here is used.
pub fn normal(u: &str) -> Option<String> {
    if let Some(r) = u.strip_prefix("roblox:") {
        let r = r.trim_start_matches('/');
        return (!r.is_empty() && r.len() <= MAX_LINK - "roblox://".len()
            && r.bytes().all(|b| b.is_ascii_graphic())).then(|| format!("roblox://{r}"));
    }
    let r = u.strip_prefix("roblox-player:")?; let p = decodifica(r.split('+').find_map(|p| p.strip_prefix("placelauncherurl:"))?); partida(p.split_once('?')?.1)
}
/// Builds the link for joining a match with the known fields only. A known field with an odd value refuses the whole link: without the code, the person would land on a public server.
fn partida(q: &str) -> Option<String> {
    let (mut o, mut lugar, mut pessoa): (Vec<(&str, &str)>, _, _) = (vec![], false, false);
    for par in q.split('&').filter(|p| !p.is_empty()) { let (k, v) = par.split_once('=')?;
        let (n, numero) = match k.to_ascii_lowercase().as_str() { "placeid" => ("placeId", true), "userid" => ("userId", true), "referredbyplayerid" => ("referredByPlayerId", true), "gameid" | "gameinstanceid" | "instanceid" => ("gameInstanceId", false), "accesscode" => ("accessCode", false),
            "linkcode" | "privateserverlinkcode" => ("linkCode", false), "reservedserveraccesscode" => ("reservedServerAccessCode", false), "launchdata" => ("launchData", false), "eventid" => ("eventId", false), "joinattemptid" => ("joinAttemptId", false), "joinattemptorigin" => ("joinAttemptOrigin", false), _ => continue };
        if v.is_empty() { continue } let ok = if numero { v.bytes().all(|b| b.is_ascii_digit()) } else { v.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.~%".contains(&b)) };
        if !ok || o.iter().any(|x| x.0 == n) { return None } lugar |= n == "placeId"; pessoa |= n == "userId"; o.push((n, v)) }
    // following someone has no place: the website uses the short form, without "experiences/start"
    let q = o.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("&"); (lugar || pessoa).then(|| if lugar { format!("roblox://experiences/start?{q}") } else { format!("roblox://{q}") }).filter(|u| u.len() <= MAX_LINK)
}
/// The link a Roblox page uses to ask to join a match, the way the Android app understands it. Any other address returns None.
/// The caller first checks that the page really is Roblox's.
pub fn da_pagina(u: &str) -> Option<String> {
    if u.len() > MAX_LINK || !u.bytes().all(|b| b.is_ascii_graphic()) { return None } if u.starts_with("roblox-player:") { return normal(u) }
    if let Some(r) = u.strip_prefix("robloxmobile:").or(u.strip_prefix("roblox:")) { let r = r.trim_start_matches('/');
        // invites and private server links in the new format
        if let Some(q) = r.strip_prefix("navigation/share_links?") { let v = |k: &str| q.split('&').find_map(|p| p.strip_prefix(k)).filter(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')); return Some(format!("roblox://navigation/share_links?code={}&type={}", v("code=")?, v("type=")?)) }
        let q = r.strip_prefix("experiences/start").map(|q| q.trim_start_matches('/').strip_prefix('?').unwrap_or("")).unwrap_or(r); return partida(q.trim_end_matches('/')) }
    let (host, r) = u.strip_prefix("https://")?.split_once('/')?; let (cam, q) = r.split('#').next()?.split_once('?')?;
    // the mobile version's Play button goes through a link shortener; the app's link is inside it
    if host == "ro.blox.com" { return q.split('&').find_map(|p| p.strip_prefix("af_dp=")).map(decodifica).filter(|d| d.starts_with("roblox")).and_then(|d| da_pagina(&d)) }
    if !crate::web::permitido(u) { return None } let mut p: Vec<&str> = cam.trim_end_matches('/').split('/').collect(); if p.first().is_some_and(|l| matches!(l.len(), 2 | 5) && *l != "games") { p.remove(0); } // language: /pt/games/...
    match p[..] { ["games", "start"] => partida(q), ["games", l, ..] if !l.is_empty() && l.bytes().all(|b| b.is_ascii_digit()) => { let c = q.split('&').find(|p| p.starts_with("privateServerLinkCode=") && !p.ends_with('='))?; partida(&format!("placeId={l}&{c}")) } _ => None }
}
/// The same request made through the page's bridge (Roblox.Hybrid.Game.launchGame). None: the message is something else.
pub fn da_ponte(t: &str) -> Option<Option<String>> { use crate::web::{json, J}; let j = json(t); if j.get("moduleID").t() != "Game" || j.get("functionName").t() != "launchGame" { return None }
    let p = j.get("params"); let p = if let J::O(_) = p.get("request") { p.get("request") } else { p }; let mut q = vec![];
    for k in ["placeId", "userId", "instanceId", "gameInstanceId", "accessCode", "linkCode", "joinAttemptId", "joinAttemptOrigin"] { match p.get(k) { J::T(v) if !v.is_empty() => { if v.contains(['&', '=']) { return Some(None) } q.push(format!("{k}={v}")) } J::N(n) => q.push(format!("{k}={n}")), _ => {} } }
    Some(partida(&q.join("&"))) }
fn decodifica(t: &str) -> String { let b = t.as_bytes(); let (mut i, mut o) = (0, vec![]); while i < b.len() { if b[i] == b'%' { if let Some(x) = t.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok()) { o.push(x); i += 3; continue } } o.push(b[i]); i += 1 } String::from_utf8_lossy(&o).into_owned() }
fn soquete(dados: &str) -> String { format!("{dados}/camada.sock") }
static TRAVA: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
/// Only one game per data folder. The lock lasts until the last process holding it closes. false: another one already has it.
pub fn travar(dados: &str) -> bool { use std::os::{fd::IntoRawFd, unix::fs::{DirBuilderExt, OpenOptionsExt}}; let _ = std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dados);
    let Ok(f) = std::fs::OpenOptions::new().create(true).write(true).truncate(false).mode(0o600).open(format!("{dados}/camada.trava")) else { return true }; let f = f.into_raw_fd();
    if unsafe { crate::c::flock(f, 2 | 4) } != 0 && std::io::Error::last_os_error().kind() == std::io::ErrorKind::WouldBlock { drop(unsafe { <std::fs::File as std::os::fd::FromRawFd>::from_raw_fd(f) }); return false } TRAVA.store(f, std::sync::atomic::Ordering::SeqCst); true }
/// Before this process is replaced by the sandboxed one: lets the lock through. Plugins, started earlier, don't receive it.
pub fn passar() { let f = TRAVA.load(std::sync::atomic::Ordering::SeqCst); if f >= 0 { unsafe { crate::c::fcntl(f, 2, 0); } std::env::set_var("CAMADA_TRAVA_FD", f.to_string()) } }
/// Inside the sandbox: holds the received lock without passing it on to ffmpeg or the login window.
pub fn herdar() { if let Some(f) = std::env::var("CAMADA_TRAVA_FD").ok().and_then(|f| f.parse::<i32>().ok()).filter(|f| *f > 2) { std::env::remove_var("CAMADA_TRAVA_FD"); unsafe { crate::c::fcntl(f, 2, 1); } } }
/// A socket address has at most 107 letters. In a folder with a longer path, it goes through the folder's descriptor, which is short.
fn com_soquete<T>(dados: &str, f: impl FnOnce(&str) -> T) -> T { let p = soquete(dados); if p.len() < 108 { return f(&p) } match std::fs::File::open(dados) { Ok(d) => f(&format!("/proc/self/fd/{}/camada.sock", std::os::fd::AsRawFd::as_raw_fd(&d))), Err(_) => f(&p) } }
pub fn aberto(dados: &str) -> bool { com_soquete(dados, |p| UnixStream::connect(p)).is_ok() }
/// Hands the link to a window already open with the same data. false: there is none.
pub fn entregar(dados: &str, link: Option<&str>) -> bool { let Ok(mut s) = com_soquete(dados, |p| UnixStream::connect(p)) else { return false }; let _ = s.write_all(link.unwrap_or("").as_bytes()); true }
/// The whole message, or None if it is too long or takes too long.
fn receber(s: UnixStream) -> Option<String> { let fim = std::time::Instant::now() + Duration::from_secs(2); let mut s = s; let (mut t, mut b) = (vec![], [0u8; 1024]);
    loop { let falta = fim.saturating_duration_since(std::time::Instant::now()); if falta.is_zero() { return None } let _ = s.set_read_timeout(Some(falta)); match s.read(&mut b) { Ok(0) => return String::from_utf8(t).ok(), Ok(n) => { t.extend(&b[..n]); if t.len() > MAX_LINK { return None } } Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {} Err(_) => return None } } }
pub fn escutar(dados: &str) { let p = soquete(dados); if aberto(dados) { return } let _ = std::fs::remove_file(&p); let Ok(l) = com_soquete(dados, |p| UnixListener::bind(p)) else { eprintln!("[links] couldn't listen on {p}"); return };
    std::thread::spawn(move || for s in l.incoming().flatten() { let Some(t) = receber(s) else { continue }; if t.is_empty() { crate::java::pede(crate::java::Pedido::Chamar) } else if let Some(s) = t.strip_prefix("som\t") { crate::som::pedido(s) } else if t == "fechar" { crate::java::pede(crate::java::Pedido::Encerrar) } else if let Some(u) = normal(&t) { println!("[links] received"); crate::java::pede(crate::java::Pedido::Link(u)) } }); }
/// Shows "playing" on Discord. Only on with CAMADA_DISCORD_ID (your application's number on Discord's portal).
pub fn discord() {
    let Some(id) = std::env::var("CAMADA_DISCORD_ID").ok().filter(|i| !i.is_empty() && i.bytes().all(|b| b.is_ascii_digit())) else { return };
    std::thread::spawn(move || { let ini = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()); let r = std::env::var("XDG_RUNTIME_DIR").unwrap_or_default();
        loop { let s = ["", "app/com.discordapp.Discord/", "snap.discord/"].iter().flat_map(|d| (0..10).map(move |i| format!("{d}discord-ipc-{i}"))).find_map(|n| UnixStream::connect(format!("{r}/{n}")).ok());
            if let Some(mut s) = s { let _ = s.set_read_timeout(Some(Duration::from_secs(5))); if apresenta(&mut s, &id, ini).is_some() { println!("[discord] presence on"); let _ = s.set_read_timeout(None); while quadro(&mut s).is_some() {} } }
            std::thread::sleep(Duration::from_secs(30)) } });
}
fn manda(s: &mut impl Write, op: u32, t: &str) -> Option<()> { let mut b = op.to_le_bytes().to_vec(); b.extend((t.len() as u32).to_le_bytes()); b.extend(t.bytes()); s.write_all(&b).ok() }
fn quadro(s: &mut impl Read) -> Option<(u32, String)> { let mut c = [0u8; 8]; s.read_exact(&mut c).ok()?; let n = u32::from_le_bytes(c[4..].try_into().unwrap()) as usize; if n > 1 << 20 { return None } let mut b = vec![0; n]; s.read_exact(&mut b).ok()?; let op = u32::from_le_bytes(c[..4].try_into().unwrap()); (op != 2).then(|| (op, String::from_utf8_lossy(&b).into_owned())) }
fn apresenta<T: Read + Write>(s: &mut T, id: &str, ini: u64) -> Option<()> { manda(s, 0, &format!("{{\"v\":1,\"client_id\":\"{id}\"}}"))?; quadro(s)?.1.contains("READY").then_some(())?;
    // inside the sandbox the process number is another one; Discord only uses it to clear the presence
    manda(s, 1, &format!("{{\"cmd\":\"SET_ACTIVITY\",\"nonce\":\"1\",\"args\":{{\"pid\":{},\"activity\":{{\"details\":\"Roblox\",\"state\":\"camada-android\",\"timestamps\":{{\"start\":{ini}}}}}}}}}", std::process::id()))?; (!quadro(s)?.1.contains("\"ERROR\"")).then_some(()) }
#[cfg(test)] mod t { use super::*;
    #[test] fn addresses() { assert_eq!(normal("roblox://placeId=1818").as_deref(), Some("roblox://placeId=1818")); assert_eq!(normal("roblox:/experiences/start?placeId=1").as_deref(), Some("roblox://experiences/start?placeId=1"));
        assert_eq!(normal("roblox-player:1+launchmode:play+gameinfo:SEGREDO+launchtime:1+placelauncherurl:https%3A%2F%2Fassetgame.roblox.com%2Fgame%2FPlaceLauncher.ashx%3Frequest%3DRequestGameJob%26placeId%3D1818%26gameId%3Dab-12%26isPlayTogetherGame%3Dfalse+robloxLocale:pt_br").as_deref(), Some("roblox://experiences/start?placeId=1818&gameInstanceId=ab-12"));
        for u in ["https://x", "roblox://a b", "roblox://a\nb", "roblox-player:1", "roblox-player:1+placelauncherurl:x%3FplaceId%3D1%0a", ""] { assert!(normal(u).is_none(), "{u}") } }
    #[test] fn website_join_button() { let e = |x: &str| Some(format!("roblox://experiences/start?{x}"));
        for (u, r) in [("robloxmobile://placeID=1818&gameInstanceId=ab-1&accessCode=c-9&joinAttemptId=j-1&joinAttemptOrigin=VipServerListJoin", e("placeId=1818&gameInstanceId=ab-1&accessCode=c-9&joinAttemptId=j-1&joinAttemptOrigin=VipServerListJoin")),
            ("https://www.roblox.com/games/start?placeId=1818&accessCode=c-9", e("placeId=1818&accessCode=c-9")), ("https://www.roblox.com/pt/games/start?placeid=1", e("placeId=1")), ("https://www.roblox.com/games/1818/Nome?privateServerLinkCode=77", e("placeId=1818&linkCode=77")),
            ("roblox://experiences/start?placeId=1&launchData=a%2520b", e("placeId=1&launchData=a%2520b")), ("roblox://placeId=1818/", e("placeId=1818")), ("robloxmobile://userId=261&joinAttemptId=j", Some("roblox://userId=261&joinAttemptId=j".into())),
            ("https://ro.blox.com/Ebh5?pid=x&af_dp=roblox%3A%2F%2Fexperiences%2Fstart%3FplaceId%3D5&af_web_dp=y", e("placeId=5")), ("roblox://navigation/share_links?code=a1&type=Server&x=1", Some("roblox://navigation/share_links?code=a1&type=Server".into())),
            ("roblox-player:1+launchmode:play+gameinfo:SEGREDO+placelauncherurl:https%3A%2F%2Fa%2Fb%3Frequest%3DRequestPrivateGame%26placeId%3D2%26accessCode%3Dc-9%26linkCode%3D", e("placeId=2&accessCode=c-9"))] { assert_eq!(da_pagina(u), r, "{u}"); if let Some(r) = r { assert_eq!(da_pagina(&r), Some(r.clone())); assert_eq!(normal(&r), Some(r)) } }
        // nothing but joining a match; and never a server other than the one asked for
        for u in ["file:///etc/passwd", "javascript:alert(1)", "intent://x#Intent;scheme=roblox;end", "roblox-studio:1", "roblox://", "roblox://navigation/buy_robux", "roblox://open-external?url=https%3A%2F%2Fx", "robloxmobile://placeID=1&accessCode=a+b", "robloxmobile://placeID=1&placeId=2", "robloxmobile://placeID=x", "roblox://placeId=1\"}", "roblox://placeId=1 ls",
            "https://www.roblox.com/games/1818/Nome", "https://www.roblox.com/games/1818/x?privateServerLinkCode=", "https://mal.com/games/start?placeId=1", "http://www.roblox.com/games/start?placeId=1", "https://www.roblox.com.mal.com/games/start?placeId=1", "https://ro.blox.com/x?af_dp=https%3A%2F%2Fmal.com%2F", "https://ro.blox.com/x?a=1", "roblox://navigation/share_links?code=a%26b&type=Server"] { assert_eq!(da_pagina(u), None, "{u}") } }
    #[test] fn page_bridge() { let p = |r: &str| da_ponte(&format!("{{\"moduleID\":\"Game\",\"functionName\":\"launchGame\",\"params\":{{\"request\":{r}}},\"callbackID\":\"1\"}}"));
        assert_eq!(p(r#"{"requestType":"RequestPrivateGame","placeId":"1818","accessCode":"c-9","browserTrackerId":"7"}"#), Some(Some("roblox://experiences/start?placeId=1818&accessCode=c-9".into()))); assert_eq!(p(r#"{"placeId":1818,"instanceId":"ab-1"}"#), Some(Some("roblox://experiences/start?placeId=1818&gameInstanceId=ab-1".into())));
        assert_eq!((p(r#"{"placeId":"1&accessCode=x"}"#), p("{}")), (Some(None), Some(None))); assert_eq!(da_ponte(r#"{"moduleID":"Navigation","functionName":"navigateToFeature","params":{}}"#), None); }
    /// One client that sends a letter at a time can't keep the others waiting.
    #[test] fn slow_client() { let (a, mut b) = UnixStream::pair().unwrap(); std::thread::spawn(move || for _ in 0..20 { if b.write_all(b"a").is_err() { break } std::thread::sleep(Duration::from_millis(250)) }); let t = std::time::Instant::now(); assert!(receber(a).is_none()); assert!(t.elapsed().as_millis() < 3000, "{:?}", t.elapsed());
        let (a, mut b) = UnixStream::pair().unwrap(); b.write_all(b"roblox://").unwrap(); b.write_all(b"placeId=1").unwrap(); drop(b); assert_eq!(receber(a).as_deref(), Some("roblox://placeId=1")); }
    #[test] fn long_path() { let raiz = std::env::temp_dir().join(format!("camada-c{}", std::process::id())); let d = raiz.join("pasta-comprida-".repeat(12)); std::fs::create_dir_all(&d).unwrap(); let ds = d.to_str().unwrap(); assert!(ds.len() > 150 && !aberto(ds)); let _l = com_soquete(ds, |p| UnixListener::bind(p)).unwrap(); assert!(aberto(ds) && entregar(ds, None)); std::fs::remove_dir_all(raiz).unwrap(); }
    #[test] fn one_per_folder() { let d = std::env::temp_dir().join(format!("camada-t{}", std::process::id())); let ds = d.to_str().unwrap(); assert!(travar(ds) && !travar(ds)); let f = TRAVA.load(std::sync::atomic::Ordering::SeqCst); drop(unsafe { <std::fs::File as std::os::fd::FromRawFd>::from_raw_fd(f) }); assert!(travar(ds)); std::fs::remove_dir_all(d).unwrap(); }
    #[test] fn instance_and_discord() { let d = std::env::temp_dir().join(format!("camada-l{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); let ds = d.to_str().unwrap(); assert!(!entregar(ds, None)); let l = UnixListener::bind(soquete(ds)).unwrap(); assert!(entregar(ds, Some("roblox://placeId=1"))); let mut t = String::new(); l.accept().unwrap().0.read_to_string(&mut t).unwrap(); assert_eq!(t, "roblox://placeId=1"); std::fs::remove_file(soquete(ds)).unwrap(); std::fs::remove_dir(&d).unwrap();
        let (mut a, mut b) = UnixStream::pair().unwrap(); let h = std::thread::spawn(move || { assert_eq!(quadro(&mut b).unwrap(), (0, "{\"v\":1,\"client_id\":\"42\"}".into())); manda(&mut b, 1, "{\"evt\":\"READY\"}"); let (o, t) = quadro(&mut b).unwrap(); assert_eq!(o, 1); assert!(t.contains("\"start\":7") && t.matches('{').count() == t.matches('}').count()); manda(&mut b, 1, "{}"); }); assert!(apresenta(&mut a, "42", 7).is_some()); h.join().unwrap(); }
}

#[cfg(test)] mod audit {
use super::*;
#[test] fn empty_link(){assert!(normal("roblox://").is_none());}
#[test] fn trailing_amp(){assert_eq!(normal("roblox-player:1+placelauncherurl:https%3A%2F%2Fassetgame.roblox.com%2F%3FplaceId%3D123%26").as_deref(),Some("roblox://experiences/start?placeId=123"));}
#[test]
fn size_socket() {
    for n in [4095, 4096, 4097] {
        let u = format!("roblox://{}", "a".repeat(n - 9));
        assert_eq!(normal(&u).is_some(), n <= 4096);
    }
    let prefix = "roblox-player:1+placelauncherurl:x%3FplaceId%3D1%26linkCode%3Da%26accessCode%3D";
    assert_eq!(normal(&format!("{prefix}b")).as_deref(),
        Some("roblox://experiences/start?placeId=1&linkCode=a&accessCode=b"));
    assert!(normal(&format!("{prefix}{}", "b".repeat(4096))).is_none());
}
}
