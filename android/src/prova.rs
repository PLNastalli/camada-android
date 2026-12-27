//! The engine that opens is always Roblox's. The APK's signature covers the file in pieces of 1 MiB; instead of keeping the APK (240 MB), installing keeps the signed part,
//! the list of piece checksums and the index (less than 1 MB). With that, every start checks what is on the disk again against Roblox Corporation's certificate.
//! Part of the protection against executors: there is no option, variable or file that turns it off (see protecao.rs and docs/ARCHITECTURE.md).
use crate::{c::*, pacote::{self, *}};
use std::{collections::BTreeMap, path::Path};
type R<T> = Result<T, String>;
/// The file name on disk since 0.3.13. It never changes: under another name, everyone would have to download Roblox again.
pub const ARQ: &str = "assinatura";
const MARCA: &[u8] = b"CAMADA-PROVA-1\n";
const M: usize = 1 << 20;
/// Checks the signed part and returns the APK checksum it guarantees.
type Assina = fn(&[u8]) -> R<Vec<u8>>;
fn poe(o: &mut Vec<u8>, d: &[u8]) { o.extend((d.len() as u32).to_le_bytes()); o.extend(d) }
/// Name on disk of an APK file that gets installed.
pub fn destino(nome: &str) -> Option<&str> { if nome == LIB { Some("libroblox.so") } else { (nome.starts_with("assets/") && !nome.ends_with('/')).then_some(nome) } }
/// Keeps the proof of the APKs, which have already been through the full check.
pub fn gravar(dir: &Path, apks: &[&[u8]]) -> R<()> {
    let mut o = MARCA.to_vec();
    for d in apks { let (v2, ini, cd) = assinatura(d)?; poe(&mut o, v2); poe(&mut o, &somas(d, ini, cd)?); let e = fim_zip(d)?; poe(&mut o, &[&d[cd..e], &final_assinado(d, e, ini)].concat());
        // the engine comes uncompressed: keeping what is missing to complete its first and last pieces is enough
        let (mut antes, mut depois) = (&d[..0], &d[..0]); if let Some(i) = itens(d)?.get(LIB).filter(|i| i.metodo == 0) { let c = inicio(d, i)?; let f = c + i.tam; if f > ini { return Err("corrupted ZIP index".into()) } antes = &d[i.pos / M * M..c]; depois = &d[f..f.next_multiple_of(M).min(ini)] }
        poe(&mut o, antes); poe(&mut o, depois); }
    std::fs::write(dir.join(ARQ), o).map_err(|e| format!("write: {e}"))
}
struct Motor { item: Item, somas: Vec<u8>, antes: Vec<u8>, depois: Vec<u8> }
struct Prova { motor: Motor, itens: BTreeMap<String, Item> }
fn abrir(dir: &Path, assina: Assina) -> R<Prova> {
    let t = std::fs::read(dir.join(ARQ)).map_err(|_| "this copy of Roblox doesn't have the proof of its signature")?; let mut r = t.strip_prefix(MARCA).ok_or("invalid proof of the signature")?; let (mut motor, mut todos) = (None, BTreeMap::new());
    while !r.is_empty() { let mut v = [&r[..0]; 5]; for x in &mut v { let (a, b) = bloco(r)?; *x = a; r = b } let [v2, somas, fim, antes, depois] = v;
        if junta(somas)?[..] != assina(v2)?[..] { return Err("invalid proof of the signature".into()) }
        // the index is signed too: the names, the sizes and the engine's position come from it
        let e = fim_zip(fim)?; let ini = n(fim, e + 16, 4)?; let indice = [pedacos(&fim[..e])?, pedacos(&fim[e..])?].concat(); let p = ini.div_ceil(M) * 32; if somas.get(p..) != Some(&indice[..]) { return Err("invalid proof of the signature".into()) }
        for (nome, i) in indice_zip(fim, 0, n(fim, e + 10, 2)?)? { if nome == LIB { motor = Some(Motor { item: i, somas: somas[..p].to_vec(), antes: antes.to_vec(), depois: depois.to_vec() }) } else if destino(&nome).is_some() { todos.insert(nome, i); } } }
    Ok(Prova { motor: motor.ok_or("proof of the signature without the engine")?, itens: todos })
}
/// File mapped read-only, so that a copy of the engine doesn't take up memory.
struct Mapa(P, usize);
extern "C" { fn munmap(a: P, n: usize) -> c_int; }
impl Mapa { fn novo(p: &Path) -> R<Self> { use std::os::fd::AsRawFd; let e = |e: std::io::Error| format!("{}: {e}", p.file_name().unwrap_or_default().to_string_lossy()); let f = std::fs::File::open(p).map_err(e)?; let t = f.metadata().map_err(e)?.len() as usize; if t == 0 { return Ok(Mapa(std::ptr::null_mut(), 0)) }
        let a = unsafe { mmap(std::ptr::null_mut(), t, 1, 2, f.as_raw_fd(), 0) }; if a as isize == -1 { Err("mmap failed".into()) } else { Ok(Mapa(a, t)) } }
    fn d(&self) -> &[u8] { if self.1 == 0 { &[] } else { unsafe { std::slice::from_raw_parts(self.0 as *const u8, self.1) } } } }
impl Drop for Mapa { fn drop(&mut self) { if self.1 > 0 { unsafe { munmap(self.0, self.1); } } } }
/// Splits `total` tasks among a few cores; each one stops at its first error.
fn dividir(total: usize, f: impl Fn(usize) -> R<()> + Sync) -> R<()> { let q = std::thread::available_parallelism().map_or(2, |x| x.get()).clamp(1, 8); let prox = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| { let t: Vec<_> = (0..q).map(|_| s.spawn(|| loop { let i = prox.fetch_add(1, std::sync::atomic::Ordering::Relaxed); if i >= total { return Ok(()) } f(i)? })).collect(); t.into_iter().map(|t| t.join().unwrap_or(Err("the check failed".into()))).collect() }) }
fn igual_ao_indice(p: &Path, i: &Item) -> R<()> { let m = Mapa::novo(p)?; if m.d().len() == i.tam && crc32(m.d())? as usize == i.crc { Ok(()) } else { Err(format!("{} was changed", p.file_name().unwrap_or_default().to_string_lossy())) } }
fn motor_ok(dir: &Path, m: &Motor) -> R<()> {
    let p = dir.join("libroblox.so"); let ruim = || "Roblox's engine was changed".to_string(); if m.item.metodo != 0 { return igual_ao_indice(&p, &m.item).map_err(|_| ruim()) }
    let a = Mapa::novo(&p)?; let d = a.d(); let c0 = m.item.pos / M; let topo = m.item.pos - c0 * M; if d.len() != m.item.tam || inicio_em(&m.antes, topo)? != m.antes.len() { return Err(ruim()) }
    let partes = [&m.antes[..], d, &m.depois[..]]; let total: usize = partes.iter().map(|x| x.len()).sum();
    dividir(total.div_ceil(M), |k| { let (a, b) = (k * M, ((k + 1) * M).min(total)); let mut o = 0; let mut v: Vec<&[u8]> = vec![]; for x in partes { let (i, f) = (a.max(o), b.min(o + x.len())); if i < f { v.push(&x[i - o..f - o]) } o += x.len() }
        if m.somas.get((c0 + k) * 32..(c0 + k + 1) * 32) == Some(&pedaco(&v)?[..]) { Ok(()) } else { Err(ruim()) } })
}
/// The engine only: this is the last thing before it is loaded, in the game's own process.
pub fn motor(lib: &Path) -> R<()> { let dir = lib.parent().unwrap_or(Path::new(".")); if lib.file_name().is_none_or(|n| n != "libroblox.so") { return Err("only opens the engine installed by camada-android itself".into()) } motor_ok(dir, &abrir(dir, pacote::assinado)?.motor) }
/// The engine and the resources (these by size and by the CRC in the signed index).
pub fn tudo(dir: &Path) -> R<()> { tudo_com(dir, pacote::assinado) }
fn tudo_com(dir: &Path, assina: Assina) -> R<()> { let p = abrir(dir, assina)?; motor_ok(dir, &p.motor)?; let v: Vec<_> = p.itens.iter().collect(); dividir(v.len(), |k| igual_ao_indice(&dir.join(v[k].0), v[k].1)) }

#[cfg(test)] mod t { use super::*;
    /// Fake APK with the signing block in the right place; in the test, the "signed part" is the checksum itself.
    fn apk(motor: &[u8], metodo: u8) -> Vec<u8> { let (mut d, mut c) = (vec![], vec![]); let e: [(&str, &[u8], u8); 3] = [("assets/content/a.txt", b"textura", 0), (LIB, motor, metodo), ("assets/ssl/cacert.pem", b"certificado", 0)];
        for (k, v, m) in e { let p = d.len() as u32; let t = (v.len() as u32).to_le_bytes(); let nl = (k.len() as u16).to_le_bytes(); let crc = crc32(v).unwrap().to_le_bytes(); d.extend(b"PK\x03\x04\0\0\0\0"); d.extend([m, 0, 0, 0, 0, 0]); d.extend(crc); d.extend(t); d.extend(t); d.extend(nl); d.extend([0, 0]); d.extend(k.bytes()); d.extend(v);
            c.extend(b"PK\x01\x02\0\0\0\0\0\0"); c.extend([m, 0, 0, 0, 0, 0]); c.extend(crc); c.extend(t); c.extend(t); c.extend(nl); c.extend([0; 12]); c.extend(p.to_le_bytes()); c.extend(k.bytes()); }
        let ini = d.len(); let mut f = b"PK\x05\x06\0\0\0\0\x03\0\x03\0".to_vec(); f.extend((c.len() as u32).to_le_bytes()); f.extend([0; 6]); let fecha = |v2: &[u8]| { let t = (12 + v2.len() + 24) as u64; let mut a = d.clone(); a.extend(t.to_le_bytes()); a.extend((v2.len() as u64 + 4).to_le_bytes()); a.extend(0x7109_871au32.to_le_bytes()); a.extend(v2); a.extend(t.to_le_bytes()); a.extend(b"APK Sig Block 42"); let cd = a.len(); a.extend(&c); let mut f = f.clone(); f[16..20].copy_from_slice(&(cd as u32).to_le_bytes()); a.extend(f); (a, cd) };
        let (a, cd) = fecha(&[0; 32]); let s = junta(&somas(&a, ini, cd).unwrap()).unwrap(); fecha(&s).0 }
    fn soma_dita(v2: &[u8]) -> R<Vec<u8>> { Ok(v2.to_vec()) }
    fn instala(nome: &str, a: &[u8], motor: &[u8]) -> std::path::PathBuf { let d = std::env::temp_dir().join(format!("camada-prova-{nome}-{}", std::process::id())); std::fs::create_dir_all(d.join("assets/content")).unwrap(); std::fs::create_dir_all(d.join("assets/ssl")).unwrap(); std::fs::write(d.join("libroblox.so"), motor).unwrap(); std::fs::write(d.join("assets/content/a.txt"), "textura").unwrap(); std::fs::write(d.join("assets/ssl/cacert.pem"), "certificado").unwrap(); gravar(&d, &[a]).unwrap(); d }
    #[test] fn only_what_the_signature_covers() { for tam in [10, M - 200, M, 3 * M + 12345] { let so: Vec<u8> = (0..tam).map(|i| (i * 31 >> 7) as u8).collect(); let d = instala(&tam.to_string(), &apk(&so, 0), &so); let confere = || tudo_com(&d, soma_dita); confere().unwrap();
        for i in [0, tam / 2, tam - 1] { let mut r = so.clone(); r[i] ^= 1; std::fs::write(d.join("libroblox.so"), &r).unwrap(); assert!(confere().unwrap_err().contains("engine"), "byte {i} of {tam}"); }
        for r in [&so[..tam - 1], &[&so[..], b"x"].concat(), b""] { std::fs::write(d.join("libroblox.so"), r).unwrap(); assert!(confere().is_err()); } std::fs::write(d.join("libroblox.so"), &so).unwrap(); confere().unwrap();
        std::fs::write(d.join("assets/ssl/cacert.pem"), "outro").unwrap(); assert!(confere().unwrap_err().contains("cacert")); std::fs::write(d.join("assets/ssl/cacert.pem"), "certificado").unwrap();
        // touching the proof, or removing it, doesn't pass either; and the real signature refuses this fake APK
        let p = std::fs::read(d.join(ARQ)).unwrap(); for i in (0..p.len()).step_by(p.len() / 97 + 1) { let mut r = p.clone(); r[i] ^= 1; std::fs::write(d.join(ARQ), r).unwrap(); assert!(confere().is_err(), "proof, byte {i} of {}; engine {tam}", p.len()); std::fs::write(d.join(ARQ), &p[..i]).unwrap(); assert!(confere().is_err()); } std::fs::write(d.join(ARQ), &p).unwrap(); confere().unwrap(); assert!(tudo(&d).is_err() && motor(&d.join("libroblox.so")).is_err());
        std::fs::remove_file(d.join(ARQ)).unwrap(); assert!(confere().is_err()); std::fs::remove_dir_all(&d).unwrap(); } }
    #[test] fn compressed_engine() { let so = vec![7; 5000]; let d = instala("z", &apk(&so, 8), &so); tudo_com(&d, soma_dita).unwrap(); std::fs::write(d.join("libroblox.so"), vec![8; 5000]).unwrap(); assert!(tudo_com(&d, soma_dita).is_err()); std::fs::remove_dir_all(&d).unwrap(); }
}
