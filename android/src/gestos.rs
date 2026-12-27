//! Gestos de toque. No Android quem reconhece toque curto, toque longo, arrasto, pinça e giro é o app, que os entrega ao motor além dos dedos; sem isso os eventos TouchPinch, TouchRotate e parecidos dos jogos não disparam.
//! Os argumentos seguem os desses eventos na documentação do Roblox: posição dos dedos, valor desde o começo e velocidade por segundo.
use std::time::Instant;
/// Estado: 0 começo, 1 mudança, 2 fim, como em UserInputState.
#[derive(Debug, Clone, PartialEq)] pub enum G { Curto(f32, f32), Longo(i32, f32, f32), Arrasto(i32, Vec<f32>, [f32; 4]), Pinca(i32, [f32; 6]), Giro(i32, [f32; 6]) }
#[derive(Clone, Copy)] struct Dedo { id: i32, ini: (f32, f32), p: (f32, f32) }
/// Um gesto em andamento: último valor e quando.
#[derive(Clone, Copy)] struct Vivo { v: f32, t: Instant, vel: f32 }
impl Vivo { fn anda(&mut self, v: f32, t: Instant) { let d = t.saturating_duration_since(self.t).as_secs_f32(); if d >= 0.001 { self.vel = (v - self.v) / d; self.t = t } self.v = v } }
#[derive(Default)] pub struct Gestos { dedos: Vec<Dedo>, desde: Option<Instant>, /* mais de um dedo ou movimento: não é mais um toque */ moveu: bool, longo: bool, arrasto: Option<(Vivo, Vivo)>, /* distância e ângulo com que o par começou */ par: Option<(f32, f32)>, pinca: Option<Vivo>, giro: Option<Vivo>, volta: f32 }
/// Quanto o dedo pode tremer e ainda ser um toque, em pontos da tela.
const FOLGA: f32 = 10.0; const LONGO_MS: u128 = 500; const CURTO_MS: u128 = 300;
fn dist(a: (f32, f32), b: (f32, f32)) -> f32 { (a.0 - b.0).hypot(a.1 - b.1) }
impl Gestos {
    fn dois(&self, v: Vivo) -> [f32; 6] { let (a, b) = (self.dedos[0].p, self.dedos[1].p); [a.0, a.1, b.0, b.1, v.v, v.vel] }
    fn pontos(&self) -> Vec<f32> { self.dedos.iter().flat_map(|d| [d.p.0, d.p.1]).collect() }
    fn andou(&self) -> (f32, f32) { let n = self.dedos.len().max(1) as f32; let s = self.dedos.iter().fold((0.0, 0.0), |s, d| (s.0 + d.p.0 - d.ini.0, s.1 + d.p.1 - d.ini.1)); (s.0 / n, s.1 / n) }
    /// Termina o que estava em andamento, com os últimos valores.
    fn fim(&mut self, o: &mut Vec<G>) { if let Some((x, y)) = self.arrasto.take() { o.push(G::Arrasto(2, self.pontos(), [x.v, y.v, x.vel, y.vel])) } if self.dedos.len() == 2 { if let Some(v) = self.pinca.take() { o.push(G::Pinca(2, self.dois(v))) } if let Some(v) = self.giro.take() { o.push(G::Giro(2, self.dois(v))) } }
        if self.longo { self.longo = false; if let Some(d) = self.dedos.first() { o.push(G::Longo(2, d.p.0, d.p.1)) } } self.par = None }
    /// O par (ou o conjunto) de dedos mudou: os valores contam daqui.
    fn comeca(&mut self) { for d in &mut self.dedos { d.ini = d.p } if let [a, b] = self.dedos[..] { self.par = Some((dist(a.p, b.p).max(1.0), (b.p.1 - a.p.1).atan2(b.p.0 - a.p.0))); self.volta = 0.0 } }
    pub fn toque(&mut self, id: i32, x: f32, y: f32, est: i32, t: Instant) -> Vec<G> { let mut o = vec![]; let k = self.dedos.iter().position(|d| d.id == id); match (est, k) {
        (0, None) => { self.fim(&mut o); if self.dedos.is_empty() { self.desde = Some(t); self.moveu = false } else { self.moveu = true } self.dedos.push(Dedo { id, ini: (x, y), p: (x, y) }); self.comeca() }
        (1, Some(k)) => { self.dedos[k].p = (x, y); if !self.moveu && dist(self.dedos[k].ini, (x, y)) > FOLGA { self.moveu = true } self.mexeu(&mut o, t) }
        (2, Some(k)) => { let curto = !self.moveu && !self.longo && self.desde.is_some_and(|d| t.saturating_duration_since(d).as_millis() < CURTO_MS); self.fim(&mut o); self.dedos.remove(k); if curto { o.push(G::Curto(x, y)) } self.comeca() }
        _ => {} } o }
    fn mexeu(&mut self, o: &mut Vec<G>, t: Instant) { if self.moveu && !self.longo { let (x, y) = self.andou(); let novo = |v| Vivo { v, t, vel: 0.0 };
            match &mut self.arrasto { Some((a, b)) => { a.anda(x, t); b.anda(y, t); let v = [a.v, b.v, a.vel, b.vel]; o.push(G::Arrasto(1, self.pontos(), v)) } None if x.hypot(y) > FOLGA => { self.arrasto = Some((novo(x), novo(y))); o.push(G::Arrasto(0, self.pontos(), [x, y, 0.0, 0.0])) } None => {} } }
        let (Some((d0, a0)), [a, b]) = (self.par, &self.dedos[..]) else { return }; let (a, b) = (a.p, b.p);
        let d = dist(a, b); let escala = d / d0; if let Some(v) = &mut self.pinca { v.anda(escala, t); let v = *v; o.push(G::Pinca(1, self.dois(v))) } else if (d - d0).abs() > FOLGA { let v = Vivo { v: escala, t, vel: 0.0 }; self.pinca = Some(v); o.push(G::Pinca(0, self.dois(v))) }
        // o ângulo salta de 180 para -180: soma sempre o caminho mais curto desde o último
        let g = ((b.1 - a.1).atan2(b.0 - a.0) - a0).to_degrees(); self.volta += (g - self.volta + 540.0).rem_euclid(360.0) - 180.0; let g = self.volta;
        if let Some(v) = &mut self.giro { v.anda(g, t); let v = *v; o.push(G::Giro(1, self.dois(v))) } else if g.abs() > 8.0 { let v = Vivo { v: g, t, vel: 0.0 }; self.giro = Some(v); o.push(G::Giro(0, self.dois(v))) } }
    /// Chamada a cada volta: o toque longo nasce do tempo, sem evento nenhum.
    pub fn tempo(&mut self, t: Instant) -> Option<G> { if self.longo || self.moveu || self.dedos.len() != 1 || !self.desde.is_some_and(|d| t.saturating_duration_since(d).as_millis() >= LONGO_MS) { return None } self.longo = true; let p = self.dedos[0].p; Some(G::Longo(0, p.0, p.1)) }
}
#[cfg(test)] mod t { use super::*; use std::time::Duration;
    #[test] fn toques() { let i = Instant::now(); let em = |ms| i + Duration::from_millis(ms); let mut g = Gestos::default(); assert!(g.toque(1, 50., 50., 0, em(0)).is_empty() && g.toque(1, 54., 50., 1, em(50)).is_empty()); assert_eq!(g.toque(1, 54., 50., 2, em(120)), [G::Curto(54., 50.)]);
        // longo: um aviso só, e soltar depois não vira toque curto
        g.toque(1, 5., 6., 0, em(1000)); assert!(g.tempo(em(1400)).is_none()); assert_eq!(g.tempo(em(1500)), Some(G::Longo(0, 5., 6.))); assert!(g.tempo(em(1600)).is_none()); assert_eq!(g.toque(1, 5., 6., 2, em(1700)), [G::Longo(2, 5., 6.)]);
        // arrasto com um dedo
        g.toque(1, 0., 0., 0, em(2000)); assert_eq!(g.toque(1, 20., 0., 1, em(2100)), [G::Arrasto(0, vec![20., 0.], [20., 0., 0., 0.])]); assert_eq!(g.toque(1, 40., 0., 1, em(2200)), [G::Arrasto(1, vec![40., 0.], [40., 0., 200., 0.])]); assert_eq!(g.toque(1, 40., 0., 2, em(2300)), [G::Arrasto(2, vec![40., 0.], [40., 0., 200., 0.])]); }
    #[test] fn dois_dedos() { let i = Instant::now(); let em = |ms| i + Duration::from_millis(ms); let mut g = Gestos::default(); g.toque(1, 100., 100., 0, em(0)); assert!(g.toque(2, 200., 100., 0, em(10)).is_empty());
        let e = g.toque(2, 300., 100., 1, em(100)); assert!(e.contains(&G::Pinca(0, [100., 100., 300., 100., 2., 0.])) && !e.iter().any(|x| matches!(x, G::Giro(..)))); let e = g.toque(2, 400., 100., 1, em(200)); assert!(e.contains(&G::Pinca(1, [100., 100., 400., 100., 3., 10.])), "{e:?}");
        assert!(g.toque(1, 100., 100., 2, em(300)).contains(&G::Pinca(2, [100., 100., 400., 100., 3., 10.]))); assert!(g.toque(2, 400., 100., 2, em(310)).iter().all(|x| !matches!(x, G::Curto(..)))); assert!(g.dedos.is_empty());
        // uma volta inteira passa de 180 graus sem saltar
        g.toque(1, 0., 0., 0, em(1000)); g.toque(2, 100., 0., 0, em(1001)); let mut u = 0.0; for k in 1..=36 { let r = (k as f32 * 10.0).to_radians(); for x in g.toque(2, 100. * r.cos(), 100. * r.sin(), 1, em(1001 + k * 10)) { if let G::Giro(_, v) = x { u = v[4] } } } assert!((u - 360.0f32).abs() < 0.1, "{u}"); }
}
