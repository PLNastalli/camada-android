//! Arquivos da camada e consultas públicas do Roblox. Nada aqui lê cookies, e nenhuma consulta leva a sua sessão.
use serde_json::Value;
use std::{collections::BTreeMap, path::{Path, PathBuf}, process::{Command, Stdio}, time::{SystemTime, UNIX_EPOCH}};

pub fn base() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute())
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share")).join("camada-android")
}
/// O programa que roda o jogo: ao lado do launcher ou no PATH.
pub fn motor() -> PathBuf {
    if let Some(p) = std::env::var_os("CAMADA_MOTOR") { return p.into() }
    let lado = std::env::current_exe().map(|e| e.with_file_name("camada-android")).unwrap_or_default();
    if lado.exists() { lado } else { "camada-android".into() }
}
/// Executa o motor para uma tarefa curta. Ok: o que ele escreveu; Err: a mensagem de erro.
pub fn pedir(args: &[&str]) -> Result<String, String> {
    // um camada-android antigo não conhece estas opções e abriria o jogo: só vale o que veio junto com o launcher
    let m = motor(); if m.is_relative() { return Err("Não encontrei o camada-android ao lado do launcher.".into()) }
    let o = Command::new(m).args(args).stdin(Stdio::null()).output().map_err(|e| format!("Não encontrei o camada-android: {e}"))?;
    let t = |b: &[u8]| String::from_utf8_lossy(b).trim().to_string();
    if o.status.success() { Ok(t(&o.stdout)) } else { Err(t(&o.stderr).lines().last().unwrap_or("falhou").trim_start_matches("erro: ").to_string()) }
}

// ---- versão nova do camada-android
#[derive(Clone, PartialEq, Debug)] pub enum Novidade { /// Espera um clique.
    Saiu(String), /// Baixada; entra quando o Roblox fechar.
    Espera(String), /// Já trocada; vale quando o launcher abrir de novo.
    Pronta(String) }
/// `sozinho`: o motor também baixa e troca. As duas opções vão juntas porque um motor antigo só conhece a primeira, e aí responde só a versão.
pub fn versao_nova(sozinho: bool) -> Result<Option<Novidade>, String> { pedir(if sozinho { &["--ha-versao-nova", "--sozinho"] } else { &["--ha-versao-nova"] }).map(|t| novidade(&t)) }
fn novidade(t: &str) -> Option<Novidade> { let t = t.lines().last()?.trim(); if t.is_empty() { return None } Some(match t.split_once(' ') { Some(("trocado", v)) => Novidade::Pronta(v.into()), Some(("espera", v)) => Novidade::Espera(v.into()), _ => Novidade::Saiu(t.into()) }) }
/// Abre outro launcher, já da versão nova. O nome vem da pasta porque o arquivo deste processo foi trocado.
pub fn reabrir() -> Result<(), String> { let v = |k: &str| std::env::var_os(k).map(PathBuf::from); let eu = std::env::current_exe().map_err(|e| e.to_string())?;
    let p = v("APPIMAGE").filter(|_| v("APPDIR").is_some_and(|d| eu.starts_with(d))).unwrap_or(eu.with_file_name("camada-launcher")); Command::new(p).env_remove("XDG_ACTIVATION_TOKEN").stdin(Stdio::null()).spawn().map(|_| ()).map_err(|e| format!("Não consegui abrir o launcher novo: {e}")) }

/// Resposta do --sons: (é microfone, nome interno, descrição).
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

// ---- contas
#[derive(Clone, PartialEq, Debug)]
pub struct Conta { pub perfil: String, pub nome: String, pub usuario: String, pub id: u64 }
impl Conta {
    pub fn pasta(&self) -> PathBuf { if self.perfil == "principal" { base().join("dados") } else { base().join("perfis").join(&self.perfil) } }
    pub fn rotulo(&self) -> String { if self.nome.is_empty() { self.perfil.clone() } else { self.nome.clone() } }
}
fn conta(perfil: &str) -> Conta {
    let mut c = Conta { perfil: perfil.into(), nome: String::new(), usuario: String::new(), id: 0 };
    // sem cookies não há sessão, mesmo que o nome tenha ficado guardado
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
/// O motor desistiu de uma versão que não abria: conta uma vez só.
pub fn voltou() -> Option<String> { let p = base().join("roblox/voltou"); let t = std::fs::read_to_string(&p).ok()?; let _ = std::fs::remove_file(p); let (a, v) = t.trim().split_once(' ')?; Some(format!("O Roblox {a} falhou ao abrir duas vezes, então voltei para o {v}. Para tentar de novo: Ajustes, Ferramentas, Voltar versão.")) }
/// A versão que o motor abre. Depois de "Voltar versão" não é a maior instalada.
pub fn roblox() -> Option<String> { roblox_em(&base().join("roblox")) }
fn roblox_em(r: &Path) -> Option<String> {
    let tem = |v: &str| r.join(v).join("libroblox.so").exists(); if let Some(v) = std::fs::read_to_string(r.join("atual")).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty() && !v.contains('/') && tem(v)) { return Some(v) }
    let num = |v: &str| v.split('.').map(|x| x.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>();
    let mut v: Vec<String> = std::fs::read_dir(r).ok()?.flatten().filter(|e| e.path().join("libroblox.so").exists()).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    v.sort_by_key(|x| num(x)); v.pop()
}

// ---- jogos
#[derive(Clone, Default, Debug)]
pub struct Jogo { pub lugar: u64, pub universo: u64, pub nome: String, pub jogando: u64, pub capa: Option<PathBuf>, pub ultima: u64, pub segundos: u64 }
pub fn agora() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }
/// "lugar última-vez segundos", escrito pelo motor.
pub fn recentes(t: &str) -> Vec<Jogo> {
    t.lines().filter_map(|l| { let v: Vec<u64> = l.split(' ').map_while(|x| x.parse().ok()).collect(); (v.len() == 3).then(|| Jogo { lugar: v[0], ultima: v[1], segundos: v[2], ..Default::default() }) }).collect()
}
fn curl(url: &str) -> Option<Vec<u8>> {
    let o = Command::new("curl").args(["-q", "-sfL", "--proto", "=https", "--proto-redir", "=https", "-m", "12", "--max-filesize", "8000000", url]).stdin(Stdio::null()).output().ok()?;
    o.status.success().then_some(o.stdout)
}
fn json(url: &str) -> Value { curl(url).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
fn guardados() -> PathBuf { let p = base().join("launcher"); let _ = std::fs::create_dir_all(&p); p }
/// Baixa a imagem uma vez; o nome do arquivo vem da parte do endereço que muda com o conteúdo.
fn imagem(url: &str) -> Option<PathBuf> {
    if !url.starts_with("https://tr.rbxcdn.com/") { return None }
    let n: String = url.split('/').nth(3)?.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect(); let p = guardados().join(format!("{n}.png"));
    if !p.exists() { let b = curl(url)?; if !b.starts_with(b"\x89PNG") && !b.starts_with(b"\xff\xd8") { return None } std::fs::write(&p, b).ok()? } else if std::fs::metadata(&p).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e.as_secs() > 7 * 86400)) { let _ = std::fs::File::options().append(true).open(&p).and_then(|f| f.set_modified(SystemTime::now())); } Some(p)
}
/// Apaga as imagens que não aparecem há 30 dias.
pub fn limpar() { limpar_em(&guardados()) }
fn limpar_em(p: &Path) { for e in std::fs::read_dir(p).into_iter().flatten().flatten() { let p = e.path(); if p.extension().is_some_and(|x| x == "png") && e.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e.as_secs() > 30 * 86400)) { let _ = std::fs::remove_file(p); } } }
pub fn avatar(id: u64) -> Option<PathBuf> {
    if id == 0 { return None }
    imagem(json(&format!("https://thumbnails.roblox.com/v1/users/avatar?userIds={id}&size=420x420&format=Png&isCircular=false"))["data"][0]["imageUrl"].as_str()?)
}
/// Completa nome, jogadores e capa. O que não vier fica em branco.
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
/// O que a pessoa colou: um link do Roblox ou o número de um lugar. None: é uma busca.
pub fn link(t: &str) -> Option<String> {
    let t = t.trim(); let abrir = |l: &str, extra: String| format!("roblox://experiences/start?placeId={l}{extra}");
    if t.len() > 5 && t.bytes().all(|b| b.is_ascii_digit()) { return Some(abrir(t, String::new())) }
    if t.starts_with("roblox:") || t.starts_with("roblox-player:") { return Some(t.into()) }
    let r = t.strip_prefix("https://").or(t.strip_prefix("http://")).unwrap_or(t); let (host, r) = r.split_once('/')?; if !matches!(host, "roblox.com" | "www.roblox.com" | "web.roblox.com") { return None }
    let (cam, q) = r.split_once('?').unwrap_or((r, "")); let par = |k: &str| q.split('&').filter_map(|p| p.split_once('=')).find(|p| p.0 == k).map(|p| p.1).filter(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'));
    // formato novo dos convites e servidores privados: quem descobre o lugar é o próprio Roblox
    if cam.trim_end_matches('/').rsplit('/').next().is_some_and(|x| matches!(x, "share" | "share-links")) { return Some(format!("roblox://navigation/share_links?code={}&type={}", par("code")?, par("type")?)) }
    let mut s = cam.split('/').skip_while(|x| *x != "games"); s.next()?; let l = s.next()?.split('#').next()?; if l.is_empty() || !l.bytes().all(|b| b.is_ascii_digit()) { return None }
    let extra = par("privateServerLinkCode").map(|c| format!("&linkCode={c}")).or(par("gameInstanceId").map(|c| format!("&gameInstanceId={c}"))).unwrap_or_default(); Some(abrir(l, extra))
}
// ---- capturas
#[derive(Clone, PartialEq, Debug)] pub struct Captura { pub arq: PathBuf, pub video: bool, pub quando: String, pub mini: Option<PathBuf> }
/// "Roblox 2026-12-27 21-03-05 (1).png" -> "27/12 às 21:03"
fn quando_foi(n: &str) -> Option<String> { let r = n.strip_prefix("Roblox ")?; let p: Vec<&str> = r.get(..19)?.split([' ', '-']).collect(); (p.len() == 6 && p.iter().all(|x| x.bytes().all(|b| b.is_ascii_digit()))).then(|| format!("{}/{} às {}:{}", p[2], p[1], p[3], p[4])) }
/// As mais novas primeiro; só o que tem nome de captura daqui.
pub fn capturas(d: &Path) -> Vec<Captura> { let mut v: Vec<(String, PathBuf)> = std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| (e.file_name().to_string_lossy().into_owned(), e.path())).collect(); v.sort_by(|a, b| b.0.cmp(&a.0));
    v.into_iter().filter_map(|(n, arq)| { let ext = n.rsplit('.').next()?.to_lowercase(); let video = matches!(&*ext, "mp4" | "webm"); if !video && !matches!(&*ext, "png" | "jpg" | "webp") { return None } Some(Captura { video, quando: quando_foi(&n)?, arq, mini: None }) }).take(24).collect() }
/// Imagem pequena feita pelo ffmpeg, guardada para a próxima vez. Sem ele, as fotos aparecem inteiras e os vídeos sem imagem.
pub fn miniatura(c: &Captura) -> Option<PathBuf> { let n = c.arq.file_stem()?.to_string_lossy().replace(' ', "_"); let p = guardados().join(format!("mini-{n}{}.png", if c.video { "-v" } else { "" })); if p.exists() { return Some(p) }
    let foi = Command::new("ffmpeg").args(["-v", "quiet", "-y", "-i"]).arg(&c.arq).args(["-vf", "scale=400:-2", "-frames:v", "1"]).arg(&p).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success()); if foi && p.exists() { Some(p) } else { (!c.video).then(|| c.arq.clone()) } }
/// Manda uma linha para todos os Roblox abertos por aqui (som trocado nos ajustes).
pub fn avisar_abertos(contas: &[Conta], t: &str) { for c in contas { let _ = aberto(&c.pasta(), t); } }
pub fn milhar(n: u64) -> String { match n { 0..=999 => n.to_string(), 1000..=999_999 => format!("{:.1} mil", n as f64 / 1e3).replace('.', ","), _ => format!("{:.1} mi", n as f64 / 1e6).replace('.', ",") } }
pub fn quando(ultima: u64, agora: u64) -> String { match agora.saturating_sub(ultima) / 86400 { 0 => "hoje".into(), 1 => "ontem".into(), d @ 2..=30 => format!("há {d} dias"), _ => "há mais de um mês".into() } }
pub fn duracao(s: u64) -> String { match s { 0..=59 => "menos de 1 min".into(), 60..=3599 => format!("{} min", s / 60), _ => format!("{} h {:02} min", s / 3600, s / 60 % 60) } }

/// Abre o jogo e devolve o processo; o que ele escreve fica em launcher/ultimo.log.
pub fn jogar(perfil: &str, link: Option<&str>) -> Result<std::process::Child, String> {
    let l = std::fs::File::create(guardados().join("ultimo.log")).map_err(|e| e.to_string())?; let l2 = l.try_clone().map_err(|e| e.to_string())?; let mut c = Command::new(motor()); c.arg("--jogar");
    if perfil != "principal" { c.arg(format!("--perfil={perfil}")); } if let Some(u) = link { c.arg(u); }
    // token de ativação que era do launcher não serve para o jogo
    c.env_remove("XDG_ACTIVATION_TOKEN").stdin(Stdio::null()).stdout(l).stderr(l2).spawn().map_err(|e| format!("Não consegui abrir o camada-android: {e}"))
}
/// O endereço de um soquete tem no máximo 107 letras: numa pasta com caminho maior, vai pelo descritor dela.
fn ligar(pasta: &Path) -> std::io::Result<std::os::unix::net::UnixStream> { use std::os::unix::{ffi::OsStrExt, net::UnixStream}; let p = pasta.join("camada.sock"); if p.as_os_str().as_bytes().len() < 108 { return UnixStream::connect(p) } let d = std::fs::File::open(pasta)?; UnixStream::connect(format!("/proc/self/fd/{}/camada.sock", std::os::fd::AsRawFd::as_raw_fd(&d))) }
/// Fala com o Roblox já aberto nesta conta (vazio: chama a janela; "fechar": encerra). false: não há nenhum.
pub fn aberto(pasta: &Path, pedido: &str) -> bool { use std::io::Write; ligar(pasta).is_ok_and(|mut s| { let _ = s.write_all(pedido.as_bytes()); true }) }
/// Pede para fechar e espera a janela sair (ela grava as opções do Roblox antes).
pub fn fechar(pasta: &Path) -> bool { if !aberto(pasta, "fechar") { return true } for _ in 0..80 { std::thread::sleep(std::time::Duration::from_millis(100)); if ligar(pasta).is_err() { return true } } false }
pub fn motivo() -> String {
    let t = std::fs::read(guardados().join("ultimo.log")).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    t.lines().rev().find_map(|l| l.strip_prefix("erro: ")).map(String::from).unwrap_or("O Roblox fechou com erro. Veja o relatório em Ajustes, Ferramentas.".into())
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
    #[test] fn galeria() { let d = std::env::temp_dir().join(format!("camada-g{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); for n in ["Roblox 2026-12-27 21-03-05.png", "Roblox 2026-12-28 09-00-00 (1).mp4", "Roblox velho.png", "outra.png", "Roblox 2026-12-27 21-03-05.txt"] { std::fs::write(d.join(n), "").unwrap() } let v = capturas(&d); std::fs::remove_dir_all(&d).unwrap();
        assert_eq!(v.iter().map(|c| (c.quando.as_str(), c.video)).collect::<Vec<_>>(), [("28/12 às 09:00", true), ("27/12 às 21:03", false)]); assert!(capturas(&d).is_empty()); }
    #[test] fn aparelhos_de_som() { assert_eq!(sons("saida\tfone\tFone azul\nmicrofone\tusb\t\nlixo\nsaida\t\tx\noutro\ta\tb"), [(false, "fone".to_string(), "Fone azul".to_string()), (true, "usb".into(), "usb".into())]); }
    #[test] fn novidades() { for (t, n) in [("", None), ("v0.4.0", Some(Novidade::Saiu("v0.4.0".into()))), ("trocado v0.4.0", Some(Novidade::Pronta("v0.4.0".into()))), ("espera v0.4.0\n", Some(Novidade::Espera("v0.4.0".into())))] { assert_eq!(novidade(t), n, "{t}") } }
    #[test] fn versao_do_roblox() { let d = std::env::temp_dir().join(format!("camada-v{}", std::process::id())); for v in ["2.749.1427", "2.750.2046"] { std::fs::create_dir_all(d.join(v)).unwrap(); std::fs::write(d.join(v).join("libroblox.so"), "").unwrap() }
        assert_eq!(roblox_em(&d).as_deref(), Some("2.750.2046")); std::fs::write(d.join("atual"), "2.749.1427").unwrap(); assert_eq!(roblox_em(&d).as_deref(), Some("2.749.1427")); std::fs::write(d.join("atual"), "2.1").unwrap(); assert_eq!(roblox_em(&d).as_deref(), Some("2.750.2046")); std::fs::remove_dir_all(d).unwrap(); }
    #[test] fn guarda_so_as_recentes() { let d = std::env::temp_dir().join(format!("camada-i{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); for (n, dias) in [("a.png", 90), ("b.png", 1), ("ultimo.log", 90)] { let f = std::fs::File::create(d.join(n)).unwrap(); f.set_modified(SystemTime::now() - std::time::Duration::from_secs(dias * 86400)).unwrap() }
        limpar_em(&d); assert!(!d.join("a.png").exists() && d.join("b.png").exists() && d.join("ultimo.log").exists()); std::fs::remove_dir_all(d).unwrap(); }
    #[test] fn textos() { assert_eq!((milhar(999), milhar(1500), milhar(1_321_807)), ("999".into(), "1,5 mil".into(), "1,3 mi".into())); assert_eq!(quando(100, 100 + 86400), "ontem"); assert_eq!(duracao(9000), "2 h 30 min"); }
    #[test] fn arquivos() { let r = recentes("12 34 56\nlixo\n1 2\n"); assert_eq!((r.len(), r[0].lugar, r[0].segundos), (1, 12, 56)); let mut a = Ajustes::de("b=2\na = 1\nruim\n"); a.0.insert("c".into(), "3".into()); assert_eq!(a.texto(), "a=1\nb=2\nc=3\n"); assert!(!nome_ok("../x") && !nome_ok("principal") && nome_ok("alt-2")); }
}
