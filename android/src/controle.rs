//! Gamepads through evdev (/dev/input), with the same codes and axes that Android gives the app.
use crate::c::*;
use std::{io::Read, os::{fd::AsRawFd, unix::fs::{MetadataExt, OpenOptionsExt}}, time::Instant};
extern "C" { fn ioctl(fd: c_int, r: u64, ...) -> c_int; }
#[derive(Debug, Clone, PartialEq)] pub enum C { Entrou { id: i32, tipo: i32, nome: String, teclas: Vec<i32>, eixos: Vec<i32> }, Saiu(i32), Botao(i32, i32, bool), Eixo(i32, i32, f32, f32, f32) }
#[derive(Clone, Copy, Default, Debug)] struct Faixa { min: i32, max: i32, folga: i32 }
/// Positions: X, Y, Z, RZ (sticks), L and R triggers, D-pad X and Y.
struct Pad { id: i32, no: String, f: std::fs::File, troca_xy: bool, /* has a motor and can be written to */ vibra: bool, efeito: i16, forca: (f32, f32), mandou: Option<Instant>, usado: u64, mapa: [Option<(usize, Faixa)>; 18], v: [f32; 8], visto: [f32; 8], teclas: Vec<i32>, perdeu: bool }
/// Linux code -> KeyEvent.KEYCODE_BUTTON_* (Android's Generic.kl map; Sony and Nintendo have X and Y swapped).
fn tecla(c: u16, troca: bool) -> i32 { match c { 0x130 => 96, 0x131 => 97, 0x132 => 98, 0x133 => if troca { 100 } else { 99 }, 0x134 => if troca { 99 } else { 100 }, 0x135 => 101, 0x136 => 102, 0x137 => 103, 0x138 => 104, 0x139 => 105, 0x13a => 109, 0x13b => 108, 0x13c => 110, 0x13d => 106, 0x13e => 107, 0x220 => 19, 0x221 => 20, 0x222 => 21, 0x223 => 22, _ => 0 } }
fn norma(v: i32, f: Faixa, gatilho: bool) -> f32 { let t = (f.max as f64 - f.min as f64).max(1.0); let p = (v as f64 - f.min as f64) / t; if gatilho { return p.clamp(0.0, 1.0) as f32 }
    let x = p * 2.0 - 1.0; if x.abs() <= (f.folga as f64 * 2.0 / t).max(0.01) { 0.0 } else { x.clamp(-1.0, 1.0) as f32 } }
/// Linux axis -> position. Without a right stick on RX/RY, it is on Z/RZ and the triggers on BRAKE/GAS.
fn posicao(e: usize, tem_rx: bool) -> Option<usize> { Some(match e { 0 => 0, 1 => 1, 3 => 2, 4 => 3, 2 => if tem_rx { 4 } else { 2 }, 5 => if tem_rx { 5 } else { 3 }, 10 => 4, 9 => 5, 16 => 6, 17 => 7, _ => return None }) }
/// Roblox's GamepadType: 1 PlayStation 4, 2 PlayStation 5, 3 Xbox, 0 other. The manufacturer counts more than the name, which over Bluetooth is often just "Wireless Controller".
fn tipo(ids: [u16; 4], nome: &str) -> i32 { match (ids[1], ids[2]) { (0x054c, 0x0ce6 | 0x0df2) => return 2, (0x054c, 0x05c4 | 0x09cc | 0x0ba0) => return 1, (0x045e, _) => return 3, _ => {} } let n = nome.to_uppercase(); if n.contains("XBOX") || n.contains("X-BOX") { 3 } else if n.contains("DUALSENSE") || n.contains("PS5") { 2 } else if n.contains("DUALSHOCK") || n.contains("PS4") || n.contains("PLAYSTATION") || n.contains("SONY") { 1 } else { 0 } }
impl Pad {
    unsafe fn abrir(no: &str, id: i32) -> Option<(Pad, C)> {
        let abre = |w: bool| std::fs::OpenOptions::new().read(true).write(w).custom_flags(0x800).open(no); let (f, escreve) = match abre(crate::vibra::quer()) { Ok(f) => (f, crate::vibra::quer()), Err(_) => (abre(false).ok()?, false) }; let fd = f.as_raw_fd(); let le = |ev: u64, n: usize| { let mut b = vec![0u8; n]; ioctl(fd, 2 << 30 | (n as u64) << 16 | 0x45 << 8 | (0x20 + ev), b.as_mut_ptr()); b };
        let k = le(1, 96); let bit = |b: &[u8], i: usize| b.get(i / 8).is_some_and(|x| x >> (i % 8) & 1 != 0); let a = le(3, 8);
        // BTN_GAMEPAD with a stick; virtual keyboards (ydotool) announce every button, letters included
        if !bit(&k, 0x130) || bit(&k, 30) || !bit(&a, 0) || !bit(&a, 1) { return None } let mut nb = [0u8; 256]; ioctl(fd, 2 << 30 | 256 << 16 | 0x45 << 8 | 6, nb.as_mut_ptr()); let nome = txt(nb.as_ptr() as S); let mut ids = [0u16; 4]; ioctl(fd, 2 << 30 | 8 << 16 | 0x45 << 8 | 2, ids.as_mut_ptr());
        let troca_xy = matches!(ids[1], 0x054c | 0x057e); let rx = bit(&a, 3) && bit(&a, 4); let mut mapa = [None; 18]; let mut v = [0f32; 8];
        for e in 0..18 { if !bit(&a, e) { continue } let Some(p) = posicao(e, rx) else { continue }; let mut i = [0i32; 6]; if ioctl(fd, 2 << 30 | 24 << 16 | 0x45 << 8 | (0x40 + e as u64), i.as_mut_ptr()) < 0 { continue } let fx = Faixa { min: i[1], max: i[2], folga: i[4] }; mapa[e] = Some((p, fx)); v[p] = norma(i[0], fx, p == 4 || p == 5) }
        let teclas: Vec<i32> = (0x130..=0x223u16).filter(|c| bit(&k, *c as usize)).map(|c| tecla(c, troca_xy)).filter(|c| *c != 0).collect(); let eixos = mapa.iter().flatten().map(|m| [0, 1, 11, 14, 17, 18, 15, 16][m.0]).collect();
        let vibra = escreve && bit(&le(0x15, 16), 0x50); let e = C::Entrou { id, tipo: tipo(ids, &nome), nome, teclas: teclas.clone(), eixos }; Some((Pad { id, no: no.into(), f, troca_xy, vibra, efeito: -1, forca: (0.0, 0.0), mandou: None, usado: 0, mapa, v, visto: [0.0; 8], teclas, perdeu: false }, e))
    }
    /// SYN_DROPPED: the system's queue filled up and some events were lost. Ignores everything until the end of the group and asks for the current state; without this, a button released in between would stay stuck.
    fn acertar(&mut self, o: &mut Vec<C>) { let fd = self.f.as_raw_fd(); let mut b = [0u8; 96]; unsafe { ioctl(fd, 2 << 30 | 96 << 16 | 0x45 << 8 | 0x18, b.as_mut_ptr()); }
        for c in 0x130..=0x223u16 { let k = tecla(c, self.troca_xy); if k != 0 && self.teclas.contains(&k) { o.push(C::Botao(self.id, k, b[c as usize / 8] >> (c % 8) & 1 != 0)) } }
        for e in 0..18 { if let Some((p, f)) = self.mapa[e] { let mut i = [0i32; 6]; if unsafe { ioctl(fd, 2 << 30 | 24 << 16 | 0x45 << 8 | (0x40 + e as u64), i.as_mut_ptr()) } >= 0 { self.v[p] = norma(i[0], f, p == 4 || p == 5) } } } }
    fn evento(&mut self, t: u16, c: u16, v: i32, o: &mut Vec<C>) { if (t, c) == (0, 3) { self.perdeu = true; return } if self.perdeu { if t != 0 { return } self.perdeu = false; self.acertar(o) } match t {
        1 if v < 2 => { let k = tecla(c, self.troca_xy); if k != 0 { o.push(C::Botao(self.id, k, v == 1)) } }
        3 => if let Some(Some((p, f))) = self.mapa.get(c as usize) { self.v[*p] = norma(v, *f, *p == 4 || *p == 5) },
        0 => self.manda(o), _ => {} } }
    /// Only the axes that changed. The app inverts the sign of the vertical ones.
    fn manda(&mut self, o: &mut Vec<C>) { let (v, a, id) = (self.v, self.visto, self.id); let m = |i: usize| v[i] != a[i];
        if m(0) || m(1) { for e in [0, 1] { o.push(C::Eixo(id, e, v[0], -v[1], 0.0)) } } if m(2) || m(3) { for e in [11, 14] { o.push(C::Eixo(id, e, v[2], -v[3], 0.0)) } }
        for (i, e, s) in [(4, 17, 1.0), (5, 18, 1.0), (6, 15, 1.0), (7, 16, -1.0)] { if m(i) { o.push(C::Eixo(id, e, 0.0, 0.0, v[i] * s)) } } self.visto = v }
    /// Force on the motors (the kernel's FF_RUMBLE). Each request lasts half a second and is renewed while needed: if the game freezes, the gamepad stops by itself.
    fn vibrar(&mut self, v: (f32, f32)) { if !self.vibra { return } let nada = v == (0.0, 0.0); let igual = (v.0 - self.forca.0).abs() < 0.02 && (v.1 - self.forca.1).abs() < 0.02 && nada == (self.forca == (0.0, 0.0));
        if igual && (nada || self.mandou.is_some_and(|t| t.elapsed().as_millis() < 200)) { return } self.forca = v; self.mandou = Some(Instant::now()); let fd = self.f.as_raw_fd();
        if nada { if self.efeito >= 0 { self.toca(0) } return } let mut e = efeito(self.efeito, v); if unsafe { ioctl(fd, 0x4030_4580, e.as_mut_ptr()) } < 0 { eprintln!("[gamepad] no vibration: {}", std::io::Error::last_os_error()); self.vibra = false; return } self.efeito = i16::from_ne_bytes([e[2], e[3]]); self.toca(1) }
    fn toca(&mut self, n: i32) { let mut b = [0u8; 24]; b[16..18].copy_from_slice(&0x15u16.to_ne_bytes()); b[18..20].copy_from_slice(&self.efeito.to_ne_bytes()); b[20..].copy_from_slice(&n.to_ne_bytes()); let _ = std::io::Write::write_all(&mut &self.f, &b); }
    fn solta(&mut self, o: &mut Vec<C>) { for k in &self.teclas { o.push(C::Botao(self.id, *k, false)) } self.v = [0.0; 8]; self.manda(o) }
}
/// struct ff_effect: type FF_RUMBLE, number (-1 asks for a new one), 500 ms long, strong and weak motor.
fn efeito(id: i16, (forte, fraco): (f32, f32)) -> [u8; 48] { let mut e = [0u8; 48]; let q = |x: f32| ((x.clamp(0.0, 1.0) * 65535.0) as u16).to_ne_bytes(); for (i, b) in [(0, 0x50u16.to_ne_bytes()), (2, id.to_ne_bytes()), (10, 500u16.to_ne_bytes()), (16, q(forte)), (18, q(fraco))] { e[i..i + 2].copy_from_slice(&b) } e }
#[derive(Default)] pub struct Controles { conta: u64, pads: Vec<Pad>, visto: Option<Instant>, prox: i32, foco: bool, /* what isn't a gamepad: path, inode and last change */ outros: Vec<(String, u64, i64)> }
impl Controles {
    /// Is there any gamepad with motors?
    pub fn vibram(&self) -> bool { self.pads.iter().any(|p| p.vibra) }
    /// Only on the last gamepad used; the others stop.
    pub fn vibrar(&mut self, v: (f32, f32)) { let u = self.pads.iter().filter(|p| p.vibra).max_by_key(|p| p.usado).map(|p| p.id); for p in &mut self.pads { p.vibrar(if Some(p.id) == u { v } else { (0.0, 0.0) }) } }
    /// Called on every turn of the main loop. Without focus, the buttons don't reach the game.
    pub unsafe fn ler(&mut self, foco: bool) -> Vec<C> { let mut o = vec![];
        if self.visto.is_none_or(|t| t.elapsed().as_secs() >= 2) { self.visto = Some(Instant::now()); if let Ok(d) = std::fs::read_dir("/dev/input") { let antes = std::mem::take(&mut self.outros); for e in d.flatten() { let n = e.path().to_string_lossy().into_owned(); if !n.contains("/event") || self.pads.iter().any(|p| p.no == n) || self.prox > 1000 { continue }
            // closing a device makes the kernel wait (synchronize_rcu); a keyboard or mouse doesn't turn into a gamepad, so those are only looked at again if they change
            let k = e.metadata().map_or((n.clone(), 0, 0), |m| (n.clone(), m.ino(), m.ctime())); if antes.contains(&k) { self.outros.push(k); continue }
            if let Some((p, e)) = Pad::abrir(&n, self.prox + 1) { self.prox += 1; self.pads.push(p); o.push(e) } else { self.outros.push(k) } } } }
        if self.foco && !foco { for p in &mut self.pads { p.solta(&mut o) } } self.foco = foco;
        self.pads.retain_mut(|p| { let mut b = [0u8; 24 * 32]; loop { match p.f.read(&mut b) { Ok(n) if n >= 24 => { let mut x = vec![]; for e in b[..n].chunks_exact(24) { p.evento(u16::from_le_bytes([e[16], e[17]]), u16::from_le_bytes([e[18], e[19]]), i32::from_le_bytes(e[20..24].try_into().unwrap()), &mut x) } if x.iter().any(|e| matches!(e, C::Botao(_, _, true) | C::Eixo(..))) { self.conta += 1; p.usado = self.conta } if foco { o.append(&mut x) } }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => return true, _ => { o.push(C::Saiu(p.id)); return false } } } }); o }
}
#[cfg(test)] mod t { use super::*;
    fn pad(troca: bool) -> Pad { let s = Faixa { min: -32768, max: 32767, folga: 128 }; let g = Faixa { min: 0, max: 255, folga: 0 }; let h = Faixa { min: -1, max: 1, folga: 0 }; let mut m = [None; 18]; for (e, f) in [(0, s), (1, s), (3, s), (4, s), (2, g), (5, g), (16, h), (17, h)] { m[e] = Some((posicao(e, true).unwrap(), f)) } Pad { id: 1, no: String::new(), f: std::fs::File::open("/dev/null").unwrap(), troca_xy: troca, vibra: false, efeito: -1, forca: (0.0, 0.0), mandou: None, usado: 0, mapa: m, v: [0.0; 8], visto: [0.0; 8], teclas: vec![96, 97], perdeu: false } }
    #[test] fn events() { let mut o = vec![]; let mut p = pad(false); p.evento(1, 0x130, 1, &mut o); p.evento(1, 0x130, 2, &mut o); p.evento(1, 0x133, 1, &mut o); assert_eq!(o, [C::Botao(1, 96, true), C::Botao(1, 99, true)]); o.clear(); pad(true).evento(1, 0x133, 1, &mut o); assert_eq!(o, [C::Botao(1, 100, true)]); o.clear();
        p.evento(3, 1, -32768, &mut o); assert!(o.is_empty()); p.evento(0, 0, 0, &mut o); assert_eq!(o, [C::Eixo(1, 0, 0.0, 1.0, 0.0), C::Eixo(1, 1, 0.0, 1.0, 0.0)]); o.clear(); // up = +1 in Roblox
        p.evento(3, 5, 255, &mut o); p.evento(3, 17, -1, &mut o); p.evento(0, 0, 0, &mut o); assert_eq!(o, [C::Eixo(1, 18, 0.0, 0.0, 1.0), C::Eixo(1, 16, 0.0, 0.0, 1.0)]); o.clear(); p.evento(0, 0, 0, &mut o); assert!(o.is_empty());
        // lost events: the rest of the group is ignored and the state is read again (here, nothing pressed)
        o.clear(); p.evento(0, 3, 0, &mut o); p.evento(1, 0x130, 1, &mut o); assert!(o.is_empty()); p.evento(0, 0, 0, &mut o); assert_eq!(o, [C::Botao(1, 96, false), C::Botao(1, 97, false)]); o.clear(); p.evento(1, 0x130, 1, &mut o); assert_eq!(o, [C::Botao(1, 96, true)]); o.clear();
        p.solta(&mut o); assert_eq!(o.len(), 6); assert_eq!(norma(100, Faixa { min: -32768, max: 32767, folga: 128 }, false), 0.0); assert_eq!((posicao(2, false), posicao(2, true)), (Some(2), Some(4))); let nada = [0u16; 4]; assert_eq!((tipo(nada, "Microsoft X-Box 360 pad"), tipo(nada, "DualSense Wireless Controller"), tipo(nada, "8BitDo")), (3, 2, 0));
        let w = "Wireless Controller"; assert_eq!((tipo([5, 0x054c, 0x0ce6, 0], w), tipo([5, 0x054c, 0x09cc, 0], w), tipo([5, 0x045e, 0x0b13, 0], w), tipo([3, 0x2dc8, 1, 0], w)), (2, 1, 3, 0)); }
    /// What the kernel reads in struct ff_effect: type, number, direction, trigger, duration and, at offset 16, the two motors.
    #[test] fn vibration_effect() { let e = efeito(-1, (1.0, 0.5)); let u = |i: usize| u16::from_ne_bytes([e[i], e[i + 1]]); assert_eq!((u(0), u(2), u(10), u(16), u(18)), (0x50, 0xffff, 500, 65535, 32767)); assert!(e[20..].iter().all(|b| *b == 0)); let mut p = pad(false); p.vibrar((1.0, 1.0)); assert_eq!(p.efeito, -1); }
}
