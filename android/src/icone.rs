//! Ícone oficial do Roblox para a janela do jogo. Sai do APK já conferido, no computador de cada pessoa: nenhuma imagem do Roblox vem com a camada.
//! Lê a tabela de recursos (resources.arsc), segue o ícone do manifesto até os arquivos e desenha com o cairo um PNG de cantos arredondados.
use crate::{c::*, pacote::{ler, itens, n, parte, textos, Item}};
use std::{collections::BTreeMap, path::Path};
type R<T> = Result<T, String>;
const LADO: f64 = 256.0;
macro_rules! f { ($l:expr, $n:literal, ($($t:ty),*) -> $r:ty) => {{ let p = dlsym($l, concat!($n, "\0").as_ptr() as S); if p.is_null() { return Err(format!("função ausente: {}", $n)) } std::mem::transmute::<P, unsafe extern "C" fn($($t),*) -> $r>(p) }} }
fn abre(x: &std::ffi::CStr) -> R<P> { let l = unsafe { dlopen(x.as_ptr(), 2) }; if l.is_null() { Err(format!("biblioteca do sistema ausente: {}", x.to_string_lossy())) } else { Ok(l) } }

// ---- recursos
#[derive(Clone, Debug, PartialEq)] enum Val { Ref(u32), Txt(String), Cor(u32), Num(f32), Parte(f32), Nada }
fn valor(tipo: usize, d: usize, txts: &[String]) -> Val { match tipo { 1 | 7 if d != 0 => Val::Ref(d as u32), 3 => Val::Txt(txts.get(d).cloned().unwrap_or_default()), 4 => Val::Num(f32::from_bits(d as u32)),
    5 => Val::Num((d as u32 as i32 >> 8) as f32 * [1.0, 1.0 / 128.0, 1.0 / 32768.0, 1.0 / 8388608.0][d >> 4 & 3]), 6 => Val::Parte((d as u32 as i32 >> 8) as f32 * [1.0, 1.0 / 128.0, 1.0 / 32768.0, 1.0 / 8388608.0][d >> 4 & 3]), 0x10 | 0x11 => Val::Num(d as i32 as f32), 0x1c..=0x1f => Val::Cor(d as u32), _ => Val::Nada } }
struct Apk<'a> { d: &'a [u8], itens: BTreeMap<String, Item>, arsc: Vec<u8> }
struct Cx<'a> { apks: Vec<Apk<'a>> }
/// Valores de um recurso em uma tabela, com a nota da configuração: vetor/adaptável primeiro, depois a maior densidade.
fn procura(a: &[u8], id: u32, o: &mut Vec<(usize, Val)>) -> R<()> {
    if n(a, 0, 2)? != 2 { return Err("tabela de recursos inválida".into()) } let (pac, tip, ent) = ((id >> 24) as usize, (id >> 16 & 255) as usize, (id & 0xffff) as usize); let (mut p, mut txts) = (n(a, 2, 2)?, vec![]);
    while p + 8 <= a.len() { let t = n(a, p + 4, 4)?; if t < 8 { break } let c = parte(a, p, t)?; match n(c, 0, 2)? { 1 => txts = textos(c)?, 0x200 if n(c, 8, 4)? == pac => { let mut q = n(c, 2, 2)?;
        while q + 8 <= c.len() { let t = n(c, q + 4, 4)?; if t < 8 { break } let x = parte(c, q, t)?; if n(x, 0, 2)? == 0x201 && n(x, 8, 1)? == tip { let (cab, marca, q, ini) = (n(x, 2, 2)?, n(x, 9, 1)?, n(x, 12, 4)?, n(x, 16, 4)?);
            let pos = if marca & 1 != 0 { (0..q).find(|i| n(x, cab + i * 4, 2) == Ok(ent)).map(|i| n(x, cab + i * 4 + 2, 2)).transpose()?.map(|v| v * 4) } else if ent >= q { None } else if marca & 2 != 0 { Some(n(x, cab + ent * 2, 2)?).filter(|v| *v != 0xffff).map(|v| v * 4) } else { Some(n(x, cab + ent * 4, 4)?).filter(|v| *v != 0xffff_ffff) };
            // configuração: idioma, densidade, versão do Android e modo noturno
            let tam = n(x, 20, 4)?; let g = |o: usize, t: usize| if o + t <= tam { n(x, 20 + o, t).unwrap_or(0) } else { 0 }; let (idioma, dens, sdk, noite) = (g(8, 4), g(14, 2), g(24, 2), g(29, 1) & 0x30 == 0x20);
            if let (Some(pos), false, false) = (pos, noite, idioma != 0) { let e = ini + pos; let fl = n(x, e + 2, 2)?; let v = if fl & 8 != 0 { valor(fl >> 8, n(x, e + 4, 4)?, &txts) } else if fl & 1 != 0 { Val::Nada } else { valor(n(x, e + 11, 1)?, n(x, e + 12, 4)?, &txts) };
                if v != Val::Nada { o.push((match dens { 0xffff => 320, 0 => 160, d => d } * 100 + sdk.min(99), v)) } } } q += t } } _ => {} } p += t } Ok(()) }
impl Cx<'_> {
    fn melhor(&self, id: u32) -> R<Val> { let mut o = vec![]; for a in self.apks.iter().filter(|a| !a.arsc.is_empty()) { procura(&a.arsc, id, &mut o)? } o.into_iter().max_by_key(|x| x.0).map(|x| x.1).ok_or(format!("recurso {id:#x} não encontrado")) }
    fn segue(&self, v: Val) -> R<Val> { let mut v = v; for _ in 0..8 { match v { Val::Ref(i) if i >> 24 == 1 => return cor_do_sistema(i), Val::Ref(i) => v = self.melhor(i)?, v => return Ok(v) } } Err("referência circular".into()) }
    fn arquivo(&self, nome: &str) -> R<Vec<u8>> { let (a, i) = self.apks.iter().find_map(|a| Some((a, a.itens.get(nome)?))).ok_or(format!("{nome} não está no APK"))?; ler(a.d, i) }
}
fn cor_do_sistema(i: u32) -> R<Val> { match i { 0x0106000b => Ok(Val::Cor(0xffff_ffff)), 0x0106000c => Ok(Val::Cor(0xff00_0000)), 0x0106000d => Ok(Val::Cor(0)), _ => Err(format!("recurso do Android não suportado: {i:#x}")) } }

// ---- XML binário
#[derive(Debug, Default)] struct El { nome: String, at: Vec<(u32, String, Val)>, filhos: Vec<El> }
impl El { fn a(&self, id: u32, nome: &str) -> Option<&Val> { self.at.iter().find(|x| if x.0 != 0 { x.0 == id } else { x.1 == nome }).map(|x| &x.2) } fn num(&self, id: u32, nome: &str, p: f32) -> f32 { match self.a(id, nome) { Some(Val::Num(v)) if v.is_finite() => *v, _ => p } }
    fn acha(&self, nome: &str) -> Option<&El> { self.filhos.iter().find(|x| x.nome == nome) } }
fn xml(d: &[u8]) -> R<El> { let (mut p, mut txts, mut ids, mut pilha) = (8, vec![], vec![], vec![El::default()]);
    while p + 8 <= d.len() { let (tipo, cab, t) = (n(d, p, 2)?, n(d, p + 2, 2)?, n(d, p + 4, 4)?); if t < 8 { break } let c = parte(d, p, t)?; match tipo { 1 => txts = textos(c)?, 0x180 => for i in 0..t.saturating_sub(cab) / 4 { ids.push(n(c, cab + i * 4, 4)? as u32) },
        0x102 => { let (o, tam, q) = (cab + n(c, cab + 8, 2)?, n(c, cab + 10, 2)?, n(c, cab + 12, 2)?); let s = |i: usize| txts.get(i).cloned().unwrap_or_default(); let mut e = El { nome: s(n(c, cab + 4, 4)?), ..Default::default() };
            for i in 0..q { let a = o + i * tam; let k = n(c, a + 4, 4)?; e.at.push((ids.get(k).copied().unwrap_or(0), s(k), valor(n(c, a + 15, 1)?, n(c, a + 16, 4)?, &txts))) } if pilha.len() > 32 { return Err("XML fundo demais".into()) } pilha.push(e) }
        0x103 => if pilha.len() > 1 { let e = pilha.pop().unwrap(); pilha.last_mut().unwrap().filhos.push(e) }, _ => {} } p += t }
    pilha.swap_remove(0).filhos.into_iter().next().ok_or("XML vazio".into()) }

// ---- desenho
struct Tela { l: P, cr: P, s: P }
impl Drop for Tela { fn drop(&mut self) { let _ = (|| -> R<()> { unsafe { f!(self.l, "cairo_destroy", (P) -> ())(self.cr); f!(self.l, "cairo_surface_destroy", (P) -> ())(self.s); } Ok(()) })(); } }
unsafe extern "C" fn le(c: P, o: *mut u8, t: u32) -> c_int { let d = &mut *(c as *mut &[u8]); if d.len() < t as usize { return 10 } std::ptr::copy_nonoverlapping(d.as_ptr(), o, t as usize); *d = &d[t as usize..]; 0 }
impl Tela {
    fn nova() -> R<Self> { unsafe { let l = abre(c"libcairo.so.2")?; let s = f!(l, "cairo_image_surface_create", (c_int, c_int, c_int) -> P)(0, LADO as c_int, LADO as c_int); Ok(Tela { l, s, cr: f!(l, "cairo_create", (P) -> P)(s) }) } }
    fn cor(&self, c: u32) -> R<()> { let k = |b: u32| (c >> b & 255) as f64 / 255.0; unsafe { f!(self.l, "cairo_set_source_rgba", (P, f64, f64, f64, f64) -> ())(self.cr, k(16), k(8), k(0), k(24)); f!(self.l, "cairo_paint", (P) -> ())(self.cr) } Ok(()) }
    /// Imagem PNG ou WebP esticada no quadrado (x, y, lado).
    fn imagem(&self, d: &[u8], (x, y, t): (f64, f64, f64)) -> R<()> { unsafe { let l = self.l; let mut mem = vec![];
        let s = if d.starts_with(b"\x89PNG") { let mut r = d; f!(l, "cairo_image_surface_create_from_png_stream", (unsafe extern "C" fn(P, *mut u8, u32) -> c_int, P) -> P)(le, &mut r as *mut &[u8] as P) }
            else if d.starts_with(b"RIFF") { let wp = abre(c"libwebp.so.7")?; let (mut w, mut h) = (0, 0); let q = f!(wp, "WebPDecodeBGRA", (*const u8, usize, *mut c_int, *mut c_int) -> *mut u8)(d.as_ptr(), d.len(), &mut w, &mut h); if q.is_null() { return Err("WebP inválido".into()) }
                mem = std::slice::from_raw_parts(q, w as usize * h as usize * 4).to_vec(); f!(wp, "WebPFree", (P) -> ())(q as P); for p in mem.chunks_exact_mut(4) { let a = p[3] as u32; for c in &mut p[..3] { *c = ((*c as u32 * a + 127) / 255) as u8 } }
                f!(l, "cairo_image_surface_create_for_data", (*mut u8, c_int, c_int, c_int, c_int) -> P)(mem.as_mut_ptr(), 0, w, h, w * 4) } else { return Err("formato de imagem não suportado".into()) };
        let (w, h) = (f!(l, "cairo_image_surface_get_width", (P) -> c_int)(s), f!(l, "cairo_image_surface_get_height", (P) -> c_int)(s)); let ok = f!(l, "cairo_surface_status", (P) -> c_int)(s) == 0 && w > 0 && h > 0;
        if ok { let cr = self.cr; f!(l, "cairo_save", (P) -> ())(cr); f!(l, "cairo_translate", (P, f64, f64) -> ())(cr, x, y); f!(l, "cairo_scale", (P, f64, f64) -> ())(cr, t / w as f64, t / h as f64); f!(l, "cairo_set_source_surface", (P, P, f64, f64) -> ())(cr, s, 0.0, 0.0);
            f!(l, "cairo_pattern_set_filter", (P, c_int) -> ())(f!(l, "cairo_get_source", (P) -> P)(cr), 2); f!(l, "cairo_paint", (P) -> ())(cr); f!(l, "cairo_restore", (P) -> ())(cr) }
        f!(l, "cairo_surface_destroy", (P) -> ())(s); drop(mem); if ok { Ok(()) } else { Err("imagem inválida".into()) } } }
    fn svg(&self, t: &str, (x, y, l): (f64, f64, f64)) -> R<()> { unsafe { let r = abre(c"librsvg-2.so.2")?; let z = std::ptr::null_mut(); let h = f!(r, "rsvg_handle_new_from_data", (*const u8, usize, P) -> P)(t.as_ptr(), t.len(), z); if h.is_null() { return Err("vetor inválido".into()) }
        let ok = f!(r, "rsvg_handle_render_document", (P, P, *const [f64; 4], P) -> c_int)(h, self.cr, &[x, y, l, l], z) != 0; f!(r, "g_object_unref", (P) -> ())(h); if ok { Ok(()) } else { Err("não consegui desenhar o vetor".into()) } } }
    /// Recorte de cantos arredondados do tamanho do ícone inteiro.
    fn cantos(&self) -> R<()> { unsafe { let (l, r) = (self.l, LADO * 14.0 / 64.0); let arco = f!(l, "cairo_arc", (P, f64, f64, f64, f64, f64) -> ()); let q = std::f64::consts::FRAC_PI_2; let m = LADO - r;
        for (x, y, a) in [(m, r, -1.0), (m, m, 0.0), (r, m, 1.0), (r, r, 2.0)] { arco(self.cr, x, y, r, a * q, (a + 1.0) * q) } f!(l, "cairo_close_path", (P) -> ())(self.cr); f!(l, "cairo_clip", (P) -> ())(self.cr) } Ok(()) }
    fn gravar(&self, p: &Path) -> R<()> { let c = std::ffi::CString::new(p.to_string_lossy().as_bytes()).map_err(|e| e.to_string())?; if unsafe { f!(self.l, "cairo_surface_flush", (P) -> ())(self.s); f!(self.l, "cairo_surface_write_to_png", (P, S) -> c_int)(self.s, c.as_ptr()) } == 0 { Ok(()) } else { Err("não consegui gravar o PNG".into()) } }
    /// Quantos pontos saíram pintados: um ícone vazio não serve.
    fn cheia(&self) -> R<bool> { unsafe { f!(self.l, "cairo_surface_flush", (P) -> ())(self.s); let d = f!(self.l, "cairo_image_surface_get_data", (P) -> *const u8)(self.s); if d.is_null() { return Ok(false) } let q = (LADO * LADO) as usize; Ok((0..q).filter(|i| *d.add(i * 4 + 3) > 32).count() > q / 10) } }
}
type Q = (f64, f64, f64);
fn camada(c: &Cx, t: &Tela, v: Val, q: Q, p: u32) -> R<()> { if p > 6 { return Err("ícone fundo demais".into()) } match c.segue(v)? { Val::Cor(k) => t.cor(k), Val::Txt(a) => { let d = c.arquivo(&a)?; if a.ends_with(".xml") || d.starts_with(&[3, 0, 8, 0]) { elemento(c, t, &xml(&d)?, q, p) } else { t.imagem(&d, q) } } _ => Err("ícone de tipo desconhecido".into()) } }
fn elemento(c: &Cx, t: &Tela, e: &El, q: Q, p: u32) -> R<()> { let dentro = |e: &El, q: Q| -> R<()> { match (e.a(0x01010199, "drawable"), e.filhos.first()) { (Some(v), _) => camada(c, t, v.clone(), q, p + 1), (None, Some(f)) => elemento(c, t, f, q, p + 1), _ => Err(format!("{} sem desenho", e.nome)) } }; match &*e.nome {
    // o desenho tem 108 unidades e só as 72 do meio aparecem
    "adaptive-icon" => { let m = q.2 * 108.0 / 72.0; let q = (q.0 - (m - q.2) / 2.0, q.1 - (m - q.2) / 2.0, m); if let Some(b) = e.acha("background") { dentro(b, q)? } dentro(e.acha("foreground").ok_or("ícone sem a camada da frente")?, q) }
    "bitmap" => camada(c, t, e.a(0x01010119, "src").cloned().ok_or("bitmap sem imagem")?, q, p + 1),
    "color" => camada(c, t, e.a(0x010101a5, "color").cloned().ok_or("cor vazia")?, q, p + 1),
    "shape" => camada(c, t, e.acha("solid").and_then(|s| s.a(0x010101a5, "color")).cloned().ok_or("forma sem cor lisa")?, q, p + 1),
    "inset" => { let g = |i, m| match e.a(i, m).or(e.a(0x010104b5, "inset")) { Some(Val::Parte(v)) => q.2 * *v as f64, Some(Val::Num(v)) => q.2 * *v as f64 / 108.0, _ => 0.0 }; let (a, b, c2) = (g(0x010101b7, "insetLeft"), g(0x010101b8, "insetRight"), g(0x010101b9, "insetTop")); if a + b >= q.2 { return Err("margem maior que o ícone".into()) } dentro(e, (q.0 + a, q.1 + c2, q.2 - a - b)) }
    "layer-list" => { for i in &e.filhos { dentro(i, q)? } Ok(()) }
    "vector" => t.svg(&vetor(c, e)?, q),
    x => Err(format!("desenho do Android não suportado: {x}")) } }
/// VectorDrawable e SVG usam a mesma linguagem de traçado; mudam os nomes dos atributos.
fn vetor(c: &Cx, e: &El) -> R<String> { let (w, h) = (e.num(0x01010402, "viewportWidth", 0.0), e.num(0x01010403, "viewportHeight", 0.0)); if !(w > 0.0 && h > 0.0) { return Err("vetor sem tamanho".into()) }
    fn dentro(c: &Cx, e: &El, o: &mut String) -> R<()> { for x in &e.filhos { let g = |i, n| x.num(i, n, 0.0); match &*x.nome {
        "group" => { let (px, py) = (g(0x010101b5, "pivotX"), g(0x010101b6, "pivotY")); *o += &format!("<g transform=\"translate({} {}) rotate({}) scale({} {}) translate({} {})\">", g(0x0101045a, "translateX") + px, g(0x0101045b, "translateY") + py, g(0x01010326, "rotation"), x.num(0x01010324, "scaleX", 1.0), x.num(0x01010325, "scaleY", 1.0), -px, -py); dentro(c, x, o)?; *o += "</g>" }
        "path" => { let d = match x.a(0x01010405, "pathData").cloned().map(|v| c.segue(v)).transpose()? { Some(Val::Txt(d)) if d.bytes().all(|b| b.is_ascii_alphanumeric() || b" ,.+-\n\t\r".contains(&b)) => d, _ => return Err("traçado inválido".into()) };
            let cor = |i, n: &str| -> R<(String, f32)> { Ok(match x.a(i, n).cloned().map(|v| c.segue(v)).transpose()? { None => ("none".into(), 1.0), Some(Val::Cor(k)) => (format!("#{:06x}", k & 0xff_ffff), (k >> 24) as f32 / 255.0), _ => return Err("cor do vetor não suportada".into()) }) };
            let ((a, aa), (b, ba)) = (cor(0x01010404, "fillColor")?, cor(0x01010406, "strokeColor")?); let regra = if x.num(0x0101051e, "fillType", 0.0) == 1.0 { "evenodd" } else { "nonzero" };
            *o += &format!("<path d=\"{d}\" fill=\"{a}\" fill-opacity=\"{}\" fill-rule=\"{regra}\" stroke=\"{b}\" stroke-opacity=\"{}\" stroke-width=\"{}\"/>", aa * x.num(0x010104cc, "fillAlpha", 1.0), ba * x.num(0x010104cb, "strokeAlpha", 1.0), g(0x01010407, "strokeWidth")) }
        y => return Err(format!("vetor com {y} não suportado")) } } Ok(()) }
    let mut o = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w} {h}\">"); dentro(c, e, &mut o)?; Ok(o + "</svg>") }
/// Desenha em `saida` o ícone declarado no manifesto. `apks`: o principal e, se houver, as partes por densidade, todos já conferidos.
pub fn extrair(apks: &[&[u8]], saida: &Path) -> R<()> {
    let mut c = Cx { apks: vec![] }; for d in apks { let i = itens(d)?; let arsc = i.get("resources.arsc").map(|x| ler(d, x)).transpose()?.unwrap_or_default(); c.apks.push(Apk { d, itens: i, arsc }) }
    let mut v = None; for a in &c.apks { let Some(m) = a.itens.get("AndroidManifest.xml") else { continue }; if let Some(x) = xml(&ler(a.d, m)?)?.acha("application").and_then(|e| e.a(0x01010002, "icon")) { v = Some(x.clone()); break } }
    // do melhor para o pior: se o adaptável usar algo que não sei desenhar, sobra o antigo em PNG
    let v = v.ok_or("o manifesto não tem ícone")?; let mut o = vec![]; if let Val::Ref(i) = v { for a in c.apks.iter().filter(|a| !a.arsc.is_empty()) { procura(&a.arsc, i, &mut o)? } o.sort_by_key(|x| std::cmp::Reverse(x.0)) } else { o.push((0, v)) }
    let mut erro = "o ícone do manifesto não está nos recursos".to_string(); for (_, v) in o { let t = Tela::nova()?; t.cantos()?; match camada(&c, &t, v, (0.0, 0.0, LADO), 0) { Err(e) => { erro = e; continue } Ok(()) if !t.cheia()? => { erro = "o ícone saiu vazio".into(); continue } _ => {} }
        let novo = saida.with_extension("novo"); t.gravar(&novo)?; return std::fs::rename(&novo, saida).map_err(|e| e.to_string()) } Err(erro)
}
#[cfg(test)] mod t { use super::*;
    /// Com um APK em CAMADA_TESTE_ICONE (vários separados por ":"), grava o ícone em CAMADA_TESTE_SAIDA.
    #[test] fn icone_de_apk() { let Some(a) = std::env::var_os("CAMADA_TESTE_ICONE") else { return }; let v: Vec<Vec<u8>> = std::env::split_paths(&a).map(|p| std::fs::read(p).unwrap()).collect(); extrair(&v.iter().map(|x| &x[..]).collect::<Vec<_>>(), Path::new(&std::env::var("CAMADA_TESTE_SAIDA").unwrap())).unwrap() }
    #[test] fn dados_ruins() { let c = Cx { apks: vec![] }; assert!(xml(&[]).is_err() && xml(&[3, 0, 8, 0, 8, 0, 0, 0]).is_err()); assert!(procura(&[2, 0, 12, 0], 1, &mut vec![]).is_ok()); assert!(procura(b"x", 1, &mut vec![]).is_err()); assert!(c.segue(Val::Ref(0x7f010000)).is_err()); assert_eq!(c.segue(Val::Ref(0x0106000b)), Ok(Val::Cor(!0))); assert_eq!(valor(5, 0x6c01, &[]), Val::Num(108.0));
        let t = Tela::nova().unwrap(); assert!(t.imagem(b"\x89PNGlixo", (0.0, 0.0, 9.0)).is_err()); assert!(t.imagem(b"GIF8", (0.0, 0.0, 9.0)).is_err()); assert!(!t.cheia().unwrap()); t.cor(!0).unwrap(); assert!(t.cheia().unwrap()); } }
