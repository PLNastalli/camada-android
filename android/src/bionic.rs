//! Differences between Android's libc (bionic) and glibc.
use crate::{c::*, elf::LIB};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicU32, Ordering::*};

extern "C" { fn va3_log(); fn va3_assert(); }
// Variadic functions with 3 fixed arguments: builds a va_list and calls the Rust version (4th argument).
#[macro_export]
macro_rules! va3 { ($($n:literal => $f:literal),*) => { $(std::arch::global_asm!(
    concat!(".globl ", $n, "\n", $n, ":"),
    "push rbp", "mov rbp, rsp", "sub rsp, 0xd0",
    "mov [rsp], rdi", "mov [rsp+8], rsi", "mov [rsp+16], rdx", "mov [rsp+24], rcx", "mov [rsp+32], r8", "mov [rsp+40], r9",
    "movaps [rsp+0x30], xmm0", "movaps [rsp+0x40], xmm1", "movaps [rsp+0x50], xmm2", "movaps [rsp+0x60], xmm3",
    "movaps [rsp+0x70], xmm4", "movaps [rsp+0x80], xmm5", "movaps [rsp+0x90], xmm6", "movaps [rsp+0xa0], xmm7",
    "mov dword ptr [rsp+0xb0], 24", "mov dword ptr [rsp+0xb4], 48", "lea rax, [rbp+16]", "mov [rsp+0xb8], rax", "mov [rsp+0xc0], rsp",
    "lea rcx, [rsp+0xb0]", concat!("call ", $f), "movq xmm0, rax", "leave", "ret");)* } }
va3!("va3_log" => "log_va", "va3_assert" => "assert_va");

pub fn log(p: c_int, tag: &str, m: &str) {
    let l = *b"??VDIWEFS".get(p as usize).unwrap_or(&b'?') as char;
    eprintln!("{l}/{tag}: {}", m.trim_end()); crate::jogo::registro(m);
}
unsafe fn fmt(f: S, ap: P) -> String { let mut b = vec![0u8; 8192]; vsnprintf(b.as_mut_ptr() as _, b.len(), f, ap); txt(b.as_ptr() as S) }
#[no_mangle] unsafe extern "C" fn log_va(p: c_int, tag: S, f: S, ap: P) -> c_int { log(p, &txt(tag), &fmt(f, ap)); 1 }
#[no_mangle] unsafe extern "C" fn assert_va(cond: S, tag: S, f: S, ap: P) -> c_int {
    log(7, &txt(tag), &if f.is_null() { format!("assert failed: {}", txt(cond)) } else { fmt(f, ap) }); std::process::abort() }
unsafe extern "C" fn log_write(p: c_int, t: S, m: S) -> c_int { log(p, &txt(t), &txt(m)); 1 }
unsafe extern "C" fn log_buf(_: c_int, p: c_int, t: S, m: S) -> c_int { log(p, &txt(t), &txt(m)); 1 }
unsafe extern "C" fn abort_msg(m: S) { log(7, "abort", &txt(m)) }
unsafe extern "C" fn bassert(f: S, l: c_int, m: S) { log(7, "assert", &format!("{}:{l}: {}", txt(f), txt(m))); std::process::abort() }

// ---- signals: bionic uses {int flags; handler; u64 mask; restorer}
#[repr(C)] struct BSa { flags: c_int, h: usize, mask: u64, rest: usize }
unsafe extern "C" fn b_sigaction(s: c_int, n: *const BSa, o: *mut BSa) -> c_int {
    let (mut a, mut b) = ([0u64; 19], [0u64; 19]);
    if !n.is_null() { a[0] = (*n).h as u64; a[1] = (*n).mask; a[17] = ((*n).flags & !0x4000000) as u32 as u64; }
    let r = sigaction(s, if n.is_null() { null_mut() } else { a.as_ptr() as _ }, b.as_mut_ptr() as _);
    if r == 0 && !o.is_null() { *o = BSa { flags: b[17] as c_int, h: b[0] as usize, mask: b[1], rest: 0 }; }
    r
}
unsafe extern "C" fn b_empty(s: *mut u64) -> c_int { *s = 0; 0 }
unsafe extern "C" fn b_fill(s: *mut u64) -> c_int { *s = !0; 0 }
unsafe extern "C" fn b_sigmask(h: c_int, n: *const u64, o: *mut u64) -> c_int {
    let (mut a, mut b) = ([0u64; 16], [0u64; 16]);
    if !n.is_null() { a[0] = *n; }
    let r = pthread_sigmask(h, if n.is_null() { null_mut() } else { a.as_ptr() }, b.as_mut_ptr());
    if r == 0 && !o.is_null() { *o = b[0]; } r
}
// ---- mutex: the static initializers for recursive (0x4000) and errorcheck (0x8000) have another value
unsafe fn fix(m: P) {
    let w = &*(m as *const AtomicU32); let v = w.load(Acquire);
    if v == 0x4000 || v == 0x8000 {
        static G: std::sync::Mutex<()> = std::sync::Mutex::new(()); let _g = G.lock().unwrap();
        if w.load(Acquire) == v { *(m as *mut u32).add(4) = if v == 0x4000 { 1 } else { 2 }; w.store(0, Release); }
    }
}
unsafe extern "C" fn m_lock(m: P) -> c_int { fix(m); pthread_mutex_lock(m) }
unsafe extern "C" fn m_try(m: P) -> c_int { fix(m); pthread_mutex_trylock(m) }
unsafe extern "C" fn m_unlock(m: P) -> c_int { fix(m); pthread_mutex_unlock(m) }
unsafe extern "C" fn c_wait(c: P, m: P) -> c_int { fix(m); pthread_cond_wait(c, m) }
unsafe extern "C" fn c_twait(c: P, m: P, t: P) -> c_int { fix(m); pthread_cond_timedwait(c, m, t) }
// ---- memory: the engine has its own allocator and asks the system for large blocks directly. Joining a game means gigabytes of 4 KB pages,
// one page fault each; with 2 MB pages there are hundreds of times fewer. Only applies where the system allows it. CAMADA_PAGINAS=0 turns it off.
extern "C" { fn madvise(p: P, n: usize, c: c_int) -> c_int; }
fn paginas() -> bool { static L: std::sync::OnceLock<bool> = std::sync::OnceLock::new(); *L.get_or_init(|| !std::env::var("CAMADA_PAGINAS").is_ok_and(|v| v == "0")) }
/// The engine's allocator (mimalloc) turns off huge pages for the whole process, to save memory on phones (PR_SET_THP_DISABLE = 41). On a PC that only slows loading down.
unsafe extern "C" fn b_prctl(op: c_int, a: usize, b: usize, c: usize, d: usize) -> c_int { if op == 41 && a != 0 && paginas() { return 0 } syscall(157, op as usize, a, b, c, d) as c_int }
unsafe extern "C" fn b_mmap(a: P, n: usize, prot: c_int, fl: c_int, fd: c_int, off: i64) -> P {
    let p = mmap(a, n, prot, fl, fd, off);
    // only ordinary memory (private and anonymous), with no imposed address, not executable and not a stack
    if n >= 2 << 20 && p as isize != -1 && a.is_null() && fl & 0x22 == 0x22 && fl & 0x20110 == 0 && prot & 4 == 0 && paginas() { let e = *__errno_location(); madvise(p, n, 14); *__errno_location() = e; }
    p
}
// ---- sem_t is 16 bytes (glibc: 32)
unsafe extern "C" fn sem_init(s: *const AtomicU32, _: c_int, v: u32) -> c_int { (*s).store(v, SeqCst); 0 }
unsafe extern "C" fn sem_ok(_: P) -> c_int { 0 }
unsafe extern "C" fn sem_post(s: *const AtomicU32) -> c_int { (*s).fetch_add(1, SeqCst); syscall(202, s, 1, 1); 0 }
unsafe extern "C" fn sem_wait(s: *const AtomicU32) -> c_int {
    loop {
        let v = (*s).load(SeqCst);
        if v > 0 { if (*s).compare_exchange(v, v - 1, SeqCst, SeqCst).is_ok() { return 0 } continue }
        if syscall(202, s, 0, 0, 0usize) == -1 && *__errno_location() == 4 { return -1 }
    }
}
// ---- sysconf has different numbering
unsafe extern "C" fn b_sysconf(n: c_int) -> c_long {
    let g = match n { 0..=1 => n, 5 => 1, 6 => 2, 8 => 3, 9 => 4, 0x27 | 0x28 => 30, 0x60 => 83, 0x61 => 84, 0x62 => 85, 0x63 => 86, 0x4c => 75,
        _ => { eprintln!("[camada] unknown sysconf({n:#x})"); return -1 } };
    sysconf(g)
}
// ---- addrinfo: ai_addr and ai_canonname swapped; positive EAI codes
fn eai(r: c_int) -> c_int { match r { 0 => 0, -1 => 3, -2 => 8, -3 => 2, -4 => 4, -5 => 7, -6 => 5, -7 => 10, -8 => 9, -10 => 6, -11 => 11, -12 => 14, _ => 4 } }
unsafe extern "C" fn b_gai(n: S, s: S, h: *const AddrInfo, r: *mut *mut AddrInfo) -> c_int {
    let mut g: AddrInfo = std::mem::zeroed();
    if !h.is_null() { let f = (*h).flags; g.flags = f & 7 | if f & 8 != 0 { 0x400 } else { 0 } | if f & 0x400 != 0 { 0x20 } else { 0 } | if f & 0x800 != 0 { 8 } else { 0 } | if f & 0x100 != 0 { 0x10 } else { 0 };
        g.family = (*h).family; g.socktype = (*h).socktype; g.protocol = (*h).protocol; }
    let e = getaddrinfo(n, s, if h.is_null() { null_mut() } else { &g }, r);
    if e == 0 { swap(*r); } eai(e)
}
unsafe fn swap(mut a: *mut AddrInfo) { while !a.is_null() { let t = (*a).a; (*a).a = (*a).b; (*a).b = t; a = (*a).next; } }
unsafe extern "C" fn b_fai(a: *mut AddrInfo) { if !a.is_null() { swap(a); freeaddrinfo(a) } }
unsafe extern "C" fn b_gni(a: P, l: u32, h: P, hl: u32, s: P, sl: u32, f: c_int) -> c_int { 
    // bionic: NOFQDN=1 NUMERICHOST=2 NAMEREQD=4 NUMERICSERV=8 DGRAM=16
    let g = (if f & 1 != 0 { 4 } else { 0 }) | (if f & 2 != 0 { 1 } else { 0 }) | (if f & 4 != 0 { 8 } else { 0 }) | (if f & 8 != 0 { 2 } else { 0 }) | f & 16;
    eai(getnameinfo(a, l, h, hl, s, sl, g)) }
unsafe extern "C" fn b_gaistr(_: c_int) -> S { c"name resolution failure".as_ptr() }
// ---- FILE: __sF is an array of 3 structures of 152 bytes; each slot holds the real FILE*
#[repr(align(16))] struct SF([usize; 57]);
static mut SFB: SF = SF([0; 57]);
static mut STD: [P; 3] = [null_mut(); 3];
unsafe fn file(f: P) -> P { let b = &raw const SFB as usize; if (f as usize).wrapping_sub(b) < 456 { *(f as *const P) } else { f } }
unsafe extern "C" fn b_fwrite(p: P, s: usize, n: usize, f: P) -> usize { fwrite(p, s, n, file(f)) }
unsafe extern "C" fn b_fwrite_chk(p: P, s: usize, n: usize, f: P, z: usize) -> usize { chk(s.saturating_mul(n), z); fwrite(p, s, n, file(f)) }
unsafe extern "C" fn b_fread_chk(p: P, s: usize, n: usize, f: P, z: usize) -> usize { chk(s.saturating_mul(n), z); fread(p, s, n, file(f)) }
unsafe extern "C" fn b_fputs(s: S, f: P) -> c_int { fputs(s, file(f)) }
unsafe extern "C" fn b_fputc(c: c_int, f: P) -> c_int { fputc(c, file(f)) }
/// Code that replaces rdi (if it points to __sF) and jumps to the real function; it also works for the variadic ones.
unsafe fn file_thunk(real: usize) -> usize {
    let mut c = vec![0x49, 0xbb]; c.extend((&raw const SFB as usize).to_le_bytes()); // mov r11, SFB
    c.extend([0x49, 0x89, 0xfa, 0x4d, 0x29, 0xda, 0x49, 0x81, 0xfa, 0xc8, 1, 0, 0, 0x73, 3, 0x48, 0x8b, 0x3f]); // mov r10,rdi; sub r10,r11; cmp r10,456; jae +3; mov rdi,[rdi]
    c.extend([0x49, 0xbb]); c.extend(real.to_le_bytes()); c.extend([0x41, 0xff, 0xe3]); code(&c)
}
/// Copies code to executable memory.
pub unsafe fn code(c: &[u8]) -> usize {
    // two views of the same memory, one for writing and one for running: another thread may be running the code next to it
    static DUAS: std::sync::Mutex<(usize, usize, usize)> = std::sync::Mutex::new((0, 0, 0)); { let mut g = DUAS.lock().unwrap(); if g.2 < c.len() { let n = (1 << 16).max(c.len()); let fd = syscall(319, c"camada-codigo".as_ptr(), 1u32) as c_int; if fd >= 0 { extern "C" { fn ftruncate(f: c_int, n: i64) -> c_int; fn close(f: c_int) -> c_int; }
        if ftruncate(fd, n as i64) == 0 { let (w, x) = (mmap(null_mut(), n, 3, 1, fd, 0) as usize, mmap(null_mut(), n, 5, 1, fd, 0) as usize); if w != usize::MAX && x != usize::MAX { *g = (w, x, n) } } close(fd); } }
        if g.2 >= c.len() { std::ptr::copy_nonoverlapping(c.as_ptr(), g.0 as *mut u8, c.len()); let (x, k) = (g.1, ((c.len() + 15) & !15).min(g.2)); *g = (g.0 + k, g.1 + k, g.2 - k); return x } }
    // systems that don't allow running a memfd
    static CUR: std::sync::Mutex<(usize, usize)> = std::sync::Mutex::new((0, 0));
    let mut g = CUR.lock().unwrap();
    if g.0 + c.len() > g.1 { let p = mmap(null_mut(), 1 << 16, 3, 0x22, -1, 0) as usize; *g = (p, p + (1 << 16)); }
    let page = g.1 - (1 << 16); mprotect(page as P, 1 << 16, 3);
    let a = g.0; std::ptr::copy_nonoverlapping(c.as_ptr(), a as *mut u8, c.len()); g.0 = (a + c.len() + 15) & !15;
    mprotect(page as P, 1 << 16, 5); a
}
// ---- fortify
fn chk(n: usize, z: usize) { if n > z { log(7, "fortify", "buffer overflow detected"); std::process::abort() } }
unsafe extern "C" fn strlen_chk(s: S, z: usize) -> usize { let n = strlen(s); chk(n + 1, z); n }
unsafe extern "C" fn strchr_chk(s: S, c: c_int, _: usize) -> *mut c_char { strchr(s, c) }
unsafe extern "C" fn strncpy2(d: *mut c_char, s: S, n: usize, z: usize, _: usize) -> *mut c_char { chk(n, z); strncpy(d, s, n) }
unsafe extern "C" fn fdset(fd: c_int, s: *mut u64, _: usize) { chk(fd as usize, 1023); *s.add(fd as usize / 64) |= 1 << (fd % 64) }
unsafe extern "C" fn fdclr(fd: c_int, s: *mut u64, _: usize) { chk(fd as usize, 1023); *s.add(fd as usize / 64) &= !(1 << (fd % 64)) }
unsafe extern "C" fn fdisset(fd: c_int, s: *const u64, _: usize) -> c_int { chk(fd as usize, 1023); (*s.add(fd as usize / 64) >> (fd % 64) & 1) as c_int }
unsafe extern "C" fn sendto_chk(fd: c_int, b: P, n: usize, z: usize, f: c_int, a: P, l: u32) -> isize { chk(n, z); sendto(fd, b, n, f, a, l) }
unsafe extern "C" fn write_chk(fd: c_int, b: P, n: usize, z: usize) -> isize { chk(n, z); write(fd, b, n) }
// ---- mallinfo uses size_t (80 bytes, returned through a pointer)
unsafe extern "C" fn b_mallinfo(o: *mut [usize; 10]) -> P { *o = [0; 10]; o as P }
unsafe extern "C" fn prop(n: S, v: *mut c_char) -> c_int {
    let s: &[u8] = match txt(n).as_str() { "ro.build.version.sdk" => b"34\0", "ro.build.version.release" => b"14\0", "ro.product.cpu.abi" => b"x86_64\0",
        o => { eprintln!("[camada] property {o:?} -> empty"); b"\0" } };
    std::ptr::copy_nonoverlapping(s.as_ptr(), v as *mut u8, s.len()); s.len() as c_int - 1
}
// ---- dynamic loader
const NOSSA: usize = 0x4c4942;
unsafe extern "C" fn b_dlopen(n: S, _: c_int) -> P {
    if n.is_null() { return NOSSA as P }
    let s = txt(n); let b = s.rsplit('/').next().unwrap();
    let ok = ["libc.so", "libm.so", "libdl.so", "liblog.so", "libandroid.so", "libEGL.so", "libGLESv2.so", "libOpenSLES.so", "libmediandk.so", "libroblox.so"].contains(&b) || (b.starts_with("libvulkan.so") && crate::vulkan::mostra());
    eprintln!("[camada] dlopen({s}) -> {}", if ok { "ok" } else { "missing" });
    if ok { NOSSA as P } else { null_mut() }
}
unsafe extern "C" fn b_dlsym(_: P, n: S) -> P {
    let s = txt(n);
    let r = LIB.get().and_then(|l| l.sym(&s)).or_else(|| crate::resolve(&s));
    if r.is_none() { eprintln!("[camada] dlsym({s}) -> missing"); } r.unwrap_or(0) as P
}
unsafe extern "C" fn b_dlclose(_: P) -> c_int { 0 }
unsafe extern "C" fn b_dlerror() -> S { c"not found".as_ptr() }
unsafe extern "C" fn b_dladdr(a: P, i: *mut DlInfo) -> c_int {
    match LIB.get() { Some(l) if l.has(a as usize) => { *i = DlInfo { fname: l.path.as_ptr(), fbase: l.base as P, sname: null_mut(), saddr: null_mut() }; 1 } _ => dladdr(a, i) }
}
unsafe extern "C" fn b_phdr(cb: PhdrCb, d: P) -> c_int {
    if let Some(l) = LIB.get() {
        let mut i = PhdrInfo { addr: l.base, name: l.path.as_ptr(), phdr: l.phdr as _, phnum: l.phnum, adds: 1, subs: 0, tls_modid: 0, tls_data: null_mut() };
        let r = cb(&mut i, std::mem::size_of::<PhdrInfo>(), d); if r != 0 { return r }
    }
    // Leaves the program itself out: Android's C++ exceptions can't cross Rust frames.
    struct A { cb: PhdrCb, d: P }
    unsafe extern "C" fn f(i: *mut PhdrInfo, n: usize, a: P) -> c_int { let a = &*(a as *const A); let eu = f as *const () as usize;
        let ph = (*i).phdr; let meu = (0..(*i).phnum as usize).any(|k| { let p = ph.add(k * 56); *(p as *const u32) == 1 && { let v = (*i).addr + *(p.add(16) as *const usize); eu >= v && eu < v + *(p.add(40) as *const usize) } });
        if meu { 0 } else { (a.cb)(i, n, a.d) } }
    dl_iterate_phdr(f, &A { cb, d } as *const A as P)
}

/// Separate stack for the crash notice: without it, a stack overflow kills the game with no report. Applies to the current thread and goes away with it.
pub unsafe fn pilha_de_falha() { struct Pilha(P); impl Drop for Pilha { fn drop(&mut self) { unsafe { sigaltstack([0u64, 2, 0].as_ptr(), null_mut()); munmap(self.0, 1 << 16); } } }
    thread_local! { static A: std::cell::OnceCell<Pilha> = const { std::cell::OnceCell::new() } }
    A.with(|a| { a.get_or_init(|| { let p = mmap(null_mut(), 1 << 16, 3, 0x22, -1, 0); if p as isize != -1 { sigaltstack([p as u64, 0, 1 << 16].as_ptr(), null_mut()); } Pilha(p) }); }) }
type Inicio = unsafe extern "C" fn(P) -> P;
extern "C" { fn pthread_create(t: P, a: P, f: Inicio, x: P) -> c_int; }
unsafe extern "C" fn b_pthread_create(t: P, a: P, f: Inicio, x: P) -> c_int {
    unsafe extern "C" fn comeca(p: P) -> P { let (f, x) = *Box::from_raw(p as *mut (Inicio, P)); pilha_de_falha(); f(x) }
    let p = Box::into_raw(Box::new((f, x))); let r = pthread_create(t, a, comeca, p as P); if r != 0 { drop(Box::from_raw(p)) } r }

pub unsafe fn init() {
    for (i, n) in [c"stdin", c"stdout", c"stderr"].iter().enumerate() {
        let f = *(dlsym(null_mut(), n.as_ptr()) as *const P); STD[i] = f; SFB.0[i * 19] = f as usize; }
}
pub unsafe fn get(n: &str) -> Option<usize> {
    macro_rules! t { ($($k:literal => $v:expr),* $(,)?) => { match n { $($k => $v as *const () as usize,)* _ => return alias(n) } } }
    static GUARD: usize = 0; // x86-64 code reads the guard from fs:0x28; this symbol only has to exist
    static KEYS: [&std::ffi::CStr; 10] = [c"i-frame-interval", c"height", c"bitrate", c"sample-rate", c"color-format", c"stride", c"channel-count", c"frame-rate", c"mime", c"width"];
    static mut KP: [S; 10] = [std::ptr::null(); 10];
    if let Some(k) = n.strip_prefix("AMEDIAFORMAT_KEY_") {
        let i = ["I_FRAME_INTERVAL", "HEIGHT", "BIT_RATE", "SAMPLE_RATE", "COLOR_FORMAT", "STRIDE", "CHANNEL_COUNT", "FRAME_RATE", "MIME", "WIDTH"].iter().position(|x| *x == k)?;
        KP[i] = KEYS[i].as_ptr(); return Some(&raw const KP[i] as usize) }
    Some(t! {
        "__errno" => __errno_location, "__stack_chk_guard" => &raw const GUARD, "__sF" => &raw const SFB,
        "stdin" => &raw const STD[0], "stdout" => &raw const STD[1], "stderr" => &raw const STD[2],
        "__android_log_print" => va3_log, "__android_log_assert" => va3_assert, "__android_log_write" => log_write, "__android_log_buf_write" => log_buf,
        "android_set_abort_message" => abort_msg, "__assert" => bassert,
        "pthread_create" => b_pthread_create, "sigaction" => b_sigaction, "sigemptyset" => b_empty, "sigfillset" => b_fill, "pthread_sigmask" => b_sigmask,
        "pthread_mutex_lock" => m_lock, "pthread_mutex_trylock" => m_try, "pthread_mutex_unlock" => m_unlock, "pthread_cond_wait" => c_wait, "pthread_cond_timedwait" => c_twait,
        "sem_init" => sem_init, "sem_destroy" => sem_ok, "sem_post" => sem_post, "sem_wait" => sem_wait,
        "mmap" => b_mmap, "prctl" => b_prctl, "sysconf" => b_sysconf, "getaddrinfo" => b_gai, "freeaddrinfo" => b_fai, "getnameinfo" => b_gni, "gai_strerror" => b_gaistr,
        "fwrite" => b_fwrite, "__fwrite_chk" => b_fwrite_chk, "__fread_chk" => b_fread_chk, "fputs" => b_fputs, "fputc" => b_fputc,
        "__strlen_chk" => strlen_chk, "__strchr_chk" => strchr_chk, "__strncpy_chk2" => strncpy2,
        "__FD_SET_chk" => fdset, "__FD_CLR_chk" => fdclr, "__FD_ISSET_chk" => fdisset, "__sendto_chk" => sendto_chk, "__write_chk" => write_chk,
        "mallinfo" => b_mallinfo, "__system_property_get" => prop,
        "dlopen" => b_dlopen, "dlsym" => b_dlsym, "dlclose" => b_dlclose, "dlerror" => b_dlerror, "dladdr" => b_dladdr, "dl_iterate_phdr" => b_phdr,
    })
}
unsafe fn host(n: &str) -> Option<usize> { let c = std::ffi::CString::new(n).ok()?; let mut p = dlsym(null_mut(), c.as_ptr()) as usize;
    if p == 0 { p = dlsym(dlopen(c"libm.so.6".as_ptr(), 2), c.as_ptr()) as usize; } (p != 0).then_some(p) }
unsafe fn alias(n: &str) -> Option<usize> {
    match n {
        "fprintf" | "vfprintf" | "fflush" | "fileno" | "fscanf" | "setvbuf" | "ferror" | "feof" | "fclose" | "clearerr" => return host(n).map(|p| file_thunk(p)),
        _ => {}
    }
    host(match n {
        "setjmp" => "_setjmp", // Android's jmp_buf is 88 bytes: glibc's mask doesn't fit
        "strerror_r" => "__xpg_strerror_r", "__gnu_strerror_r" => "strerror_r",
        // long double on x86-64 Android is 128-bit IEEE
        "strtold_l" => "strtof128_l", "roundl" => "roundf128", "llroundl" => "llroundf128",
        _ => n })
}
#[cfg(test)] mod t { use super::*;
    /// One thread runs a piece of code while another adds pieces to the same page.
    #[test] fn code_in_use() { unsafe { let f: unsafe extern "C" fn() -> c_int = std::mem::transmute(code(&[0xb8, 7, 0, 0, 0, 0xc3])); let fim = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)); let comecou = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)); let (g, c) = (fim.clone(), comecou.clone()); let h = std::thread::spawn(move || { let mut n = 0u64; while !g.load(std::sync::atomic::Ordering::SeqCst) { assert_eq!(f(), 7); n += 1; if n == 1 { c.store(true, std::sync::atomic::Ordering::SeqCst) } } n });
        // on a busy machine the thread can take a while to start: without this wait, the test ended before it did
        while !comecou.load(std::sync::atomic::Ordering::SeqCst) && !h.is_finished() { std::thread::yield_now() }
        for i in 0..3000u32 { let x: unsafe extern "C" fn() -> u32 = std::mem::transmute(code(&[&[0xb8][..], &i.to_le_bytes(), &[0xc3]].concat())); assert_eq!(x(), i) } fim.store(true, std::sync::atomic::Ordering::SeqCst); assert!(h.join().unwrap() > 0); } } }
