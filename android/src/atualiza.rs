//! camada-android's own update, asked for with a click (--update) or done by itself when the launcher opens (--check-update --auto).
//! Everything is downloaded, checked and tried next to the current program; the swap is the last step, applies to both programs or to neither, and never happens while Roblox is open.
use crate::{integra::{imagem, instalado}, pacote::base, web::{json, J}};
use std::{fs::File, os::fd::AsRawFd, path::{Path, PathBuf}, process::{Command, Stdio}, sync::OnceLock, time::Duration};
type R<T> = Result<T, String>;
const REPO: &str = "PLNastalli/camada-android";
/// Stays readable inside the program: that way the version of the .anterior copy can be known without running it (old ones would open the game).
const MARCA: &str = concat!("camada-versao=", env!("CARGO_PKG_VERSION"), ";");
pub fn versao() -> &'static str { std::hint::black_box(MARCA).trim_start_matches("camada-versao=").trim_end_matches(';') }
fn curl(a: &[&str]) -> R<Vec<u8>> { let o = Command::new("curl").args(["-q", "-sSfL", "--proto", "=https", "--proto-redir", "=https", "--connect-timeout", "10", "--max-filesize", "1073741824"]).args(a).output().map_err(|e| format!("couldn't run curl: {e}"))?; if o.status.success() { Ok(o.stdout) } else { Err(format!("the download failed: {}", String::from_utf8_lossy(&o.stderr).trim())) } }
fn num(v: &str) -> Vec<u32> { v.trim_start_matches('v').split('.').map(|x| x.parse().unwrap_or(0)).collect() }
/// The latest release: its version, and whether its signature is already there. The signature arrives minutes after the files, from the publisher's own computer.
fn publicada(t: &str) -> R<(String, bool)> { let j = json(t); let v = j.get("tag_name").t().to_string(); if v.is_empty() || !v.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-') { return Err("unexpected answer from GitHub".into()) }
    let s = matches!(j.get("assets"), J::L(l) if l.iter().any(|a| a.get("name").t() == "SHA256SUMS.sig")); Ok((v, s)) }
fn ultima() -> R<Option<(String, bool)>> { let (v, s) = publicada(&String::from_utf8_lossy(&curl(&["-m", "15", &format!("https://api.github.com/repos/{REPO}/releases/latest")])?))?; Ok((num(&v) > num(versao())).then_some((v, s))) }
/// Published version newer than this one, if any. Whoever builds a version newer than the published one keeps it.
/// One that isn't signed yet doesn't count: this version keeps running and the next check finds the new one ready.
pub fn nova() -> R<Option<String>> { Ok(ultima()?.filter(|x| x.1 || !EXIGE).map(|x| x.0)) }
/// The "checksum  name" line of SHA256SUMS.
fn soma(t: &str, n: &str) -> Option<String> { t.lines().find_map(|l| { let (s, r) = l.split_once(' ')?; (r.trim_start_matches([' ', '*']) == n && s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())).then(|| s.to_ascii_lowercase()) }) }
fn confere(p: &Path, s: &str) -> bool { std::fs::read(p).is_ok_and(|d| crate::pacote::soma(&d).is_ok_and(|x| x == s)) }

// ---- signature of the checksums. The checksum and the program come from the same place; the signing key stays only with the publisher, outside GitHub (empacotar/assinar.sh)
/// The publisher's certificate. Empty while there is no key: then nothing is checked.
const DONO: &[u8] = include_bytes!("../../empacotar/assinatura.der");
/// install.sh has the same key. The first signed release is 0.3.14.
const EXIGE: bool = true;
/// The signed list says which version it belongs to: an old version published again under another number would also have a valid signature.
fn assinada(dono: &[u8], somas: &[u8], ass: Option<&[u8]>, exige: bool, v: &str) -> R<()> { if dono.is_empty() { return Ok(()) } match ass { Some(a) if crate::pacote::rsa(dono, somas, a)? => if String::from_utf8_lossy(somas).lines().any(|l| l.strip_prefix("# versao ") == Some(v)) { Ok(()) } else { Err("the signature belongs to another version; nothing was changed".into()) }, Some(_) => Err("the new version's signature doesn't match; nothing was changed".into()), None if exige => Err("the new version isn't signed yet; nothing was changed".into()), None => Ok(()) } }

// ---- locks (flock): they vanish by themselves when the process ends, even if it crashes
const JUNTO: i32 = 1; const SO_EU: i32 = 2;
/// None: another process holds the lock. `espera`: how many times to retry, 50 ms apart.
fn travar(b: &Path, nome: &str, modo: i32, espera: u32) -> Option<File> { let _ = std::fs::create_dir_all(b); let f = File::options().read(true).write(true).create(true).truncate(false).open(b.join(nome)).ok()?;
    for i in 0..=espera { if i > 0 { std::thread::sleep(Duration::from_millis(50)) } if unsafe { crate::c::syscall(73, f.as_raw_fd(), modo | 4) } == 0 { return Some(f) } } None }
static USO: OnceLock<File> = OnceLock::new();
/// The game holds this lock while it exists. It comes before anything that uses the program's own path.
pub fn em_uso() { if let Some(f) = travar(&base(), "em-uso", JUNTO, 40) { let _ = USO.set(f); }
    // swapped between opening and locking: this process is the old program, which no longer has a file for the sandbox and the login window to use
    if let Some(p) = trocado(std::env::current_exe().ok()) { use std::os::unix::process::CommandExt; let e = Command::new(&p).args(std::env::args_os().skip(1)).exec(); eprintln!("[update] {}: {e}", p.display()) } }
fn trocado(eu: Option<PathBuf>) -> Option<PathBuf> { let eu = eu?; if eu.exists() { return None } let p = PathBuf::from(eu.to_str()?.strip_suffix(" (deleted)")?); p.exists().then_some(p) }
/// Takes the lock into the sandbox. Only when entering it, so that plugins don't inherit it.
pub fn levar_trava() { if let Some(f) = USO.get() { unsafe { crate::c::syscall(72, f.as_raw_fd(), 2, 0); } } }

// ---- swap
struct Item { nome: &'static str, alvo: PathBuf, prova: &'static str, soma: String }
fn ao_lado(p: &Path, f: &str) -> PathBuf { let mut x = p.as_os_str().to_owned(); x.push(f); x.into() }
/// What still differs from the published version. The engine comes last: its version is what says whether an update is still needed.
fn itens(somas: &str, eu: &Path, imagem: Option<PathBuf>) -> R<Vec<Item>> { let item = |nome: &'static str, alvo: PathBuf, prova| -> R<Item> { Ok(Item { nome, alvo, prova, soma: soma(somas, nome).ok_or(format!("{nome} isn't in the list of checksums"))? }) };
    let mut v = vec![]; if let Some(a) = imagem { v.push(item("camada-android-x86_64.AppImage", a, "--ajuda")?) } else { let l = eu.with_file_name("camada-launcher"); if l.exists() && soma(somas, "camada-launcher").is_some() { v.push(item("camada-launcher", l, "--versao")?) } v.push(item("camada-android", eu.into(), "--ajuda")?) }
    v.retain(|i| !confere(&i.alvo, &i.soma)); Ok(v) }
/// Leaves the new file ready as .novo. What was already ready (Roblox was open when it was time to swap) isn't downloaded again.
fn preparar(i: &Item, baixa: &dyn Fn(&str, &Path) -> R<()>) -> R<()> { use std::os::unix::fs::PermissionsExt; let n = ao_lado(&i.alvo, ".novo");
    if !confere(&n, &i.soma) { let r = baixa(i.nome, &n).and_then(|_| if confere(&n, &i.soma) { Ok(()) } else { Err(format!("{}: the checksum doesn't match; nothing was changed", i.nome)) }); if r.is_err() { let _ = std::fs::remove_file(&n); return r } }
    std::fs::set_permissions(&n, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    // if it doesn't run, the .novo file stays: without it, every start of the launcher would download everything again
    let prova = || Command::new(&n).arg(i.prova).stdin(Stdio::null()).stdout(Stdio::null()).status(); let mut r = prova();
    // "text file busy" (ETXTBSY): a process being born still holds the file just written; it passes in moments
    for _ in 0..20 { if !r.as_ref().is_err_and(|e| e.raw_os_error() == Some(26)) { break } std::thread::sleep(Duration::from_millis(20)); r = prova() }
    if r.is_ok_and(|s| s.success()) { Ok(()) } else { Err(format!("{}: the new version doesn't run on this system; nothing was changed", i.nome)) } }
/// Swaps all or none. The programs from before are kept with the .anterior ending.
fn trocar(v: &[Item]) -> R<()> { let guarda = |i: &Item| ao_lado(&i.alvo, ".guarda"); let limpa = || for i in v { let _ = std::fs::remove_file(guarda(i)); }; limpa();
    for i in v { if let Err(e) = std::fs::hard_link(&i.alvo, guarda(i)).or_else(|_| std::fs::copy(&i.alvo, guarda(i)).map(|_| ())) { limpa(); return Err(format!("{}: {e}; nothing was changed", i.nome)) } }
    for (k, i) in v.iter().enumerate() { if let Err(e) = std::fs::rename(ao_lado(&i.alvo, ".novo"), &i.alvo) { for j in &v[..k] { let _ = std::fs::rename(guarda(j), &j.alvo); } limpa(); return Err(format!("{}: {e}; the previous version was kept", i.nome)) } }
    for i in v { let _ = std::fs::rename(guarda(i), ao_lado(&i.alvo, ".anterior")); } Ok(()) }
/// Whoever used `install.sh --rollback` has the version they left in .anterior: it doesn't come back by itself, only one newer than it.
fn largada(ant: &Path, s: &str, v: &str) -> bool { let Ok(d) = std::fs::read(ant) else { return false }; if crate::pacote::soma(&d).is_ok_and(|x| x == s) { return true } let m = MARCA.split_inclusive('=').next().unwrap().as_bytes();
    d.windows(m.len()).enumerate().filter(|x| x.1 == m).any(|(i, _)| { let r = &d[i + m.len()..]; let r = &r[..r.len().min(24)]; r.iter().position(|b| *b == b';').and_then(|f| std::str::from_utf8(&r[..f]).ok()).is_some_and(|t| t.starts_with(|c: char| c.is_ascii_digit()) && num(t) >= num(v)) }) }

#[derive(Debug, PartialEq)] enum Fim { Igual, Aberto, Largada, Desligada, Trocado }
fn fazer(v: &str, sozinho: bool) -> R<Fim> { let b = base(); let eu = std::env::current_exe().map_err(|e| e.to_string())?; let u = format!("https://github.com/{REPO}/releases/download/{v}"); let somas = curl(&["-m", "60", &format!("{u}/SHA256SUMS")])?; let ass = match curl(&["-m", "60", &format!("{u}/SHA256SUMS.sig")]) { Ok(a) => Some(a), Err(e) if EXIGE => return Err(e), Err(_) => None }; assinada(DONO, &somas, ass.as_deref(), EXIGE, v)?; let somas = String::from_utf8_lossy(&somas).into_owned(); let l = itens(&somas, &eu, imagem(&eu))?;
    let Some(m) = l.last() else { return Ok(Fim::Igual) }; if sozinho && largada(&ao_lado(&m.alvo, ".anterior"), &m.soma, v) { return Ok(Fim::Largada) }
    // no total time limit: only gives up if the connection stalls
    for i in &l { preparar(i, &|n, p| curl(&["--speed-limit", "1000", "--speed-time", "30", "-o", &p.to_string_lossy(), &format!("{u}/{n}")]).map(|_| ()))? }
    let Some(_t) = travar(&b, "em-uso", SO_EU, 0) else { return Ok(Fim::Aberto) }; if sozinho && !automatica(&b) { return Ok(Fim::Desligada) } trocar(&l).map(|_| Fim::Trocado) }
/// procurar_atualizacao in ajustes.conf: 1 (default) updates by itself, "avisar" waits for a click, 0 doesn't even check.
fn automatica(b: &Path) -> bool { let t = std::fs::read_to_string(b.join("ajustes.conf")).unwrap_or_default(); t.lines().filter_map(|l| l.split_once('=')).filter(|x| x.0.trim() == "procurar_atualizacao").all(|x| matches!(x.1.trim(), "" | "1")) }
/// With a click.
pub fn atualizar() -> R<String> { if Path::new("/.flatpak-info").exists() { return Err("on Flatpak, download the new camada-android.flatpak from the releases page and open it: it installs over this one.".into()) } let Some(_t) = travar(&base(), "atualizando", SO_EU, 0) else { return Err("an update is already in progress".into()) };
    let Some((v, pronta)) = ultima()? else { return Ok(format!("{} (already the latest)", versao())) }; if EXIGE && !pronta { return Err(format!("{v} was just published and isn't signed yet. You can keep using {}; try again in a while.", versao())) } match fazer(&v, false)? { Fim::Aberto => Err(format!("close Roblox and try again: {v} is already downloaded")), _ => Ok(v) } }
/// Without anyone asking. Empty: nothing to do. "trocado V": done. "espera V": downloaded, waiting for Roblox to close. Just "V": there is a new version, but the swap waits for a click (also what old engines answer).
pub fn sozinho() -> R<String> { let Some(v) = nova()? else { return Ok(String::new()) }; let eu = std::env::current_exe().map_err(|e| e.to_string())?;
    // Flatpak, build folder or loose copy: only gives notice
    if Path::new("/.flatpak-info").exists() || !automatica(&base()) || (imagem(&eu).is_none() && !instalado(&base(), &eu)) { return Ok(v) }
    let Some(_t) = travar(&base(), "atualizando", SO_EU, 0) else { return Ok(String::new()) }; // another launcher is already on it
    Ok(match fazer(&v, true) { Ok(Fim::Trocado) => format!("trocado {v}"), Ok(Fim::Aberto) => format!("espera {v}"), Ok(Fim::Igual) => String::new(), Ok(Fim::Largada | Fim::Desligada) => v, Err(e) => { eprintln!("[update] {e}"); v } }) }

#[cfg(test)] mod t { use super::*; use std::fs::{read_to_string as le, write};
    fn pasta(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("camada-{n}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); d }
    fn s(t: &str) -> String { crate::pacote::soma(t.as_bytes()).unwrap() }
    const BOM: &str = "#!/bin/sh\nexit 0\n# new"; const RUIM: &str = "#!/bin/sh\nexit 1\n";
    fn dois(d: &Path) -> (PathBuf, PathBuf) { let (m, l) = (d.join("camada-android"), d.join("camada-launcher")); write(&m, "old engine").unwrap(); write(&l, "old launcher").unwrap(); (m, l) }
    /// Certificate and signature from a throwaway key, only for this test.
    #[test] fn checksum_signature() { let h = |t: &str| (0..t.len() / 2).map(|i| u8::from_str_radix(&t[i * 2..i * 2 + 2], 16).unwrap()).collect::<Vec<u8>>(); let (c, s) = (h("30820303308201eba00302010202140739e9635e5a3b8214d1b24b7b6af007af77317c300d06092a864886f70d01010b05003010310e300c06035504030c0574657374653020170d3236313232373231343035395a180f32313236313230333231343035395a3010310e300c06035504030c05746573746530820122300d06092a864886f70d01010105000382010f003082010a0282010100b0604f9049fe987d8ef8f2bde1d098822ab4413d4c9cbd88aebd9e88bd85600383051524db1f9402cbbe394e8752ac08267265dddc7742cc107ed08e2a61c8ac54d865a4345e39f9d17949f21680fc38487b0ec91a6a095220c8d0f906b8b61233ce320d19bb4161178cc07693c76ccb5ed1282bcdf6b157607bd0fcd6d2f8d47ac75fe136f602e6866ebb5c6c3f0820af54aff74a999f50e50156739a86e1925dbef9f7d88b284c8d88ae6cd569ec4f831ffca3cc7f533c0fd90ff68f325d427703ed15bc2a841c273d91056b1d826c4f454d3ad3f8afe06854379dff7c7e1905c243edc1514fb3c392dccacd8651e4b25ddd1515527dfa5a3495405df675f70203010001a3533051301d0603551d0e04160414efffb6981c9b23d8c73e94ae5851723389403f67301f0603551d23041830168014efffb6981c9b23d8c73e94ae5851723389403f67300f0603551d130101ff040530030101ff300d06092a864886f70d01010b050003820101006eea466e7d2083ebca474d38215b19eb7db4e2fb1dd7013b159faafe81692ff9d37537780a0483ff55f8d149df063a36e651c31af683c1f4fda206f19c4733e71a7f3a066bf54cdc77a162417db348c663371b56d682bf6f9697c884319ea150660675543eb8606f1c1a90f97c6c61b4a6ca285adfcd7c639618bb46491fe8bde48483d001a275dc5360e5da1b8a92fd30a339f900c87b07e951706b9e1f6bd6b5c5a8e353506e9b4a58a96139f273fd3bb50a4f7be0907e4a791c06a1faa715dafc6da7e8b20b0e18e9e4cb683093e9878a15e9c3b9f5e626efcef74072cc06999c33698f48f2efeb6fa9378fd5403ad54c052255e84855fee5e6198869df81"), h("a003f628ba41f121807c3c6f6e1fee0abb9794ab64d5599c7f34f12e59b0947c76f98b1424bd4121b31531479eb2992967f2d6d94cf1af0936bc875831b9e46a6c2557b61fb14bf39910537e7fc1cea23e5590850e7bc219566b11bc40896e26ed91df66a58efbc3df6144544d24b468df8c63f46c03644ed5a083fef3b1f4ef4d34555c8bf57cbfed8840adcda56fc381a40fb88dc6b39e89f0fe94d586bf4e584b8084fe68bd1b334003f5f1b329440a8a6f98f4db07752a2349441ad2b83f5e89eaa87dfe630ac8647c8f6907a87ad4f37fe448c1902ec08368b367934d41bab551e0da79d5165d4236b3a2c3ce7c23dbff870d027d9f08de7c5e77745740")); let t = b"# versao v9.9.9\nabc  camada-android\n"; let v = "v9.9.9";
        assert!(assinada(&c, t, Some(&s), true, v).is_ok()); assert!(assinada(&c, t, Some(&s), false, "v9.9.10").unwrap_err().contains("another version")); assert!(assinada(&c, b"# versao v9.9.9\nabd  camada-android\n", Some(&s), false, v).unwrap_err().contains("doesn't match")); assert!(assinada(&c, t, Some(b"x"), false, v).is_err());
        assert!(assinada(&c, t, None, true, v).is_err() && assinada(&c, t, None, false, v).is_ok() && assinada(b"", t, None, true, v).is_ok()); assert!(!EXIGE || !DONO.is_empty()); assert!(soma(&String::from_utf8_lossy(t), "versao").is_none()); }
    #[test] fn not_signed_yet() { let r = |a: &str| publicada(&format!(r#"{{"tag_name":"v9.0.0","assets":[{{"name":"SHA256SUMS"}}{a}]}}"#)).unwrap(); assert_eq!(r(""), ("v9.0.0".into(), false)); assert_eq!(r(r#",{"name":"SHA256SUMS.sig"}"#), ("v9.0.0".into(), true)); assert_eq!(publicada(r#"{"tag_name":"v9.0.0"}"#).unwrap().1, false); assert!(publicada(r#"{"message":"rate limit"}"#).is_err() && publicada(r#"{"tag_name":"../x"}"#).is_err()); }
    /// install.sh is downloaded alone, so it carries its own copy of the certificate and of the requirement.
    #[test] fn installer_matches() { let i = include_str!("../../install.sh"); let l = |n: &str| i.lines().find_map(|l| l.strip_prefix(n)).unwrap().split(' ').next().unwrap().trim_matches('"').to_string(); assert_eq!(l("EXIGE="), (EXIGE as u8).to_string());
        const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"; let mut b = String::new(); for c in DONO.chunks(3) { let n = (0..3).fold(0u32, |n, i| n << 8 | *c.get(i).unwrap_or(&0) as u32); for i in 0..4 { b.push(if i > c.len() { '=' } else { A[(n >> (18 - 6 * i) & 63) as usize] as char }) } } assert_eq!(l("DONO="), b); }
    #[test] fn checksums_and_versions() { let h = "a".repeat(64); assert_eq!(soma(&format!("{h}  camada-android\n{}  other", "b".repeat(64)), "camada-android").unwrap(), h); assert!(soma("abc  camada-android", "camada-android").is_none()); assert!(num("v0.10.0") > num("0.9.9")); assert_eq!(versao(), env!("CARGO_PKG_VERSION")); }
    #[test] fn swaps_and_reuses() { let d = pasta("troca"); let (m, l) = dois(&d); let somas = format!("{}  camada-android\n{}  camada-launcher\n", s(BOM), s(BOM)); let v = itens(&somas, &m, None).unwrap(); assert_eq!(v.iter().map(|i| i.nome).collect::<Vec<_>>(), ["camada-launcher", "camada-android"]);
        let vezes = std::cell::Cell::new(0); let baixa = |_: &str, p: &Path| { vezes.set(vezes.get() + 1); write(p, BOM).map_err(|e| e.to_string()) }; for _ in 0..2 { for i in &v { preparar(i, &baixa).unwrap() } } assert_eq!(vezes.get(), 2);
        assert_eq!(le(&m).unwrap(), "old engine"); trocar(&v).unwrap(); assert_eq!((le(&m).unwrap(), le(&l).unwrap()), (BOM.into(), BOM.into())); assert_eq!((le(ao_lado(&m, ".anterior")).unwrap(), le(ao_lado(&l, ".anterior")).unwrap()), ("old engine".into(), "old launcher".into()));
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 4); assert!(itens(&somas, &m, None).unwrap().is_empty()); std::fs::remove_dir_all(d).unwrap(); }
    #[test] fn nothing_changes_on_failure() { let d = pasta("falha"); let (m, l) = dois(&d); write(ao_lado(&m, ".anterior"), "even older").unwrap(); let igual = || { assert_eq!((le(&m).unwrap(), le(&l).unwrap(), le(ao_lado(&m, ".anterior")).unwrap()), ("old engine".into(), "old launcher".into(), "even older".into())) };
        let v = itens(&format!("{}  camada-android\n{}  camada-launcher\n", s(RUIM), s(BOM)), &m, None).unwrap(); let n = ao_lado(&m, ".novo");
        assert!(preparar(&v[1], &|_, p| { write(p, "half").unwrap(); Err("dropped".into()) }).unwrap_err().contains("dropped") && !n.exists()); assert!(preparar(&v[1], &|_, p| write(p, "something else").map_err(|e| e.to_string())).unwrap_err().contains("checksum") && !n.exists()); igual();
        assert!(preparar(&v[1], &|_, p| write(p, RUIM).map_err(|e| e.to_string())).unwrap_err().contains("doesn't run") && n.exists()); igual();
        // the launcher was already swapped when the engine fails: it goes back
        std::fs::remove_file(&n).unwrap(); write(ao_lado(&l, ".novo"), BOM).unwrap(); assert!(trocar(&v).unwrap_err().contains("the previous version was kept")); igual(); assert!(!ao_lado(&l, ".guarda").exists() && !ao_lado(&m, ".guarda").exists() && !ao_lado(&l, ".anterior").exists()); std::fs::remove_dir_all(d).unwrap(); }
    #[test] fn respects_rollback() { let d = pasta("largada"); let a = d.join("x"); assert!(!largada(&a, "", "v0.4.0")); write(&a, "junk camada-versao=\0 camada-versao=0.4.0;").unwrap(); assert!(largada(&a, "", "v0.4.0") && largada(&a, "", "v0.3.12") && !largada(&a, "", "v0.4.1")); write(&a, "published").unwrap(); assert!(largada(&a, &s("published"), "v9.0.0") && !largada(&a, "", "v9.0.0")); std::fs::remove_dir_all(d).unwrap(); }
    #[test] fn choices_and_locks() { let d = pasta("travas"); assert!(automatica(&d)); for (t, x) in [("procurar_atualizacao=1\n", true), ("fps=60\nprocurar_atualizacao = 0\n", false), ("procurar_atualizacao=avisar\n", false)] { write(d.join("ajustes.conf"), t).unwrap(); assert_eq!(automatica(&d), x, "{t}") }
        let (a, b) = (travar(&d, "t", JUNTO, 0), travar(&d, "t", JUNTO, 0)); assert!(a.is_some() && b.is_some() && travar(&d, "t", SO_EU, 0).is_none()); drop((a, b)); let c = travar(&d, "t", SO_EU, 0); assert!(c.is_some() && travar(&d, "t", JUNTO, 1).is_none()); drop(c);
        let p = d.join("prog"); assert!(trocado(Some(p.clone())).is_none()); write(&p, "").unwrap(); assert!(trocado(Some(p.clone())).is_none()); assert_eq!(trocado(Some(ao_lado(&p, " (deleted)"))), Some(p)); std::fs::remove_dir_all(d).unwrap(); } }
