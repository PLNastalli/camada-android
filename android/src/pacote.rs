//! Baixa, confere e extrai o pacote oficial do Roblox. O site de download não precisa ser confiável:
//! só é aceito um APK cuja assinatura v2 cobre o arquivo inteiro e foi feita com o certificado da Roblox Corporation.
use crate::c::*;
use std::{collections::BTreeMap, io::Write, path::{Path, PathBuf}, sync::{atomic::{AtomicU32, AtomicU64, Ordering::SeqCst}, Mutex}};
type R<T> = Result<T, String>;
/// SHA-256 do certificado de assinatura da Roblox Corporation.
const CERT: &str = "44932ea35a17a267372d71b54d1a0cb3da0dca5113e94406ae2fe18090ba1477";
const API: &str = "https://api.pureapk.com/m/v3/cms/app_version?hl=en-US&package_name=com.roblox.client";
/// Ícone oficial, tirado do APK de cada pessoa.
pub const ICONE: &str = "icone-roblox.png";
pub const LIB: &str = "lib/x86_64/libroblox.so";

macro_rules! fun { ($l:expr, $n:literal, ($($t:ty),*) -> $r:ty) => {{ let p = dlsym($l, concat!($n, "\0").as_ptr() as S); if p.is_null() { return Err(format!("função ausente: {}", $n)) } std::mem::transmute::<P, unsafe extern "C" fn($($t),*) -> $r>(p) }} }
fn lib(n: &[&std::ffi::CStr]) -> R<P> { for x in n { let l = unsafe { dlopen(x.as_ptr(), 2) }; if !l.is_null() { return Ok(l) } } Err(format!("biblioteca do sistema ausente: {}", n[0].to_string_lossy())) }
pub fn n(d: &[u8], o: usize, t: usize) -> R<usize> { let b = o.checked_add(t).and_then(|f| d.get(o..f)).ok_or("arquivo truncado")?; Ok(b.iter().rev().fold(0usize, |a, x| a << 8 | *x as usize)) }
pub fn parte(d: &[u8], o: usize, t: usize) -> R<&[u8]> { o.checked_add(t).and_then(|f| d.get(o..f)).ok_or("arquivo truncado".into()) }
/// Bloco precedido do tamanho em 32 bits; devolve o bloco e o resto.
pub fn bloco(d: &[u8]) -> R<(&[u8], &[u8])> { let t = n(d, 0, 4)?; Ok((parte(d, 4, t)?, &d[4 + t..])) }

// ---- criptografia (libcrypto do sistema)
fn cripto() -> R<P> { lib(&[c"libcrypto.so.3", c"libcrypto.so.4", c"libcrypto.so.1.1"]) }
fn sha256(partes: &[&[u8]]) -> R<[u8; 32]> { unsafe {
    let l = cripto()?; let c = fun!(l, "EVP_MD_CTX_new", () -> P)(); let mut o = [0u8; 32]; if c.is_null() { return Err("sem memória".into()) }
    let mut ok = fun!(l, "EVP_DigestInit_ex", (P, P, P) -> c_int)(c, fun!(l, "EVP_sha256", () -> P)(), std::ptr::null_mut()) == 1;
    for p in partes { ok &= fun!(l, "EVP_DigestUpdate", (P, *const u8, usize) -> c_int)(c, p.as_ptr(), p.len()) == 1 }
    ok &= fun!(l, "EVP_DigestFinal_ex", (P, *mut u8, P) -> c_int)(c, o.as_mut_ptr(), std::ptr::null_mut()) == 1; fun!(l, "EVP_MD_CTX_free", (P) -> ())(c);
    if ok { Ok(o) } else { Err("falha ao calcular SHA-256".into()) } } }
pub fn soma(d: &[u8]) -> R<String> { sha256(&[d]).map(|s| hex(&s)) }
/// AES-256-GCM: número único (12 bytes) + dados + etiqueta (16 bytes).
pub fn cifrar(k: &[u8; 32], d: &[u8]) -> R<Vec<u8>> { use std::io::Read; let mut iv = [0u8; 12]; std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut iv)).map_err(|e| e.to_string())?; gcm(k, &iv, d, None).map(|x| [&iv[..], &x].concat()) }
pub fn decifrar(k: &[u8; 32], d: &[u8]) -> R<Vec<u8>> { if d.len() < 28 { return Err("curto demais".into()) } let (iv, r) = d.split_at(12); let (c, e) = r.split_at(r.len() - 16); gcm(k, iv, c, Some(e)) }
fn gcm(k: &[u8; 32], iv: &[u8], d: &[u8], etiqueta: Option<&[u8]>) -> R<Vec<u8>> { unsafe { let l = cripto()?; let z = std::ptr::null_mut::<c_void>(); let c = fun!(l, "EVP_CIPHER_CTX_new", () -> P)(); if c.is_null() { return Err("sem memória".into()) }
    let ctrl = fun!(l, "EVP_CIPHER_CTX_ctrl", (P, c_int, c_int, P) -> c_int); let livre = fun!(l, "EVP_CIPHER_CTX_free", (P) -> ()); let alg = fun!(l, "EVP_aes_256_gcm", () -> P)(); let (ini, upd, fim) = (fun!(l, "EVP_CipherInit_ex", (P, P, P, *const u8, *const u8, c_int) -> c_int), fun!(l, "EVP_CipherUpdate", (P, *mut u8, *mut c_int, *const u8, c_int) -> c_int), fun!(l, "EVP_CipherFinal_ex", (P, *mut u8, *mut c_int) -> c_int));
    let mut o = vec![0u8; d.len() + 32]; let (mut a, mut b) = (0, 0); let mut ok = ini(c, alg, z, k.as_ptr(), iv.as_ptr(), etiqueta.is_none() as c_int) == 1 && upd(c, o.as_mut_ptr(), &mut a, d.as_ptr(), d.len() as c_int) == 1;
    if let Some(e) = etiqueta { ok = ok && ctrl(c, 0x11, 16, e.as_ptr() as P) == 1 } ok = ok && fim(c, o.as_mut_ptr().add(a as usize), &mut b) == 1; o.truncate((a + b) as usize); if ok && etiqueta.is_none() { let mut e = [0u8; 16]; ok = ctrl(c, 0x10, 16, e.as_mut_ptr() as P) == 1; o.extend(e) } livre(c); if ok { Ok(o) } else { Err("não consegui cifrar ou decifrar".into()) } } }
fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }
/// RSA PKCS#1 v1.5 com SHA-256, usando a chave de dentro do certificado.
pub fn rsa(cert: &[u8], dados: &[u8], ass: &[u8]) -> R<bool> { unsafe {
    let l = cripto()?; let z = std::ptr::null_mut(); let mut p = cert.as_ptr(); let x = fun!(l, "d2i_X509", (P, *mut *const u8, c_long) -> P)(z, &mut p, cert.len() as c_long); if x.is_null() { return Err("certificado inválido".into()) }
    let k = fun!(l, "X509_get_pubkey", (P) -> P)(x); let c = fun!(l, "EVP_MD_CTX_new", () -> P)();
    let ok = !k.is_null() && !c.is_null() && fun!(l, "EVP_DigestVerifyInit", (P, P, P, P, P) -> c_int)(c, z, fun!(l, "EVP_sha256", () -> P)(), z, k) == 1
        && fun!(l, "EVP_DigestVerify", (P, *const u8, usize, *const u8, usize) -> c_int)(c, ass.as_ptr(), ass.len(), dados.as_ptr(), dados.len()) == 1;
    fun!(l, "EVP_MD_CTX_free", (P) -> ())(c); fun!(l, "EVP_PKEY_free", (P) -> ())(k); fun!(l, "X509_free", (P) -> ())(x); Ok(ok) } }

/// Confere a própria criptografia do sistema com um certificado de teste, assinado por ele mesmo: o original passa e o alterado não.
pub fn provar_cripto() -> R<()> { let c: &[u8] = include_bytes!("prova.der"); let t = 4 + ((parte(c, 6, 2)?[0] as usize) << 8 | c[7] as usize); let (corpo, ass) = (parte(c, 4, t)?, &c[c.len() - 256..]);
    if hex(&sha256(&[b"a", b"bc"])?) != "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad" { return Err("SHA-256 errado".into()) }
    let mut ruim = corpo.to_vec(); ruim[t / 2] ^= 1; if rsa(c, corpo, ass)? && !rsa(c, &ruim, ass)? { Ok(()) } else { Err("verificação de assinatura errada".into()) } }

// ---- ZIP
pub struct Item { pub metodo: usize, comp: usize, pub tam: usize, pub pos: usize, pub crc: usize }
pub fn fim_zip(d: &[u8]) -> R<usize> { (d.len().saturating_sub(65557)..=d.len().saturating_sub(22)).rev().find(|i| d[*i..].starts_with(b"PK\x05\x06") && n(d, i + 20, 2).is_ok_and(|c| i + 22 + c == d.len())).ok_or("não é um arquivo ZIP/APK".into()) }
pub fn itens(d: &[u8]) -> R<BTreeMap<String, Item>> {
    let e = fim_zip(d)?; indice_zip(d, n(d, e + 16, 4)?, n(d, e + 10, 2)?)
}
/// Índice do ZIP a partir da posição `p`, com `q` entradas.
pub fn indice_zip(d: &[u8], mut p: usize, q: usize) -> R<BTreeMap<String, Item>> {
    let mut m = BTreeMap::new();
    for _ in 0..q { if parte(d, p, 4)? != b"PK\x01\x02" { return Err("índice do ZIP corrompido".into()) }
        let nome = std::str::from_utf8(parte(d, p + 46, n(d, p + 28, 2)?)?).map_err(|_| "nome inválido no ZIP")?.to_string();
        if m.insert(nome, Item { metodo: n(d, p + 10, 2)?, comp: n(d, p + 20, 4)?, tam: n(d, p + 24, 4)?, pos: n(d, p + 42, 4)?, crc: n(d, p + 16, 4)? }).is_some() { return Err("nome repetido no ZIP".into()) }
        p += 46 + n(d, p + 28, 2)? + n(d, p + 30, 2)? + n(d, p + 32, 2)?; }
    Ok(m)
}
/// Onde começam os dados da entrada cujo cabeçalho está em `p`.
pub fn inicio_em(d: &[u8], p: usize) -> R<usize> { if parte(d, p, 4)? != b"PK\x03\x04" { return Err("entrada do ZIP corrompida".into()) } Ok(p + 30 + n(d, p + 26, 2)? + n(d, p + 28, 2)?) }
pub fn inicio(d: &[u8], i: &Item) -> R<usize> { let c = inicio_em(d, i.pos)?; parte(d, c, i.comp)?; Ok(c) }
pub fn crc32(d: &[u8]) -> R<u32> { unsafe { let l = lib(&[c"libz.so.1"])?; let f = fun!(l, "crc32", (u64, *const u8, u32) -> u64); Ok(d.chunks(1 << 30).fold(0, |c, x| f(c, x.as_ptr(), x.len() as u32)) as u32) } }
pub fn ler(d: &[u8], i: &Item) -> R<Vec<u8>> {
    let c = parte(d, inicio(d, i)?, i.comp)?;
    match i.metodo { 0 if i.comp == i.tam => Ok(c.to_vec()), 8 if i.tam < 1 << 30 => unsafe {
        // z_stream do zlib em x86-64: next_in, avail_in, total_in, next_out, avail_out, total_out, ... (112 bytes)
        let l = lib(&[c"libz.so.1"])?; let mut o = vec![0u8; i.tam]; let mut z = [0u64; 14]; let mut sobra = 0u8;
        z[0] = c.as_ptr() as u64; z[1] = c.len() as u64; z[3] = if i.tam == 0 { &mut sobra as *mut u8 as u64 } else { o.as_mut_ptr() as u64 }; z[4] = i.tam.max(1) as u64;
        if fun!(l, "inflateInit2_", (*mut u64, c_int, S, c_int) -> c_int)(z.as_mut_ptr(), -15, c"1.2.11".as_ptr(), 112) != 0 { return Err("zlib não iniciou".into()) }
        let r = fun!(l, "inflate", (*mut u64, c_int) -> c_int)(z.as_mut_ptr(), 4); let feito = z[5] as usize; fun!(l, "inflateEnd", (*mut u64) -> c_int)(z.as_mut_ptr());
        if r == 1 && feito == i.tam { Ok(o) } else { Err("dados comprimidos corrompidos".into()) } },
        m => Err(format!("compressão {m} não suportada")) }
}

// ---- assinatura APK v2
/// (parte v2 do bloco de assinatura, onde o bloco começa, onde o índice começa)
pub fn assinatura(d: &[u8]) -> R<(&[u8], usize, usize)> {
    let e = fim_zip(d)?; let cd = n(d, e + 16, 4)?; if cd < 32 || cd > e || parte(d, cd - 16, 16)? != b"APK Sig Block 42" { return Err("o APK não tem assinatura v2".into()) }
    let t = n(d, cd - 24, 8)?; let ini = cd.checked_sub(t).and_then(|x| x.checked_sub(8)).ok_or("bloco de assinatura inválido")?; if n(d, ini, 8)? != t { return Err("bloco de assinatura inválido".into()) }
    let (mut p, mut v2) = (ini + 8, None); while p < cd - 24 { let t = n(d, p, 8)?; if t < 4 { return Err("bloco de assinatura inválido".into()) } if n(d, p + 8, 4)? == 0x7109_871a { v2 = Some(parte(d, p + 12, t - 4)?) } p = p.checked_add(8 + t).ok_or("bloco de assinatura inválido")?; }
    Ok((v2.ok_or("o APK não tem assinatura v2")?, ini, cd))
}
/// Confere o certificado e a assinatura, e devolve a soma do conteúdo que a Roblox assinou.
pub fn assinado(v2: &[u8]) -> R<Vec<u8>> {
    let (assinantes, _) = bloco(v2)?; let (a, resto) = bloco(assinantes)?; if !resto.is_empty() { return Err("mais de um assinante".into()) }
    let (dados, a) = bloco(a)?; let (asss, _) = bloco(a)?; let (digs, r) = bloco(dados)?; let (certs, _) = bloco(r)?; let (cert, _) = bloco(certs)?;
    if hex(&sha256(&[cert])?) != CERT { return Err("o APK não foi assinado pela Roblox Corporation".into()) }
    let acha = |mut l: &[u8]| -> R<Vec<u8>> { while !l.is_empty() { let (x, r) = bloco(l)?; if n(x, 0, 4)? == 0x103 { return Ok(bloco(&x[4..])?.0.to_vec()) } l = r } Err("algoritmo de assinatura não suportado".into()) };
    let (dig, ass) = (acha(digs)?, acha(asss)?); if rsa(cert, dados, &ass)? { Ok(dig) } else { Err("assinatura inválida".into()) }
}
// o conteúdo assinado: antes do bloco, índice e final (com a posição do índice apontando para o bloco), em pedaços de 1 MiB
pub fn pedaco(partes: &[&[u8]]) -> R<[u8; 32]> { let t = (partes.iter().map(|x| x.len()).sum::<usize>() as u32).to_le_bytes(); sha256(&[&[&[0xa5][..], &t], partes].concat()) }
pub fn pedacos(d: &[u8]) -> R<Vec<u8>> { let mut h = vec![]; for c in d.chunks(1 << 20) { h.extend(pedaco(&[c])?) } Ok(h) }
pub fn final_assinado(d: &[u8], e: usize, ini: usize) -> Vec<u8> { let mut f = d[e..].to_vec(); f[16..20].copy_from_slice(&(ini as u32).to_le_bytes()); f }
pub fn somas(d: &[u8], ini: usize, cd: usize) -> R<Vec<u8>> { let e = fim_zip(d)?; Ok([pedacos(&d[..ini])?, pedacos(&d[cd..e])?, pedacos(&final_assinado(d, e, ini))?].concat()) }
pub fn junta(somas: &[u8]) -> R<[u8; 32]> { sha256(&[&[0x5a], &(somas.len() as u32 / 32).to_le_bytes(), somas]) }
fn conferir(d: &[u8]) -> R<()> { let (v2, ini, cd) = assinatura(d)?; let dig = assinado(v2)?; if junta(&somas(d, ini, cd)?)?[..] == dig[..] { Ok(()) } else { Err("o APK foi alterado depois de assinado".into()) } }
/// Lista de textos dos formatos binários do Android.
pub fn textos(c: &[u8]) -> R<Vec<String>> { let mut txts = vec![]; let (q, utf8, base) = (n(c, 8, 4)?, n(c, 16, 4)? & 0x100 != 0, n(c, 20, 4)?); for i in 0..q { let mut o = base + n(c, 28 + i * 4, 4)?;
    txts.push(if utf8 { o += if n(c, o, 1)? > 127 { 2 } else { 1 }; let mut l = n(c, o, 1)?; o += 1; if l > 127 { l = (l & 127) << 8 | n(c, o, 1)?; o += 1 } String::from_utf8_lossy(parte(c, o, l)?).into_owned() }
        else { let l = n(c, o, 2)?; if l > 0x7fff { String::new() } else { String::from_utf16_lossy(&parte(c, o + 2, l * 2)?.chunks(2).map(|x| u16::from_le_bytes([x[0], x[1]])).collect::<Vec<_>>()) } }) } Ok(txts) }
/// (pacote, versão, código) do AndroidManifest.xml binário. O nome da versão só existe no APK principal.
fn manifesto(d: &[u8]) -> R<(String, String, u32)> {
    let (mut p, mut txts, mut ids) = (8, vec![], vec![]); let (mut pac, mut ver, mut cod) = (String::new(), String::new(), 0);
    while p + 8 <= d.len() { let (tipo, cab, t) = (n(d, p, 2)?, n(d, p + 2, 2)?, n(d, p + 4, 4)?); let c = parte(d, p, t)?; if t < 8 { break }
        match tipo {
            1 => txts = textos(c)?,
            0x180 => for i in 0..(t - cab) / 4 { ids.push(n(c, cab + i * 4, 4)?) },
            0x102 => { let (o, tam, q) = (cab + n(c, cab + 8, 2)?, n(c, cab + 10, 2)?, n(c, cab + 12, 2)?); let s = |i: usize| txts.get(i).cloned().unwrap_or_default();
                for i in 0..q { let a = o + i * tam; let (nome, val) = (n(c, a + 4, 4)?, n(c, a + 16, 4)?); match ids.get(nome) { Some(0x0101021b) => cod = val as u32, Some(0x0101021c) => ver = s(val), _ => if s(nome) == "package" { pac = s(val) } } }
                return Ok((pac, ver, cod)) }
            _ => {} } p += t }
    Err("manifesto do APK inválido".into())
}

// ---- pastas
pub fn base() -> PathBuf { std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share")).join("camada-android") }
pub fn versao(t: &str) -> Vec<u32> { t.split('.').map(|x| x.parse().unwrap_or(0)).collect() }
fn valida(t: &str) -> bool { !t.is_empty() && t.len() < 40 && t.split('.').all(|x| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit())) }
pub fn atual(b: &Path) -> Option<String> { let v = std::fs::read_to_string(b.join("roblox/atual")).ok()?.trim().to_string(); (valida(&v) && b.join("roblox").join(&v).join("libroblox.so").exists() && b.join("roblox").join(&v).join("assets/content").is_dir()).then_some(v) }
fn io<T>(r: std::io::Result<T>, q: &str) -> R<T> { r.map_err(|e| format!("{q}: {e}")) }

/// Confere e extrai um .apk, um .xapk/.apkm ou um conjunto de APKs divididos. Nada é extraído antes de todas as assinaturas conferirem.
/// `minima`: a versão anunciada pelo servidor. Um Roblox antigo também tem assinatura válida.
pub fn extrair(b: &Path, arquivos: &[Vec<u8>], minima: Option<&str>) -> R<String> {
    fase("Conferindo a assinatura da Roblox…"); let mut apks: Vec<std::borrow::Cow<[u8]>> = vec![]; let mut imagens = vec![];
    for a in arquivos { let i = itens(a)?; if i.contains_key("AndroidManifest.xml") { apks.push(a[..].into()); continue }
        for (nome, x) in i.iter().filter(|(k, _)| k.ends_with(".apk")) { let d = ler(a, x)?; let j = itens(&d)?; if j.contains_key(LIB) || j.keys().any(|k| k.starts_with("assets/content/")) { apks.push(d.into()) } else if nome.contains("dpi") { imagens.push(d) } } }
    let (mut ver, mut cod, mut tem) = (String::new(), None, false);
    for a in &apks { conferir(a)?; let i = itens(a)?; let (p, v, c) = manifesto(&ler(a, i.get("AndroidManifest.xml").ok_or("APK sem manifesto")?)?)?;
        if p != "com.roblox.client" { return Err(format!("não é o aplicativo do Roblox: {p}")) } if *cod.get_or_insert(c) != c { return Err("os APKs são de versões diferentes".into()) }
        if valida(&v) { ver = v } tem |= i.contains_key(LIB); }
    if !tem { return Err("este pacote não tem a versão x86_64".into()) } if ver.is_empty() { return Err("falta o APK principal".into()) }
    if minima.is_some_and(|m| versao(&ver) < versao(m)) { return Err(format!("o servidor anunciou o Roblox {} e entregou o {ver}, mais antigo; nada foi instalado", minima.unwrap_or_default())) }
    fase("Extraindo…"); let r = b.join("roblox"); let novo = r.join(".novo"); let _ = std::fs::remove_dir_all(&novo); io(std::fs::create_dir_all(&novo), "criar pasta")?;
    for a in &apks { for (nome, i) in itens(a)? { let Some(dest) = crate::prova::destino(&nome) else { continue };
        if nome.contains('\\') || nome.contains('\0') || nome.split('/').any(|p| matches!(p, "" | "." | "..")) { return Err(format!("nome suspeito no APK: {nome}")) }
        let p = novo.join(dest); io(std::fs::create_dir_all(p.parent().unwrap()), "criar pasta")?; io(std::fs::write(&p, ler(a, &i)?), "gravar")?; } }
    if !novo.join("assets/content").is_dir() { return Err("falta o APK principal (recursos do jogo)".into()) }
    crate::prova::gravar(&novo, &apks.iter().map(|a| &a[..]).collect::<Vec<_>>())?; crate::prova::tudo(&novo)?;
    // grava de verdade no disco antes de apontar para lá: uma queda de energia deixaria arquivos vazios
    if let Ok(f) = std::fs::File::open(&novo) { unsafe { crate::c::syncfs(std::os::fd::AsRawFd::as_raw_fd(&f)); } }
    let anterior = atual(b); let dest = r.join(&ver); if dest.exists() { io(renovar(&novo, &dest), "instalar")?; let _ = std::fs::remove_dir_all(&novo); } else { io(std::fs::rename(&novo, &dest), "instalar")? }
    io(std::fs::write(r.join("atual.novo"), &ver), "gravar")?; io(std::fs::rename(r.join("atual.novo"), r.join("atual")), "gravar")?;
    // o ícone é um extra: se falhar, a janela fica com o ícone da camada
    if !Path::new("/.flatpak-info").exists() { let mut v: Vec<&[u8]> = apks.iter().map(|a| &a[..]).collect(); v.extend(imagens.iter().filter(|a| conferir(a).is_ok()).map(|a| &a[..])); match crate::icone::extrair(&v, &b.join(ICONE)) { Ok(()) => println!("[pacote] ícone oficial extraído"), Err(e) => println!("[pacote] sem o ícone oficial: {e}") } }
    // guarda também a versão anterior, que pode estar em uso por uma janela aberta
    for e in io(std::fs::read_dir(&r), "listar")?.flatten() { let q = e.file_name().to_string_lossy().into_owned(); if valida(&q) && q != ver && Some(&q) != anterior.as_ref() && e.path().join("libroblox.so").exists() { let _ = std::fs::remove_dir_all(e.path()); } }
    Ok(ver)
}

/// Reinstala por cima da mesma versão, que pode estar em uso: troca só os arquivos diferentes, um a um, sem que falte nenhum no meio do caminho.
fn renovar(de: &Path, para: &Path) -> std::io::Result<()> { std::fs::create_dir_all(para)?; for e in std::fs::read_dir(de)? { let e = e?; let (a, d) = (e.path(), para.join(e.file_name())); if e.file_type()?.is_dir() { if d.exists() && !d.is_dir() { std::fs::remove_file(&d)? } renovar(&a, &d)? } else {
    let igual = std::fs::metadata(&d).is_ok_and(|m| m.is_file() && e.metadata().is_ok_and(|n| n.len() == m.len())) && std::fs::read(&a)? == std::fs::read(&d)?; if !igual { if d.is_dir() { std::fs::remove_dir_all(&d)? } std::fs::rename(&a, &d)? } } } Ok(()) }

// ---- download
static FASE: Mutex<String> = Mutex::new(String::new()); static FEITO: AtomicU64 = AtomicU64::new(0); static TOTAL: AtomicU64 = AtomicU64::new(0); static CURL: AtomicU32 = AtomicU32::new(0);
fn fase(t: &str) { println!("[pacote] {t}"); let _ = std::io::stdout().flush(); *FASE.lock().unwrap() = t.into(); }
fn curl() -> std::process::Command { let mut c = std::process::Command::new("curl"); c.args(["-q", "-sSfL", "--proto", "=https", "--proto-redir", "=https", "--connect-timeout", "10"]); c }
fn b64(t: &str) -> Vec<u8> { let (mut a, mut q, mut o) = (0u32, 0, vec![]); for c in t.bytes() { let v = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' | b'-' => 62, b'/' | b'_' => 63, _ => break }; a = a << 6 | v as u32; q += 6; if q >= 8 { q -= 8; o.push((a >> q) as u8); a &= (1 << q) - 1 } } o }
/// Endereços de APKs com x86_64 na resposta da API, do mais novo para o mais antigo.
fn ofertas(d: &[u8]) -> Vec<(String, String)> {
    let t = String::from_utf8_lossy(d); let mut v: Vec<(String, String)> = t.split("https://download.pureapk.com/b/APK/").skip(1).filter_map(|r| { let r = &r[..r.find(|c: char| !c.is_ascii_alphanumeric() && !"_-=?&%.+".contains(c)).unwrap_or(r.len())];
        if !String::from_utf8_lossy(&b64(r.split('?').next()?)).starts_with("com.roblox.client_") { return None }
        let nome = String::from_utf8_lossy(&b64(r.split("_fn=").nth(1)?.split('&').next()?)).into_owned(); let ver = nome.split("_v").nth(1)?.split('_').next()?.to_string(); valida(&ver).then(|| (ver, format!("https://download.pureapk.com/b/APK/{r}"))) }).collect();
    v.sort_by(|a, b| versao(&b.0).cmp(&versao(&a.0))); v
}
fn consultar(seg: &str) -> R<(String, String)> {
    let o = curl().args(["-m", seg, "-H", "x-cv: 3172501", "-H", "x-sv: 29", "-H", "x-abis: x86_64", "-H", "x-gp: 1", API]).output().map_err(|e| format!("não consegui executar o curl: {e}"))?;
    if !o.status.success() { return Err(format!("sem resposta do site de download: {}", String::from_utf8_lossy(&o.stderr).trim())) } ofertas(&o.stdout).into_iter().next().ok_or("o site de download não oferece a versão x86_64".into())
}
fn baixar(b: &Path) -> R<String> {
    fase("Procurando a versão mais recente do Roblox…"); let (v, u) = consultar("30")?; // quem instalou antes da 0.3.9 ainda não tem o ícone oficial, e o APK não fica guardado
    let falta = !b.join(ICONE).exists() && !Path::new("/.flatpak-info").exists() && atual(b).is_some_and(|a| a == v); let ruim = atual(b).is_some_and(|a| crate::prova::tudo(&b.join("roblox").join(a)).is_err()); if !falta && !ruim && atual(b).is_some_and(|a| versao(&a) >= versao(&v)) { return Ok(format!("{} (já é a mais recente)", atual(b).unwrap())) }
    let r = b.join("roblox"); io(std::fs::create_dir_all(&r), "criar pasta")?; let (arq, cab) = (r.join(".baixando"), r.join(".cabecalho")); fase(&format!("Baixando o Roblox {v}…"));
    let mut p = curl().args(["--retry", "3", "--speed-limit", "1000", "--speed-time", "60", "-D"]).arg(&cab).arg("-o").arg(&arq).arg(&u).spawn().map_err(|e| format!("não consegui executar o curl: {e}"))?; CURL.store(p.id(), SeqCst); let mut dito = 0;
    let s = loop { if let Some(s) = io(p.try_wait(), "curl")? { break s }
        let t = std::fs::read_to_string(&cab).unwrap_or_default().lines().rev().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:")?.trim().parse().ok()).unwrap_or(0); let f = std::fs::metadata(&arq).map_or(0, |m| m.len());
        TOTAL.store(t, SeqCst); FEITO.store(f, SeqCst); if t > 0 && f * 10 / t > dito { dito = f * 10 / t; println!("[pacote] {}% de {} MB", f * 100 / t, t / 1_000_000) } std::thread::sleep(std::time::Duration::from_millis(150)) };
    CURL.store(0, SeqCst); TOTAL.store(0, SeqCst); let _ = std::fs::remove_file(&cab); let d = if s.success() { io(std::fs::read(&arq), "ler o download") } else { Err("o download falhou; confira a internet e tente de novo".into()) };
    let _ = std::fs::remove_file(&arq); extrair(b, &[d?], Some(&v))
}
/// --instalar: baixa (ou usa os arquivos dados) mostrando uma janela de progresso, se houver tela.
pub fn instalar(arquivos: Vec<String>) -> i32 {
    let faz = move || -> R<String> { let b = base(); io(std::fs::create_dir_all(&b), "criar pasta")?; if arquivos.is_empty() { baixar(&b) } else { let v: R<Vec<_>> = arquivos.iter().map(|a| io(std::fs::read(a), a)).collect(); extrair(&b, &v?, None) }.inspect(|_| { let _ = crate::integra::atalho_do_jogo(false); }) };
    static FIM: Mutex<Option<R<String>>> = Mutex::new(None); let t = std::thread::spawn(move || { let r = faz(); match &r { Ok(v) => fase(&format!("Roblox {v} pronto.")), Err(e) => { fase(&format!("Erro: {e}")) } } *FIM.lock().unwrap() = Some(r) });
    if std::env::var_os("DISPLAY").is_some() || std::env::var_os("WAYLAND_DISPLAY").is_some() { let _ = unsafe { janela(&FIM) }; }
    let _ = t.join(); let ok = matches!(&*FIM.lock().unwrap(), Some(Ok(_))); if ok { 0 } else { 1 }
}
struct Jan { gtk: P, txt: P, barra: P, fim: &'static Mutex<Option<R<String>>> }
unsafe extern "C" fn fechou(_: P, _: P) { let p = CURL.load(SeqCst); if p != 0 { let _ = std::process::Command::new("kill").arg(p.to_string()).status(); } _exit(1) }
unsafe extern "C" fn pulso(d: P) -> c_int { let j = &*(d as *const Jan); let _ = (|| -> R<()> {
    let t = std::ffi::CString::new(FASE.lock().unwrap().replace('\0', "")).unwrap(); fun!(j.gtk, "gtk_label_set_text", (P, S) -> ())(j.txt, t.as_ptr()); let (f, t) = (FEITO.load(SeqCst), TOTAL.load(SeqCst));
    if matches!(&*j.fim.lock().unwrap(), Some(Ok(_))) { fun!(j.gtk, "gtk_main_quit", () -> ())() }
    if j.fim.lock().unwrap().is_some() { fun!(j.gtk, "gtk_progress_bar_set_fraction", (P, f64) -> ())(j.barra, 0.0) } else if t > 0 { fun!(j.gtk, "gtk_progress_bar_set_fraction", (P, f64) -> ())(j.barra, f as f64 / t as f64); let s = std::ffi::CString::new(format!("{} de {} MB", f / 1_000_000, t / 1_000_000)).unwrap(); fun!(j.gtk, "gtk_progress_bar_set_text", (P, S) -> ())(j.barra, s.as_ptr()) }
    else { fun!(j.gtk, "gtk_progress_bar_set_text", (P, S) -> ())(j.barra, c" ".as_ptr()); fun!(j.gtk, "gtk_progress_bar_pulse", (P) -> ())(j.barra) } Ok(()) })(); 1 }
unsafe fn janela(fim: &'static Mutex<Option<R<String>>>) -> R<()> {
    let g = lib(&[c"libgtk-3.so.0"])?; let z = std::ptr::null_mut(); if fun!(g, "gtk_init_check", (P, P) -> c_int)(z, z) == 0 { return Err("sem tela".into()) }
    let w = fun!(g, "gtk_window_new", (c_int) -> P)(0); fun!(g, "gtk_window_set_title", (P, S) -> ())(w, c"camada-android: preparando o Roblox".as_ptr()); fun!(g, "gtk_window_set_default_size", (P, c_int, c_int) -> ())(w, 460, 130);
    fun!(g, "gtk_container_set_border_width", (P, u32) -> ())(w, 20); let cx = fun!(g, "gtk_box_new", (c_int, c_int) -> P)(1, 14); let txt = fun!(g, "gtk_label_new", (S) -> P)(c"".as_ptr()); fun!(g, "gtk_label_set_line_wrap", (P, c_int) -> ())(txt, 1); let barra = fun!(g, "gtk_progress_bar_new", () -> P)(); fun!(g, "gtk_progress_bar_set_show_text", (P, c_int) -> ())(barra, 1);
    let pe = fun!(g, "gtk_label_new", (S) -> P)(c"Fonte: APKPure. Só é instalado se a assinatura for da Roblox Corporation.".as_ptr());
    for x in [txt, barra, pe] { fun!(g, "gtk_box_pack_start", (P, P, c_int, c_int, u32) -> ())(cx, x, 0, 0, 0) } fun!(g, "gtk_container_add", (P, P) -> ())(w, cx);
    fun!(g, "g_signal_connect_data", (P, S, P, P, P, c_int) -> u64)(w, c"destroy".as_ptr(), fechou as *const () as P, z, z, 0); fun!(g, "gtk_widget_show_all", (P) -> ())(w);
    let j = Box::leak(Box::new(Jan { gtk: g, txt, barra, fim })) as *mut Jan as P; fun!(g, "g_timeout_add", (u32, P, P) -> u32)(80, pulso as *const () as P, j); fun!(g, "gtk_main", () -> ())(); Ok(())
}
/// Versão instalada que não é a atual (a anterior, guardada em cada atualização).
fn outra(b: &Path) -> Option<String> { let a = atual(b)?; let mut v: Vec<String> = std::fs::read_dir(b.join("roblox")).ok()?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|q| valida(q) && *q != a && b.join("roblox").join(q).join("libroblox.so").exists() && b.join("roblox").join(q).join(crate::prova::ARQ).exists()).collect(); v.sort_by_key(|q| versao(q)); v.pop() }
/// Troca para a versão anterior e não oferece de novo a que falhou.
pub fn voltar(b: &Path) -> R<String> { let (a, o) = (atual(b).ok_or("o Roblox não foi instalado")?, outra(b).ok_or("não há outra versão guardada")?); let r = b.join("roblox");
    io(std::fs::write(r.join("recusada"), &a), "gravar")?; io(std::fs::write(r.join("atual.novo"), &o), "gravar")?; io(std::fs::rename(r.join("atual.novo"), r.join("atual")), "gravar")?; let _ = std::fs::remove_file(r.join("tentativas")); Ok(o) }
fn recusada(b: &Path, v: &str) -> bool { std::fs::read_to_string(b.join("roblox/recusada")).is_ok_and(|r| r.trim() == v) }
/// Conta as aberturas de uma versão que nunca chegou a funcionar por 10 s. Depois de duas, volta para a anterior.
/// Fechar a janela cedo, com o jogo já desenhando, não é falha: o motor deixa "fechou" nos dados.
fn vigiar(b: &Path, dados: &Path) { let Some(a) = atual(b) else { return }; let t = b.join("roblox/tentativas"); let boa = b.join("roblox/boa"); let e = |p: &Path| std::fs::read_to_string(p).is_ok_and(|v| v == a); if e(&boa) || e(&dados.join("versao-boa")) { let _ = std::fs::write(boa, &a); let _ = std::fs::remove_file(t); return } if std::fs::remove_file(dados.join("fechou")).is_ok() { let _ = std::fs::remove_file(&t); }
    let n = std::fs::read_to_string(&t).ok().and_then(|x| x.strip_prefix(&format!("{a} "))?.parse::<u32>().ok()).unwrap_or(0);
    if n >= 2 && outra(b).is_some_and(|o| versao(&o) < versao(&a)) { match voltar(b) { Ok(v) => { eprintln!("[pacote] o Roblox {a} não funcionou em {n} tentativas; voltando para o {v}"); let _ = std::fs::write(b.join("roblox/voltou"), format!("{a} {v}")); return } Err(e) => eprintln!("[pacote] {e}") } } let _ = std::fs::write(t, format!("{a} {}", n + 1)); }
pub fn dados() -> PathBuf { std::env::var_os("CAMADA_DADOS").map(PathBuf::from).unwrap_or_else(|| base().join("dados")) }
/// Já é hora de procurar versão nova? Uma consulta que falhou (sem internet, por exemplo) não vale pelo dia inteiro.
fn vencida(idade: Option<u64>, marca: &str, atual: &str) -> bool { idade.is_none_or(|s| s >= if marca == "falhou" || versao(atual) < vec![2, 750] { 3600 } else { 86400 }) }
/// Abertura normal: instala na primeira vez, procura versão nova uma vez por dia (uma vez por hora até o 2.750, que corrige as texturas; ver vulkan.rs) e devolve a pasta da versão. Sem internet, usa a que já tem.
pub fn preparar() -> R<PathBuf> {
    let b = base(); let marca = b.join("roblox/verificado"); let filho = || { let _ = std::env::current_exe().and_then(|e| std::process::Command::new(e).arg("--instalar").status()); }; let idade = std::fs::metadata(&marca).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).map(|t| t.as_secs());
    match atual(&b) { None => filho(), Some(a) if vencida(idade, &std::fs::read_to_string(&marca).unwrap_or_default(), &a) && std::env::var_os("CAMADA_SEM_ATUALIZAR").is_none() => { let q = consultar("6"); let _ = std::fs::write(&marca, if q.is_ok() { "" } else { "falhou" }); if let Ok((v, _)) = q { if versao(&v) > versao(&a) && !recusada(&b, &v) { filho() } } } _ => {} }
    vigiar(&b, &dados()); let pasta = || atual(&b).map(|v| b.join("roblox").join(v)).ok_or("o Roblox não foi instalado".to_string());
    // arquivos trocados ou estragados, ou instalados antes de existir a prova: baixa de novo, uma vez
    if let Err(e) = crate::prova::tudo(&pasta()?) { println!("[pacote] {e}; instalando de novo"); filho(); crate::prova::tudo(&pasta()?).map_err(|e| format!("{e}. Confira a internet e abra de novo, ou instale com --apk=ARQUIVO"))? }
    let v = atual(&b).ok_or("o Roblox não foi instalado")?; let _ = crate::java::VERSAO.set(v.clone()); Ok(b.join("roblox").join(v))
}

#[cfg(test)] mod t { use super::*;
    fn zip(e: &[(&str, &[u8])]) -> Vec<u8> { let (mut d, mut c) = (vec![], vec![]); for (k, v) in e { let p = d.len() as u32; let t = (v.len() as u32).to_le_bytes(); let nl = (k.len() as u16).to_le_bytes();
        d.extend(b"PK\x03\x04"); d.extend([0; 14]); d.extend(t); d.extend(t); d.extend(nl); d.extend([0, 0]); d.extend(k.bytes()); d.extend(*v); c.extend(b"PK\x01\x02"); c.extend([0; 16]); c.extend(t); c.extend(t); c.extend(nl); c.extend([0; 12]); c.extend(p.to_le_bytes()); c.extend(k.bytes()); }
        let (o, t, q) = (d.len() as u32, c.len() as u32, (e.len() as u16).to_le_bytes()); d.extend(c); d.extend(b"PK\x05\x06"); d.extend([0; 4]); d.extend(q); d.extend(q); d.extend(t.to_le_bytes()); d.extend(o.to_le_bytes()); d.extend([0, 0]); d }
    #[test] fn cripto_do_sistema() { provar_cripto().unwrap() }
    #[test] fn zip_e_recusas() { let z = zip(&[("a/b.txt", b"oi"), ("AndroidManifest.xml", b"x")]); let i = itens(&z).unwrap(); assert_eq!(ler(&z, &i["a/b.txt"]).unwrap(), b"oi"); assert!(conferir(&z).unwrap_err().contains("assinatura"));
        for k in 0..z.len() { let _ = itens(&z[..k]).map(|_| ()); let _ = conferir(&z[..k]); let _ = manifesto(&z[k..]); } assert!(itens(&zip(&[("a", b""), ("a", b"")])).is_err());
        let d = std::env::temp_dir().join(format!("camada-teste-{}", std::process::id())); assert!(extrair(&d, &[z], None).is_err()); assert!(extrair(&d, &[zip(&[("x", b"")])], None).is_err()); assert!(!d.exists()); }
    #[test] fn sha_e_versoes() { assert_eq!(hex(&sha256(&[b"a", b"bc"]).unwrap()), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"); assert!(versao("2.750.1") > versao("2.749.1427") && versao("2.1000") > versao("2.999")); for v in ["", "..", "2..1", "../x", "2.a"] { assert!(!valida(v), "{v}") } }
    #[test] fn volta_de_versao() { let b = std::env::temp_dir().join(format!("camada-volta-{}", std::process::id())); let r = b.join("roblox"); for v in ["2.10.1", "2.9.1"] { std::fs::create_dir_all(r.join(v).join("assets/content")).unwrap(); for f in ["libroblox.so", crate::prova::ARQ] { std::fs::write(r.join(v).join(f), "").unwrap(); } } std::fs::write(r.join("atual"), "2.10.1").unwrap();
        vigiar(&b, &b); vigiar(&b, &b); assert_eq!(atual(&b).unwrap(), "2.10.1"); std::fs::write(b.join("versao-boa"), "2.10.1").unwrap(); vigiar(&b, &b); std::fs::remove_file(b.join("versao-boa")).unwrap(); std::fs::remove_file(r.join("boa")).unwrap(); vigiar(&b, &b); vigiar(&b, &b); assert_eq!(atual(&b).unwrap(), "2.10.1"); vigiar(&b, &b);
        assert_eq!(atual(&b).unwrap(), "2.9.1"); assert!(recusada(&b, "2.10.1") && !recusada(&b, "2.11.1")); for _ in 0..4 { vigiar(&b, &b) } assert_eq!(atual(&b).unwrap(), "2.9.1"); assert_eq!(voltar(&b).unwrap(), "2.10.1"); std::fs::remove_dir_all(&b).unwrap(); }
    #[test] fn fechar_cedo_nao_e_falha() { let b = std::env::temp_dir().join(format!("camada-cedo-{}", std::process::id())); let r = b.join("roblox"); for v in ["2.10.1", "2.9.1"] { std::fs::create_dir_all(r.join(v).join("assets/content")).unwrap(); for f in ["libroblox.so", crate::prova::ARQ] { std::fs::write(r.join(v).join(f), "").unwrap(); } } std::fs::write(r.join("atual"), "2.10.1").unwrap();
        for _ in 0..5 { vigiar(&b, &b); std::fs::write(b.join("fechou"), "").unwrap() } assert_eq!(atual(&b).unwrap(), "2.10.1"); assert!(!r.join("voltou").exists()); for _ in 0..3 { vigiar(&b, &b) } assert_eq!(atual(&b).unwrap(), "2.9.1"); assert_eq!(std::fs::read_to_string(r.join("voltou")).unwrap(), "2.10.1 2.9.1"); std::fs::remove_dir_all(&b).unwrap(); }
    #[test] fn reinstala_por_cima() { let d = std::env::temp_dir().join(format!("camada-renova-{}", std::process::id())); let (a, b) = (d.join("a"), d.join("b")); for p in [&a, &b] { std::fs::create_dir_all(p.join("x")).unwrap(); std::fs::write(p.join("igual"), "1").unwrap() } std::fs::write(a.join("x/novo"), "n").unwrap(); std::fs::write(a.join("muda"), "2").unwrap(); std::fs::write(b.join("muda"), "1").unwrap();
        use std::{io::Read, os::unix::fs::MetadataExt}; let ino = || std::fs::metadata(b.join("igual")).unwrap().ino(); let i = ino(); let mut aberto = std::fs::File::open(b.join("muda")).unwrap(); renovar(&a, &b).unwrap(); let le = |n: &str| std::fs::read_to_string(b.join(n)).unwrap(); assert_eq!((le("igual"), le("muda"), le("x/novo"), ino()), ("1".into(), "2".into(), "n".into(), i)); let mut t = String::new(); aberto.read_to_string(&mut t).unwrap(); assert_eq!(t, "1"); std::fs::remove_dir_all(d).unwrap(); }
    #[test] fn quando_procurar() { let a = "2.750.1"; assert!(vencida(None, "", a) && vencida(Some(90000), "", a) && !vencida(Some(4000), "", a) && vencida(Some(4000), "falhou", a) && !vencida(Some(60), "falhou", a) && vencida(Some(4000), "", "2.749.1") && !vencida(Some(60), "", "2.749.1")); }
    #[test] fn api() { let d = b"lixo\x01https://download.pureapk.com/b/APK/Y29tLnJvYmxveC5jbGllbnRfMjQwODZfYmQ4ZmE2YjM?_fn=Um9ibG94X3YyLjc0OS4xNDI3X2Fwa3B1cmUuY29tLmFwaw&as=1\x02https://download.pureapk.com/b/APK/b3V0cm8?_fn=eA&k=1"; let o = ofertas(d); assert_eq!(o.len(), 1); assert_eq!(o[0].0, "2.749.1427"); assert!(o[0].1.ends_with("&as=1")); }
    /// Com um APK oficial em CAMADA_TESTE_APK: aceita o original e recusa qualquer byte trocado.
    #[test] fn assinatura_real() { let Some(a) = std::env::var_os("CAMADA_TESTE_APK") else { return }; let mut d = std::fs::read(a).unwrap(); conferir(&d).unwrap(); let e = fim_zip(&d).unwrap(); let cd = n(&d, e + 16, 4).unwrap();
        for p in [40, d.len() / 3, cd - 40000.min(cd / 2), cd + 60, e + 9] { d[p] ^= 1; assert!(conferir(&d).is_err(), "byte {p}"); d[p] ^= 1 } conferir(&d).unwrap(); } }
