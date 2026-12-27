//! Gamepad vibration. The engine treats Android's vibration as HapticProtocol messages: it asks whether there are motors and sends waves (HapticEffect) or a continuous force (HapticService).
//! Here they become force on the two motors of the last gamepad used; controle.rs is what talks to the gamepad.
use crate::web::{json, J};
use std::{sync::{atomic::AtomicBool, Mutex}, time::Instant};
pub const PEDIDOS: [&str; 4] = ["SupportsHaptics", "GetMotors", "SetMotorState", "UpdateSingletonVibration"];
/// Low on the left and high on the right, as on Xbox and PlayStation pads.
pub const MOTORES: &str = "{\"large\":{\"x\":-1.0,\"y\":0.0,\"z\":0.0},\"small\":{\"x\":1.0,\"y\":0.0,\"z\":0.0}}";
/// The game loaded: the engine forgets that there are motors and has to hear it again.
pub static REPETIR: AtomicBool = AtomicBool::new(false);
/// A wave: forces from 0 to 1, each lasting `passo` seconds.
#[derive(Clone)] struct Onda { ini: Instant, passo: f32, v: Vec<f32> }
impl Onda { fn em(&self, t: Instant) -> f32 { let i = (t.saturating_duration_since(self.ini).as_secs_f32() / self.passo) as usize; self.v.get(i).copied().unwrap_or(0.0) } }
#[derive(Default)] struct Estado { grave: Option<Onda>, agudo: Option<Onda>, fixa: f32 }
static E: Mutex<Estado> = Mutex::new(Estado { grave: None, agudo: None, fixa: 0.0 });
pub fn quer() -> bool { crate::ajustes::ligado("CAMADA_VIBRACAO", true) }
fn f(j: &J) -> f32 { if let J::N(n) = j { let n = *n as f32; if n.is_finite() { return n } } 0.0 }
fn onda(j: &J, agora: Instant) -> Option<Onda> { let J::L(v) = j.get("intensities") else { return None }; let ms = f(j.get("millisecondsPerSample")); if ms <= 0.0 { return None }
    // the engine sends a few seconds at a time at most; the limit prevents a huge message
    Some(Onda { ini: agora, passo: ms.clamp(1.0, 5000.0) / 1000.0, v: v.iter().take(4096).map(|x| f(x).clamp(0.0, 1.0)).collect() }) }
/// Message from the engine; arrives on any thread. A new wave replaces the previous one on the same motor.
pub fn mensagem(m: &str, t: &str) { let j = json(t); let agora = Instant::now(); let mut e = E.lock().unwrap(); match m {
    "UpdateSingletonVibration" => e.fixa = f(j.get("intensity")).clamp(0.0, 1.0),
    "SetMotorState" => { if let Some(o) = onda(j.get("defaultMotor"), agora) { e.grave = Some(o.clone()); e.agudo = Some(o) } if let Some(o) = onda(j.get("large"), agora) { e.grave = Some(o) } if let Some(o) = onda(j.get("small"), agora) { e.agudo = Some(o) } }
    _ => {} } }
/// (low, high) now, from 0 to 1.
pub fn agora() -> (f32, f32) { em(&E.lock().unwrap(), Instant::now()) }
fn em(e: &Estado, t: Instant) -> (f32, f32) { let v = |o: &Option<Onda>| o.as_ref().map_or(0.0, |o| o.em(t)).max(e.fixa); (v(&e.grave), v(&e.agudo)) }
/// End of the match or of the game: nothing keeps vibrating.
pub fn parar() { *E.lock().unwrap() = Estado::default() }
#[cfg(test)] mod t { use super::*; use std::time::Duration;
    #[test] fn waves() { let agora = Instant::now(); mensagem("SetMotorState", r#"{"large":{"millisecondsPerSample":25,"intensities":[1,0.5,7]},"small":{"millisecondsPerSample":100,"intensities":[0.25]}}"#);
        let e = { let g = E.lock().unwrap(); Estado { grave: g.grave.clone().map(|o| Onda { ini: agora, ..o }), agudo: g.agudo.clone().map(|o| Onda { ini: agora, ..o }), fixa: 0.0 } }; let a = |ms| em(&e, agora + Duration::from_millis(ms));
        assert_eq!((a(0), a(30), a(60), a(80), a(120)), ((1.0, 0.25), (0.5, 0.25), (1.0, 0.25), (0.0, 0.25), (0.0, 0.0)));
        // the continuous force applies underneath the wave, and an empty wave silences only its own motor
        mensagem("UpdateSingletonVibration", "{\"intensity\":0.4}"); assert!(super::agora().0 >= 0.4); mensagem("SetMotorState", "{\"defaultMotor\":{\"millisecondsPerSample\":25,\"intensities\":[]}}"); assert_eq!(super::agora(), (0.4, 0.4));
        for t in ["", "[]", "{\"large\":{\"millisecondsPerSample\":0,\"intensities\":[1]}}", "{\"large\":3}", "{\"large\":{\"millisecondsPerSample\":5}}"] { mensagem("SetMotorState", t) } assert_eq!(super::agora(), (0.4, 0.4)); parar(); assert_eq!(super::agora(), (0.0, 0.0)); } }
