//! Movimento do aparelho (acelerômetro e giroscópio), para jogos que se controlam inclinando a tela. Só com o ajuste ligado: sem ele nenhum sensor é aberto.
//! Fontes: o sensor de notebooks e tablets que viram (IIO, no /sys) e, na falta dele, o do DualSense e do DualShock 4 (evdev). A leitura fica numa thread própria, porque o IIO pode demorar milissegundos.
use crate::c::*;
use std::{io::Read, os::{fd::AsRawFd, unix::fs::OpenOptionsExt}, path::{Path, PathBuf}, sync::Mutex, time::{Duration, Instant}};
type V3 = [f32; 3];
/// Nos eixos do Android: x para a direita, y para o alto da tela, z para fora dela. Aceleração em m/s² (com a gravidade), giro em rad/s.
#[derive(Clone, Copy, Debug, Default, PartialEq)] pub struct Leitura { pub acel: V3, pub giro: Option<V3> }
/// O que o motor recebe. `giro`: rotação desde a última vez, em radianos, e a orientação acumulada (x, y, z, w).
#[derive(Clone, Copy, Debug, PartialEq)] pub struct Movimento { pub acel: V3, pub gravidade: V3, pub giro: Option<(V3, [f32; 4])> }
static ULTIMA: Mutex<Option<(Leitura, Instant)>> = Mutex::new(None);
pub fn quer() -> bool { crate::ajustes::ligado("CAMADA_MOVIMENTO", false) }
fn num(p: &Path) -> Option<f32> { std::fs::read_to_string(p).ok()?.trim().parse().ok() }
/// "1, 0, 0; 0, 1, 0; 0, 0, 1": como o fabricante prendeu o sensor na tela.
fn matriz(t: &str) -> Option<[V3; 3]> { let v: Vec<f32> = t.split([',', ';']).map(|x| x.trim().parse().ok()).collect::<Option<_>>()?; (v.len() == 9).then(|| std::array::from_fn(|l| std::array::from_fn(|c| v[l * 3 + c]))) }
struct Eixos { arq: [PathBuf; 3], escala: V3, m: [V3; 3] }
impl Eixos {
    fn abrir(d: &Path, n: &str) -> Option<Eixos> { let arq = ["x", "y", "z"].map(|e| d.join(format!("in_{n}_{e}_raw"))); if !arq.iter().all(|a| a.exists()) { return None } let geral = num(&d.join(format!("in_{n}_scale"))).unwrap_or(1.0);
        let m = [format!("in_{n}_mount_matrix"), "in_mount_matrix".into(), "mount_matrix".into()].iter().find_map(|x| matriz(&std::fs::read_to_string(d.join(x)).ok()?)).unwrap_or([[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]]);
        Some(Eixos { arq, escala: ["x", "y", "z"].map(|e| num(&d.join(format!("in_{n}_{e}_scale"))).unwrap_or(geral)), m }) }
    fn ler(&self) -> Option<V3> { let mut v = [0.0; 3]; for i in 0..3 { v[i] = num(&self.arq[i])? * self.escala[i] } Some(std::array::from_fn(|l| (0..3).map(|c| self.m[l][c] * v[c]).sum())) }
}
fn iio(raiz: &Path) -> Option<(Eixos, Option<Eixos>)> { let mut v: Vec<PathBuf> = std::fs::read_dir(raiz).ok()?.flatten().map(|e| e.path()).collect(); v.sort();
    // alguns notebooks têm outro sensor na base do teclado: vale o da tela
    let base = |d: &PathBuf| std::fs::read_to_string(d.join("label")).is_ok_and(|t| t.contains("base")) || std::fs::read_to_string(d.join("location")).is_ok_and(|t| t.trim() == "base"); v.retain(|d| !base(d));
    Some((v.iter().find_map(|d| Eixos::abrir(d, "accel"))?, v.iter().find_map(|d| Eixos::abrir(d, "anglvel")))) }
extern "C" { fn ioctl(fd: c_int, r: u64, ...) -> c_int; }
/// Sensor de movimento de um controle: um dispositivo separado dos botões, com a propriedade INPUT_PROP_ACCELEROMETER. `div`: unidades por g e por grau/s.
fn controle() -> Result<(std::fs::File, [f32; 6]), bool> { let mut negado = false; for e in std::fs::read_dir("/dev/input").into_iter().flatten().flatten() { let p = e.path(); if !p.to_string_lossy().contains("/event") { continue }
        let f = match std::fs::File::options().read(true).custom_flags(0x800).open(&p) { Ok(f) => f, Err(_) => { let n = p.file_name().unwrap().to_string_lossy().into_owned(); negado |= std::fs::read_to_string(format!("/sys/class/input/{n}/device/name")).is_ok_and(|t| t.contains("Motion Sensors")); continue } };
        let fd = f.as_raw_fd(); let mut b = [0u8; 8]; if unsafe { ioctl(fd, 2 << 30 | 8 << 16 | 0x45 << 8 | 9, b.as_mut_ptr()) } < 0 || b[0] >> 6 & 1 == 0 { continue }
        let mut div = [0.0; 6]; for (k, d) in div.iter_mut().enumerate() { let mut i = [0i32; 6]; unsafe { ioctl(fd, 2 << 30 | 24 << 16 | 0x45 << 8 | (0x40 + k as u64), i.as_mut_ptr()); } *d = i[5].max(1) as f32 } return Ok((f, div)) } Err(negado) }
/// Controle deitado nas mãos: x à direita, y para cima, z para a pessoa. No Android a face fica virada para z.
fn do_controle(v: [i32; 6], div: [f32; 6]) -> Leitura { let q = |i: usize| v[i] as f32 / div[i]; let a = |x: f32, y: f32, z: f32, k: f32| [x * k, -z * k, y * k]; Leitura { acel: a(q(0), q(1), q(2), 9.80665), giro: Some(a(q(3), q(4), q(5), std::f32::consts::PI / 180.0)) } }
fn guarda(l: Leitura) { *ULTIMA.lock().unwrap() = Some((l, Instant::now())) }
pub fn iniciar() { if !quer() { return } std::thread::Builder::new().name("camada-sensor".into()).spawn(|| {
    if let Some((a, g)) = iio(Path::new("/sys/bus/iio/devices")) { println!("[movimento] sensor do aparelho{}", if g.is_some() { ", com giroscópio" } else { "" }); while let Some(acel) = a.ler() { guarda(Leitura { acel, giro: g.as_ref().and_then(|g| g.ler()) }); std::thread::sleep(Duration::from_millis(16)) } println!("[movimento] o sensor parou de responder"); return }
    let mut disse = false; loop { match controle() { Err(negado) => { if !disse { disse = true; println!("[movimento] {}", if negado { "o sistema não deixa ler o sensor do controle" } else { "nenhum sensor encontrado; procurando um controle que tenha" }) } std::thread::sleep(Duration::from_secs(3)) }
        Ok((mut f, div)) => { disse = false; println!("[movimento] sensor do controle"); let mut v = [0i32; 6]; let mut b = [0u8; 24 * 32]; loop { match f.read(&mut b) { Ok(n) if n >= 24 => for e in b[..n].chunks_exact(24) { let (t, c, x) = (u16::from_le_bytes([e[16], e[17]]), u16::from_le_bytes([e[18], e[19]]) as usize, i32::from_le_bytes(e[20..24].try_into().unwrap())); if t == 3 && c < 6 { v[c] = x } else if (t, c) == (0, 0) { guarda(do_controle(v, div)) } },
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(4)), _ => { println!("[movimento] sensor do controle desconectado"); break } } } } } }
    }).unwrap(); }
/// Junta as leituras no que o motor espera, 60 vezes por segundo.
pub struct Fusao { grav: Option<V3>, q: [f32; 4], t: Instant, pub avisado: Option<bool> }
impl Fusao {
    pub fn nova() -> Self { Fusao { grav: None, q: [0., 0., 0., 1.], t: Instant::now(), avisado: None } }
    pub fn passo(&mut self) -> Option<Movimento> { let agora = Instant::now(); let dt = agora.duration_since(self.t); if dt.as_millis() < 16 { return None } self.t = agora; let (l, q) = (*ULTIMA.lock().unwrap())?; if q.elapsed().as_secs() >= 1 { return None } Some(self.junta(l, dt.as_secs_f32().min(0.1))) }
    fn junta(&mut self, l: Leitura, dt: f32) -> Movimento { let mut g = self.grav.unwrap_or(l.acel);
        // a gravidade gira ao contrário do aparelho; o acelerômetro corrige aos poucos
        if let Some(w) = l.giro { let c = [g[1] * w[2] - g[2] * w[1], g[2] * w[0] - g[0] * w[2], g[0] * w[1] - g[1] * w[0]]; for i in 0..3 { g[i] += c[i] * dt } }
        let k = if l.giro.is_some() { 0.04 } else { 0.2 }; for i in 0..3 { g[i] += (l.acel[i] - g[i]) * k } self.grav = Some(g);
        let giro = l.giro.map(|w| { let d = w.map(|x| x * dt); let (a, b) = (self.q, [d[0] / 2.0, d[1] / 2.0, d[2] / 2.0, 1.0]); let mut q = [a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1], a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0], a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3], a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2]];
            let n = q.iter().map(|x| x * x).sum::<f32>().sqrt(); for x in &mut q { *x /= n } self.q = q; (d, q) }); Movimento { acel: l.acel, gravidade: g, giro } }
}
#[cfg(test)] mod t { use super::*;
    #[test] fn sensor_do_sistema() { let d = std::env::temp_dir().join(format!("camada-iio{}", std::process::id())); let (a, b) = (d.join("iio:device0"), d.join("iio:device1")); for x in [&a, &b] { std::fs::create_dir_all(x).unwrap() } let p = |d: &Path, n: &str, v: &str| std::fs::write(d.join(n), v).unwrap(); assert!(iio(&d).is_none());
        // a base fica de fora, e a matriz do fabricante troca os eixos
        for x in [&a, &b] { for (e, v) in [("x", "0"), ("y", "981\n"), ("z", "10")] { p(x, &format!("in_accel_{e}_raw"), v) } p(x, "in_accel_scale", "0.01") } p(&a, "label", "accel-base"); p(&b, "in_accel_mount_matrix", "0, -1, 0; 1, 0, 0; 0, 0, 1\n"); let (e, g) = iio(&d).unwrap(); assert!(g.is_none()); let v = e.ler().unwrap(); assert!((v[0] + 9.81).abs() < 1e-3 && v[1] == 0.0 && (v[2] - 0.1).abs() < 1e-4, "{v:?}"); std::fs::remove_dir_all(d).unwrap(); assert!(e.ler().is_none()); }
    #[test] fn sensor_do_controle() { let l = do_controle([0, 8192, 0, 0, 0, 1024 * 90], [8192., 8192., 8192., 1024., 1024., 1024.]); assert!((l.acel[2] - 9.80665).abs() < 1e-3 && l.acel[0] == 0.0); assert!((l.giro.unwrap()[1] + std::f32::consts::FRAC_PI_2).abs() < 1e-3);
        // girar 90 graus em x em 1 s: a gravidade sai de z e vai para y, e a orientação acumulada dá os mesmos 90
        let mut f = Fusao::nova(); let w = std::f32::consts::FRAC_PI_2; let mut m = f.junta(Leitura { acel: [0., 0., 9.8], giro: Some([0.; 3]) }, 0.01); for i in 1..=100 { let r = w * i as f32 / 100.0; m = f.junta(Leitura { acel: [0., 9.8 * r.sin(), 9.8 * r.cos()], giro: Some([w, 0., 0.]) }, 0.01) } assert!((m.gravidade[1] - 9.8).abs() < 0.2 && m.gravidade[2].abs() < 0.2, "{m:?}"); let q = m.giro.unwrap().1; assert!((2.0 * q[3].acos() - w).abs() < 0.01 && q[0] > 0.7, "{q:?}"); }
}
