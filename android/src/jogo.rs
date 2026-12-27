//! O que está acontecendo no jogo, visto pelas mensagens que o próprio motor manda para o registro do Android: jogos recentes e volta automática quando a internet cai.
use std::{net::{TcpStream, ToSocketAddrs}, sync::{atomic::{AtomicBool, AtomicU64, Ordering::SeqCst}, Mutex}, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};
pub static FOCO: AtomicBool = AtomicBool::new(true);
/// Milissegundos do último teste de conexão com o Roblox; !0 = sem resposta.
pub static PING: AtomicU64 = AtomicU64::new(!0);
#[derive(Default)] struct Est { lugar: Option<(u64, Instant)>, caiu: Option<Instant>, sem_rede: Option<Instant>, voltas: Vec<Instant> }
static E: Mutex<Option<Est>> = Mutex::new(None);
#[derive(Debug, PartialEq)] pub enum Aviso { Entrou(u64), Caiu, Saiu }
pub fn entender(m: &str) -> Option<Aviso> { if !m.contains("[FLog::") { return None }
    if let Some(r) = m.split_once("! Joining game '").and_then(|x| x.1.split_once("' place ")) { return r.1.split(' ').next()?.parse().ok().map(Aviso::Entrou) }
    if m.contains("Lost connection with reason") || m.contains("ID_CONNECTION_LOST") || m.contains("[FLog::Network] Connection lost") { return Some(Aviso::Caiu) }
    if m.contains("Sending disconnect with reason") { return Some(Aviso::Saiu) } None }
/// Último tamanho em que o motor avisou ter refeito a cena.
static ALVO: AtomicU64 = AtomicU64::new(0);
fn alvo(m: &str) -> Option<u64> { let (w, h) = m.split_once("SceneManager: resizing main targets to ")?.1.split_once('x')?; Some(w.parse::<u32>().ok()? as u64 * (1 << 32) + h.split(|c: char| !c.is_ascii_digit()).next()?.parse::<u32>().ok()? as u64) }
/// A cena já está neste tamanho?
pub fn cena(t: (i32, i32)) -> bool { ALVO.load(SeqCst) == t.0 as u64 * (1 << 32) + t.1 as u64 }
pub fn registro(m: &str) { if let Some(a) = alvo(m) { ALVO.store(a, SeqCst) } crate::fps::registro(m); let Some(a) = entender(m) else { return }; let mut g = E.lock().unwrap(); let e = g.get_or_insert_default();
    match a { Aviso::Entrou(l) => { anotar(e, true); e.lugar = Some((l, Instant::now())); e.caiu = None; *ENTROU.lock().unwrap() = Some(Instant::now()); drop(g); anotar_lugar(l, 0) } Aviso::Caiu => if e.lugar.is_some() && e.caiu.is_none() { e.caiu = Some(Instant::now()) },
        // o motor também manda isto logo depois de perder a conexão
        Aviso::Saiu => if e.caiu.is_none() { anotar(e, true) } } }
fn anotar(e: &mut Est, fim: bool) { if let Some((l, t)) = e.lugar { let s = t.elapsed().as_secs(); anotar_lugar(l, s); e.lugar = if fim { None } else { Some((l, Instant::now())) } } }
/// Soma o tempo jogado desde a última anotação.
pub fn salvar() { if let Some(e) = E.lock().unwrap().as_mut() { anotar(e, false) } }
fn anotar_lugar(l: u64, s: u64) { let Some(d) = crate::java::DIRS.get() else { return }; let p = format!("{}/recentes", d.data); let a = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |x| x.as_secs()); let _ = std::fs::write(&p, somar(&std::fs::read_to_string(&p).unwrap_or_default(), l, s, a)); }
/// Linhas "lugar última-vez segundos", mais recente primeiro, no máximo 30. Fica só no computador.
pub fn somar(t: &str, l: u64, s: u64, agora: u64) -> String { let mut v: Vec<[u64; 3]> = t.lines().filter_map(|x| { let mut p = x.split(' ').map(|y| y.parse().ok()); Some([p.next()??, p.next()??, p.next()??]) }).collect(); let ja = v.iter().find(|x| x[0] == l).map_or(0, |x| x[2]); v.retain(|x| x[0] != l); v.insert(0, [l, agora, ja.saturating_add(s)]); v.truncate(30); v.iter().map(|x| format!("{} {} {}\n", x[0], x[1], x[2])).collect() }
fn testar() -> Option<u64> { let a = ("www.roblox.com", 443).to_socket_addrs().ok()?.next()?; let t = Instant::now(); TcpStream::connect_timeout(&a, Duration::from_secs(3)).ok()?; Some(t.elapsed().as_millis() as u64) }
/// Só volta ao jogo se a internet deste computador caiu mesmo: expulsão, servidor fechado ou inatividade não contam.
fn deve_voltar(caiu: Instant, sem_rede: Option<Instant>, agora: Instant, voltas: usize) -> bool { voltas < 3 && agora.duration_since(caiu) < Duration::from_secs(600) && sem_rede.is_some_and(|r| r + Duration::from_secs(90) > caiu) }
pub fn iniciar() { let volta = crate::ajustes::ligado("CAMADA_RECONECTAR", true); std::thread::spawn(move || { let mut bons = 0; let mut avisou = false; loop {
    let (jogando, caiu) = { let mut g = E.lock().unwrap(); let e = g.get_or_insert_default(); (e.lugar.is_some(), e.caiu.is_some()) }; let olha = volta && jogando;
    if olha || crate::painel::aberto() { let p = testar(); PING.store(p.unwrap_or(!0), SeqCst); let mut g = E.lock().unwrap(); let e = g.get_or_insert_default(); let ag = Instant::now(); if p.is_none() { bons = 0; if e.caiu.is_some() && !avisou { avisou = true; crate::ajuda::avisar("caiu", "") } e.sem_rede = Some(ag) } else { bons += 1 }
        if let (true, Some(c), Some((l, _))) = (volta, e.caiu, e.lugar) { if bons >= 2 && ag.duration_since(c).as_secs() >= 5 { e.voltas.retain(|v| ag.duration_since(*v).as_secs() < 900); avisou = false; let sim = deve_voltar(c, e.sem_rede, ag, e.voltas.len()); anotar(e, true); e.caiu = None;
            if sim { e.voltas.push(ag); crate::ajuda::avisar("voltou", ""); println!("[rede] a internet voltou; entrando de novo no jogo {l}"); crate::java::pede(crate::java::Pedido::Link(format!("roblox://experiences/start?placeId={l}"))) } else { println!("[rede] a desconexão não foi por queda da internet; não vou entrar de novo") } } } }
    std::thread::sleep(Duration::from_secs(if caiu { 2 } else if crate::painel::aberto() { 5 } else { 10 })) } }); }
/// Há uma partida aberta?
pub fn jogando() -> bool { E.lock().unwrap().as_ref().is_some_and(|e| e.lugar.is_some()) }
/// Carregando: os primeiros 30 s depois de entrar. O motor monta o jogo um pouco por quadro, então segurar os quadros atrasaria a entrada.
static ENTROU: Mutex<Option<Instant>> = Mutex::new(None);
/// Com a janela em segundo plano por mais de 3 s (um aviso que rouba o foco não conta), desenha menos (CAMADA_FPS_FUNDO, 0 desliga). O som e a conexão continuam.
pub fn ritmo() { static L: std::sync::OnceLock<u64> = std::sync::OnceLock::new(); static U: Mutex<Option<Instant>> = Mutex::new(None); static F: Mutex<Option<Instant>> = Mutex::new(None); { let mut f = F.lock().unwrap(); if FOCO.load(SeqCst) { *f = None; return } if f.get_or_insert_with(Instant::now).elapsed().as_secs() < 3 { return } } if ENTROU.lock().unwrap().is_some_and(|t| t.elapsed().as_secs() < 30) { return } let l = *L.get_or_init(|| std::env::var("CAMADA_FPS_FUNDO").ok().and_then(|v| v.parse().ok()).unwrap_or(30).min(240)); if l == 0 { return }
    let mut u = U.lock().unwrap(); let q = Duration::from_micros(1_000_000 / l); if let Some(p) = *u { let d = p.elapsed(); if d < q { std::thread::sleep(q - d) } } *u = Some(Instant::now()); }
#[cfg(test)] mod t { use super::*;
    #[test] fn tamanho_da_cena() { assert!(!cena((1920, 1080))); registro("2026-12-27T15:19:23.716Z,144.7,b9ff56c0,6 [FLog::Graphics] SceneManager: resizing main targets to 1920x1080\n"); assert!(cena((1920, 1080)) && !cena((1280, 720)));
        assert_eq!((alvo("[FLog::Graphics] Vulkan: resizing window framebuffer to 1920x1080"), alvo("SceneManager: resizing main targets to x")), (None, None)); }
    #[test] fn mensagens() { assert_eq!(entender("2026-12-27T14:16:10Z,61.1,49,6 [FLog::Output] ! Joining game 'ab-12' place 6884319169 at 10.0.0.1"), Some(Aviso::Entrou(6884319169))); assert_eq!(entender("[FLog::Network] Lost connection with reason : x"), Some(Aviso::Caiu)); assert_eq!(entender("[FLog::Network] Sending disconnect with reason: 285"), Some(Aviso::Saiu)); assert_eq!(entender("! Joining game 'a' place 1 at"), None);
        let t = somar(&somar(&somar("", 1, 0, 10), 2, 5, 20), 1, 60, 30); assert_eq!(t, "1 30 60\n2 20 5\n"); }
    #[test] fn volta_so_por_queda() { let a = Instant::now(); let s = Duration::from_secs; let c = a + s(100); assert!(deve_voltar(c, Some(a + s(80)), c + s(60), 0)); assert!(!deve_voltar(c, None, c + s(9), 0)); assert!(!deve_voltar(c, Some(a + s(1)), c + s(9), 0)); assert!(!deve_voltar(c, Some(a + s(80)), c + s(9), 3)); assert!(!deve_voltar(c, Some(a + s(80)), c + s(700), 0)); } }

#[cfg(test)] mod audit {
use super::*;
#[test]
fn historico() {
    assert_eq!(somar("1 42 18446744073709551615",1,1,43), "1 43 18446744073709551615\n");
    assert_eq!(somar("1 42 10",1,3,43), "1 43 13\n");
    let mut t = String::new();
    for i in 1..=31 { t = somar(&t, i, 1, i); }
    assert_eq!(t.lines().count(), 30);
    assert_eq!(t.lines().last(), Some("2 2 1"));
}
#[test]
fn limites_reconexao() {
    for m in ["ID_CONNECTION_LOST", "Connection lost"] {
        assert_eq!(entender(&format!("[FLog::Network] {m}")), Some(Aviso::Caiu));
    }
    let t = Instant::now();
    let c = t + Duration::from_secs(89);
    assert!(deve_voltar(c, Some(t), c + Duration::from_secs(599), 2));
    assert!(!deve_voltar(c, Some(t), c + Duration::from_secs(600), 2));
}
}
