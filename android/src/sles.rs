//! OpenSL ES mínimo (motor, mixagem e tocador com fila de buffers) e gravador, sobre o PulseAudio/PipeWire.
use crate::c::*;
use std::{collections::VecDeque, sync::{atomic::{AtomicU32, AtomicU64, Ordering::SeqCst}, Arc, Condvar, Mutex, OnceLock}, thread::JoinHandle};
type U = u32;
const NAO: U = 12; // SL_RESULT_FEATURE_UNSUPPORTED
/// Quadros enviados e maior amostra vista (para diagnóstico).
pub static ENVIADOS: AtomicU64 = AtomicU64::new(0);
pub static PICO: AtomicU32 = AtomicU32::new(0);
#[repr(C)] struct Itf { vt: *const usize, p: *const Alvo }
struct Alvo { fila: Mutex<Fila>, cv: Condvar, th: Mutex<Option<JoinHandle<()>>>, fmt: Fmt, max: usize, tipo: u8, itfs: Mutex<Vec<(usize, usize)>> }
#[derive(Default)] struct Fila { q: VecDeque<(usize, usize)>, estado: U, cb: usize, ctx: usize, quit: bool, i: U, /* muda quando o motor esvazia a fila */ vez: u64 }
#[derive(Clone, Copy, Default, Debug)] struct Fmt { pa: c_int, rate: U, ch: u8, bytes: usize }
unsafe extern "C" fn nao() -> U { NAO }
unsafe extern "C" fn ok() -> U { 0 }
fn vt(n: usize, f: &[(usize, usize)]) -> *const usize { let mut v = vec![nao as *const () as usize; n]; for (i, p) in f { v[*i] = *p } Box::leak(v.into_boxed_slice()).as_ptr() }
macro_rules! v { ($n:expr; $($i:expr => $f:expr),*) => {{ static V: OnceLock<usize> = OnceLock::new(); *V.get_or_init(|| vt($n, &[$(($i, $f as *const () as usize)),*]) as usize) as *const usize }} }
const N: [&str; 5] = ["SL_IID_ENGINE", "SL_IID_PLAY", "SL_IID_ANDROIDSIMPLEBUFFERQUEUE", "SL_IID_ANDROIDCONFIGURATION", "SL_IID_RECORD"];
/// Cada SL_IID_* é uma variável que contém o endereço de um identificador único.
fn iid(i: usize) -> usize { static V: OnceLock<[usize; 5]> = OnceLock::new(); &V.get_or_init(|| std::array::from_fn(|i| Box::leak(Box::new([i as u64 + 1, 0x6361_6d61_6461u64])) as *mut _ as usize))[i] as *const usize as usize }
fn novo(tipo: u8, fmt: Fmt, max: usize) -> *mut Itf {
    let a = Arc::new(Alvo { fila: Mutex::new(Fila { estado: 1, ..Default::default() }), cv: Condvar::new(), th: Mutex::new(None), fmt, max, tipo, itfs: Default::default() });
    if tipo >= 2 { let b = a.clone(); *a.th.lock().unwrap() = Some(std::thread::Builder::new().name(if tipo == 2 { "camada-audio" } else { "camada-mic" }.into()).spawn(move || if tipo == 2 { tocar(&b) } else { gravar(&b) }).unwrap()); }
    Box::into_raw(Box::new(Itf { vt: v![10; 0 => ok, 1 => ok, 2 => estado, 3 => interface, 4 => ok, 5 => ok, 6 => destruir, 7 => ok, 8 => ok, 9 => ok], p: Arc::into_raw(a) }))
}
unsafe extern "C" fn estado(_: *mut Itf, o: *mut U) -> U { *o = 2; 0 }
unsafe extern "C" fn interface(s: *mut Itf, id: usize, o: *mut usize) -> U {
    let a = &*(*s).p; let Some(k) = (0..5).find(|i| *(iid(*i) as *const usize) == id) else { return NAO };
    let t = match (a.tipo, k) { (0, 0) => v![15; 2 => tocador, 3 => gravador, 7 => mixagem],
        (2, 1) => v![12; 0 => set_play, 1 => get_play, 2 => duracao, 3 => posicao, 4 => ok, 5 => ok],
        (3, 4) => v![12; 0 => set_play, 1 => get_play, 2 => ok, 3 => posicao, 4 => ok, 5 => ok],
        (2 | 3, 2) => v![4; 0 => por, 1 => limpar, 2 => fila, 3 => registrar], (2 | 3, 3) => v![4; 0 => ok], _ => return NAO };
    let mut l = a.itfs.lock().unwrap(); let p = match l.iter().find(|e| e.0 == k) { Some(e) => e.1, None => { let p = Box::into_raw(Box::new(Itf { vt: t, p: (*s).p })) as usize; l.push((k, p)); p } }; *o = p; 0
}
unsafe extern "C" fn destruir(s: *mut Itf) {
    let o = Box::from_raw(s); let a = Arc::from_raw(o.p); a.fila.lock().unwrap().quit = true; a.cv.notify_all();
    if let Some(t) = a.th.lock().unwrap().take() { if t.thread().id() != std::thread::current().id() { let _ = t.join(); } }
    for (_, p) in a.itfs.lock().unwrap().drain(..) { drop(Box::from_raw(p as *mut Itf)) }
}
unsafe extern "C" fn mixagem(_: *mut Itf, o: *mut *mut Itf) -> U { *o = novo(1, Fmt::default(), 0); 0 }
unsafe extern "C" fn tocador(_: *mut Itf, o: *mut *mut Itf, src: *const [*const U; 2]) -> U {
    let Some((m, n)) = formato(*src) else { return NAO }; diz(&format!("tocador criado: {} Hz, {} canais, {n} buffers", m.rate, m.ch)); *o = novo(2, m, n); 0
}
unsafe extern "C" fn gravador(_: *mut Itf, o: *mut *mut Itf, _: usize, dst: *const [*const U; 2]) -> U {
    let Some((m, n)) = formato(*dst) else { return NAO }; diz(&format!("gravador criado: {} Hz, {} canais, {n} buffers", m.rate, m.ch)); *o = novo(3, m, n); 0
}
/// Fila de buffers + formato PCM -> (formato, quantidade de buffers).
unsafe fn formato([loc, f]: [*const U; 2]) -> Option<(Fmt, usize)> {
    if loc.is_null() || f.is_null() || *loc != 0x8000_07bd || !matches!(*f, 2 | 4) { return None }
    let (ch, rate, bits, rep) = (*f.add(1), *f.add(2) / 1000, *f.add(4), if *f == 4 { *f.add(7) } else { 0 });
    let pa = match (bits, rep) { (8, _) => 0, (16, _) => 3, (32, 3) => 5, (32, _) => 7, _ => return None };
    if ch == 0 || ch > 8 || rate == 0 { return None }
    Some((Fmt { pa, rate, ch: ch as u8, bytes: (bits / 8 * ch) as usize }, *loc.add(1) as usize))
}
unsafe extern "C" fn set_play(s: *mut Itf, e: U) -> U { let a = &*(*s).p; a.fila.lock().unwrap().estado = e; a.cv.notify_all(); 0 }
unsafe extern "C" fn get_play(s: *mut Itf, o: *mut U) -> U { *o = (*(*s).p).fila.lock().unwrap().estado; 0 }
unsafe extern "C" fn duracao(_: *mut Itf, o: *mut U) -> U { *o = !0; 0 }
unsafe extern "C" fn posicao(s: *mut Itf, o: *mut U) -> U { *o = (ENVIADOS.load(SeqCst) * 1000 / (*(*s).p).fmt.rate.max(1) as u64) as U; 0 }
unsafe extern "C" fn por(s: *mut Itf, b: usize, n: U) -> U { let a = &*(*s).p; if b == 0 || n == 0 { return 2 } let mut f = a.fila.lock().unwrap(); if f.q.len() >= a.max { return 7 } f.q.push_back((b, n as usize)); a.cv.notify_all(); 0 }
unsafe extern "C" fn limpar(s: *mut Itf) -> U { let mut f = (*(*s).p).fila.lock().unwrap(); f.q.clear(); f.vez += 1; 0 }
unsafe extern "C" fn fila(s: *mut Itf, o: *mut [U; 2]) -> U { let f = (*(*s).p).fila.lock().unwrap(); *o = [f.q.len() as U, f.i]; 0 }
unsafe extern "C" fn registrar(s: *mut Itf, cb: usize, ctx: usize) -> U { let mut f = (*(*s).p).fila.lock().unwrap(); f.cb = cb; f.ctx = ctx; f.i = 0; 0 }

/// Aviso no terminal e em dados/audio.log (recomeça a cada execução).
fn diz(t: &str) {
    eprintln!("[audio] {t}"); static N: AtomicU32 = AtomicU32::new(0); let Some(d) = crate::java::DIRS.get() else { return };
    let n = N.fetch_add(1, SeqCst); if n > 200 { return } let p = format!("{}/audio.log", d.data);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).write(true).append(n > 0).truncate(n == 0).open(p) { use std::io::Write; let _ = writeln!(f, "{t}"); }
}
// ---- org.fmod.AudioDevice: a saída que o FMOD usa quando não há AAudio nem baixa latência (no Android, um AudioTrack de 16 bits com escrita bloqueante)
struct Trilha { fmt: Fmt, saida: Option<Pulse>, vez: U, tentou: std::time::Instant, blocos: u64, som: bool }
unsafe impl Send for Trilha {}
static TRILHAS: Mutex<Vec<(usize, Arc<Mutex<Trilha>>)>> = Mutex::new(vec![]);
fn trilha(o: usize) -> Option<Arc<Mutex<Trilha>>> { TRILHAS.lock().unwrap().iter().find(|e| e.0 == o).map(|e| e.1.clone()) }
pub fn trilha_abrir(o: usize, canais: i64, rate: i64) -> bool {
    if !matches!(canais, 1 | 2 | 6 | 8) || !(4000..=192_000).contains(&rate) { diz(&format!("formato recusado: {rate} Hz, {canais} canais")); return false }
    trilha_fechar(o); let fmt = Fmt { pa: 3, rate: rate as U, ch: canais as u8, bytes: canais as usize * 2 }; let saida = unsafe { abrir(fmt) };
    diz(&format!("trilha aberta: {rate} Hz, {canais} canais, saída {}", if saida.is_some() { "PulseAudio/PipeWire" } else { "nenhuma (sem som)" }));
    TRILHAS.lock().unwrap().push((o, Arc::new(Mutex::new(Trilha { fmt, saida, vez: crate::som::VEZ.load(SeqCst), tentou: std::time::Instant::now(), blocos: 0, som: false })))); true
}
pub fn trilha_tocar(o: usize, dados: usize, n: i64) {
    let Some(t) = trilha(o) else { return }; let mut t = t.lock().unwrap(); let t = &mut *t;
    let mut d = match crate::jni::obj(dados).map(|a| a.k.lock().unwrap()).as_deref() { Some(crate::jni::K::Prim(v, 1)) => v[..(n.max(0) as usize).min(v.len())].to_vec(), _ => return };
    d.truncate(d.len() / t.fmt.bytes * t.fmt.bytes); if d.is_empty() { return }
    let pico = d.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]).unsigned_abs() as u32).max().unwrap_or(0); PICO.fetch_max(pico, SeqCst);
    t.blocos += 1; if t.blocos == 1 { diz(&format!("primeiro bloco: {} bytes", d.len())) } if pico > 0 && !t.som { t.som = true; diz("o jogo começou a mandar som") }
    crate::captura::som(o, 3, t.fmt.rate, t.fmt.ch, &d); if std::env::var_os("CAMADA_MUDO").is_some() { d.fill(0) }
    // a saída pode sumir (fone desligado, servidor reiniciado): tenta de novo a cada 2 s
    let vez = crate::som::VEZ.load(SeqCst); let trocou = t.vez != vez; if trocou { t.vez = vez; if let Some(p) = t.saida.take() { unsafe { (p.free)(p.h) } } }
    if t.saida.is_none() && (trocou || t.tentou.elapsed().as_secs() >= 2) { t.tentou = std::time::Instant::now(); t.saida = unsafe { abrir(t.fmt) }; if t.saida.is_some() { diz("saída recuperada") } }
    let mut e = 0; let foi = t.saida.as_ref().is_some_and(|p| unsafe { (p.write)(p.h, d.as_ptr() as _, d.len(), &mut e) } == 0);
    if !foi { if let Some(p) = t.saida.take() { diz(&format!("saída perdida (erro {e})")); unsafe { (p.free)(p.h) } } std::thread::sleep(std::time::Duration::from_micros((d.len() / t.fmt.bytes) as u64 * 1_000_000 / t.fmt.rate as u64)); }
    ENVIADOS.fetch_add((d.len() / t.fmt.bytes) as u64, SeqCst);
}
pub fn trilha_fechar(o: usize) {
    let t = { let mut l = TRILHAS.lock().unwrap(); l.iter().position(|e| e.0 == o).map(|i| l.remove(i).1) };
    if let Some(t) = t { let mut t = t.lock().unwrap(); if let Some(p) = t.saida.take() { unsafe { (p.free)(p.h) } } diz(&format!("trilha fechada após {} blocos", t.blocos)); }
}

struct Pulse { h: P, write: unsafe extern "C" fn(P, *const c_void, usize, *mut c_int) -> c_int, free: unsafe extern "C" fn(P) }
unsafe fn abrir(f: Fmt) -> Option<Pulse> { conectar(f, false) }
/// Com `mic`, a mesma estrutura serve à gravação: `write` passa a ser pa_simple_read, que tem os mesmos argumentos.
unsafe fn conectar(f: Fmt, mic: bool) -> Option<Pulse> {
    if cfg!(test) && std::env::var_os("CAMADA_TESTE_SOM").is_none() { return None }
    let l = dlopen(c"libpulse-simple.so.0".as_ptr(), 2); if l.is_null() { return None }
    let g = |n: &std::ffi::CStr| { let p = dlsym(l, n.as_ptr()); (!p.is_null()).then_some(p) };
    let new: unsafe extern "C" fn(S, S, c_int, S, S, *const [U; 3], P, *const [U; 5], *mut c_int) -> P = std::mem::transmute(g(c"pa_simple_new")?);
    let alvo = f.rate as usize * f.bytes * 60 / 1000; let mut e = 0;
    let mut abre = |onde: S| new(std::ptr::null(), c"Roblox (camada-android)".as_ptr(), 1 + mic as c_int, onde, if mic { c"microfone" } else { c"jogo" }.as_ptr(), &[f.pa as U, f.rate, f.ch as U], std::ptr::null_mut(), &[!0, if mic { !0 } else { alvo as U }, !0, !0, if mic { alvo as U / 3 } else { !0 }], &mut e);
    // o aparelho escolhido pode estar desligado: aí vale o padrão do sistema, em vez de ficar sem som
    let quer = crate::som::escolhido(mic); if quer.is_some() { crate::som::vigiar(mic) } let mut h = quer.as_ref().map_or(std::ptr::null_mut(), |q| abre(q.as_ptr())); if h.is_null() { if quer.is_some() { diz(if mic { "o microfone escolhido não está ligado: usando o do sistema" } else { "a saída escolhida não está ligada: usando a do sistema" }) } h = abre(std::ptr::null()) }
    if h.is_null() { return None }
    Some(Pulse { h, write: std::mem::transmute(g(if mic { c"pa_simple_read" } else { c"pa_simple_write" })?), free: std::mem::transmute(g(c"pa_simple_free")?) })
}
fn tocar(a: &Alvo) {
    let mudo = std::env::var_os("CAMADA_MUDO").is_some(); let mut saida: Option<Pulse> = None; let mut tentou: Option<std::time::Instant> = None; let mut onde = crate::som::VEZ.load(SeqCst);
    loop {
        // copia dentro da trava: depois de esvaziar a fila o motor pode liberar o bloco
        let (d, vez) = { let mut f = a.fila.lock().unwrap(); while !f.quit && (f.estado != 3 || f.q.is_empty()) { f = a.cv.wait(f).unwrap(); } if f.quit { break } let (b, n) = f.q[0]; (unsafe { std::slice::from_raw_parts(b as *const u8, n) }.to_vec(), f.vez) }; let (d, n) = (&d[..], d.len());
        // a saída pode sumir (fone desligado, servidor reiniciado): tenta de novo a cada 2 s
        let ja = crate::som::VEZ.load(SeqCst); let trocou = onde != ja; if trocou { onde = ja; if let Some(p) = saida.take() { unsafe { (p.free)(p.h) } } }
        if saida.is_none() && (trocou || tentou.is_none_or(|t| t.elapsed().as_secs() >= 2)) { saida = unsafe { abrir(a.fmt) }; let volta = tentou.replace(std::time::Instant::now()).is_some();
            match (saida.is_some(), volta) { (true, false) => diz("saída: PulseAudio/PipeWire"), (true, true) => diz(if trocou { "saída trocada" } else { "saída recuperada" }), (false, false) => diz("saída: nenhuma (sem som)"), _ => {} } }
        if a.fmt.pa == 3 { PICO.fetch_max(d.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]).unsigned_abs() as u32).max().unwrap_or(0), SeqCst); }
        if a.fmt.pa == 5 { PICO.fetch_max(d.chunks_exact(4).map(|c| (f32::from_le_bytes(c.try_into().unwrap()).abs() * 32767.0) as u32).max().unwrap_or(0), SeqCst); }
        crate::captura::som(a as *const Alvo as usize, a.fmt.pa, a.fmt.rate, a.fmt.ch, d); let mut e = 0; let zero; let d = if mudo { zero = vec![0u8; n]; &zero[..] } else { d };
        let foi = saida.as_ref().is_some_and(|p| unsafe { (p.write)(p.h, d.as_ptr() as _, n, &mut e) } == 0);
        if !foi { if let Some(p) = saida.take() { diz(&format!("saída perdida (erro {e})")); unsafe { (p.free)(p.h) } } std::thread::sleep(std::time::Duration::from_micros((n / a.fmt.bytes) as u64 * 1_000_000 / a.fmt.rate as u64)); }
        ENVIADOS.fetch_add((n / a.fmt.bytes) as u64, SeqCst);
        let (cb, ctx) = { let mut f = a.fila.lock().unwrap(); if f.quit { break } if f.vez != vez { continue } f.q.pop_front(); f.i = f.i.wrapping_add(1); (f.cb, f.ctx) };
        if cb != 0 { let i = a.itfs.lock().unwrap().iter().find(|e| e.0 == 2).map_or(0, |e| e.1); let g: unsafe extern "C" fn(usize, usize) = unsafe { std::mem::transmute(cb) }; unsafe { g(i, ctx) } }
    }
    if let Some(p) = saida { unsafe { (p.free)(p.h) } }
}
/// Mudado pelo launcher com o jogo aberto: 1 ligado, 2 desligado, 0 vale o ajuste de quando abriu.
pub static MUDO: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
/// CAMADA_MICROFONE=0 desliga; o jogo recebe silêncio.
pub fn microfone() -> bool { match MUDO.load(SeqCst) { 1 => return true, 2 => return false, _ => {} } std::env::var("CAMADA_MICROFONE").map_or(true, |v| v != "0") }
/// O microfone só fica aberto enquanto o motor está gravando.
fn gravar(a: &Alvo) {
    let mut ent: Option<Pulse> = None; let mut tentou: Option<std::time::Instant> = None; let mut onde = crate::som::VEZ.load(SeqCst); let fecha = |e: &mut Option<Pulse>, t: &mut Option<std::time::Instant>| if t.take().is_some() { if let Some(p) = e.take() { unsafe { (p.free)(p.h) } } diz("microfone fechado") };
    loop {
        let (n, vez) = { let mut f = a.fila.lock().unwrap(); while !f.quit && (f.estado != 3 || f.q.is_empty()) { if f.estado != 3 && tentou.is_some() { drop(f); fecha(&mut ent, &mut tentou); f = a.fila.lock().unwrap(); continue } f = a.cv.wait(f).unwrap(); } if f.quit { break } (f.q[0].1, f.vez) }; let mut d = vec![0u8; n];
        let ja = crate::som::VEZ.load(SeqCst); let trocou = onde != ja; if trocou { onde = ja; if let Some(p) = ent.take() { unsafe { (p.free)(p.h) } } }
        if ent.is_none() && (trocou || tentou.is_none_or(|t| t.elapsed().as_secs() >= 2)) { if microfone() { ent = unsafe { conectar(a.fmt, true) } } let volta = tentou.replace(std::time::Instant::now()).is_some();
            match (ent.is_some(), volta) { (true, false) => diz("microfone aberto"), (true, true) => diz("microfone recuperado"), (false, false) => diz("microfone indisponível ou desligado: enviando silêncio"), _ => {} } }
        let mut e = 0; let foi = ent.as_ref().is_some_and(|p| unsafe { (p.write)(p.h, d.as_mut_ptr() as _, n, &mut e) } == 0);
        if !foi { d.fill(if a.fmt.pa == 0 { 128 } else { 0 }); if let Some(p) = ent.take() { diz(&format!("microfone perdido (erro {e})")); unsafe { (p.free)(p.h) } } std::thread::sleep(std::time::Duration::from_micros((n / a.fmt.bytes) as u64 * 1_000_000 / a.fmt.rate as u64)); }
        // limpar a fila no meio da leitura (parada) descarta o bloco
        let (cb, ctx) = { let mut f = a.fila.lock().unwrap(); if f.quit { break } if f.vez != vez { continue } let Some((b, _)) = f.q.pop_front() else { continue }; unsafe { std::ptr::copy_nonoverlapping(d.as_ptr(), b as *mut u8, n) } f.i = f.i.wrapping_add(1); (f.cb, f.ctx) };
        if cb != 0 { let i = a.itfs.lock().unwrap().iter().find(|e| e.0 == 2).map_or(0, |e| e.1); let g: unsafe extern "C" fn(usize, usize) = unsafe { std::mem::transmute(cb) }; unsafe { g(i, ctx) } }
    }
    fecha(&mut ent, &mut tentou);
}
/// --testar-microfone: ouve 1 s e mostra só o volume; nada é guardado.
pub unsafe fn testar_microfone() { let f = Fmt { pa: 3, rate: 48000, ch: 1, bytes: 2 }; let Some(p) = conectar(f, true) else { println!("Nenhum microfone encontrado."); return }; let mut b = vec![0i16; 48000]; let mut e = 0; let r = (p.write)(p.h, b.as_mut_ptr() as _, 96000, &mut e); (p.free)(p.h); println!("{}", volume(r == 0, b.iter().map(|x| x.unsigned_abs()).max().unwrap_or(0))) }
fn volume(lido: bool, maior: u16) -> String { if !lido { "O microfone não respondeu.".into() } else if maior < 100 { "O microfone abriu, mas só chegou silêncio. Veja se ele está mudo no sistema.".into() } else { format!("O microfone funciona: volume de até {}%.", (maior as u32 * 100 / 32768).max(1)) } }
unsafe extern "C" fn criar(o: *mut *mut Itf) -> U { *o = novo(0, Fmt::default(), 0); diz("motor OpenSL ES criado"); 0 }
pub fn get(n: &str) -> Option<usize> { if n == "slCreateEngine" { return Some(criar as *const () as usize) } N.iter().position(|x| *x == n).map(iid) }

/// Toca um tom de 1 s pelo mesmo caminho do jogo (diagnóstico: --testar-audio).
pub unsafe fn testar() {
    let p = novo(2, Fmt { pa: 3, rate: 48000, ch: 2, bytes: 4 }, 4); let (mut q, mut y) = (0usize, 0usize); interface(p, *(iid(2) as *const usize), &mut q); interface(p, *(iid(1) as *const usize), &mut y);
    let b: Vec<i16> = (0..48000).flat_map(|i| { let v = ((i as f32 * 440.0 * std::f32::consts::TAU / 48000.0).sin() * 3000.0) as i16; [v, v] }).collect();
    let t = std::time::Instant::now(); for c in b.chunks(24000) { por(q as *mut Itf, c.as_ptr() as usize, c.len() as U * 2); } set_play(y as *mut Itf, 3);
    while !(*(*p).p).fila.lock().unwrap().q.is_empty() && t.elapsed().as_secs() < 5 { std::thread::sleep(std::time::Duration::from_millis(10)) }
    destruir(p); println!("[áudio] OpenSL ES: {} quadros em {:?}, pico {}", ENVIADOS.swap(0, SeqCst), t.elapsed(), PICO.swap(0, SeqCst));
    let t = std::time::Instant::now(); // pela tabela JNI, exatamente como o motor chama
    crate::jni::init(); let e = crate::jni::env(); macro_rules! j { ($i:expr, ($($t:ty),*) -> $r:ty) => { std::mem::transmute::<usize, unsafe extern "C" fn(P $(, $t)*) -> $r>(*(*(e as *const *const usize)).add($i)) } }
    let c = j!(6, (S) -> usize)(e, c"org/fmod/AudioDevice".as_ptr()); let id = |n: &std::ffi::CStr, s: &std::ffi::CStr| j!(33, (usize, S, S) -> usize)(e, c, n.as_ptr(), s.as_ptr()); let o = j!(27, (usize) -> usize)(e, c);
    let f: unsafe extern "C" fn(P, usize, usize, ...) -> u8 = std::mem::transmute(*(*(e as *const *const usize)).add(37)); let g: unsafe extern "C" fn(P, usize, usize, ...) = std::mem::transmute(*(*(e as *const *const usize)).add(61));
    let abriu = f(e, o, id(c"init", c"(IIII)Z"), 2 as c_int, 48000 as c_int, 1024 as c_int, 4 as c_int); let a = j!(176, (c_int) -> usize)(e, 4096); let w = id(c"write", c"([BI)V");
    for c in b.chunks(2048) { j!(208, (usize, c_int, c_int, *const i16) -> ())(e, a, 0, c.len() as c_int * 2, c.as_ptr()); g(e, o, w, a, c.len() as c_int * 2); } g(e, o, id(c"close", c"()V"));
    println!("[áudio] AudioDevice: abriu={abriu}, {} quadros em {:?}, pico {}", ENVIADOS.load(SeqCst), t.elapsed(), PICO.load(SeqCst));
}
#[cfg(test)] mod t { use super::*;
    static VOLTAS: AtomicU32 = AtomicU32::new(0); static BUF: [i16; 480] = [1000; 480];
    unsafe extern "C" fn cb(q: usize, ctx: usize) { assert_eq!(ctx, 7); if VOLTAS.fetch_add(1, SeqCst) < 8 { let q = q as *mut Itf; let f: unsafe extern "C" fn(*mut Itf, usize, U) -> U = std::mem::transmute(*(*q).vt); assert_eq!(f(q, BUF.as_ptr() as usize, 960), 0); } }
    /// CAMADA_TESTE_SOM=aparelho: toca 20 s e troca para ele depois de 3 s; quem confere é o servidor de som (pactl).
    #[test] fn troca_de_saida() { let Ok(q) = std::env::var("CAMADA_TESTE_SOM") else { return }; let t = std::time::Instant::now(); assert!(trilha_abrir(77, 2, 48000)); let b = crate::jni::bytes(&[0; 4096]); let mut foi = false; while t.elapsed().as_secs() < 20 { trilha_tocar(77, b, 4096); if !foi && t.elapsed().as_secs() >= 3 { foi = true; crate::som::trocar(false, &q) } } trilha_fechar(77) }
    // chamado pelo teste seguinte: os dois somam no mesmo contador de quadros
    fn audio_device() {
        assert!(!trilha_abrir(9, 3, 48000) && !trilha_abrir(9, 2, 0)); assert!(trilha_abrir(9, 2, 48000)); assert!(trilha_abrir(9, 1, 44100)); assert_eq!(TRILHAS.lock().unwrap().len(), 1);
        for n in [0, -1, 1, 4, 999] { trilha_tocar(9, crate::jni::bytes(&[0; 4]), n) } trilha_tocar(9, 0, 4); trilha_tocar(8, 0, 4);
        assert_eq!(trilha(9).unwrap().lock().unwrap().blocos, 2); trilha_fechar(9); trilha_fechar(9); trilha_tocar(9, 0, 4); assert!(trilha(9).is_none());
    }
    /// Percorre o caminho do FMOD: motor -> mixagem -> tocador -> fila -> retorno de chamada -> destruição.
    #[test] fn fila_de_audio() { unsafe {
        macro_rules! m { ($o:expr, $i:expr, ($($t:ty),*) $(, $a:expr)*) => {{ let f: unsafe extern "C" fn(*mut Itf $(, $t)*) -> U = std::mem::transmute(*(*$o).vt.add($i)); f($o $(, $a)*) }} }
        let id = |n: &str| *(get(n).unwrap() as *const usize); let mut e = std::ptr::null_mut(); assert_eq!(criar(&mut e), 0);
        let mut g: *mut Itf = std::ptr::null_mut(); assert_eq!(m!(e, 3, (usize, *mut *mut Itf), id("SL_IID_ENGINE"), &mut g), 0);
        let mut p: *mut Itf = std::ptr::null_mut(); let loc = [0x8000_07bdu32, 2]; let f = [2u32, 2, 48_000_000, 16, 16, 3, 2];
        assert_eq!(m!(g, 2, (*mut *mut Itf, *const [*const U; 2]), &mut p, &[loc.as_ptr(), f.as_ptr()]), 0);
        // microfone: sem servidor de som nos testes, chega silêncio no ritmo certo e a parada interrompe
        static V: AtomicU32 = AtomicU32::new(0); unsafe extern "C" fn mic(_: usize, c: usize) { V.fetch_add(c as u32, SeqCst); } let mut b = [7i16; 480]; let mut r: *mut Itf = std::ptr::null_mut(); let fm = [2u32, 1, 48_000_000, 16, 16, 4, 2];
        assert_eq!(m!(g, 3, (*mut *mut Itf, usize, *const [*const U; 2]), &mut r, 0, &[loc.as_ptr(), fm.as_ptr()]), 0); let (mut rq, mut rr): (*mut Itf, *mut Itf) = (std::ptr::null_mut(), std::ptr::null_mut());
        assert_eq!((m!(r, 3, (usize, *mut *mut Itf), id("SL_IID_ANDROIDSIMPLEBUFFERQUEUE"), &mut rq), m!(r, 3, (usize, *mut *mut Itf), id("SL_IID_RECORD"), &mut rr), m!(r, 3, (usize, *mut *mut Itf), id("SL_IID_PLAY"), &mut rr.clone())), (0, 0, NAO));
        m!(rq, 3, (usize, usize), mic as *const () as usize, 1); m!(rq, 0, (usize, U), b.as_mut_ptr() as usize, 960); std::thread::sleep(std::time::Duration::from_millis(30)); assert_eq!(V.load(SeqCst), 0); // só grava quando mandam
        m!(rr, 0, (U), 3); std::thread::sleep(std::time::Duration::from_millis(100)); assert_eq!((V.load(SeqCst), b), (1, [0; 480])); m!(rr, 0, (U), 1); destruir(r);
        let (mut q, mut y): (*mut Itf, *mut Itf) = (std::ptr::null_mut(), std::ptr::null_mut());
        assert_eq!(m!(p, 3, (usize, *mut *mut Itf), id("SL_IID_ANDROIDSIMPLEBUFFERQUEUE"), &mut q), 0); assert_eq!(m!(p, 3, (usize, *mut *mut Itf), id("SL_IID_PLAY"), &mut y), 0);
        m!(q, 3, (usize, usize), cb as *const () as usize, 7);
        for r in [0, 0, 7] { assert_eq!(m!(q, 0, (usize, U), BUF.as_ptr() as usize, 960), r); }
        std::thread::sleep(std::time::Duration::from_millis(30)); assert_eq!(VOLTAS.load(SeqCst), 0); // parado não toca
        m!(y, 0, (U), 3); std::thread::sleep(std::time::Duration::from_millis(300));
        assert_eq!((VOLTAS.load(SeqCst), ENVIADOS.load(SeqCst), PICO.load(SeqCst)), (10, 2400, 1000)); destruir(p); destruir(e); audio_device(); limpar_no_meio();
    } }
    /// Esvaziar a fila no meio de um bloco e pôr outro, no mesmo endereço: o novo toca inteiro e só ele avisa.
    unsafe fn limpar_no_meio() { ENVIADOS.store(0, SeqCst); static N: AtomicU32 = AtomicU32::new(0); unsafe extern "C" fn cb(_: usize, _: usize) { N.fetch_add(1, SeqCst); }
        let p = novo(2, Fmt { pa: 3, rate: 48000, ch: 2, bytes: 4 }, 4); let (mut q, mut y) = (0usize, 0usize); interface(p, *(iid(2) as *const usize), &mut q); interface(p, *(iid(1) as *const usize), &mut y); let (q, y) = (q as *mut Itf, y as *mut Itf); registrar(q, cb as *const () as usize, 0);
        let b = vec![1i16; 9600]; por(q, b.as_ptr() as usize, 19200); set_play(y, 3); std::thread::sleep(std::time::Duration::from_millis(40)); limpar(q); por(q, b.as_ptr() as usize, 19200); std::thread::sleep(std::time::Duration::from_millis(400));
        assert_eq!((ENVIADOS.load(SeqCst), N.load(SeqCst), (*(*p).p).fila.lock().unwrap().q.len()), (9600, 1, 0)); destruir(p); } }
