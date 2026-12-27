//! Atualização do próprio camada-android, pedida com um clique (--atualizar) ou feita sozinha quando o launcher abre (--ha-versao-nova --sozinho).
//! Tudo é baixado, conferido e provado ao lado do programa atual; a troca é a última etapa, vale para os dois programas ou para nenhum, e nunca acontece com o Roblox aberto.
use crate::{integra::{imagem, instalado}, pacote::base, web::json};
use std::{fs::File, os::fd::AsRawFd, path::{Path, PathBuf}, process::{Command, Stdio}, sync::OnceLock, time::Duration};
type R<T> = Result<T, String>;
const REPO: &str = "PLNastalli/camada-android";
/// Fica legível dentro do programa: assim dá para saber a versão do .anterior sem executá-lo (os antigos abririam o jogo).
const MARCA: &str = concat!("camada-versao=", env!("CARGO_PKG_VERSION"), ";");
pub fn versao() -> &'static str { std::hint::black_box(MARCA).trim_start_matches("camada-versao=").trim_end_matches(';') }
fn curl(a: &[&str]) -> R<Vec<u8>> { let o = Command::new("curl").args(["-q", "-sSfL", "--proto", "=https", "--proto-redir", "=https", "--connect-timeout", "10"]).args(a).output().map_err(|e| format!("não consegui executar o curl: {e}"))?; if o.status.success() { Ok(o.stdout) } else { Err(format!("o download falhou: {}", String::from_utf8_lossy(&o.stderr).trim())) } }
fn num(v: &str) -> Vec<u32> { v.trim_start_matches('v').split('.').map(|x| x.parse().unwrap_or(0)).collect() }
/// Versão publicada mais nova que esta, se houver. Quem compila uma versão mais nova que a publicada fica com ela.
pub fn nova() -> R<Option<String>> { let j = json(&String::from_utf8_lossy(&curl(&["-m", "15", &format!("https://api.github.com/repos/{REPO}/releases/latest")])?)); let v = j.get("tag_name").t().to_string(); if v.is_empty() || !v.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-') { return Err("resposta inesperada do GitHub".into()) } Ok((num(&v) > num(versao())).then_some(v)) }
/// Linha "soma  nome" do SHA256SUMS.
fn soma(t: &str, n: &str) -> Option<String> { t.lines().find_map(|l| { let (s, r) = l.split_once(' ')?; (r.trim_start_matches([' ', '*']) == n && s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())).then(|| s.to_ascii_lowercase()) }) }
fn confere(p: &Path, s: &str) -> bool { std::fs::read(p).is_ok_and(|d| crate::pacote::soma(&d).is_ok_and(|x| x == s)) }

// ---- travas (flock): somem sozinhas quando o processo acaba, mesmo se ele falhar
const JUNTO: i32 = 1; const SO_EU: i32 = 2;
/// None: outro processo segura a trava. `espera`: por quantas vezes de 50 ms insistir.
fn travar(b: &Path, nome: &str, modo: i32, espera: u32) -> Option<File> { let _ = std::fs::create_dir_all(b); let f = File::options().read(true).write(true).create(true).truncate(false).open(b.join(nome)).ok()?;
    for i in 0..=espera { if i > 0 { std::thread::sleep(Duration::from_millis(50)) } if unsafe { crate::c::syscall(73, f.as_raw_fd(), modo | 4) } == 0 { return Some(f) } } None }
static USO: OnceLock<File> = OnceLock::new();
/// O jogo segura esta trava enquanto existir. Vem antes de tudo o que usa o caminho do próprio programa.
pub fn em_uso() { if let Some(f) = travar(&base(), "em-uso", JUNTO, 40) { let _ = USO.set(f); }
    // trocado entre abrir e travar: este processo é o programa antigo, que já não tem arquivo para o isolamento e a janela de login usarem
    if let Some(p) = trocado(std::env::current_exe().ok()) { use std::os::unix::process::CommandExt; let e = Command::new(&p).args(std::env::args_os().skip(1)).exec(); eprintln!("[atualização] {}: {e}", p.display()) } }
fn trocado(eu: Option<PathBuf>) -> Option<PathBuf> { let eu = eu?; if eu.exists() { return None } let p = PathBuf::from(eu.to_str()?.strip_suffix(" (deleted)")?); p.exists().then_some(p) }
/// Leva a trava para dentro do isolamento. Só na hora de entrar, para os plugins não a herdarem.
pub fn levar_trava() { if let Some(f) = USO.get() { unsafe { crate::c::syscall(72, f.as_raw_fd(), 2, 0); } } }

// ---- troca
struct Item { nome: &'static str, alvo: PathBuf, prova: &'static str, soma: String }
fn ao_lado(p: &Path, f: &str) -> PathBuf { let mut x = p.as_os_str().to_owned(); x.push(f); x.into() }
/// O que ainda difere do publicado. O motor vem por último: é a versão dele que diz se falta atualizar.
fn itens(somas: &str, eu: &Path, imagem: Option<PathBuf>) -> R<Vec<Item>> { let item = |nome: &'static str, alvo: PathBuf, prova| -> R<Item> { Ok(Item { nome, alvo, prova, soma: soma(somas, nome).ok_or(format!("{nome} não está na lista de somas"))? }) };
    let mut v = vec![]; if let Some(a) = imagem { v.push(item("camada-android-x86_64.AppImage", a, "--ajuda")?) } else { let l = eu.with_file_name("camada-launcher"); if l.exists() && soma(somas, "camada-launcher").is_some() { v.push(item("camada-launcher", l, "--versao")?) } v.push(item("camada-android", eu.into(), "--ajuda")?) }
    v.retain(|i| !confere(&i.alvo, &i.soma)); Ok(v) }
/// Deixa o arquivo novo pronto em .novo. O que já estava pronto (o Roblox estava aberto na hora de trocar) não é baixado de novo.
fn preparar(i: &Item, baixa: &dyn Fn(&str, &Path) -> R<()>) -> R<()> { use std::os::unix::fs::PermissionsExt; let n = ao_lado(&i.alvo, ".novo");
    if !confere(&n, &i.soma) { let r = baixa(i.nome, &n).and_then(|_| if confere(&n, &i.soma) { Ok(()) } else { Err(format!("{}: a soma não confere; nada foi trocado", i.nome)) }); if r.is_err() { let _ = std::fs::remove_file(&n); return r } }
    std::fs::set_permissions(&n, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    // se não abre, o .novo fica: sem ele, cada abertura do launcher baixaria tudo outra vez
    if Command::new(&n).arg(i.prova).stdin(Stdio::null()).stdout(Stdio::null()).status().is_ok_and(|s| s.success()) { Ok(()) } else { Err(format!("{}: a versão nova não abre neste sistema; nada foi trocado", i.nome)) } }
/// Troca todos ou nenhum. Os programas de antes ficam com o final .anterior.
fn trocar(v: &[Item]) -> R<()> { let guarda = |i: &Item| ao_lado(&i.alvo, ".guarda"); let limpa = || for i in v { let _ = std::fs::remove_file(guarda(i)); }; limpa();
    for i in v { if let Err(e) = std::fs::hard_link(&i.alvo, guarda(i)).or_else(|_| std::fs::copy(&i.alvo, guarda(i)).map(|_| ())) { limpa(); return Err(format!("{}: {e}; nada foi trocado", i.nome)) } }
    for (k, i) in v.iter().enumerate() { if let Err(e) = std::fs::rename(ao_lado(&i.alvo, ".novo"), &i.alvo) { for j in &v[..k] { let _ = std::fs::rename(guarda(j), &j.alvo); } limpa(); return Err(format!("{}: {e}; ficou a versão de antes", i.nome)) } }
    for i in v { let _ = std::fs::rename(guarda(i), ao_lado(&i.alvo, ".anterior")); } Ok(()) }
/// Quem usou `instalar.sh --voltar` tem no .anterior a versão que largou: ela não volta sozinha, só uma mais nova que ela.
fn largada(ant: &Path, s: &str, v: &str) -> bool { let Ok(d) = std::fs::read(ant) else { return false }; if crate::pacote::soma(&d).is_ok_and(|x| x == s) { return true } let m = MARCA.split_inclusive('=').next().unwrap().as_bytes();
    d.windows(m.len()).enumerate().filter(|x| x.1 == m).any(|(i, _)| { let r = &d[i + m.len()..]; let r = &r[..r.len().min(24)]; r.iter().position(|b| *b == b';').and_then(|f| std::str::from_utf8(&r[..f]).ok()).is_some_and(|t| t.starts_with(|c: char| c.is_ascii_digit()) && num(t) >= num(v)) }) }

#[derive(Debug, PartialEq)] enum Fim { Igual, Aberto, Largada, Desligada, Trocado }
fn fazer(v: &str, sozinho: bool) -> R<Fim> { let b = base(); let eu = std::env::current_exe().map_err(|e| e.to_string())?; let u = format!("https://github.com/{REPO}/releases/download/{v}"); let somas = String::from_utf8_lossy(&curl(&["-m", "60", &format!("{u}/SHA256SUMS")])?).into_owned(); let l = itens(&somas, &eu, imagem(&eu))?;
    let Some(m) = l.last() else { return Ok(Fim::Igual) }; if sozinho && largada(&ao_lado(&m.alvo, ".anterior"), &m.soma, v) { return Ok(Fim::Largada) }
    // sem limite de tempo total: só desiste se a conexão parar
    for i in &l { preparar(i, &|n, p| curl(&["--speed-limit", "1000", "--speed-time", "30", "-o", &p.to_string_lossy(), &format!("{u}/{n}")]).map(|_| ()))? }
    let Some(_t) = travar(&b, "em-uso", SO_EU, 0) else { return Ok(Fim::Aberto) }; if sozinho && !automatica(&b) { return Ok(Fim::Desligada) } trocar(&l).map(|_| Fim::Trocado) }
/// procurar_atualizacao em ajustes.conf: 1 (padrão) atualiza sozinho, "avisar" espera um clique, 0 nem procura.
fn automatica(b: &Path) -> bool { let t = std::fs::read_to_string(b.join("ajustes.conf")).unwrap_or_default(); t.lines().filter_map(|l| l.split_once('=')).filter(|x| x.0.trim() == "procurar_atualizacao").all(|x| matches!(x.1.trim(), "" | "1")) }
/// Com um clique.
pub fn atualizar() -> R<String> { if Path::new("/.flatpak-info").exists() { return Err("no Flatpak a atualização é feita por ele: flatpak update".into()) } let Some(_t) = travar(&base(), "atualizando", SO_EU, 0) else { return Err("já há uma atualização em andamento".into()) };
    let Some(v) = nova()? else { return Ok(format!("{} (já é a mais recente)", versao())) }; match fazer(&v, false)? { Fim::Aberto => Err(format!("feche o Roblox e tente de novo: a {v} já está baixada")), _ => Ok(v) } }
/// Sem ninguém pedir. Vazio: nada a fazer. "trocado V": feito. "espera V": baixada, falta fechar o Roblox. Só "V": há versão nova, mas a troca fica para o clique (é também o que os motores antigos respondem).
pub fn sozinho() -> R<String> { let Some(v) = nova()? else { return Ok(String::new()) }; let eu = std::env::current_exe().map_err(|e| e.to_string())?;
    // Flatpak, pasta de compilação ou cópia avulsa: só avisa
    if Path::new("/.flatpak-info").exists() || !automatica(&base()) || (imagem(&eu).is_none() && !instalado(&base(), &eu)) { return Ok(v) }
    let Some(_t) = travar(&base(), "atualizando", SO_EU, 0) else { return Ok(String::new()) }; // outro launcher já está cuidando disso
    Ok(match fazer(&v, true) { Ok(Fim::Trocado) => format!("trocado {v}"), Ok(Fim::Aberto) => format!("espera {v}"), Ok(Fim::Igual) => String::new(), Ok(Fim::Largada | Fim::Desligada) => v, Err(e) => { eprintln!("[atualização] {e}"); v } }) }

#[cfg(test)] mod t { use super::*; use std::fs::{read_to_string as le, write};
    fn pasta(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("camada-{n}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); d }
    fn s(t: &str) -> String { crate::pacote::soma(t.as_bytes()).unwrap() }
    const BOM: &str = "#!/bin/sh\nexit 0\n# novo"; const RUIM: &str = "#!/bin/sh\nexit 1\n";
    fn dois(d: &Path) -> (PathBuf, PathBuf) { let (m, l) = (d.join("camada-android"), d.join("camada-launcher")); write(&m, "motor velho").unwrap(); write(&l, "launcher velho").unwrap(); (m, l) }
    #[test] fn somas_e_versoes() { let h = "a".repeat(64); assert_eq!(soma(&format!("{h}  camada-android\n{}  outro", "b".repeat(64)), "camada-android").unwrap(), h); assert!(soma("abc  camada-android", "camada-android").is_none()); assert!(num("v0.10.0") > num("0.9.9")); assert_eq!(versao(), env!("CARGO_PKG_VERSION")); }
    #[test] fn troca_e_reaproveita() { let d = pasta("troca"); let (m, l) = dois(&d); let somas = format!("{}  camada-android\n{}  camada-launcher\n", s(BOM), s(BOM)); let v = itens(&somas, &m, None).unwrap(); assert_eq!(v.iter().map(|i| i.nome).collect::<Vec<_>>(), ["camada-launcher", "camada-android"]);
        let vezes = std::cell::Cell::new(0); let baixa = |_: &str, p: &Path| { vezes.set(vezes.get() + 1); write(p, BOM).map_err(|e| e.to_string()) }; for _ in 0..2 { for i in &v { preparar(i, &baixa).unwrap() } } assert_eq!(vezes.get(), 2);
        assert_eq!(le(&m).unwrap(), "motor velho"); trocar(&v).unwrap(); assert_eq!((le(&m).unwrap(), le(&l).unwrap()), (BOM.into(), BOM.into())); assert_eq!((le(ao_lado(&m, ".anterior")).unwrap(), le(ao_lado(&l, ".anterior")).unwrap()), ("motor velho".into(), "launcher velho".into()));
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 4); assert!(itens(&somas, &m, None).unwrap().is_empty()); std::fs::remove_dir_all(d).unwrap(); }
    #[test] fn nada_muda_quando_falha() { let d = pasta("falha"); let (m, l) = dois(&d); write(ao_lado(&m, ".anterior"), "mais velho").unwrap(); let igual = || { assert_eq!((le(&m).unwrap(), le(&l).unwrap(), le(ao_lado(&m, ".anterior")).unwrap()), ("motor velho".into(), "launcher velho".into(), "mais velho".into())) };
        let v = itens(&format!("{}  camada-android\n{}  camada-launcher\n", s(RUIM), s(BOM)), &m, None).unwrap(); let n = ao_lado(&m, ".novo");
        assert!(preparar(&v[1], &|_, p| { write(p, "metade").unwrap(); Err("caiu".into()) }).unwrap_err().contains("caiu") && !n.exists()); assert!(preparar(&v[1], &|_, p| write(p, "outra coisa").map_err(|e| e.to_string())).unwrap_err().contains("soma") && !n.exists()); igual();
        assert!(preparar(&v[1], &|_, p| write(p, RUIM).map_err(|e| e.to_string())).unwrap_err().contains("não abre") && n.exists()); igual();
        // o launcher já foi trocado quando o motor falha: volta
        std::fs::remove_file(&n).unwrap(); write(ao_lado(&l, ".novo"), BOM).unwrap(); assert!(trocar(&v).unwrap_err().contains("ficou a versão de antes")); igual(); assert!(!ao_lado(&l, ".guarda").exists() && !ao_lado(&m, ".guarda").exists() && !ao_lado(&l, ".anterior").exists()); std::fs::remove_dir_all(d).unwrap(); }
    #[test] fn respeita_quem_voltou() { let d = pasta("largada"); let a = d.join("x"); assert!(!largada(&a, "", "v0.4.0")); write(&a, "lixo camada-versao=\0 camada-versao=0.4.0;").unwrap(); assert!(largada(&a, "", "v0.4.0") && largada(&a, "", "v0.3.12") && !largada(&a, "", "v0.4.1")); write(&a, "publicado").unwrap(); assert!(largada(&a, &s("publicado"), "v9.0.0") && !largada(&a, "", "v9.0.0")); std::fs::remove_dir_all(d).unwrap(); }
    #[test] fn escolhas_e_travas() { let d = pasta("travas"); assert!(automatica(&d)); for (t, x) in [("procurar_atualizacao=1\n", true), ("fps=60\nprocurar_atualizacao = 0\n", false), ("procurar_atualizacao=avisar\n", false)] { write(d.join("ajustes.conf"), t).unwrap(); assert_eq!(automatica(&d), x, "{t}") }
        let (a, b) = (travar(&d, "t", JUNTO, 0), travar(&d, "t", JUNTO, 0)); assert!(a.is_some() && b.is_some() && travar(&d, "t", SO_EU, 0).is_none()); drop((a, b)); let c = travar(&d, "t", SO_EU, 0); assert!(c.is_some() && travar(&d, "t", JUNTO, 1).is_none()); drop(c);
        let p = d.join("prog"); assert!(trocado(Some(p.clone())).is_none()); write(&p, "").unwrap(); assert!(trocado(Some(p.clone())).is_none()); assert_eq!(trocado(Some(ao_lado(&p, " (deleted)"))), Some(p)); std::fs::remove_dir_all(d).unwrap(); } }
