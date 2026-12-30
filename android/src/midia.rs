//! AMediaCodec and AMediaFormat: the engine asks the system for the video and sound formats it doesn't carry itself (H.264, H.265 and AAC), for VideoFrame and for the clips it records.
//! The system's ffmpeg does the decoding and encoding, in a separate process: a malformed video only takes that process down. Without ffmpeg the requests are refused, as on a device without the format.
//! VP8, VP9, AV1 and Opus stay refused on purpose: the engine is expected to decode those itself, without the extra process.
use crate::c::*;
use std::{collections::VecDeque, ffi::{CStr, CString}, io::{Read, Write}, process::{Child, Command, Stdio}, sync::{mpsc, Arc, Condvar, Mutex}, time::{Duration, Instant}};
const OK: c_int = 0; const DESCONHECIDO: c_int = -10000; const INVALIDO: c_int = -10004; const OPERACAO: c_int = -10005;
const CONFIG: u32 = 2; const FIM: u32 = 4; const CHAVE: u32 = 1; const NV12: i32 = 21; const N: usize = 8;

// ---- AMediaFormat
#[derive(Clone, Debug, PartialEq)] enum V { I(i32), F(f32), T(CString), B(Vec<u8>) }
#[derive(Default)] pub struct Formato { m: Vec<(String, V)>, txt: Option<CString> }
impl Formato {
    fn por(&mut self, k: &str, v: V) { self.m.retain(|x| x.0 != k); self.m.push((k.into(), v)) }
    fn get(&self, k: &str) -> Option<&V> { self.m.iter().find(|x| x.0 == k).map(|x| &x.1) }
    fn i(&self, k: &str) -> Option<i32> { match self.get(k)? { V::I(i) => Some(*i), V::F(f) => Some(*f as i32), _ => None } }
    fn b(&self, k: &str) -> &[u8] { if let Some(V::B(b)) = self.get(k) { b } else { &[] } }
}
unsafe extern "C" fn f_novo() -> *mut Formato { Box::into_raw(Box::default()) }
unsafe extern "C" fn f_apaga(f: *mut Formato) -> c_int { if !f.is_null() { drop(Box::from_raw(f)) } OK }
unsafe extern "C" fn f_int(f: *mut Formato, k: S, v: i32) { if let Some(f) = f.as_mut() { f.por(&txt(k), V::I(v)) } }
unsafe extern "C" fn f_float(f: *mut Formato, k: S, v: f32) { if let Some(f) = f.as_mut() { f.por(&txt(k), V::F(v)) } }
unsafe extern "C" fn f_str(f: *mut Formato, k: S, v: S) { if let (Some(f), false) = (f.as_mut(), v.is_null()) { f.por(&txt(k), V::T(CStr::from_ptr(v).into())) } }
unsafe extern "C" fn f_buf(f: *mut Formato, k: S, d: *const u8, n: usize) { if let Some(f) = f.as_mut() { f.por(&txt(k), V::B(if d.is_null() { vec![] } else { std::slice::from_raw_parts(d, n).to_vec() })) } }
unsafe extern "C" fn f_le_int(f: *const Formato, k: S, o: *mut i32) -> u8 { match f.as_ref().and_then(|f| f.i(&txt(k))) { Some(v) if !o.is_null() => { *o = v; 1 } _ => 0 } }
unsafe extern "C" fn f_le_buf(f: *const Formato, k: S, d: *mut *const u8, n: *mut usize) -> u8 { match f.as_ref().and_then(|f| f.get(&txt(k))) { Some(V::B(b)) if !d.is_null() && !n.is_null() => { *d = b.as_ptr(); *n = b.len(); 1 } _ => 0 } }
unsafe extern "C" fn f_texto(f: *mut Formato) -> S { let Some(f) = f.as_mut() else { return std::ptr::null() }; let t = f.m.iter().map(|(k, v)| match v { V::I(i) => format!("{k}={i}"), V::F(x) => format!("{k}={x}"), V::T(t) => format!("{k}={}", t.to_string_lossy()), V::B(b) => format!("{k}={} bytes", b.len()) }).collect::<Vec<_>>().join(", "); f.txt = CString::new(t).ok(); f.txt.as_ref().map_or(std::ptr::null(), |t| t.as_ptr()) }
/// Each AMEDIAFORMAT_KEY_* is a variable that holds the address of the text.
#[allow(dead_code)] struct Chave(S); unsafe impl Sync for Chave {}
macro_rules! chaves { ($($n:literal $v:literal),*) => { fn chave(n: &str) -> Option<usize> { match n { $($n => { static K: Chave = Chave($v.as_ptr()); Some(&K as *const Chave as usize) })* _ => None } } } }
chaves! { "BIT_RATE" c"bitrate", "CHANNEL_COUNT" c"channel-count", "COLOR_FORMAT" c"color-format", "FRAME_RATE" c"frame-rate", "HEIGHT" c"height", "I_FRAME_INTERVAL" c"i-frame-interval", "MIME" c"mime", "SAMPLE_RATE" c"sample-rate", "STRIDE" c"stride", "WIDTH" c"width", "SLICE_HEIGHT" c"slice-height", "DURATION" c"durationUs", "MAX_INPUT_SIZE" c"max-input-size", "AAC_PROFILE" c"aac-profile", "BITRATE_MODE" c"bitrate-mode" }

// ---- AMediaCodec
#[derive(Clone, Copy, PartialEq, Debug)] enum Tipo { H264, H265, Aac }
struct Saida { d: Vec<u8>, pts: i64, marcas: u32 }
#[derive(Default)] struct Fila { /* inputs the engine may fill */ livres: Vec<usize>, prontas: VecDeque<Saida>, /* held by the engine */ usadas: Vec<Option<Saida>>, pts: Vec<i64>, novo: Option<Vec<(String, V)>>, formato: Vec<(String, V)>, vivo: bool, /* pictures from the surface that ffmpeg hasn't taken yet */ voo: usize }
struct Trab { fila: Mutex<Fila>, cv: Condvar }
struct Ativo { t: Arc<Trab>, tx: Option<mpsc::Sender<(usize, Vec<u8>)>>, p: Child, th: Vec<std::thread::JoinHandle<()>> }
pub struct Codec { tipo: Tipo, dec: bool, cfg: Option<Formato>, a: Option<Ativo>, ent: Vec<Vec<u8>>, sup: Option<(usize, Arc<Entrada>)> }
fn tem_ffmpeg() -> bool { static T: std::sync::OnceLock<bool> = std::sync::OnceLock::new(); *T.get_or_init(|| crate::ajustes::ligado("CAMADA_VIDEO", true) && std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join("ffmpeg").is_file()))) }
/// One picture out for each picture in. The option changed its name in ffmpeg 5.1.
pub fn ritmo() -> &'static str { static R: std::sync::OnceLock<bool> = std::sync::OnceLock::new(); if *R.get_or_init(|| Command::new("ffmpeg").arg("-version").stdin(Stdio::null()).output().is_ok_and(|o| antigo(&String::from_utf8_lossy(&o.stdout)))) { "-vsync" } else { "-fps_mode" } }
fn antigo(t: &str) -> bool { let v = t.strip_prefix("ffmpeg version ").unwrap_or("").trim_start_matches('n'); let mut p = v.split(|c: char| !c.is_ascii_digit()).map(|x| x.parse::<u32>().ok()); match (p.next().flatten(), p.next().flatten()) { (Some(a), b) if v.contains('.') => (a, b.unwrap_or(0)) < (5, 1), _ => false } }
fn novo(mime: S, dec: bool) -> *mut Codec { let m = unsafe { txt(mime) }; let tipo = match m.as_str() { "video/avc" => Tipo::H264, "video/hevc" if dec => Tipo::H265, "audio/mp4a-latm" => Tipo::Aac, _ => return std::ptr::null_mut() }; if !tem_ffmpeg() || (!dec && tipo == Tipo::H264 && crate::captura::codec().is_none()) { return std::ptr::null_mut() }
    println!("[video] {} {m}", if dec { "decoding" } else { "encoding" }); Box::into_raw(Box::new(Codec { tipo, dec, cfg: None, a: None, ent: vec![], sup: None })) }
unsafe extern "C" fn c_dec(m: S) -> *mut Codec { novo(m, true) }
unsafe extern "C" fn c_enc(m: S) -> *mut Codec { novo(m, false) }
unsafe extern "C" fn c_nome(_: S) -> *mut Codec { std::ptr::null_mut() }
/// With a surface the frame would go straight to the graphics card. Only plain memory is offered here, and the engine has to hear that now.
unsafe extern "C" fn c_configura(c: *mut Codec, f: *const Formato, sup: P, _: P, marcas: u32) -> c_int { let (Some(c), Some(f)) = (c.as_mut(), f.as_ref()) else { return INVALIDO }; if !sup.is_null() || (marcas & 1 != 0) == c.dec { return INVALIDO } let n = Formato { m: f.m.clone(), txt: None };
    let bom = if c.tipo == Tipo::Aac { n.i("sample-rate").is_some_and(|r| (8000..=96000).contains(&r)) && n.i("channel-count").is_some_and(|k| (1..=8).contains(&k)) } else { [n.i("width"), n.i("height")].iter().all(|x| x.is_some_and(|x| (2..=8192).contains(&x))) }; if !bom { return INVALIDO } c.cfg = Some(n); OK }
/// The encoder's window. The engine draws on it with Vulkan (see `superficie`) instead of filling input buffers.
struct Entrada { w: u32, h: u32, liga: Mutex<Option<(mpsc::Sender<(usize, Vec<u8>)>, Arc<Trab>)>> }
static JANELAS: Mutex<Vec<(usize, Arc<Entrada>)>> = Mutex::new(vec![]);
/// Number of a picture that didn't come in one of the input buffers.
const DA_JANELA: usize = usize::MAX;
fn entrada(j: usize) -> Option<Arc<Entrada>> { JANELAS.lock().unwrap().iter().find(|x| x.0 == j).map(|x| x.1.clone()) }
/// Size of an encoder's window; None for any other window.
pub fn janela(j: usize) -> Option<(u32, u32)> { entrada(j).map(|e| (e.w, e.h)) }
/// A picture drawn on the window, 4 bytes per pixel. If ffmpeg falls behind, pictures are skipped: the game doesn't wait.
pub fn quadro(j: usize, bgr: bool, d: &[u8], pts: i64) { let Some(e) = entrada(j) else { return }; let g = e.liga.lock().unwrap(); let Some((tx, t)) = g.as_ref() else { return }; { let mut f = t.fila.lock().unwrap(); if !f.vivo || f.voo >= N { return } f.voo += 1; f.pts.push(pts) } let mut d = d.to_vec(); if bgr { for p in d.chunks_exact_mut(4) { p.swap(0, 2) } } let _ = tx.send((DA_JANELA, d)); }
unsafe extern "C" fn c_superficie(c: *mut Codec, o: *mut *const crate::android::Win) -> c_int { let Some(c) = c.as_mut() else { return INVALIDO }; if o.is_null() { return INVALIDO } *o = std::ptr::null(); let Some(f) = c.cfg.as_ref().filter(|_| !c.dec && c.tipo == Tipo::H264 && c.a.is_none() && c.sup.is_none()) else { return OPERACAO };
    if !crate::vulkan::fora() { eprintln!("[video] recording inside Roblox needs Vulkan with VK_EXT_headless_surface"); return DESCONHECIDO } let (w, h) = (f.i("width").unwrap_or(0), f.i("height").unwrap_or(0));
    // stays in memory on purpose (12 bytes): the engine may still hold the window after the encoder is gone
    let j: &'static crate::android::Win = Box::leak(Box::new(crate::android::Win { xid: 0.into(), w: w.into(), h: h.into() })); let (k, e) = (j as *const _ as usize, Arc::new(Entrada { w: w as u32, h: h as u32, liga: Mutex::new(None) })); JANELAS.lock().unwrap().push((k, e.clone())); c.sup = Some((k, e)); *o = j; OK }
/// End of the recording: what the card is still copying goes in first.
unsafe extern "C" fn c_fim(c: *mut Codec) -> c_int { let Some(c) = c.as_mut() else { return INVALIDO }; let (Some((j, e)), Some(a)) = (c.sup.as_ref(), c.a.as_mut()) else { return OPERACAO }; crate::superficie::terminar(*j); *e.liga.lock().unwrap() = None; a.tx = None; OK }
unsafe extern "C" fn c_comeca(c: *mut Codec) -> c_int { let Some(c) = c.as_mut() else { return INVALIDO }; c.comeca().map_or_else(|e| { eprintln!("[video] {e}"); DESCONHECIDO }, |_| OK) }
unsafe extern "C" fn c_para(c: *mut Codec) -> c_int { let Some(c) = c.as_mut() else { return INVALIDO }; c.para(); OK }
unsafe extern "C" fn c_apaga(c: *mut Codec) -> c_int { if !c.is_null() { let mut c = Box::from_raw(c); c.para(); if let Some((j, _)) = &c.sup { JANELAS.lock().unwrap().retain(|x| x.0 != *j) } } OK }
/// Drops what is in flight (seeking): the process starts over with the same header.
unsafe extern "C" fn c_limpa(c: *mut Codec) -> c_int { let Some(c) = c.as_mut() else { return INVALIDO }; if c.a.is_none() { return OPERACAO } c.para(); c_comeca(c) }
fn espera<T>(t: &Trab, us: i64, mut f: impl FnMut(&mut Fila) -> Option<T>) -> Option<T> { let ate = (us >= 0).then(|| Instant::now() + Duration::from_micros(us as u64)); let mut g = t.fila.lock().unwrap(); loop { if let Some(r) = f(&mut g) { return Some(r) } if !g.vivo { return None } g = match ate { None => t.cv.wait(g).unwrap(), Some(a) => { let r = a.saturating_duration_since(Instant::now()); if r.is_zero() { return None } t.cv.wait_timeout(g, r).unwrap().0 } } } }
unsafe extern "C" fn c_pega_ent(c: *mut Codec, us: i64) -> isize { let Some(a) = c.as_ref().and_then(|c| c.a.as_ref()) else { return OPERACAO as isize }; espera(&a.t, us, |f| f.livres.pop()).map_or(-1, |i| i as isize) }
unsafe extern "C" fn c_ent(c: *mut Codec, i: usize, n: *mut usize) -> *mut u8 { let Some(b) = c.as_mut().and_then(|c| c.ent.get_mut(i)) else { return std::ptr::null_mut() }; if !n.is_null() { *n = b.len() } b.as_mut_ptr() }
unsafe extern "C" fn c_por(c: *mut Codec, i: usize, ini: i64, n: usize, pts: u64, marcas: u32) -> c_int { let Some(c) = c.as_mut() else { return INVALIDO }; let (tipo, dec) = (c.tipo, c.dec); let Some(d) = c.ent.get(i).and_then(|b| b.get(ini as usize..(ini as usize).checked_add(n)?)) else { return INVALIDO }; let Some(a) = c.a.as_mut() else { return OPERACAO };
    if n > 0 { let adts; let d = if dec && tipo == Tipo::Aac && marcas & CONFIG == 0 { adts = c.cfg.as_ref().map(|f| cabecalho_aac(f, d.len())).unwrap_or_default(); [&adts[..], d].concat() } else if tipo == Tipo::Aac && marcas & CONFIG != 0 { vec![] } else { d.to_vec() };
        // the timestamp goes in before the data, because the answer may come right away
        if marcas & CONFIG == 0 { a.t.fila.lock().unwrap().pts.push(pts as i64) } let foi = a.tx.as_ref().is_some_and(|t| t.send((i, d)).is_ok()); if !foi { return OPERACAO } } else { let mut f = a.t.fila.lock().unwrap(); f.livres.push(i); a.t.cv.notify_all() }
    // no more input: ffmpeg lets go of what is left and ends
    if marcas & FIM != 0 { a.tx = None } OK }
/// -2: the output format became known; -1: nothing yet.
unsafe extern "C" fn c_pega_sai(c: *mut Codec, info: *mut Info, us: i64) -> isize { let Some(a) = c.as_ref().and_then(|c| c.a.as_ref()) else { return OPERACAO as isize }; if info.is_null() { return INVALIDO as isize }
    espera(&a.t, us, |f| { if let Some(n) = f.novo.take() { f.formato = n; return Some(-2) } let k = f.usadas.iter().position(|u| u.is_none())?; let s = f.prontas.pop_front()?; unsafe { *info = Info { ini: 0, n: s.d.len() as i32, pts: s.pts, marcas: s.marcas } } f.usadas[k] = Some(s); a.t.cv.notify_all(); Some(k as isize) }).unwrap_or(-1) }
#[repr(C)] #[derive(Default, Debug)] struct Info { ini: i32, n: i32, pts: i64, marcas: u32 }
unsafe extern "C" fn c_sai(c: *mut Codec, i: usize, n: *mut usize) -> *mut u8 { let Some(a) = c.as_ref().and_then(|c| c.a.as_ref()) else { return std::ptr::null_mut() }; let mut f = a.t.fila.lock().unwrap(); let Some(Some(s)) = f.usadas.get_mut(i) else { return std::ptr::null_mut() }; if !n.is_null() { *n = s.d.len() } s.d.as_mut_ptr() }
unsafe extern "C" fn c_solta(c: *mut Codec, i: usize, _: u8) -> c_int { let Some(a) = c.as_ref().and_then(|c| c.a.as_ref()) else { return OPERACAO }; let mut f = a.t.fila.lock().unwrap(); match f.usadas.get_mut(i) { Some(u) if u.is_some() => { *u = None; a.t.cv.notify_all(); OK } _ => INVALIDO } }
unsafe extern "C" fn c_formato(c: *mut Codec) -> *mut Formato { let m = c.as_ref().and_then(|c| c.a.as_ref()).map(|a| a.t.fila.lock().unwrap().formato.clone()).unwrap_or_default(); Box::into_raw(Box::new(Formato { m, txt: None })) }

const HZ: [i32; 13] = [96000, 88200, 64000, 48000, 44100, 32000, 24000, 22050, 16000, 12000, 11025, 8000, 7350];
fn hz(r: i32) -> usize { HZ.iter().position(|h| *h == r).unwrap_or(4) }
/// A raw AAC frame says nothing about rate or channels; the ADTS header does. They come from csd-0 (AudioSpecificConfig) or, without it, from the format.
fn cabecalho_aac(f: &Formato, n: usize) -> [u8; 7] { let c = f.b("csd-0"); let (obj, sr, ch) = if c.len() >= 2 && c[0] >> 3 != 31 && (c[0] & 7) << 1 | c[1] >> 7 != 15 { (c[0] >> 3, ((c[0] & 7) << 1 | c[1] >> 7) as usize, c[1] >> 3 & 15) } else { (2, hz(f.i("sample-rate").unwrap_or(44100)), f.i("channel-count").unwrap_or(2) as u8) };
    // ADTS only knows the first four profiles; SBR and PS ride on top of LC
    let obj = if (1..=4).contains(&obj) { obj - 1 } else { 1 }; let t = n + 7; [0xff, 0xf1, obj << 6 | (sr as u8) << 2 | ch >> 2 & 1, (ch & 3) << 6 | (t >> 11) as u8 & 3, (t >> 3) as u8, (t as u8 & 7) << 5 | 0x1f, 0xfc] }
/// Splits Annex B into NAL units, without the start codes.
fn nals(d: &[u8]) -> Vec<&[u8]> { let mut v = vec![]; let mut ini = None; let mut i = 0; while i + 3 <= d.len() { if d[i..i + 3] == [0, 0, 1] { if let Some(a) = ini { let mut f = i; while f > a && d[f - 1] == 0 { f -= 1 } v.push(&d[a..f]) } i += 3; ini = Some(i) } else { i += 1 } } if let Some(a) = ini { v.push(&d[a..]) } v }
fn junta(v: &[&[u8]]) -> Vec<u8> { v.iter().flat_map(|n| [&[0, 0, 0, 1], *n].concat()).collect() }
/// Start of the next picture: NAL 9 (delimiter), which ffmpeg is asked to put before each one.
fn proxima(d: &[u8], de: usize) -> Option<usize> { (de..d.len().saturating_sub(3)).find(|i| d[*i..i + 3] == [0, 0, 1] && d[i + 3] & 31 == 9).map(|i| if i > 0 && d[i - 1] == 0 { i - 1 } else { i }) }
impl Codec {
    fn para(&mut self) { if let Some((_, e)) = &self.sup { *e.liga.lock().unwrap() = None } if let Some(mut a) = self.a.take() { a.tx = None; { let mut f = a.t.fila.lock().unwrap(); f.vivo = false; a.t.cv.notify_all() } let _ = a.p.kill(); let _ = a.p.wait(); for t in a.th { let _ = t.join(); } } }
    fn argumentos(&self, f: &Formato) -> Result<Vec<String>, String> { let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>(); let (w, h) = (f.i("width").unwrap_or(0), f.i("height").unwrap_or(0)); let tam = format!("{w}x{h}"); let (sr, ch) = (f.i("sample-rate").unwrap_or(48000).to_string(), f.i("channel-count").unwrap_or(2).to_string()); let taxa = f.i("bitrate").filter(|b| *b > 0);
        let mut a = s(&["-v", "error", "-nostdin"]); match (self.dec, self.tipo) {
            // no probing: the format is already known. One thread, because ffmpeg holds one picture back for each extra one
            (true, Tipo::Aac) => a.extend(s(&["-probesize", "32", "-analyzeduration", "0", "-f", "aac", "-i", "pipe:0", "-f", "s16le", "-ar", &sr, "-ac", &ch, "-flush_packets", "1", "pipe:1"])),
            (true, t) => a.extend(s(&["-threads", "1", "-probesize", "32", "-f", if t == Tipo::H264 { "h264" } else { "hevc" }, "-i", "pipe:0", "-map", "0:v:0", ritmo(), "passthrough", "-s", &tam, "-pix_fmt", "nv12", "-f", "rawvideo", "pipe:1"])),
            (false, Tipo::Aac) => a.extend(s(&["-f", "s16le", "-ar", &sr, "-ac", &ch, "-i", "pipe:0", "-c:a", "aac", "-b:a", &taxa.unwrap_or(128_000).to_string(), "-f", "adts", "-flush_packets", "1", "pipe:1"])),
            (false, _) => { let c = crate::captura::codec().ok_or("no video encoder")?; let fps = f.i("frame-rate").filter(|x| (1..=240).contains(x)).unwrap_or(30); a.extend(crate::captura::entrada(c)); a.extend(s(&["-f", "rawvideo", "-pix_fmt", if self.sup.is_some() { "rgb0" } else if f.i("color-format") == Some(19) { "yuv420p" } else { "nv12" }, "-s", &tam, "-r", &fps.to_string(), "-i", "pipe:0"]));
                a.extend(if c.1.is_some() { s(&["-vf", "format=nv12,hwupload"]) } else { s(&["-pix_fmt", "yuv420p"]) }); a.extend(s(&["-c:v", c.0, "-b:v", &taxa.unwrap_or(6_000_000).to_string(), "-g", &(fps * f.i("i-frame-interval").unwrap_or(1).clamp(1, 10)).to_string(), "-bf", "0"])); if c.0 == "libx264" { a.extend(s(&["-preset", "veryfast", "-tune", "zerolatency"])) } a.extend(s(&[ritmo(), "passthrough", "-bsf:v", "h264_metadata=aud=insert", "-f", "h264", "-flush_packets", "1", "pipe:1"])) } } Ok(a) }
    fn comeca(&mut self) -> Result<(), String> { if self.a.is_some() { return Ok(()) } let f = self.cfg.as_ref().ok_or("started without being configured")?; let mut p = Command::new("ffmpeg").args(self.argumentos(f)?).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().map_err(|e| e.to_string())?; let (mut i, o) = (p.stdin.take().unwrap(), p.stdout.take().unwrap());
        let (w, h) = (f.i("width").unwrap_or(0) as usize, f.i("height").unwrap_or(0) as usize); let (sr, ch) = (f.i("sample-rate").unwrap_or(48000), f.i("channel-count").unwrap_or(2)); let imagem = w * h + w.div_ceil(2) * h.div_ceil(2) * 2;
        let cap = match (self.dec, self.tipo) { (_, Tipo::Aac) => 1 << 16, (true, _) => (f.i("max-input-size").unwrap_or(0) as usize).max(imagem).max(1 << 20), (false, _) => imagem }; self.ent = vec![vec![0; cap]; N];
        let t = Arc::new(Trab { fila: Mutex::new(Fila { livres: (0..N).collect(), usadas: (0..N).map(|_| None).collect(), vivo: true, ..Default::default() }), cv: Condvar::new() }); let (tx, rx) = mpsc::channel::<(usize, Vec<u8>)>(); let cab = if self.dec && self.tipo != Tipo::Aac { [f.b("csd-0"), f.b("csd-1"), f.b("csd-2")].concat() } else { vec![] };
        let t1 = t.clone(); let escreve = std::thread::spawn(move || { let mut foi = cab.is_empty() || i.write_all(&cab).is_ok(); for (k, d) in rx { foi = foi && i.write_all(&d).is_ok(); { let mut f = t1.fila.lock().unwrap(); if k == DA_JANELA { f.voo -= 1 } else { f.livres.push(k) } } t1.cv.notify_all() } });
        let video = self.tipo != Tipo::Aac; let base: Vec<(String, V)> = { let n = |k: &str, v: i32| (k.to_string(), V::I(v)); if video { vec![n("width", w as i32), n("height", h as i32), n("stride", w as i32), n("slice-height", h as i32), n("color-format", NV12), n("crop-left", 0), n("crop-top", 0), n("crop-right", w as i32 - 1), n("crop-bottom", h as i32 - 1)] } else { vec![n("sample-rate", sr), n("channel-count", ch), n("pcm-encoding", 2)] } };
        let (t2, dec) = (t.clone(), self.dec); let le = std::thread::spawn(move || { let ch = ch as usize; match (dec, video) { (true, true) => imagens(&t2, o, imagem, base), (true, false) => som(&t2, o, sr as i64, 1024 * ch * 2, base), (false, true) => video_h264(&t2, o, base), (false, false) => aac(&t2, o, sr, ch as u8, base) } let mut f = t2.fila.lock().unwrap(); let pts = f.pts.iter().copied().max().unwrap_or(0); f.prontas.push_back(Saida { d: vec![], pts, marcas: FIM }); t2.cv.notify_all() });
        if let Some((_, e)) = &self.sup { *e.liga.lock().unwrap() = Some((tx.clone(), t.clone())) } self.a = Some(Ativo { t, tx: Some(tx), p, th: vec![escreve, le] }); Ok(()) }
}
/// Waits for room, so ffmpeg doesn't run ahead of the engine. false: stopped.
fn entrega(t: &Trab, s: Saida, formato: &mut Option<Vec<(String, V)>>) -> bool { let mut f = t.fila.lock().unwrap(); if let Some(n) = formato.take() { f.novo = Some(n) } while f.vivo && f.prontas.len() >= 4 { f = t.cv.wait(f).unwrap() } if !f.vivo { return false } f.prontas.push_back(s); t.cv.notify_all(); true }
/// Decoded pictures come out in display order: each one takes the smallest timestamp still waiting.
fn menor(t: &Trab) -> i64 { let mut f = t.fila.lock().unwrap(); let Some(k) = f.pts.iter().enumerate().min_by_key(|x| x.1).map(|x| x.0) else { return 0 }; f.pts.swap_remove(k) }
fn primeiro(t: &Trab) -> i64 { let mut f = t.fila.lock().unwrap(); if f.pts.is_empty() { 0 } else { f.pts.remove(0) } }
fn imagens(t: &Trab, mut o: impl Read, n: usize, base: Vec<(String, V)>) { let mut fm = Some(base); loop { let mut d = vec![0; n]; if o.read_exact(&mut d).is_err() { return } if !entrega(t, Saida { d, pts: menor(t), marcas: 0 }, &mut fm) { return } } }
/// For sound, time follows the samples, starting at the first block.
fn som(t: &Trab, mut o: impl Read, sr: i64, n: usize, base: Vec<(String, V)>) { let mut fm = Some(base); let mut ini = None; let mut k = 0i64; loop { let mut d = vec![0; n]; let mut v = 0; while v < n { match o.read(&mut d[v..]) { Ok(x) if x > 0 => v += x, _ => break } } if v == 0 { return } d.truncate(v); let i = *ini.get_or_insert_with(|| t.fila.lock().unwrap().pts.first().copied().unwrap_or(0)); if !entrega(t, Saida { d, pts: i + k * 1024 * 1_000_000 / sr, marcas: 0 }, &mut fm) { return } k += 1; { let mut f = t.fila.lock().unwrap(); if f.pts.len() > 1 { f.pts.remove(0); } } if v < n { return } } }
fn video_h264(t: &Trab, mut o: impl Read, mut base: Vec<(String, V)>) { let mut b: Vec<u8> = vec![]; let mut p = vec![0; 1 << 16]; let mut fm = None; let mut abriu = false; let mut visto = 4; loop { let n = o.read(&mut p).unwrap_or(0); b.extend(&p[..n]);
        loop { let corte = match proxima(&b, visto) { Some(k) => k, None if n == 0 && !b.is_empty() => b.len(), None => { visto = b.len().saturating_sub(4).max(4); break } }; visto = 4; let q: Vec<u8> = b.drain(..corte).collect(); let v = nals(&q); let tipo = |x: &&[u8]| x.first().map_or(0, |b| b & 31);
            // SPS and PPS go out once, in the format and in a block of their own, as Android's encoders do
            if !abriu { let so = |k: u8| v.iter().copied().filter(|x| tipo(x) == k).collect::<Vec<_>>(); let (s, pp) = (junta(&so(7)), junta(&so(8))); if s.is_empty() { continue } abriu = true; base.push(("csd-0".into(), V::B(s.clone()))); base.push(("csd-1".into(), V::B(pp.clone()))); fm = Some(std::mem::take(&mut base)); if !entrega(t, Saida { d: [s, pp].concat(), pts: 0, marcas: CONFIG }, &mut fm) { return } }
            let v: Vec<&[u8]> = v.into_iter().filter(|x| !matches!(tipo(x), 6 | 7 | 8 | 9)).collect(); if v.is_empty() { continue } let marcas = if v.iter().any(|x| tipo(x) == 5) { CHAVE } else { 0 }; if !entrega(t, Saida { d: junta(&v), pts: primeiro(t), marcas }, &mut fm) { return } }
        if n == 0 { return } } }
fn aac(t: &Trab, mut o: impl Read, sr: i32, ch: u8, mut base: Vec<(String, V)>) { let i = hz(sr) as u8; let asc = vec![2 << 3 | i >> 1, i << 7 | ch << 3]; base.push(("csd-0".into(), V::B(asc.clone()))); let mut fm = Some(base); if !entrega(t, Saida { d: asc, pts: 0, marcas: CONFIG }, &mut fm) { return } let mut ini = None; let mut k = 0i64;
    loop { let mut c = [0u8; 7]; if o.read_exact(&mut c).is_err() || c[0] != 0xff { return } let n = ((c[3] & 3) as usize) << 11 | (c[4] as usize) << 3 | (c[5] >> 5) as usize; let crc = if c[1] & 1 == 0 { 2 } else { 0 }; let mut d = vec![0; n.saturating_sub(7)]; if o.read_exact(&mut d).is_err() { return } d.drain(..crc.min(d.len()));
        let a = *ini.get_or_insert_with(|| t.fila.lock().unwrap().pts.first().copied().unwrap_or(0)); if !entrega(t, Saida { d, pts: a + k * 1024 * 1_000_000 / sr as i64, marcas: CHAVE }, &mut fm) { return } k += 1 } }

/// Refusals for what doesn't exist here (AImageReader, AHardwareBuffer): creating returns null and everything else returns an error.
unsafe extern "C" fn nulo() -> usize { 0 }
unsafe extern "C" fn erro() -> isize { -10000 }
pub fn get(n: &str) -> Option<usize> { if let Some(k) = n.strip_prefix("AMEDIAFORMAT_KEY_") { return chave(k) }
    macro_rules! t { ($($k:literal => $v:expr),* $(,)?) => { match n { $($k => $v as *const () as usize,)* _ if n.starts_with("AMedia") || n.starts_with("AImage") || n.starts_with("AHardwareBuffer") => if !n.starts_with("AImage") && ["_new", "create", "getBuffer", "toString"].iter().any(|x| n.contains(x)) { nulo as *const () as usize } else { erro as *const () as usize }, _ => return None } } }
    Some(t! { "AMediaFormat_new" => f_novo, "AMediaFormat_delete" => f_apaga, "AMediaFormat_setInt32" => f_int, "AMediaFormat_setFloat" => f_float, "AMediaFormat_setString" => f_str, "AMediaFormat_setBuffer" => f_buf, "AMediaFormat_getInt32" => f_le_int, "AMediaFormat_getBuffer" => f_le_buf, "AMediaFormat_toString" => f_texto,
        "AMediaCodec_createDecoderByType" => c_dec, "AMediaCodec_createEncoderByType" => c_enc, "AMediaCodec_createCodecByName" => c_nome, "AMediaCodec_configure" => c_configura, "AMediaCodec_createInputSurface" => c_superficie, "AMediaCodec_signalEndOfInputStream" => c_fim, "AMediaCodec_start" => c_comeca, "AMediaCodec_stop" => c_para, "AMediaCodec_flush" => c_limpa, "AMediaCodec_delete" => c_apaga,
        "AMediaCodec_dequeueInputBuffer" => c_pega_ent, "AMediaCodec_getInputBuffer" => c_ent, "AMediaCodec_queueInputBuffer" => c_por, "AMediaCodec_dequeueOutputBuffer" => c_pega_sai, "AMediaCodec_getOutputBuffer" => c_sai, "AMediaCodec_releaseOutputBuffer" => c_solta, "AMediaCodec_getOutputFormat" => c_formato }) }

#[cfg(test)] mod t { use super::*;
    fn cs(t: &str) -> CString { CString::new(t).unwrap() }
    #[test] fn format_and_keys() { unsafe { let f = f_novo(); f_int(f, c"width".as_ptr(), 64); f_int(f, c"width".as_ptr(), 128); f_float(f, c"frame-rate".as_ptr(), 30.0); f_buf(f, c"csd-0".as_ptr(), [1u8, 2, 3].as_ptr(), 3); f_str(f, c"mime".as_ptr(), c"video/avc".as_ptr()); let (mut i, mut p, mut n) = (0, std::ptr::null(), 0);
        assert_eq!((f_le_int(f, c"width".as_ptr(), &mut i), i, f_le_int(f, c"height".as_ptr(), &mut i)), (1, 128, 0)); assert_eq!((f_le_buf(f, c"csd-0".as_ptr(), &mut p, &mut n), n, *p.add(2)), (1, 3, 3)); assert_eq!(txt(f_texto(f)), "width=128, frame-rate=30, csd-0=3 bytes, mime=video/avc"); f_apaga(f);
        let k = get("AMEDIAFORMAT_KEY_I_FRAME_INTERVAL").unwrap() as *const S; assert_eq!(txt(*k), "i-frame-interval"); assert!(get("AImageReader_newWithUsage").is_some() && get("glClear").is_none()); assert!(c_dec(c"video/x-vnd.on2.vp9".as_ptr()).is_null()); } }
    #[test] fn bitstreams() { let d = [0, 0, 0, 1, 9, 0xf0, 0, 0, 1, 0x67, 1, 2, 0, 0, 0, 1, 0x65, 3, 0, 0, 1, 9, 0xf0]; assert_eq!(nals(&d), [&[9, 0xf0][..], &[0x67, 1, 2], &[0x65, 3], &[9, 0xf0]]); assert_eq!((proxima(&d, 4), proxima(&d, 0)), (Some(18), Some(0)));
        let mut f = Formato::default(); f.por("sample-rate", V::I(48000)); f.por("channel-count", V::I(2)); assert_eq!(cabecalho_aac(&f, 100), [0xff, 0xf1, 0x4c, 0x80, 13, 0x7f, 0xfc]); f.por("csd-0", V::B(vec![0x12, 0x08])); assert_eq!(cabecalho_aac(&f, 100)[2..4], [0x50, 0x40]);
        assert_eq!(["ffmpeg version 4.4.2-0ubuntu0.22.04.1 Copyright", "ffmpeg version 5.0", "ffmpeg version n7.1", "ffmpeg version 6.1.1-3ubuntu5", "ffmpeg version N-112233-gabc", ""].map(antigo), [true, true, false, false, false, false]); }
    /// Feeds every block and collects every output, the way the engine does: never waiting for one output per input.
    unsafe fn roda(c: *mut Codec, blocos: &[(Vec<u8>, i64)]) -> (Vec<(Vec<u8>, i64, u32)>, *mut Formato) { let (mut o, mut fm, mut k) = (vec![], std::ptr::null_mut(), 0); let t = Instant::now(); loop { assert!(t.elapsed().as_secs() < 20, "stuck at {k} in, {} out", o.len());
            if k <= blocos.len() { let i = c_pega_ent(c, 0); if i >= 0 { let mut n = 0; let p = c_ent(c, i as usize, &mut n); if k < blocos.len() { let (d, pts) = &blocos[k]; assert!(d.len() <= n); std::ptr::copy_nonoverlapping(d.as_ptr(), p, d.len()); assert_eq!(c_por(c, i as usize, 0, d.len(), *pts as u64, 0), 0) } else { assert_eq!(c_por(c, i as usize, 0, 0, 0, FIM), 0) } k += 1 } }
            let mut f = Info::default(); match c_pega_sai(c, &mut f, 2000) { -2 => fm = c_formato(c), -1 => {} i => { let mut n = 0; let p = c_sai(c, i as usize, &mut n); assert_eq!(n, f.n as usize); o.push((std::slice::from_raw_parts(p, n).to_vec(), f.pts, f.marcas)); assert_eq!((c_solta(c, i as usize, 0), c_solta(c, i as usize, 0)), (0, INVALIDO)); if f.marcas & FIM != 0 { return (o, fm) } } } } }
    unsafe fn formato(v: &[(&str, i32)], csd: &[(&str, &[u8])]) -> *mut Formato { let f = f_novo(); for (k, x) in v { f_int(f, cs(k).as_ptr(), *x) } for (k, b) in csd { f_buf(f, cs(k).as_ptr(), b.as_ptr(), b.len()) } f }
    /// Records 40 pictures and plays them back: same count, same times, and a picture that still looks the same. Needs ffmpeg with an H.264 encoder.
    #[test] fn clip_there_and_back() { unsafe { let (w, h) = (320usize, 180usize); let e = c_enc(c"video/avc".as_ptr()); if e.is_null() { println!("no ffmpeg here"); return } let v = [("width", w as i32), ("height", h as i32), ("frame-rate", 30), ("bitrate", 4_000_000), ("i-frame-interval", 1), ("color-format", 21)]; let f = formato(&v, &[]);
        assert_eq!(c_configura(e, f, 1 as P, std::ptr::null_mut(), 1), INVALIDO); assert_eq!((c_configura(e, f, std::ptr::null_mut(), std::ptr::null_mut(), 1), c_comeca(e)), (0, 0));
        let quadro = |k: usize| { let mut d: Vec<u8> = (0..w * h).map(|i| 40 + ((i % w + k * 4) % 160) as u8).collect(); d.extend(std::iter::repeat_n(128, w * h / 2)); d }; let ent: Vec<_> = (0..40).map(|k| (quadro(k), 1_000_000 + k as i64 * 33_333)).collect(); let (o, fm) = roda(e, &ent); assert_eq!(c_apaga(e), 0);
        assert_eq!(o[0].2, CONFIG); let q: Vec<_> = o[1..o.len() - 1].to_vec(); assert_eq!(q.iter().map(|x| x.1).collect::<Vec<_>>(), ent.iter().map(|x| x.1).collect::<Vec<_>>()); assert!(q[0].2 == CHAVE && q[30].2 == CHAVE && q[1].2 == 0);
        let csd = |k: &str| { let (mut p, mut n) = (std::ptr::null(), 0); assert_eq!(f_le_buf(fm, cs(k).as_ptr(), &mut p, &mut n), 1); std::slice::from_raw_parts(p, n).to_vec() }; let (a, b) = (csd("csd-0"), csd("csd-1")); assert_eq!((a[..5].to_vec(), b[4] & 31), (vec![0, 0, 0, 1, 0x67], 8));
        let d = c_dec(c"video/avc".as_ptr()); let f = formato(&v[..2], &[("csd-0", &a), ("csd-1", &b)]); assert_eq!((c_configura(d, f, std::ptr::null_mut(), std::ptr::null_mut(), 0), c_comeca(d)), (0, 0)); let t = Instant::now(); let (o, fm) = roda(d, &q.iter().map(|x| (x.0.clone(), x.1)).collect::<Vec<_>>()); println!("decoded in {:?}", t.elapsed()); let o = &o[..o.len() - 1];
        assert_eq!(o.iter().map(|x| x.1).collect::<Vec<_>>(), ent.iter().map(|x| x.1).collect::<Vec<_>>()); for k in [0, 20, 39] { let erro: u64 = o[k].0.iter().zip(&ent[k].0).map(|(a, b)| a.abs_diff(*b) as u64).sum(); assert!(erro / (o[k].0.len() as u64) < 8, "picture {k}: {erro}") } let mut i = 0; f_le_int(fm, c"color-format".as_ptr(), &mut i); assert_eq!(i, 21);
        // seeking: what was queued is dropped and the same codec plays again
        assert_eq!(c_limpa(d), 0); assert_eq!(roda(d, &q.iter().take(5).map(|x| (x.0.clone(), x.1)).collect::<Vec<_>>()).0.len(), 6); assert_eq!((c_para(d), c_pega_ent(d, 0), c_apaga(d)), (0, OPERACAO as isize, 0)); } }
    #[test] fn sound_there_and_back() { unsafe { let e = c_enc(c"audio/mp4a-latm".as_ptr()); if e.is_null() { println!("no ffmpeg here"); return } let v = [("sample-rate", 48000), ("channel-count", 2), ("bitrate", 128_000)]; c_configura(e, formato(&v, &[]), std::ptr::null_mut(), std::ptr::null_mut(), 1); assert_eq!(c_comeca(e), 0);
        let onda: Vec<u8> = (0..48000).flat_map(|i| { let s = ((i as f32 * 440.0 * std::f32::consts::TAU / 48000.0).sin() * 9000.0) as i16; [s, s] }).flat_map(|s| s.to_le_bytes()).collect(); let ent: Vec<_> = onda.chunks(4096).enumerate().map(|(k, c)| (c.to_vec(), 500_000 + k as i64 * 21_333)).collect(); let (o, _) = roda(e, &ent); c_apaga(e); assert_eq!((o[0].0.clone(), o[0].2), (vec![0x11, 0x90], CONFIG)); let q = &o[1..o.len() - 1]; assert!((46..=50).contains(&q.len()), "{}", q.len()); assert_eq!((q[0].1, q[3].1), (500_000, 564_000));
        let d = c_dec(c"audio/mp4a-latm".as_ptr()); c_configura(d, formato(&v[..2], &[("csd-0", &o[0].0)]), std::ptr::null_mut(), std::ptr::null_mut(), 0); assert_eq!(c_comeca(d), 0); let (s, _) = roda(d, &q.iter().map(|x| (x.0.clone(), x.1)).collect::<Vec<_>>()); c_apaga(d); let pcm: Vec<i16> = s.iter().flat_map(|x| x.0.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]))).collect(); assert!((90_000..=104_000).contains(&pcm.len()), "{}", pcm.len()); let pico = pcm.iter().map(|x| x.unsigned_abs()).max().unwrap(); assert!((8000..10500).contains(&pico), "{pico}"); assert_eq!(s[1].1 - s[0].1, 21_333); } }
}
