//! Scheduler target, separate from VSync and from the background limit.
use crate::c::{dlopen, dlsym, P};
use std::{sync::{atomic::{AtomicBool, Ordering}, mpsc}, time::{Duration, Instant}};

const URL: &str = "https://clientsettingscdn.roblox.com/v2/settings-compressed/application/GoogleAndroidApp.zst";
const MAX: usize = 16 * 1024 * 1024;
static ATUALIZOU: AtomicBool = AtomicBool::new(false);

pub fn registro(linha: &str) {
    if linha.contains("[FLog::DynamicFastVariableReloader] DynamicFastVariableReloader finished flag fetch") {
        ATUALIZOU.store(true, Ordering::Relaxed);
    }
}

fn alvo(valor: &str) -> Option<u32> {
    valor.parse::<u32>().ok().filter(|n| matches!(*n, 30 | 60 | 90 | 120 | 144 | 165 | 180 | 240))
}

// Walks the JSON without re-serializing the numbers or strings of other settings.
// Keeps only the bounds of the selected value, in bytes of the original document.
struct Json<'a> {
    bytes: &'a [u8],
    i: usize,
    troca: Option<(usize, usize, String)>,
}

impl Json<'_> {
    fn tem(&mut self, c: u8) -> bool {
        if self.bytes.get(self.i) != Some(&c) { return false }
        self.i += 1;
        true
    }

    fn espacos(&mut self) {
        while matches!(self.bytes.get(self.i), Some(b' ' | b'\n' | b'\r' | b'\t')) { self.i += 1 }
    }

    // Both keys searched for are ASCII. Compares \u00XX escapes too.
    fn texto(&mut self, chave: &[u8]) -> Option<bool> {
        if !self.tem(b'"') { return None }
        let mut iguais = true;
        let mut j = 0;
        loop {
            let b = *self.bytes.get(self.i)?;
            self.i += 1;
            let codigo = match b {
                b'"' => return Some(iguais && j == chave.len()),
                0..=31 => return None,
                b'\\' if self.tem(b'u') => {
                    let hex = self.bytes.get(self.i..self.i+4)?;
                    if !hex.iter().all(u8::is_ascii_hexdigit) { return None }
                    self.i += 4;
                    u16::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok()?
                }
                b'\\' => {
                    if !b"\"\\/bfnrt".contains(self.bytes.get(self.i)?) { return None }
                    self.i += 1;
                    0
                }
                _ => u16::from(b),
            };
            iguais &= chave.get(j).copied().map(u16::from) == Some(codigo);
            j += 1;
        }
    }

    fn digitos(&mut self) -> Option<()> {
        let inicio = self.i;
        while self.bytes.get(self.i).is_some_and(u8::is_ascii_digit) { self.i += 1 }
        (self.i > inicio).then_some(())
    }

    fn valor(&mut self, nivel: usize, ajustes: bool, fps: u32) -> Option<()> {
        const CHAVE: &str = "DFIntTaskSchedulerTargetFps";
        if nivel > 64 { return None }
        self.espacos();
        let objeto = self.tem(b'{');
        if (nivel == 0 || ajustes) && !objeto { return None }
        if objeto || self.tem(b'[') {
            let fim = if objeto { b'}' } else { b']' };
            let inicio = self.i;
            let mut encontrou = false;
            self.espacos();
            let vazio = self.tem(fim);
            if !vazio {
                loop {
                    let mut alvo = false;
                    if objeto {
                        self.espacos();
                        let k = if ajustes { CHAVE } else { "applicationSettings" };
                        alvo = self.texto(k.as_bytes())? && (nivel == 0 || ajustes);
                        if alvo && encontrou { return None }
                        encontrou |= alvo;
                        self.espacos();
                        if !self.tem(b':') { return None }
                    }
                    self.espacos();
                    let pos = self.i;
                    self.valor(nivel+1, alvo && nivel == 0, fps)?;
                    if alvo && ajustes {
                        let v = std::str::from_utf8(&self.bytes[pos..self.i]).ok()?;
                        let numero = v.strip_prefix('"').and_then(|s| s.strip_suffix('"')).unwrap_or(v);
                        numero.parse::<i64>().ok()?;
                        self.troca = Some((pos, self.i, format!("\"{fps}\"")));
                    }
                    self.espacos();
                    if self.tem(fim) { break }
                    if !self.tem(b',') { return None }
                }
            }
            if ajustes && !encontrou {
                let virgula = if vazio { "" } else { "," };
                self.troca = Some((inicio, inicio, format!("\"{CHAVE}\":\"{fps}\"{virgula}")));
            }
        } else if self.bytes.get(self.i) == Some(&b'"') {
            self.texto(b"")?;
        } else if let Some(p) = ["true", "false", "null"].iter().find(|s| self.bytes[self.i..].starts_with(s.as_bytes())) {
            self.i += p.len();
        } else {
            self.tem(b'-');
            if !self.tem(b'0') { self.digitos()? }
            if self.tem(b'.') { self.digitos()? }
            if self.tem(b'e') || self.tem(b'E') {
                if !self.tem(b'+') { self.tem(b'-'); }
                self.digitos()?;
            }
        }
        Some(())
    }
}

fn ajustar(doc: &str, fps: u32) -> Option<String> {
    let mut json = Json { bytes: doc.as_bytes(), i: 0, troca: None };
    json.valor(0, false, fps)?;
    json.espacos();
    if json.i != doc.len() { return None }
    let (inicio, fim, valor) = json.troca?;
    let mut novo = doc.to_owned();
    novo.replace_range(inicio..fim, &valor);
    Some(novo)
}

fn buscar(fps: u32) -> Option<String> {
    let r = std::process::Command::new("curl").args(["-q", "-fsS", "--proto", "=https",
        "--max-time", "10", "--max-filesize", "4194304", URL]).output().ok()?;
    if !r.status.success() || r.stdout.len() > 4194304 { return None }
    let mut buf = vec![0u8; MAX];
    // libzstd is optional. ZSTD_decompress returns a size_t > capacity on error.
    let n = unsafe {
        static FUN: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
        let ptr = *FUN.get_or_init(|| {
            let lib = dlopen(c"libzstd.so.1".as_ptr(), 2);
            if lib.is_null() { 0 } else { dlsym(lib, c"ZSTD_decompress".as_ptr()) as usize }
        });
        if ptr == 0 { return None }
        let descompactar: unsafe extern "C" fn(P, usize, *const u8, usize) -> usize = std::mem::transmute(ptr);
        descompactar(buf.as_mut_ptr().cast(), MAX, r.stdout.as_ptr(), r.stdout.len())
    };
    ajustar(std::str::from_utf8(buf.get(..n)?).ok()?, fps)
}

pub struct Meta {
    pub fps: u32,
    resposta: Option<mpsc::Receiver<Option<String>>>,
    ultima: Option<Instant>,
}

impl Meta {
    pub fn nova() -> Option<Self> {
        Self::configurar(std::env::var("CAMADA_FPS").ok())
    }

    fn configurar(valor: Option<String>) -> Option<Self> {
        let fps = alvo(valor.as_deref().unwrap_or("240"))?;
        Some(Self { fps, resposta: None, ultima: None })
    }

    fn aguardar(&self) -> bool {
        self.ultima.is_some_and(|t| t.elapsed() < Duration::from_secs(15))
    }

    // One request at a time, outside the graphics loop. Never reapplies an old copy from the CDN.
    pub fn receber(&mut self) -> Option<String> {
        if let Some(rx) = &self.resposta {
            let doc = match rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => return None,
                res => res.ok().flatten(),
            };
            self.resposta = None;
            if doc.is_none() { eprintln!("[fps] CDN or libzstd unavailable, keeping the game's settings"); }
            return doc;
        }
        if self.aguardar() { return None }
        if !ATUALIZOU.swap(false, Ordering::Relaxed) && self.ultima.is_some() { return None }
        self.ultima = Some(Instant::now());
        let (tx, rx) = mpsc::channel();
        let fps = self.fps;
        if std::thread::Builder::new().name("meta-fps".into()).spawn(move || { let _ = tx.send(buscar(fps)); }).is_ok() {
            self.resposta = Some(rx);
        }
        None
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn meta() {
        assert_eq!(alvo("240"), Some(240));
        assert_eq!(alvo("0"), None);
        assert_eq!(alvo("999"), None);
        assert_eq!(ajustar(r#"{"applicationSettings":{"DFIntTaskSchedulerTargetFps":"60","x":"1"}}"#, 240).unwrap(),
                   r#"{"applicationSettings":{"DFIntTaskSchedulerTargetFps":"240","x":"1"}}"#);
        assert_eq!(ajustar(r#"{"applicationSettings":{}}"#, 120).unwrap(),
                   r#"{"applicationSettings":{"DFIntTaskSchedulerTargetFps":"120"}}"#);
        assert!(ajustar("{}", 240).is_none());
    }
}

#[cfg(test)] mod audit {
use super::*;
#[test] fn fps_outside_settings() {
 let doc=r#"{"applicationSettings":{"x":1},"metadata":{"DFIntTaskSchedulerTargetFps":"60"}}"#;
 let out=ajustar(doc,240).unwrap();
 assert!(out.contains(r#""metadata":{"DFIntTaskSchedulerTargetFps":"60"}"#),"{out}");
}
#[test] fn fps_malformed_json() {
 assert!(ajustar(r#"{"applicationSettings":{"x":1}"#,240).is_none());
}
#[test]
fn limits_and_update() {
    for n in [30, 60, 90, 120, 144, 165, 180, 240] {
        assert_eq!(alvo(&n.to_string()), Some(n));
    }
    let mut m = Meta::configurar(None).unwrap();
    assert_eq!(m.fps, 240);
    assert!(Meta::configurar(Some("0".into())).is_none());
    m.ultima = Some(Instant::now());
    assert!(m.aguardar());
    registro("[FLog::DynamicFastVariableReloader] DynamicFastVariableReloader finished flag fetch");
    assert!(ATUALIZOU.swap(false, Ordering::Relaxed));
}
#[test]
fn json_structure() {
    for invalido in [
        r#"{"applicationSettings":{},"applicationSettings":{}}"#,
        r#"{"applicationSettings":{"DFIntTaskSchedulerTargetFps":1,"DFIntTaskSchedulerTargetFps":2}}"#,
        r#"{"applicationSettings":{"DFIntTaskSchedulerTargetFps":"abc"}}"#,
        r#"{"applicationSettings":{},"x":01}"#,
        r#"{"applicationSettings":{"x":1,}}"#,
        r#"{"applicationSettings":{}}{}"#,
        r#"{"applicationSettings":{"x":"\q"}}"#,
        r#"{"applicationSettings":[]}"#,
    ] { assert!(ajustar(invalido, 240).is_none(), "{invalido}"); }
    let doc = r#"{"applicationSettings":{"DFIntTaskSchedulerTargetFp\u0073":60,"n":[null,false,true,-1.2e+3,"é\"}"]}}"#;
    assert_eq!(ajustar(doc, 120).unwrap(), doc.replace(":60,", ":\"120\","));
}
}
