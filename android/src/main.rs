#![allow(static_mut_refs)]
mod ajuda; mod ajustes; mod android; mod app; mod atualiza; mod bionic; mod c; mod captura; mod chaveiro; mod controle; mod egl; mod elf; mod fps; mod gestos; mod icone; mod integra; mod janela; mod java; mod jni; mod jogo; mod links; mod midia; mod pacote; mod painel; mod partilha; mod plugins; mod protecao; mod prova; mod quadro; mod sandbox; mod sensores; mod sles; mod som; mod superficie; mod vibra; mod vulkan; mod wayland; mod web;
pub fn verbose() -> bool { static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new(); *V.get_or_init(|| std::env::var_os("CAMADA_LOG").is_some()) }
use c::*;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
std::arch::global_asm!(".globl _start", "_start:", "xor ebp, ebp", "mov r9, rdx", "mov rsi, [rsp]", "lea rdx, [rsp+8]", "and rsp, -16", "push rax", "push rsp",
    "lea rdi, [rip+main]", "xor ecx, ecx", "xor r8d, r8d", "call [rip+__libc_start_main@GOTPCREL]", "hlt");

static STAGE: AtomicUsize = AtomicUsize::new(0);
pub fn resolve(n: &str) -> Option<usize> { unsafe {
    android::get(n).or_else(|| midia::get(n)).or_else(|| egl::get(n)).or_else(|| vulkan::get(n)).or_else(|| sles::get(n)).or_else(|| bionic::get(n)).or_else(|| {
        let l = if n.starts_with("egl") { c"libEGL.so.1" } else if n.starts_with("gl") { c"libGLESv2.so.2" } else { return None };
        let h = dlopen(l.as_ptr(), 2); if h.is_null() { return None }
        let s = std::ffi::CString::new(n).ok()?; let p = dlsym(h, s.as_ptr()) as usize; (p != 0).then_some(p)
    }) } }
unsafe extern "C" fn faltando(n: S) -> ! {
    let ret = (std::env::var("CAMADA_LOG").is_ok()).then(|| format!(" (constructor {})", STAGE.load(SeqCst))).unwrap_or_default();
    eprintln!("[camada] Android function not implemented yet: {}{ret}", txt(n)); _exit(70) }
unsafe fn stub(n: &str) -> usize {
    let s = std::ffi::CString::new(n).unwrap().into_raw() as usize;
    let mut c = vec![0x48, 0xbf]; c.extend(s.to_le_bytes()); c.extend([0x48, 0xb8]); c.extend((faltando as *const () as usize).to_le_bytes()); c.extend([0xff, 0xe0]); bionic::code(&c)
}
/// Text in a fixed space: with memory corrupted, asking for more would freeze the game instead of closing it.
struct Fixo { b: [u8; 1024], n: usize }
impl std::fmt::Write for Fixo { fn write_str(&mut self, s: &str) -> std::fmt::Result { let k = s.len().min(self.b.len() - self.n); self.b[self.n..self.n + k].copy_from_slice(&s.as_bytes()[..k]); self.n += k; Ok(()) } }
/// Only the visible bytes, without creating a String.
struct Cru(S); impl std::fmt::Display for Cru { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { use std::fmt::Write; if self.0.is_null() { return f.write_str("?") } for c in unsafe { std::ffi::CStr::from_ptr(self.0) }.to_bytes() { f.write_char(if c.is_ascii_graphic() || *c == b' ' { *c as char } else { '?' })? } Ok(()) } }
struct Onde(usize); impl std::fmt::Display for Onde { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { let a = self.0; if let Some(l) = elf::LIB.get().filter(|l| l.has(a)) { return write!(f, "lib+{:#x}", a - l.base) } unsafe { let mut i: DlInfo = std::mem::zeroed(); if dladdr(a as P, &mut i) == 0 || i.fname.is_null() { return write!(f, "{a:#x}") }
    let mut n = i.fname; let mut p = n; while *p != 0 { if *p == b'/' as c_char { n = p.add(1) } p = p.add(1) } write!(f, "{}+{:#x} ({})", Cru(n), a - i.fbase as usize, Cru(i.sname)) } } }
/// Folder and header of the report, ready before any crash.
static RELATORIO: std::sync::OnceLock<(String, String)> = std::sync::OnceLock::new();
unsafe extern "C" fn crash(sig: c_int, si: *const usize, uc: *const usize) {
    use std::fmt::Write; extern "C" { fn alarm(s: u32) -> u32; fn open(p: S, f: c_int, ...) -> c_int; fn prctl(o: c_int, ...) -> c_int; fn pause() -> c_int; }
    static UMA: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false); if UMA.swap(true, SeqCst) { loop { pause(); } } // another thread is already reporting
    // if something here freezes, the system closes the game within 5 s
    sigaction(14, [0u64; 19].as_ptr() as _, std::ptr::null_mut()); pthread_sigmask(1, &(1 << 13), std::ptr::null_mut()); alarm(5);
    let r = |i: usize| *uc.add(5 + i); // gregs: r8..r15 rdi rsi rbp rbx rdx rax rcx rsp rip
    let mut fd = -1; if let Some((p, _)) = RELATORIO.get() { let mut n = Fixo { b: [0; 1024], n: 0 }; let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()); let _ = write!(n, "{p}/{s}.txt\0"); if n.b[n.n - 1] == 0 { fd = open(n.b.as_ptr() as S, 0o1101 | 0o2000000, 0o600) } }
    let diz = |t: &[u8], tela: bool| { if tela { write(2, t.as_ptr() as _, t.len()); } if fd >= 0 { write(fd, t.as_ptr() as _, t.len()); } }; let linha = |a: std::fmt::Arguments| { let mut b = Fixo { b: [0; 1024], n: 0 }; let _ = b.write_fmt(a); diz(&b.b[..b.n], true) };
    if let Some((_, c)) = RELATORIO.get() { diz(c.as_bytes(), false) } let mut nome = [0u8; 17]; prctl(16, nome.as_mut_ptr());
    // each line is written at once: if the next one fails, what is already out stays
    linha(format_args!("[camada] signal {sig} (thread {}) at {} address={:#x} stage={}\n", Cru(nome.as_ptr() as S), Onde(r(16)), *si.add(2), STAGE.load(SeqCst)));
    let sp = r(15) as *const usize; let mut n = 0; for i in 0..200 { let v = *sp.add(i); if elf::LIB.get().is_some_and(|l| l.has(v)) { linha(format_args!("    stack: {}\n", Onde(v))); n += 1; if n > 11 { break } } }
    _exit(128 + sig)
}
/// Crash report in dados/falhas (the last 5). It stays on the computer only: nothing is sent, and it has no user name, account, cookies or internet addresses.
fn preparar_relatorio(dados: &str) {
    let p = format!("{dados}/falhas"); let _ = std::fs::create_dir_all(&p); let mut v = falhas(dados); while v.len() > 4 { let _ = std::fs::remove_file(v.remove(0)); }
    let so = std::fs::read_to_string("/etc/os-release").unwrap_or_default().lines().find_map(|l| l.strip_prefix("PRETTY_NAME=").map(|x| x.trim_matches('"').to_string())).unwrap_or_default(); let k = std::fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default();
    let _ = RELATORIO.set((p, format!("camada-android {} · Roblox {} · {so} · kernel {} · {} · {} · sandbox {}\n", env!("CARGO_PKG_VERSION"), java::versao(), k.trim(), if janela::wayland().is_some() { "Wayland" } else { "X11" }, if vulkan::ativo() { "Vulkan" } else { "OpenGL" }, sandbox::dentro())));
}
/// Libraries loaded while in use. The optional ones only turn a feature off.
fn conferir() -> i32 {
    let mut ruim = 0; match pacote::provar_cripto() { Ok(()) => println!("ok      libcrypto (signature check works)"), Err(e) => { ruim += 1; println!("MISSING libcrypto: {e}") } }
    for (n, falta) in [("libz.so.1", ""), ("libEGL.so.1", ""), ("libGLESv2.so.2", ""), ("libcairo.so.2", ""), ("libgtk-3.so.0", ""), ("libwebkit2gtk-4.1.so.0", ""), ("libX11.so.6", "no X11 window"), ("libXrandr.so.2", "no monitor refresh rate on X11"), ("libXi.so.6", "no raw mouse on X11"), ("libwayland-client.so.0", "no native Wayland"), ("libwayland-egl.so.1", "no OpenGL on Wayland"), ("libwayland-cursor.so.0", "no cursor on Wayland"), ("libxkbcommon.so.0", "no native Wayland"), ("libvulkan.so.1", "no Vulkan: uses OpenGL ES"), ("libpulse-simple.so.0", "no sound")] {
        let ok = !unsafe { dlopen(std::ffi::CString::new(n).unwrap().as_ptr(), 1) }.is_null(); if !ok && falta.is_empty() { ruim += 1 } println!("{} {n}{}", if ok { "ok     " } else if falta.is_empty() { "MISSING" } else { "warning" }, if ok || falta.is_empty() { String::new() } else { format!(" ({falta})") }) }
    for (n, falta) in [("curl", ""), ("bwrap", "no sandbox")] { let ok = std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(n).exists())); if !ok && falta.is_empty() { ruim += 1 } println!("{} {n}", if ok { "ok     " } else if falta.is_empty() { "MISSING" } else { "warning" }) } ruim
}
/// The NVIDIA driver is told never to clean the shader cache, because its limit is small for Roblox. The limit here is larger: past it, the cache starts from zero.
fn limitar(p: &std::path::Path, max: u64) { fn soma(p: &std::path::Path) -> u64 { std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| match e.metadata() { Ok(m) if m.is_dir() => soma(&e.path()), Ok(m) => m.len(), _ => 0 }).sum() } if soma(p) > max { println!("[vulkan] shader cache over {} MB: starting over", max >> 20); let _ = std::fs::remove_dir_all(p); } }
#[cfg(test)] mod t { #[test] fn limited_cache() { let d = std::env::temp_dir().join(format!("camada-cache{}", std::process::id())); std::fs::create_dir_all(d.join("a/b")).unwrap(); std::fs::write(d.join("a/b/x"), [0; 300]).unwrap(); super::limitar(&d, 300); assert!(d.join("a/b/x").exists()); super::limitar(&d, 299); assert!(!d.exists()); super::limitar(&d, 0); } }
fn falhas(dados: &str) -> Vec<std::path::PathBuf> { let mut v: Vec<_> = std::fs::read_dir(format!("{dados}/falhas")).map(|d| d.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "txt")).collect()).unwrap_or_default(); v.sort(); v }
unsafe fn handlers() {
    bionic::pilha_de_falha();
    for s in [4, 5, 6, 7, 8, 11] { let mut a = [0u64; 19]; a[0] = crash as *const () as u64; a[17] = 0x0800_0004; sigaction(s, a.as_ptr() as _, std::ptr::null_mut()); }
}
fn main() {
    protecao::ambiente(); ajustes::variables();
    let typed: Vec<String> = std::env::args().skip(1).collect(); let old = |n: &str| typed.iter().any(|a| a == n); let mut args: Vec<String> = typed.iter().cloned().map(ajustes::option).collect();
    // without options it opens the launcher, which calls back with --play; also true for old shortcuts
    if args.is_empty() && !std::path::Path::new("/.flatpak-info").exists() { if let Some(l) = std::env::current_exe().ok().map(|e| e.with_file_name("camada-launcher")).filter(|l| l.exists()) { if std::process::Command::new(&l).arg("--versao").output().is_ok_and(|o| o.status.success()) { use std::os::unix::process::CommandExt; let e = std::process::Command::new(&l).exec(); eprintln!("[launcher] {e}; opening the game directly") } } }
    // on native Wayland the game doesn't need the X server
    if sandbox::dentro() && std::env::var_os("DISPLAY").is_none() { sandbox::fechar_abstratos(); }
    args.retain(|a| a != "--play");
    if args.first().is_some_and(|a| a == "--helper") { ajuda::processo() }
    if args.first().is_some_and(|a| a == "--webview") { unsafe { web::processo() } }
    if args.iter().any(|a| a == "--check") { std::process::exit(conferir()) }
    if args.iter().any(|a| a == "--test-microphone") { ajustes::aplicar(&pacote::base()); unsafe { sles::testar_microfone() } return }
    if args.iter().any(|a| a == "--test-audio") { ajustes::aplicar(&pacote::base()); unsafe { sles::testar() } return }
    if args.iter().any(|a| a == "--help") { println!("usage: camada-android [options]\n  (no options)     opens the launcher\n  --play           opens Roblox directly; the first time, downloads the official APK\n  --install        downloads the latest version of Roblox\n  --apk=FILE       installs from an .apk, .xapk or .apkm you already have (repeat it for split APKs)\n  roblox://...     opens the link (in the window already open, if there is one)\n  --profile=NAME   uses another account, with its own data; several profiles can be open at the same time\n  --profiles       lists the profiles\n  --forget-session signs out of the account on this computer\n  --fullscreen     opens in full screen (F11 or Alt+Enter toggles it)\n  --plugins        lists the plugins; --plugin-enable=NAME and --plugin-disable=NAME\n  --rollback       goes back to the previous version of Roblox\n  --update         updates camada-android itself\n  --import=sober|cordial  brings over the preferences of those programs\n  --steam          creates a Steam shortcut\n  --game-shortcut  recreates the hidden shortcut that gives the game window its own icon\n  --gpus, --monitors, --sounds  list what can be chosen in the settings\n  --report         shows the report of the last crash\n  --no-sandbox     doesn't isolate Roblox from the rest of the system\n  --sandbox-status says whether the sandbox works here\n  --test-sandbox, --test-protection  check the sandbox and the protection against cheats\n  --check          checks whether the system has the libraries it needs\n  --analyze        lists the Android functions that are missing\n  --test-audio     plays a 1 s tone\n  --test-microphone  records 1 s and shows only the volume\n  --seconds=N      closes by itself after N seconds\n  --version        shows the version\n\nIn the game: F8 shows FPS, CPU, GPU, memory and ping; F12 takes a screenshot; Shift+F12 records");
        // the installer up to 0.3.17 looks for the old name in this text before it creates the shortcut
        if old("--ajuda") { println!("\nThe names from before (--jogar, --instalar, --atalho-do-jogo...) still work") } return }
    let fala = |r: Result<String, String>| -> ! { match r { Ok(t) => { println!("{t}"); std::process::exit(0) } Err(e) => { eprintln!("error: {e}"); std::process::exit(1) } } };
    if args.iter().any(|a| a == "--version") { println!("camada-android {}", atualiza::versao()); return }
    if args.iter().any(|a| a == "--check-update") { fala(if args.iter().any(|a| a == "--auto") { atualiza::sozinho() } else { atualiza::nova().map(|v| v.unwrap_or_default()) }) }
    if args.iter().any(|a| a == "--update") { fala(atualiza::atualizar()) }
    if args.iter().any(|a| a == "--steam") { fala(integra::steam()) }
    if args.iter().any(|a| a == "--game-shortcut") { fala(integra::atalho_do_jogo(true).map(|_| "game window shortcut created".into())) }
    if let Some(d) = args.iter().find_map(|a| a.strip_prefix("--import=")) { fala(integra::importar(&pacote::base(), d).map(|n| format!("{n} settings imported"))) }
    if args.iter().any(|a| a == "--gpus") { unsafe { vulkan::listar() } return }
    if args.iter().any(|a| a == "--sandbox-status") { fala(sandbox::conferir().map(|_| "ok".into())) }
    if args.iter().any(|a| a == "--monitors") { unsafe { janela::listar() } return }
    if args.iter().any(|a| a == "--captures-folder") { println!("{}", std::env::var_os("CAMADA_CAPTURAS").map_or_else(ajustes::capturas, Into::into).display()); return }
    if args.iter().any(|a| a == "--sounds") { unsafe { som::mostrar(old("--sons")) } return }
    ajustes::aplicar(&pacote::base()); if !ajustes::ligado("CAMADA_QUER_SANDBOX", true) && !args.iter().any(|a| a == "--no-sandbox") { args.push("--no-sandbox".into()) }
    if std::env::var_os("CAMADA_CAPTURAS").is_none() { std::env::set_var("CAMADA_CAPTURAS", ajustes::capturas()) }
    if let Some(p) = args.iter().find_map(|a| a.strip_prefix("--profile=")) { if !plugins::nome_ok(p) { eprintln!("error: a profile name can only have unaccented letters, numbers, - and _"); std::process::exit(2) } std::env::set_var("CAMADA_DADOS", pacote::base().join("perfis").join(p)); std::env::set_var("CAMADA_PERFIL", p) }
    if args.iter().any(|a| a == "--profiles") { println!("(main account: no option needed)"); if let Ok(d) = std::fs::read_dir(pacote::base().join("perfis")) { for e in d.flatten() { println!("{}", e.file_name().to_string_lossy()) } } return }
    if args.iter().any(|a| a == "--fullscreen") { std::env::set_var("CAMADA_TELA_CHEIA", "1") }
    { let g = |p: &str| args.iter().find_map(|a| a.strip_prefix(p)); let (a, d) = (g("--plugin-enable="), g("--plugin-disable=")); if a.is_some() || d.is_some() || args.iter().any(|a| a == "--plugins") { if let Err(e) = plugins::comando(&pacote::base(), a, d) { eprintln!("error: {e}"); std::process::exit(1) } return } }
    let apks: Vec<String> = args.iter().filter_map(|a| a.strip_prefix("--apk=").map(String::from)).collect(); if !apks.is_empty() || args.iter().any(|a| a == "--install") { std::process::exit(pacote::instalar(apks)) }
    if args.iter().any(|a| a == "--rollback") { match pacote::voltar(&pacote::base()) { Ok(v) => println!("Roblox {v}"), Err(e) => { eprintln!("error: {e}"); std::process::exit(1) } } return }
    let dados = pacote::dados().to_string_lossy().into_owned(); if args.iter().any(|a| a == "--report") { match falhas(&dados).pop() { Some(p) => println!("{}\nTo report the problem, paste the text above at https://github.com/PLNastalli/camada-android/issues", std::fs::read_to_string(p).unwrap_or_default()), None => println!("no crash recorded") } return }
    if args.iter().any(|a| a == "--forget-session") { if links::aberto(&dados) { eprintln!("error: close this account's Roblox first"); std::process::exit(1) } for f in ["cookies", "usuario.json"] { let _ = std::fs::remove_file(format!("{dados}/{f}")); } web::esquecer_cache(&dados); println!("Session removed from this computer"); return }
    let link = args.iter().find(|a| a.starts_with("roblox:") || a.starts_with("roblox-player:")); if let Some(l) = link { if links::normal(l).is_none() { eprintln!("error: invalid Roblox link"); std::process::exit(2) } if links::entregar(&dados, links::normal(l).as_deref()) { return } } let link = link.and_then(|l| links::normal(l));
    if !sandbox::dentro() && !args.iter().any(|a| a.starts_with("--test-") || a == "--analyze" || a == "--load-only") && links::entregar(&dados, None) { println!("Roblox is already open in this profile. To open another account at the same time: camada-android --profile=NAME"); return }
    // the socket only exists after a few seconds: the lock covers startup, download and sandbox
    if !sandbox::dentro() && !args.iter().any(|a| a.starts_with("--test-") || a == "--analyze" || a == "--load-only") { let t = std::time::Instant::now(); while !links::travar(&dados) {
        if link.is_none() || t.elapsed().as_secs() > 90 { println!("Roblox is already starting in this profile."); return } if links::entregar(&dados, link.as_deref()) { return } std::thread::sleep(std::time::Duration::from_millis(200)) } } else { links::herdar() }
    let only = args.iter().any(|a| a == "--analyze");
    if !only && !sandbox::dentro() { atualiza::em_uso(); let _ = integra::atalho_do_jogo(false); } // the AppImage and people who updated through the launcher don't go through the installer
    let teste = args.iter().any(|a| a == "--test-sandbox" || a == "--test-protection"); // these don't open Roblox, so they don't need it installed
    let p = match args.iter().find(|a| !a.starts_with("--") && !a.starts_with("roblox:") && !a.starts_with("roblox-player:")).cloned().or_else(|| std::env::current_exe().ok().filter(|_| teste).map(|e| { if std::env::var_os("CAMADA_ASSETS").is_none() { std::env::set_var("CAMADA_ASSETS", e.parent().unwrap()) } e.to_string_lossy().into_owned() })) { Some(p) => p, None => match pacote::preparar() { Err(e) => { eprintln!("error: {e}"); std::process::exit(1) }
        Ok(d) => { std::env::set_var("CAMADA_ASSETS", d.join("assets")); std::env::set_var("CAMADA_DADOS", &dados); std::env::set_var("CAMADA_VERSAO", java::versao()); d.join("libroblox.so").to_string_lossy().into_owned() } } }; let p = &p;
    if let Ok(v) = std::env::var("CAMADA_VERSAO") { let _ = java::VERSAO.set(v); }
    if !only { let d = std::env::var("CAMADA_DADOS").unwrap_or("dados".into()); let _ = std::fs::create_dir_all(&d); if let Ok(d) = std::fs::canonicalize(&d) { std::env::set_var("CAMADA_DADOS", &d);
        // the driver's shader cache next to the data, to survive the sandbox and updates
        let c = d.join("cache-gpu"); limitar(&c, 4 << 30); let _ = std::fs::create_dir_all(&c); for (k, v) in [("MESA_SHADER_CACHE_DIR", c.as_os_str()), ("__GL_SHADER_DISK_CACHE_PATH", c.as_os_str()), ("__GL_SHADER_DISK_CACHE", "1".as_ref()), ("__GL_SHADER_DISK_CACHE_SKIP_CLEANUP", "1".as_ref())] { if std::env::var_os(k).is_none() { std::env::set_var(k, v) } }
        if !sandbox::dentro() && !args.iter().any(|a| a == "--no-sandbox") { let a = std::path::PathBuf::from(std::env::var("CAMADA_ASSETS").unwrap_or("apk/assets".into()));
            if let (Ok(p), Ok(a)) = (std::fs::canonicalize(p), std::fs::canonicalize(a)) { std::env::set_var("CAMADA_ASSETS", &a); let mut n: Vec<String> = args.iter().filter(|a| a.starts_with("--")).cloned().collect(); n.extend(link.clone()); n.push(p.to_string_lossy().into_owned()); sandbox::entrar(&[p.parent().unwrap().into(), a], &d, &n) } }
        if args.iter().any(|a| a == "--test-sandbox") { std::process::exit(sandbox::testar(&d.to_string_lossy())) } if teste { std::process::exit(protecao::testar(&d)) } } }
    if !only { if let Err(e) = protecao::antes_do_motor(std::path::Path::new(p)) { eprintln!("error: {e}. camada-android only opens the original Roblox; to install it again: camada-android --install"); std::process::exit(1) } std::env::set_var("CAMADA_ASSETS", std::path::Path::new(p).with_file_name("assets")); }
    unsafe {
        bionic::init(); jni::init();
        let (lib, rep) = match elf::load(p, &resolve, &|n| stub(n)) { Ok(x) => x, Err(e) => { eprintln!("error: {e}"); std::process::exit(1) } };
        println!("[1] mapped at {:#x} ({} MiB), {} relocations applied", lib.base, lib.size >> 20, rep.relocs);
        println!("[2] symbols without an implementation: {}", rep.missing.len());
        if only { for m in &rep.missing { println!("    {m}") } return }
        lib.protect(); let lib = { let _ = elf::LIB.set(lib); elf::LIB.get().unwrap() };
        handlers();
        let t = std::time::Instant::now();
        for (i, f) in lib.init.iter().enumerate() {
            STAGE.store(i, SeqCst);
            if std::env::var_os("CAMADA_LOG").is_some() { eprintln!("constructor {i} lib+{:#x}", f - lib.base); }
            let f: unsafe extern "C" fn(c_int, P, P) = std::mem::transmute(*f); f(0, std::ptr::null_mut(), std::ptr::null_mut());
        }
        println!("[3] {} constructors run in {:?}", lib.init.len(), t.elapsed());
        STAGE.store(100000, SeqCst);
        if lib.sym("JNI_OnLoad").is_none() { println!("[4] no JNI_OnLoad"); fim(0) }
        let game = lib.sym("Java_com_google_androidgamesdk_GameActivity_initializeNativeCode").is_some() || lib.sym("Java_com_roblox_engine_jni_NativeGLInterface_nativeGameGlobalInit").is_some();
        if game && !args.iter().any(|a| a == "--load-only") {
            let d = std::env::var("CAMADA_DADOS").unwrap_or("dados".into()); let _ = std::fs::create_dir_all(&d); { use std::os::unix::fs::PermissionsExt; let _ = std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o700)); } let d = std::fs::canonicalize(d).unwrap().to_string_lossy().into_owned();
            let a = std::path::PathBuf::from(std::env::var("CAMADA_ASSETS").unwrap_or("apk/assets".into()));
            let Ok(a) = std::fs::canonicalize(&a) else { eprintln!("error: APK resources missing in {}", a.display()); fim(1) };
            let dirs = java::Dirs { files: format!("{d}/files"), cache: format!("{d}/cache"), ext: format!("{d}/external/files"), assets: a.join("content").to_string_lossy().into_owned(), data: d };
            for p in [&dirs.files, &dirs.cache, &dirs.ext] { let _ = std::fs::create_dir_all(p); }
            // as the app does at startup: versions before 2.750 read the certificates from here
            let ca = format!("{}/exe/ssl", dirs.files); if let Ok(c) = std::fs::read(a.join("ssl/cacert.pem")) { let _ = std::fs::create_dir_all(&ca); let ca = format!("{ca}/cacert.pem"); if std::fs::read(&ca).ok().as_ref() != Some(&c) { let _ = std::fs::write(ca, c); } }
            let _ = android::ASSETS.set(a); let _ = java::DIRS.set(dirs);
            if !sandbox::dentro() || std::path::Path::new("/.flatpak-info").exists() { chaveiro::preparar(std::path::Path::new(&java::DIRS.get().unwrap().data)) } chaveiro::ligar(); sandbox::soltar_nucleos(); jogo::iniciar(); painel::iniciar(); plugins::ligar(); ajuda::ligar(); links::escutar(&java::DIRS.get().unwrap().data); links::discord();
            if let Err(e) = janela::abrir(1280, 720) { eprintln!("error: {e}"); fim(1) }
            preparar_relatorio(&java::DIRS.get().unwrap().data);
        }
        println!("[4] JNI_OnLoad returned {:#x}", app::onload());
        if game && !args.iter().any(|a| a == "--load-only") { app::rodar(args.iter().find_map(|a| a.strip_prefix("--seconds=")?.parse().ok()), link); captura::parar(); jogo::salvar(); plugins::avisar("sessao", "{\"event\":\"session\",\"state\":\"closed\",\"evento\":\"sessao\",\"estado\":\"fechou\"}"); println!("[8] frames drawn: {}", egl::QUADROS.load(SeqCst)); println!("[9] audio: {} frames sent, peak {}", sles::ENVIADOS.load(SeqCst), sles::PICO.load(SeqCst)); println!("[10] Java objects: {} alive of {} created", jni::VIVOS.load(SeqCst), jni::CRIADOS.load(SeqCst)); jni::mostra_classes(); }
        fim(0)
    }
}
fn fim(c: i32) -> ! { use std::io::Write; let _ = std::io::stdout().flush(); unsafe { _exit(c) } }
