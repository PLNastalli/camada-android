#![allow(static_mut_refs)]
mod android; mod app; mod bionic; mod c; mod egl; mod elf; mod janela; mod java; mod jni; mod pacote; mod sles; mod web;
pub fn verbose() -> bool { static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new(); *V.get_or_init(|| std::env::var_os("CAMADA_LOG").is_some()) }
use c::*;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
std::arch::global_asm!(".globl _start", "_start:", "xor ebp, ebp", "mov r9, rdx", "mov rsi, [rsp]", "lea rdx, [rsp+8]", "and rsp, -16", "push rax", "push rsp",
    "lea rdi, [rip+main]", "xor ecx, ecx", "xor r8d, r8d", "call [rip+__libc_start_main@GOTPCREL]", "hlt");

static STAGE: AtomicUsize = AtomicUsize::new(0);
pub fn resolve(n: &str) -> Option<usize> { unsafe {
    android::get(n).or_else(|| egl::get(n)).or_else(|| sles::get(n)).or_else(|| bionic::get(n)).or_else(|| {
        let l = if n.starts_with("egl") { c"libEGL.so.1" } else if n.starts_with("gl") { c"libGLESv2.so.2" } else { return None };
        let h = dlopen(l.as_ptr(), 2); if h.is_null() { return None }
        let s = std::ffi::CString::new(n).ok()?; let p = dlsym(h, s.as_ptr()) as usize; (p != 0).then_some(p)
    }) } }
unsafe extern "C" fn faltando(n: S) -> ! {
    let ret = (std::env::var("CAMADA_LOG").is_ok()).then(|| format!(" (construtor {})", STAGE.load(SeqCst))).unwrap_or_default();
    eprintln!("[camada] função do Android ainda não implementada: {}{ret}", txt(n)); _exit(70) }
unsafe fn stub(n: &str) -> usize {
    let s = std::ffi::CString::new(n).unwrap().into_raw() as usize;
    let mut c = vec![0x48, 0xbf]; c.extend(s.to_le_bytes()); c.extend([0x48, 0xb8]); c.extend((faltando as *const () as usize).to_le_bytes()); c.extend([0xff, 0xe0]); bionic::code(&c)
}
unsafe extern "C" fn crash(sig: c_int, si: *const usize, uc: *const usize) {
    let r = |i: usize| *uc.add(5 + i); // gregs: r8..r15 rdi rsi rbp rbx rdx rax rcx rsp rip
    let nome = |a: usize| match elf::LIB.get() { Some(l) if l.has(a) => format!("lib+{:#x}", a - l.base), _ => { let mut i: DlInfo = std::mem::zeroed();
        if dladdr(a as P, &mut i) != 0 { format!("{}+{:#x} ({})", txt(i.fname).rsplit('/').next().unwrap(), a - i.fbase as usize, txt(i.sname)) } else { format!("{a:#x}") } } };
    eprintln!("[camada] sinal {sig} (thread {}) em {} endereço={:#x} etapa={}", std::fs::read_to_string("/proc/thread-self/comm").unwrap_or_default().trim(), nome(r(16)), *si.add(2), STAGE.load(SeqCst));
    let sp = r(15) as *const usize; let mut n = 0;
    for i in 0..200 { let v = *sp.add(i); if elf::LIB.get().is_some_and(|l| l.has(v)) { eprintln!("    pilha: {}", nome(v)); n += 1; if n > 11 { break } } }
    _exit(128 + sig)
}
unsafe fn handlers() {
    let st = mmap(std::ptr::null_mut(), 1 << 17, 3, 0x22, -1, 0) as u64; sigaltstack([st, 0, 1 << 17].as_ptr(), std::ptr::null_mut());
    for s in [4, 5, 6, 7, 8, 11] { let mut a = [0u64; 19]; a[0] = crash as *const () as u64; a[17] = 0x0800_0004; sigaction(s, a.as_ptr() as _, std::ptr::null_mut()); }
}
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "--webview") { unsafe { web::processo() } }
    if args.iter().any(|a| a == "--testar-audio") { unsafe { sles::testar() } return }
    if args.iter().any(|a| a == "--ajuda" || a == "--help") { println!("uso: camada-android [opções] [biblioteca.so]\n  (sem opções)     abre o Roblox; na primeira vez, baixa o APK oficial\n  --instalar       baixa a versão mais recente\n  --apk=ARQUIVO    instala de um .apk, .xapk ou .apkm que você já tem (pode repetir para APKs divididos)\n  --so-analisar    lista as funções do Android que faltam\n  --testar-audio   toca um tom de 1 s\n  --segundos=N     fecha sozinho depois de N segundos"); return }
    let apks: Vec<String> = args.iter().filter_map(|a| a.strip_prefix("--apk=").map(String::from)).collect(); if !apks.is_empty() || args.iter().any(|a| a == "--instalar") { std::process::exit(pacote::instalar(apks)) }
    let only = args.iter().any(|a| a == "--so-analisar");
    let p = match args.iter().find(|a| !a.starts_with("--")) { Some(p) => p.clone(), None => match pacote::preparar() { Err(e) => { eprintln!("erro: {e}"); std::process::exit(1) }
        Ok(d) => { std::env::set_var("CAMADA_ASSETS", d.join("assets")); if std::env::var_os("CAMADA_DADOS").is_none() { std::env::set_var("CAMADA_DADOS", pacote::base().join("dados")) } d.join("libroblox.so").to_string_lossy().into_owned() } } }; let p = &p;
    unsafe {
        bionic::init(); jni::init();
        let (lib, rep) = match elf::load(p, &resolve, &|n| stub(n)) { Ok(x) => x, Err(e) => { eprintln!("erro: {e}"); std::process::exit(1) } };
        println!("[1] mapeada em {:#x} ({} MiB), {} relocações aplicadas", lib.base, lib.size >> 20, rep.relocs);
        println!("[2] símbolos sem implementação: {}", rep.missing.len());
        if only { for m in &rep.missing { println!("    {m}") } return }
        lib.protect(); let lib = { let _ = elf::LIB.set(lib); elf::LIB.get().unwrap() };
        handlers();
        let t = std::time::Instant::now();
        for (i, f) in lib.init.iter().enumerate() {
            STAGE.store(i, SeqCst);
            if std::env::var_os("CAMADA_LOG").is_some() { eprintln!("construtor {i} lib+{:#x}", f - lib.base); }
            let f: unsafe extern "C" fn(c_int, P, P) = std::mem::transmute(*f); f(0, std::ptr::null_mut(), std::ptr::null_mut());
        }
        println!("[3] {} construtores executados em {:?}", lib.init.len(), t.elapsed());
        STAGE.store(100000, SeqCst);
        if lib.sym("JNI_OnLoad").is_none() { println!("[4] sem JNI_OnLoad"); fim(0) }
        let game = lib.sym("Java_com_google_androidgamesdk_GameActivity_initializeNativeCode").is_some() || lib.sym("Java_com_roblox_engine_jni_NativeGLInterface_nativeGameGlobalInit").is_some();
        if game && !args.iter().any(|a| a == "--so-carregar") {
            let d = std::env::var("CAMADA_DADOS").unwrap_or("dados".into()); let _ = std::fs::create_dir_all(&d); { use std::os::unix::fs::PermissionsExt; let _ = std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o700)); } let d = std::fs::canonicalize(d).unwrap().to_string_lossy().into_owned();
            let a = std::path::PathBuf::from(std::env::var("CAMADA_ASSETS").unwrap_or("apk/assets".into()));
            let Ok(a) = std::fs::canonicalize(&a) else { eprintln!("erro: recursos do APK ausentes em {}", a.display()); fim(1) };
            let dirs = java::Dirs { files: format!("{d}/files"), cache: format!("{d}/cache"), ext: format!("{d}/external/files"), assets: a.join("content").to_string_lossy().into_owned(), data: d };
            for p in [&dirs.files, &dirs.cache, &dirs.ext] { let _ = std::fs::create_dir_all(p); }
            // como o app faz ao iniciar: versões anteriores à 2.750 leem os certificados daqui
            let ca = format!("{}/exe/ssl", dirs.files); if let Ok(c) = std::fs::read(a.join("ssl/cacert.pem")) { let _ = std::fs::create_dir_all(&ca); let ca = format!("{ca}/cacert.pem"); if std::fs::read(&ca).ok().as_ref() != Some(&c) { let _ = std::fs::write(ca, c); } }
            let _ = android::ASSETS.set(a); let _ = java::DIRS.set(dirs);
            if let Err(e) = janela::abrir(1280, 720) { eprintln!("erro: {e}"); fim(1) }
        }
        println!("[4] JNI_OnLoad devolveu {:#x}", app::onload());
        if game && !args.iter().any(|a| a == "--so-carregar") { app::rodar(args.iter().find_map(|a| a.strip_prefix("--segundos=")?.parse().ok())); println!("[8] quadros desenhados: {}", egl::QUADROS.load(SeqCst)); println!("[9] áudio: {} quadros enviados, pico {}", sles::ENVIADOS.load(SeqCst), sles::PICO.load(SeqCst)); }
        fim(0)
    }
}
fn fim(c: i32) -> ! { use std::io::Write; let _ = std::io::stdout().flush(); unsafe { _exit(c) } }
