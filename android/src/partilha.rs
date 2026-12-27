//! Copiar e compartilhar. O app do Android abre a folha de compartilhar do sistema; no Linux não existe uma, então o link vai para a área de transferência e as imagens para a pasta de capturas.
use crate::{java::{pede, Pedido}, web::{json, J}};
use std::path::{Path, PathBuf};
/// (nome da nossa classe, método que diz o número da mensagem)
pub const MENSAGENS: [(&str, &str); 4] = [("Texto", "getShareTextId"), ("Url", "getShareUrlId"), ("Imagem", "getShareImageId"), ("Video", "getShareVideoId")];
/// Publicada pelo motor quando a pessoa toca em copiar; é a única que não tem um método para o número.
pub const COPIAR: &str = "ExternalContentSharing.setClipboardText";
const MAX: usize = 64 * 1024;
fn textos(j: &J, v: &mut Vec<String>) { match j { J::T(t) if !t.trim().is_empty() => v.push(t.clone()), J::L(l) => l.iter().for_each(|x| textos(x, v)), J::O(o) => o.iter().for_each(|x| textos(&x.1, v)), _ => {} } }
/// O nome do campo não é documentado: os prováveis primeiro, depois o que for texto.
fn conteudo(t: &str, url: bool) -> Option<String> { let j = json(t); let mut v = vec![]; for k in ["content", "url", "text", "value", "link", "message"] { let c = j.get(k).t(); if !c.trim().is_empty() { v.push(c.to_string()) } } textos(&j, &mut v); let r = if url { v.iter().find(|x| x.starts_with("https://") || x.starts_with("http://")).or(v.first()) } else { v.first() }; r.filter(|x| x.len() <= MAX).cloned() }
fn arquivo(t: &str) -> Option<PathBuf> { let mut v = vec![]; textos(&json(t), &mut v); v.iter().map(|x| PathBuf::from(x.strip_prefix("file://").unwrap_or(x))).find(|p| p.is_absolute() && p.is_file()) }
/// Mensagem do motor; chega em qualquer thread. O conteúdo nunca vai para o registro: pode ser um convite de servidor privado.
pub fn mensagem(m: &str, t: &str) { match m { "Copiar" => if let Some(c) = conteudo(t, false) { pede(Pedido::Copiar(c, false)) }, "Texto" | "Url" => if let Some(c) = conteudo(t, m == "Url") { pede(Pedido::Copiar(c, true)) }, _ => if let Some(p) = arquivo(t) { std::thread::spawn(move || match guardar(&p) { Ok(d) => crate::ajuda::avisar(if m_video(&d) { "video" } else { "foto" }, &d), Err(e) => eprintln!("[captura] {e}") }); } } }
fn m_video(p: &str) -> bool { p.ends_with(".mp4") || p.ends_with(".webm") }
/// O tipo sai do começo do arquivo, não do nome.
fn tipo(b: &[u8]) -> Option<&'static str> { if b.starts_with(b"\x89PNG") { Some("png") } else if b.starts_with(b"\xff\xd8\xff") { Some("jpg") } else if b.len() > 12 && b.starts_with(b"RIFF") && &b[8..12] == b"WEBP" { Some("webp") } else if b.len() > 8 && &b[4..8] == b"ftyp" { Some("mp4") } else if b.starts_with(b"\x1a\x45\xdf\xa3") { Some("webm") } else { None } }
/// Copia uma imagem ou um vídeo que o motor fez para a pasta de capturas. Devolve o caminho novo.
pub fn guardar(p: &Path) -> Result<String, String> { use std::io::Read; let mut c = [0u8; 16]; let n = std::fs::File::open(p).and_then(|mut f| f.read(&mut c)).map_err(|e| e.to_string())?; let ext = tipo(&c[..n]).ok_or("o arquivo não é uma imagem nem um vídeo")?; let d = crate::captura::nome(ext).ok_or("sem pasta de capturas")?; std::fs::copy(p, &d).map_err(|e| e.to_string())?; println!("[captura] {d}"); Ok(d) }
/// saveImageToAlbum: guarda fora da thread do motor e depois conta como foi.
pub fn album(p: String) { std::thread::spawn(move || { let r = guardar(Path::new(p.strip_prefix("file://").unwrap_or(&p))); if let Ok(d) = &r { crate::ajuda::avisar("foto", d) } pede(Pedido::Album(p, r.err().unwrap_or_default())) }); }
#[cfg(test)] mod t { use super::*;
    #[test] fn conteudos() { assert_eq!(conteudo("{\"content\":\"oi\"}", false).as_deref(), Some("oi")); assert_eq!(conteudo("{\"title\":\"Venha jogar\",\"x\":{\"y\":\"https://www.roblox.com/share?code=a\"}}", true).as_deref(), Some("https://www.roblox.com/share?code=a")); assert_eq!(conteudo("{\"text\":\"a\",\"content\":\"b\"}", false).as_deref(), Some("b"));
        for t in ["", "{}", "[1,true]", "{\"text\":\"  \"}"] { assert_eq!(conteudo(t, true), None) } assert_eq!(conteudo(&format!("{{\"text\":\"{}\"}}", "a".repeat(MAX + 1)), false), None); }
    #[test] fn album_do_roblox() { let d = std::env::temp_dir().join(format!("camada-album{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); let (a, b) = (d.join("x.tmp"), d.join("y.png")); std::fs::write(&a, b"\x89PNG\r\n\x1a\n0123456789").unwrap(); std::fs::write(&b, "texto qualquer, com nome de imagem").unwrap();
        std::env::set_var("CAMADA_CAPTURAS", d.join("fotos")); let n = guardar(&a).unwrap(); assert!(n.ends_with(".png") && std::fs::read(&n).unwrap() == std::fs::read(&a).unwrap()); assert!(guardar(&b).is_err() && guardar(&d.join("nada")).is_err()); assert_eq!(arquivo(&format!("{{\"path\":\"file://{}\"}}", a.display())), Some(a)); std::fs::remove_dir_all(d).unwrap(); }
}
