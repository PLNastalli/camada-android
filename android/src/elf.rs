//! Loader for Android's x86-64 ELF libraries.
use crate::c::*;
use std::sync::OnceLock;

pub struct Lib { pub base: usize, pub size: usize, pub phdr: usize, pub phnum: u16, pub symtab: usize, pub strtab: usize, pub nsyms: usize,
    pub init: Vec<usize>, pub path: std::ffi::CString, relro: (usize, usize), nomes: OnceLock<std::collections::HashMap<&'static [u8], usize>> }
pub static LIB: OnceLock<Lib> = OnceLock::new();

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rela { pub off: u64, pub info: u64, pub add: i64 }

fn u16a(d: &[u8], o: usize) -> u16 { u16::from_le_bytes(d[o..o + 2].try_into().unwrap()) }
fn u32a(d: &[u8], o: usize) -> u32 { u32::from_le_bytes(d[o..o + 4].try_into().unwrap()) }
fn u64a(d: &[u8], o: usize) -> u64 { u64::from_le_bytes(d[o..o + 8].try_into().unwrap()) }

/// Android's packed relocations ("APS2").
pub fn aps2(d: &[u8]) -> Result<Vec<Rela>, String> {
    if d.get(..4) != Some(b"APS2") { return Err("relocations: APS2 signature missing".into()); }
    let mut p = 4;
    let mut n = || -> Result<i64, String> {
        let (mut v, mut s) = (0i64, 0);
        loop {
            let b = *d.get(p).ok_or("truncated relocations")?; p += 1;
            if s < 64 { v |= ((b & 0x7f) as i64) << s; }
            s += 7;
            if b & 0x80 == 0 { if s < 64 && b & 0x40 != 0 { v |= -1i64 << s; } return Ok(v); }
        }
    };
    let total = n()?; let mut off = n()?; let (mut add, mut info) = (0i64, 0i64);
    let mut out = Vec::new();
    while (out.len() as i64) < total {
        let count = n()?; let fl = n()?;
        if count <= 0 || count > total - out.len() as i64 { return Err("relocations: invalid group".into()); }
        let delta = if fl & 2 != 0 { n()? } else { 0 };
        if fl & 1 != 0 { info = n()?; }
        if fl & 8 == 0 { add = 0 } else if fl & 4 != 0 { add = add.wrapping_add(n()?) }
        for _ in 0..count {
            off = off.wrapping_add(if fl & 2 != 0 { delta } else { n()? });
            if fl & 1 == 0 { info = n()?; }
            if fl & 8 != 0 && fl & 4 == 0 { add = add.wrapping_add(n()?); }
            out.push(Rela { off: off as u64, info: info as u64, add });
        }
    }
    Ok(out)
}

pub struct Report { pub relocs: usize, pub missing: Vec<String> }

pub unsafe fn load(path: &str, resolve: &dyn Fn(&str) -> Option<usize>, stub: &dyn Fn(&str) -> usize) -> Result<(Lib, Report), String> {
    let f = std::fs::File::open(path).map_err(|e| format!("{path}: {e}"))?;
    // only the headers: the rest of the library (more than 100 MB) is mapped, without going through memory
    let le = |o: usize, n: usize| -> Result<Vec<u8>, String> { use std::os::unix::fs::FileExt; let mut b = vec![0; n]; f.read_exact_at(&mut b, o as u64).map(|_| b).map_err(|_| "truncated headers".to_string()) }; let d = le(0, 64)?;
    if &d[..6] != b"\x7fELF\x02\x01" || u16a(&d, 18) != 62 || u16a(&d, 16) != 3 { return Err("not an x86-64 ELF library".into()); }
    let (pho, phn) = (u64a(&d, 32) as usize, u16a(&d, 56) as usize);
    let d = le(pho, phn * 56)?;
    let ph: Vec<(u32, u32, [usize; 4])> = (0..phn).map(|i| { let o = i * 56;
        (u32a(&d, o), u32a(&d, o + 4), [u64a(&d, o + 8) as usize, u64a(&d, o + 16) as usize, u64a(&d, o + 32) as usize, u64a(&d, o + 40) as usize]) }).collect();
    if ph.iter().any(|p| p.0 == 7) { return Err("native TLS segment not supported yet".into()); }
    let up = |x: usize| (x + 4095) & !4095;
    let size = up(ph.iter().filter(|p| p.0 == 1).map(|p| p.2[1] + p.2[3]).max().ok_or("no segments")?);
    // Reservation aligned to 16 KiB
    let r = mmap(std::ptr::null_mut(), size + 0x4000, 0, 0x4022, -1, 0) as usize;
    if r == usize::MAX { return Err("mmap failed".into()); }
    let base = (r + 0x3fff) & !0x3fff;
    use std::os::fd::AsRawFd;
    let prot = |f: u32| ((f & 4) >> 2 | (f & 2) | (f & 1) << 2) as c_int;
    for (_, fl, [off, va, fsz, msz]) in ph.iter().filter(|p| p.0 == 1) {
        let pg = va & !4095; let skew = va - pg;
        if off & 4095 != skew { return Err("misaligned segment".into()); }
        let fend = up(va + fsz);
        if mmap((base + pg) as P, fend - pg, prot(*fl), 0x12, f.as_raw_fd(), (off - skew) as i64) as usize == usize::MAX { return Err("segment mmap failed".into()); }
        if fl & 2 != 0 { std::ptr::write_bytes((base + va + fsz) as *mut u8, 0, fend - (va + fsz)); }
        let mend = up(va + msz);
        if mend > fend { mmap((base + fend) as P, mend - fend, prot(*fl), 0x32, -1, 0); }
    }
    let rd = |a: usize| *((base + a) as *const u64);
    let dy = ph.iter().find(|p| p.0 == 2).ok_or("no dynamic segment")?.2;
    let mut t = std::collections::HashMap::new();
    for i in 0..dy[2] / 16 { let k = rd(dy[1] + i * 16); if k == 0 { break } t.entry(k).or_insert(rd(dy[1] + i * 16 + 8) as usize); }
    let g = |k: u64| t.get(&k).copied().unwrap_or(0);
    let (sym, strt) = (base + g(6), base + g(5));
    let mut rel = Vec::new();
    if g(0x60000011) != 0 { rel = aps2(std::slice::from_raw_parts((base + g(0x60000011)) as *const u8, g(0x60000012)))?; }
    for (a, n) in [(g(7), g(8)), (g(0x17), g(2))] { for i in 0..n / 24 { let o = a + i * 24; rel.push(Rela { off: rd(o), info: rd(o + 8), add: rd(o + 16) as i64 }); } }
    let mut cache: std::collections::HashMap<usize, usize> = Default::default();
    let mut missing = vec![]; let mut nsyms = 0;
    // Number of symbols: comes from the hash table (DT_HASH, or the last chain of GNU_HASH)
    let w = |a: usize| *((base + a) as *const u32) as usize;
    if g(4) != 0 { nsyms = w(g(4) + 4); } else if g(0x6ffffef5) != 0 {
        let h = g(0x6ffffef5); let (nb, so, bl) = (w(h), w(h + 4), w(h + 8)); let bk = h + 16 + bl * 8;
        let mut m = (0..nb).map(|i| w(bk + i * 4)).max().unwrap_or(0);
        nsyms = so; if m >= so { while w(bk + nb * 4 + (m - so) * 4) & 1 == 0 { m += 1 } nsyms = m + 1; }
    }
    for r in &rel {
        let (ty, si) = (r.info as u32, (r.info >> 32) as usize);
        let mut s = 0;
        if si != 0 {
            s = match cache.get(&si) { Some(v) => *v, None => {
                let e = sym + si * 24; let name = txt((strt + *(e as *const u32) as usize) as S);
                let (info, shn, val) = (*((e + 4) as *const u8), *((e + 6) as *const u16), *((e + 8) as *const usize));
                let v = if shn != 0 { base + val } else { match resolve(&name) { Some(v) => v, None if info >> 4 == 2 => 0,
                    None => { missing.push(name.clone()); stub(&name) } } };
                cache.insert(si, v); v } };
        }
        if r.off as usize + 8 > size { return Err("relocation outside the image".into()); }
        let w = (base + r.off as usize) as *mut usize;
        *w = match ty { 8 => base.wrapping_add(r.add as usize), 6 | 7 => s, 1 => if s == 0 { 0 } else { s.wrapping_add(r.add as usize) }, 0 => continue, _ => return Err(format!("relocation type {ty} not supported")) };
    }
    let relro = ph.iter().find(|p| p.0 == 0x6474e552).map(|p| ((base + p.2[1]) & !4095, (base + p.2[1] + p.2[3]) & !4095)).unwrap_or((0, 0));
    let init = (0..g(27) / 8).map(|i| rd(g(25) + i * 8) as usize).filter(|&x| x != 0 && x != usize::MAX).collect();
    let abs = std::fs::canonicalize(path).unwrap().to_string_lossy().into_owned();
    Ok((Lib { base, size, phdr: base + pho, phnum: phn as u16, symtab: sym, strtab: strt, nsyms, init, path: std::ffi::CString::new(abs).unwrap(), relro, nomes: OnceLock::new() },
        Report { relocs: rel.len(), missing }))
}
impl Lib {
    pub unsafe fn protect(&self) { if self.relro.1 > self.relro.0 { mprotect(self.relro.0 as P, self.relro.1 - self.relro.0, 1); } }
    /// The library never leaves memory, so its names can be borrowed.
    pub unsafe fn exports(&self) -> impl Iterator<Item = (&'static [u8], usize)> + '_ {
        (1..self.nsyms).filter_map(move |i| { let e = self.symtab + i * 24;
            if *((e + 6) as *const u16) == 0 { return None }
            Some((std::ffi::CStr::from_ptr((self.strtab + *(e as *const u32) as usize) as S).to_bytes(), self.base + *((e + 8) as *const usize))) })
    }
    pub unsafe fn sym(&self, n: &str) -> Option<usize> { self.nomes.get_or_init(|| { let mut m = std::collections::HashMap::new(); for (n, a) in self.exports() { m.entry(n).or_insert(a); } m }).get(n.as_bytes()).copied() }
    pub fn has(&self, a: usize) -> bool { a >= self.base && a < self.base + self.size }
}
#[cfg(test)]
mod t { use super::*;
    #[test] fn bad_files() { let p = std::env::temp_dir().join(format!("camada-elf{}", std::process::id())); let s = p.to_str().unwrap(); let erro = |d: &[u8]| { std::fs::write(&p, d).unwrap(); unsafe { load(s, &|_| None, &|_| 0) }.err().unwrap() }; assert_eq!(erro(b"\x7fELF"), "truncated headers"); assert!(erro(&[0; 80]).contains("ELF")); let mut c = [0u8; 80]; c[..6].copy_from_slice(b"\x7fELF\x02\x01"); c[16] = 3; c[18] = 62; c[32] = 64; c[56] = 9; assert_eq!(erro(&c), "truncated headers"); std::fs::remove_file(p).unwrap(); }
    #[test] fn symbols_by_name() { let nomes: &'static [u8] = b"\0um\0dois\0fora\0"; let mut s = vec![0u64; 3]; for (n, dentro, v) in [(1u64, 1u64, 0x10u64), (4, 1, 0x20), (9, 0, 0x30), (1, 1, 0x40)] { s.extend([n | dentro << 48, v, 0]) }
        let l = Lib { base: 0x1000, size: 0, phdr: 0, phnum: 0, symtab: s.as_ptr() as usize, strtab: nomes.as_ptr() as usize, nsyms: 5, init: vec![], path: Default::default(), relro: (0, 0), nomes: OnceLock::new() };
        unsafe { assert_eq!((l.sym("um"), l.sym("dois"), l.sym("fora"), l.sym("")), (Some(0x1010), Some(0x1020), None, None)); } }
    #[test] fn groups() {
        // 3 relocations: a group of 2 (same info and delta), then 1 with an addend
        let d = [b"APS2".as_slice(), &[3, 0x10, 2, 3, 8, 7, 1, 8, 4, 1, 0x7f]].concat();
        assert_eq!(aps2(&d).unwrap(), vec![Rela { off: 24, info: 7, add: 0 }, Rela { off: 32, info: 7, add: 0 }, Rela { off: 36, info: 1, add: -1 }]);
        assert!(aps2(b"APS2\x03").is_err());
    } }
