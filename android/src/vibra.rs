//! Vibração do controle. O motor trata a vibração do Android como mensagens do HapticProtocol: pergunta se há motores e manda ondas (HapticEffect) ou uma força contínua (HapticService).
//! Aqui elas viram força nos dois motores do último controle usado; quem fala com o controle é o controle.rs.
use crate::web::{json, J};
use std::{sync::{atomic::AtomicBool, Mutex}, time::Instant};
pub const PEDIDOS: [&str; 4] = ["SupportsHaptics", "GetMotors", "SetMotorState", "UpdateSingletonVibration"];
/// Grave à esquerda e agudo à direita, como nos controles de Xbox e PlayStation.
pub const MOTORES: &str = "{\"large\":{\"x\":-1.0,\"y\":0.0,\"z\":0.0},\"small\":{\"x\":1.0,\"y\":0.0,\"z\":0.0}}";
/// O jogo carregou: o motor esquece que há motores e precisa ouvir de novo.
pub static REPETIR: AtomicBool = AtomicBool::new(false);
/// Uma onda: forças de 0 a 1, cada uma por `passo` segundos.
#[derive(Clone)] struct Onda { ini: Instant, passo: f32, v: Vec<f32> }
impl Onda { fn em(&self, t: Instant) -> f32 { let i = (t.saturating_duration_since(self.ini).as_secs_f32() / self.passo) as usize; self.v.get(i).copied().unwrap_or(0.0) } }
#[derive(Default)] struct Estado { grave: Option<Onda>, agudo: Option<Onda>, fixa: f32 }
static E: Mutex<Estado> = Mutex::new(Estado { grave: None, agudo: None, fixa: 0.0 });
pub fn quer() -> bool { crate::ajustes::ligado("CAMADA_VIBRACAO", true) }
fn f(j: &J) -> f32 { if let J::N(n) = j { let n = *n as f32; if n.is_finite() { return n } } 0.0 }
fn onda(j: &J, agora: Instant) -> Option<Onda> { let J::L(v) = j.get("intensities") else { return None }; let ms = f(j.get("millisecondsPerSample")); if ms <= 0.0 { return None }
    // o motor manda no máximo alguns segundos por vez; o limite evita uma mensagem enorme
    Some(Onda { ini: agora, passo: ms.clamp(1.0, 5000.0) / 1000.0, v: v.iter().take(4096).map(|x| f(x).clamp(0.0, 1.0)).collect() }) }
/// Mensagem do motor; chega em qualquer thread. Uma onda nova toma o lugar da anterior do mesmo motor.
pub fn mensagem(m: &str, t: &str) { let j = json(t); let agora = Instant::now(); let mut e = E.lock().unwrap(); match m {
    "UpdateSingletonVibration" => e.fixa = f(j.get("intensity")).clamp(0.0, 1.0),
    "SetMotorState" => { if let Some(o) = onda(j.get("defaultMotor"), agora) { e.grave = Some(o.clone()); e.agudo = Some(o) } if let Some(o) = onda(j.get("large"), agora) { e.grave = Some(o) } if let Some(o) = onda(j.get("small"), agora) { e.agudo = Some(o) } }
    _ => {} } }
/// (grave, agudo) agora, de 0 a 1.
pub fn agora() -> (f32, f32) { em(&E.lock().unwrap(), Instant::now()) }
fn em(e: &Estado, t: Instant) -> (f32, f32) { let v = |o: &Option<Onda>| o.as_ref().map_or(0.0, |o| o.em(t)).max(e.fixa); (v(&e.grave), v(&e.agudo)) }
/// Fim da partida ou do jogo: nada fica vibrando.
pub fn parar() { *E.lock().unwrap() = Estado::default() }
#[cfg(test)] mod t { use super::*; use std::time::Duration;
    #[test] fn ondas() { let agora = Instant::now(); mensagem("SetMotorState", r#"{"large":{"millisecondsPerSample":25,"intensities":[1,0.5,7]},"small":{"millisecondsPerSample":100,"intensities":[0.25]}}"#);
        let e = { let g = E.lock().unwrap(); Estado { grave: g.grave.clone().map(|o| Onda { ini: agora, ..o }), agudo: g.agudo.clone().map(|o| Onda { ini: agora, ..o }), fixa: 0.0 } }; let a = |ms| em(&e, agora + Duration::from_millis(ms));
        assert_eq!((a(0), a(30), a(60), a(80), a(120)), ((1.0, 0.25), (0.5, 0.25), (1.0, 0.25), (0.0, 0.25), (0.0, 0.0)));
        // a força contínua vale por baixo da onda, e uma onda vazia cala só o motor dela
        mensagem("UpdateSingletonVibration", "{\"intensity\":0.4}"); assert!(super::agora().0 >= 0.4); mensagem("SetMotorState", "{\"defaultMotor\":{\"millisecondsPerSample\":25,\"intensities\":[]}}"); assert_eq!(super::agora(), (0.4, 0.4));
        for t in ["", "[]", "{\"large\":{\"millisecondsPerSample\":0,\"intensities\":[1]}}", "{\"large\":3}", "{\"large\":{\"millisecondsPerSample\":5}}"] { mensagem("SetMotorState", t) } assert_eq!(super::agora(), (0.4, 0.4)); parar(); assert_eq!(super::agora(), (0.0, 0.0)); } }
