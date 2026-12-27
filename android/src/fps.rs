//! Meta do escalonador, separada do VSync e do limite em segundo plano.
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

// Não serializa novamente o restante do documento. Só aceita um campo numérico
// simples (texto ou inteiro) ou insere a chave ausente no objeto de configurações.
fn ajustar(doc: &str, fps: u32) -> Option<String> {
    const CHAVE: &str = "\"DFIntTaskSchedulerTargetFps\"";
    let (_, resto) = doc.split_once("\"applicationSettings\"")?;
    let corpo = resto.trim_start().strip_prefix(':')?.trim_start().strip_prefix('{')?.trim_start();
    if !corpo.starts_with(['"', '}']) || !doc.trim_end().ends_with('}') || doc.contains('\0') { return None }
    let mut novo = doc.to_owned();
    if let Some((_, depois)) = corpo.split_once(CHAVE) {
        if depois.contains(CHAVE) { return None }
        let valor = depois.trim_start().strip_prefix(':')?.trim_start();
        let fim = valor.find([',', '}'])?;
        let antigo = valor[..fim].trim_end();
        let numero = antigo.strip_prefix('"').and_then(|v| v.strip_suffix('"')).unwrap_or(antigo);
        numero.parse::<i64>().ok()?;
        let i = doc.len() - valor.len();
        novo.replace_range(i..i+antigo.len(), &format!("\"{fps}\""));
    } else {
        let virgula = if corpo.starts_with('}') { "" } else { "," };
        novo.insert_str(doc.len()-corpo.len(), &format!("{CHAVE}:\"{fps}\"{virgula}"));
    }
    Some(novo)
}

fn buscar(fps: u32) -> Option<String> {
    let r = std::process::Command::new("curl").args(["-q", "-fsS", "--proto", "=https",
        "--max-time", "10", "--max-filesize", "4194304", URL]).output().ok()?;
    if !r.status.success() || r.stdout.len() > 4194304 { return None }
    let mut buf = vec![0u8; MAX];
    // libzstd é opcional. ZSTD_decompress devolve um size_t > capacidade em caso de erro.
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
        let fps = alvo(&std::env::var("CAMADA_FPS").unwrap_or_else(|_| "240".into()))?;
        Some(Self { fps, resposta: None, ultima: None })
    }

    // Uma consulta por vez, fora do laço gráfico. Nunca reaplica uma cópia antiga do CDN.
    pub fn receber(&mut self) -> Option<String> {
        if let Some(rx) = &self.resposta {
            let doc = match rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => return None,
                res => res.ok().flatten(),
            };
            self.resposta = None;
            if doc.is_none() { eprintln!("[fps] CDN ou libzstd indisponível, mantendo ajustes do jogo"); }
            return doc;
        }
        if self.ultima.is_some_and(|t| t.elapsed() < Duration::from_secs(15)) { return None }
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
