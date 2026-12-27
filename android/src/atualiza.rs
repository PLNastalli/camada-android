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

// ---- assinatura das somas. A soma e o programa saem do mesmo lugar; a chave da assinatura fica só com quem publica, fora do GitHub (empacotar/assinar.sh)
/// Certificado de quem publica. Vazio enquanto a chave não existe: aí nada é conferido.
const DONO: &[u8] = include_bytes!("../../empacotar/assinatura.der");
/// Só pode virar true depois de sair uma versão assinada; antes disso ninguém conseguiria atualizar.
const EXIGE: bool = false;
fn assinada(dono: &[u8], somas: &[u8], ass: Option<&[u8]>, exige: bool) -> R<()> { if dono.is_empty() { return Ok(()) } match ass { Some(a) if crate::pacote::rsa(dono, somas, a)? => Ok(()), Some(_) => Err("a assinatura da versão nova não confere; nada foi trocado".into()), None if exige => Err("a versão nova ainda não foi assinada".into()), None => Ok(()) } }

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
    let prova = || Command::new(&n).arg(i.prova).stdin(Stdio::null()).stdout(Stdio::null()).status(); let mut r = prova();
    // "arquivo ocupado" (ETXTBSY): um processo que está nascendo ainda segura o arquivo recém-gravado; passa em instantes
    for _ in 0..20 { if !r.as_ref().is_err_and(|e| e.raw_os_error() == Some(26)) { break } std::thread::sleep(Duration::from_millis(20)); r = prova() }
    if r.is_ok_and(|s| s.success()) { Ok(()) } else { Err(format!("{}: a versão nova não abre neste sistema; nada foi trocado", i.nome)) } }
/// Troca todos ou nenhum. Os programas de antes ficam com o final .anterior.
fn trocar(v: &[Item]) -> R<()> { let guarda = |i: &Item| ao_lado(&i.alvo, ".guarda"); let limpa = || for i in v { let _ = std::fs::remove_file(guarda(i)); }; limpa();
    for i in v { if let Err(e) = std::fs::hard_link(&i.alvo, guarda(i)).or_else(|_| std::fs::copy(&i.alvo, guarda(i)).map(|_| ())) { limpa(); return Err(format!("{}: {e}; nada foi trocado", i.nome)) } }
    for (k, i) in v.iter().enumerate() { if let Err(e) = std::fs::rename(ao_lado(&i.alvo, ".novo"), &i.alvo) { for j in &v[..k] { let _ = std::fs::rename(guarda(j), &j.alvo); } limpa(); return Err(format!("{}: {e}; ficou a versão de antes", i.nome)) } }
    for i in v { let _ = std::fs::rename(guarda(i), ao_lado(&i.alvo, ".anterior")); } Ok(()) }
/// Quem usou `instalar.sh --voltar` tem no .anterior a versão que largou: ela não volta sozinha, só uma mais nova que ela.
fn largada(ant: &Path, s: &str, v: &str) -> bool { let Ok(d) = std::fs::read(ant) else { return false }; if crate::pacote::soma(&d).is_ok_and(|x| x == s) { return true } let m = MARCA.split_inclusive('=').next().unwrap().as_bytes();
    d.windows(m.len()).enumerate().filter(|x| x.1 == m).any(|(i, _)| { let r = &d[i + m.len()..]; let r = &r[..r.len().min(24)]; r.iter().position(|b| *b == b';').and_then(|f| std::str::from_utf8(&r[..f]).ok()).is_some_and(|t| t.starts_with(|c: char| c.is_ascii_digit()) && num(t) >= num(v)) }) }

#[derive(Debug, PartialEq)] enum Fim { Igual, Aberto, Largada, Desligada, Trocado }
fn fazer(v: &str, sozinho: bool) -> R<Fim> { let b = base(); let eu = std::env::current_exe().map_err(|e| e.to_string())?; let u = format!("https://github.com/{REPO}/releases/download/{v}"); let somas = curl(&["-m", "60", &format!("{u}/SHA256SUMS")])?; let ass = if DONO.is_empty() { None } else { curl(&["-m", "60", &format!("{u}/SHA256SUMS.sig")]).ok() }; assinada(DONO, &somas, ass.as_deref(), EXIGE)?; let somas = String::from_utf8_lossy(&somas).into_owned(); let l = itens(&somas, &eu, imagem(&eu))?;
    let Some(m) = l.last() else { return Ok(Fim::Igual) }; if sozinho && largada(&ao_lado(&m.alvo, ".anterior"), &m.soma, v) { return Ok(Fim::Largada) }
    // sem limite de tempo total: só desiste se a conexão parar
    for i in &l { preparar(i, &|n, p| curl(&["--speed-limit", "1000", "--speed-time", "30", "-o", &p.to_string_lossy(), &format!("{u}/{n}")]).map(|_| ()))? }
    let Some(_t) = travar(&b, "em-uso", SO_EU, 0) else { return Ok(Fim::Aberto) }; if sozinho && !automatica(&b) { return Ok(Fim::Desligada) } trocar(&l).map(|_| Fim::Trocado) }
/// procurar_atualizacao em ajustes.conf: 1 (padrão) atualiza sozinho, "avisar" espera um clique, 0 nem procura.
fn automatica(b: &Path) -> bool { let t = std::fs::read_to_string(b.join("ajustes.conf")).unwrap_or_default(); t.lines().filter_map(|l| l.split_once('=')).filter(|x| x.0.trim() == "procurar_atualizacao").all(|x| matches!(x.1.trim(), "" | "1")) }
/// Com um clique.
pub fn atualizar() -> R<String> { if Path::new("/.flatpak-info").exists() { return Err("no Flatpak, baixe o camada-android.flatpak novo na página de versões e abra: ele instala por cima.".into()) } let Some(_t) = travar(&base(), "atualizando", SO_EU, 0) else { return Err("já há uma atualização em andamento".into()) };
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
    /// Certificado e assinatura de uma chave descartável, só deste teste.
    #[test] fn assinatura_das_somas() { let h = |t: &str| (0..t.len() / 2).map(|i| u8::from_str_radix(&t[i * 2..i * 2 + 2], 16).unwrap()).collect::<Vec<u8>>(); let (c, s) = (h("30820303308201eba00302010202143d5cf34d4f05de12238d93ac6c45d27452a0befc300d06092a864886f70d01010b05003010310e300c06035504030c0574657374653020170d3236313232373231333232325a180f32313236313230333231333232325a3010310e300c06035504030c05746573746530820122300d06092a864886f70d01010105000382010f003082010a0282010100ef755c45c6c695fb583e04ccf57778d588140d68cf460f357d678b5ab4896c4a033e735269c28ffb61528b6ea6e09becc71b9d61e1ee3922702f646fad7ba30a37bd626a9de1cea561be2dce054fbef463d8ae28853db2203c2bad85c76a523def8234d1cf5167c90f025a145e8d415920c74011afeb4ff763328c629495fa5951018b1b7e1024f505c5b7118dddf20d15b9242addc19f1de0e6d5cac200fb75b0f9ccea11fec6e68a8ed26cf054165cc5ef0a7dfbee1350260baaf036b5a9c6fc5e4f603f0bfd33e0e9b4a5d0eb2eba33ad41de6fa41d09bd054ca43013f63f8224ba00ce00f0d90595bcfceac5570ab09c4a4edb559416fd1be6699b2a2b210203010001a3533051301d0603551d0e04160414a4bd58a8989cc6694d30ff974c64c719a6de3403301f0603551d23041830168014a4bd58a8989cc6694d30ff974c64c719a6de3403300f0603551d130101ff040530030101ff300d06092a864886f70d01010b0500038201010086b042ac5e3eba8d61c19bd43afb762eb912e675f801c84c0196fe36f1efc59d91a7ae43b1503319c89f007cf38e5b30c55c77259f8ce05b5293d167f55dfefc591854cc7c5eb2421f7a9bd080eea44ffa4d61d592dfe724d85c5ce38ed94d40a8b6691958bec2863dbeddbc2c64917aa147212988b6ce9014bf9cdca0a25e43f019ed7d08312180c0f726d95979d16a3bfaeb0c9a3f290c05550c660aaa74761f5075ca711be459afe00a10c04ad11d83b686dee499b1a587bf4555ca7cfad1df3b38c0961ecd3cf3f77bc73d957408176b5059434b65be81261b0ba73c63e0dc88f6d7c96343333275b70ea39734b7091c326552ba800c64ffeb01e16bb9e9"), h("95263e478f53afa547d754dbeb596e1999eee5d3be90bf7f6d75c7ec4821ffe61e1e9095570dacf6cb8e49a3389a91a6dfc816678eec2d910d8e427365c3b40e04a71de7a227d9a3fcb930a82fb023f7e9a5589f52431fd814b13ab2f9b5784551125c54da06a9ce72da7d55e5d910469456c36dd0e846a68a6212e0e209c8168459a049df26bea4f7ed17e8f82d5ab678401aabe4b6b786bd42efd3f067a71812f2e993bfc5480f059966902bb06d910416e640ab1b0027310685a3d3424c1e23bf29acc9c2dc117ebcee2a5caf888e98792278a073e385af04668d8afaf6ab4da6ae0a3b141ac202e25c1e2d155e5bd1cba376ece8077a5516958f7d30c73c")); let t = b"abc  camada-android\n";
        assert!(assinada(&c, t, Some(&s), true).is_ok()); assert!(assinada(&c, b"abd  camada-android\n", Some(&s), false).unwrap_err().contains("não confere")); assert!(assinada(&c, t, Some(b"x"), false).is_err()); assert!(assinada(&c, t, None, true).is_err() && assinada(&c, t, None, false).is_ok() && assinada(b"", t, None, true).is_ok()); assert!(!EXIGE || !DONO.is_empty()); }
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
