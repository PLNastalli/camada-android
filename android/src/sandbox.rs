//! Isolates Roblox with bubblewrap (bwrap): it only sees the system read-only, the game's files and this layer's data folder.
use std::{os::unix::process::CommandExt, path::{Path, PathBuf}, process::{Command, Stdio}};
pub fn dentro() -> bool { std::env::var_os("CAMADA_SANDBOX").is_some() || Path::new("/.flatpak-info").exists() }
/// `ler`: read-only folders; `gravar`: the data folder.
fn argumentos(ler: &[PathBuf], gravar: &Path) -> Vec<String> {
    let mut a: Vec<String> = ["--unshare-pid", "--unshare-uts", "--unshare-cgroup-try", "--proc", "/proc", "--dev", "/dev", "--ro-bind", "/sys", "/sys", "--tmpfs", "/tmp", "--tmpfs", "/run"].map(String::from).to_vec();
    // without this a program could type into your terminal; newer kernels already block it, and then Ctrl+C keeps working
    if std::fs::read_to_string("/proc/sys/dev/tty/legacy_tiocsti").map_or(true, |x| x.trim() != "0") { a.push("--new-session".into()) }
    let mut p = |t: &str, x: &str| a.extend([t.into(), x.into(), x.to_string()]); p("--ro-bind", "/usr"); p("--ro-bind", "/etc");
    for d in ["/bin", "/sbin", "/lib", "/lib32", "/lib64", "/nix", "/gnu", "/opt/nvidia", "/var/cache/fontconfig", "/run/systemd/resolve", "/run/NetworkManager/resolv.conf", "/run/opengl-driver", "/run/udev/data"] { p("--ro-bind-try", d) }
    p("--dev-bind-try", "/dev/dri"); p("--dev-bind-try", "/dev/input"); if let Ok(d) = std::fs::read_dir("/dev") { for e in d.flatten() { let n = e.file_name().to_string_lossy().into_owned(); if n.starts_with("nvidia") || n == "kfd" { p("--dev-bind-try", &format!("/dev/{n}")) } } }
    let v = |n: &str| std::env::var(n).ok().filter(|x| !x.is_empty());
    if let Some(h) = v("HOME") { a.extend(["--tmpfs".into(), h.clone()]); for d in [".local/share/fonts", ".fonts", ".config/fontconfig", ".icons", ".local/share/icons", ".config/pulse/cookie"] { a.extend(["--ro-bind-try".into(), format!("{h}/{d}"), format!("{h}/{d}")]) } }
    let mut t = |x: String| a.extend(["--ro-bind-try".into(), x.clone(), x]);
    // only the display in use: with native Wayland the X server is left out
    let x11 = std::env::var("CAMADA_JANELA").is_ok_and(|j| j == "x11") || v("WAYLAND_DISPLAY").is_none(); if x11 { t("/tmp/.X11-unix".into()); if let Some(x) = v("XAUTHORITY") { t(x) } }
    if let Some(r) = v("XDG_RUNTIME_DIR") { if let (Some(w), false) = (v("WAYLAND_DISPLAY"), x11) { t(if w.starts_with('/') { w } else { format!("{r}/{w}") }) } t(format!("{r}/pulse")); t(format!("{r}/pipewire-0")); if v("CAMADA_DISCORD_ID").is_some() { for i in 0..3 { t(format!("{r}/discord-ipc-{i}")); t(format!("{r}/app/com.discordapp.Discord/discord-ipc-{i}")) } } }
    for d in ler { let d = d.to_string_lossy().into_owned(); a.extend(["--ro-bind".into(), d.clone(), d]) } let g = gravar.to_string_lossy().into_owned(); a.extend(["--bind".into(), g.clone(), g, "--chdir".into(), "/".into()]);
    if let Some(c) = v("CAMADA_CAPTURAS").filter(|c| std::fs::create_dir_all(c).is_ok()) { a.extend(["--bind-try".into(), c.clone(), c]) }
    let outra = if x11 { "WAYLAND_DISPLAY" } else { "DISPLAY" }; for (e, _) in std::env::vars_os() { let e = e.to_string_lossy().into_owned(); if e == outra || !passa(&e) { a.extend(["--unsetenv".into(), e]) } } a.extend(["--setenv".into(), "CAMADA_SANDBOX".into(), "1".into()]); a
}
/// Terminal variables the game may see. The rest is left out: keys and passwords of other programs are often there.
fn passa(n: &str) -> bool { let u = n.to_ascii_uppercase(); if ["TOKEN", "SECRET", "PASSW", "SENHA", "CREDENTIAL", "APIKEY", "API_KEY", "PRIVATE"].iter().any(|x| u.contains(x)) { return false }
    matches!(n, "PATH" | "HOME" | "USER" | "LOGNAME" | "LANG" | "LANGUAGE" | "TZ" | "TERM" | "DISPLAY" | "XAUTHORITY" | "XMODIFIERS" | "LD_LIBRARY_PATH" | "LD_PRELOAD" | "APPDIR" | "APPIMAGE" | "http_proxy" | "https_proxy" | "all_proxy" | "no_proxy" | "HTTP_PROXY" | "HTTPS_PROXY" | "ALL_PROXY" | "NO_PROXY" | "MANGOHUD" | "DXVK_HUD" | "ENABLE_VKBASALT" | "DRI_PRIME" | "SSL_CERT_FILE" | "SSL_CERT_DIR")
        || ["CAMADA_", "LC_", "XDG_", "WAYLAND_", "XCURSOR_", "XKB_", "GDK_", "GTK_", "GSK_", "GIO_", "GSETTINGS_", "GST_", "WEBKIT_", "FONTCONFIG_", "PANGO_", "MESA_", "LIBGL_", "LIBVA_", "VDPAU_", "GALLIUM_", "EGL_", "__EGL_", "__GL_", "__GLX_", "__NV_", "__VK_", "NVIDIA_", "NV_", "VK_", "RADV_", "AMD_", "ACO_", "ANV_", "INTEL_", "ZINK_", "NVK_", "PULSE_", "PIPEWIRE_", "ALSA_", "MANGOHUD_", "VKBASALT_", "GAMEMODE", "NIX_", "GUIX_", "LOCALE_ARCHIVE"].iter().any(|p| n.starts_with(p)) }
/// An X server also answers at an address that isn't a file, and the sandbox only hides files. Landlock (Linux 6.12 and later) closes that path; `true` if it worked.
/// Called right at the start, before other threads exist: it applies to everything opened afterwards.
pub fn fechar_abstratos() -> bool { use crate::c::*; extern "C" { fn prctl(o: c_int, ...) -> c_int; fn close(f: c_int) -> c_int; } unsafe { if syscall(444, std::ptr::null::<u8>(), 0usize, 1u32) < 6 { return false } let a = [0u64, 0, 1]; let f = syscall(444, a.as_ptr(), 24usize, 0u32) as c_int; if f < 0 { return false } let r = prctl(38, 1u64, 0u64, 0u64, 0u64) == 0 && syscall(446, f, 0u32) == 0; close(f); r } }
/// Does any X server on this computer answer from here at the address without a file?
fn x_abstrato() -> bool { use std::os::{linux::net::SocketAddrExt, unix::net::{SocketAddr, UnixStream}}; (0..32).any(|n| SocketAddr::from_abstract_name(format!("/tmp/.X11-unix/X{n}")).is_ok_and(|a| UnixStream::connect_addr(&a).is_ok())) }
fn motivo(e: &str) -> String { let ubuntu = std::fs::read_to_string("/proc/sys/kernel/apparmor_restrict_unprivileged_userns").is_ok_and(|t| t.trim() == "1");
    if ubuntu && (e.contains("uid map") || e.contains("ermission denied") || e.contains("not permitted")) { "Ubuntu is blocking bubblewrap. The README shows how to allow it.".into() } else { format!("bwrap failed ({}).", e.trim().trim_start_matches("bwrap: ")) } }
fn provar(a: &[String]) -> Result<(), String> { match Command::new("bwrap").args(a).arg("/bin/true").stdout(Stdio::null()).stderr(Stdio::piped()).output() { Err(_) => Err("bubblewrap isn't installed (package bubblewrap).".into()), Ok(o) if !o.status.success() => Err(motivo(&String::from_utf8_lossy(&o.stderr))), Ok(_) => Ok(()) } }
/// --sandbox-status: for the launcher to warn before opening the game.
pub fn conferir() -> Result<(), String> { if dentro() { return Ok(()) } let d = std::env::temp_dir(); provar(&argumentos(&[], &d)) }
/// Starts the program again inside the sandbox. Only returns if that isn't possible.
pub fn entrar(ler: &[PathBuf], gravar: &Path, args: &[String]) {
    let Ok(eu) = std::env::current_exe() else { return }; let mut l = ler.to_vec(); l.push(eu.clone()); let a = argumentos(&l, gravar);
    crate::ajuda::iniciar(); crate::plugins::iniciar(&crate::pacote::base()); gamemode();
    let e = match provar(&a) { Err(e) => e, Ok(()) => { /* after the plugins, so that none inherits the key */ crate::chaveiro::preparar(gravar); crate::atualiza::levar_trava(); crate::links::passar(); crate::ajuda::passar(); crate::plugins::passar(); Command::new("bwrap").args(&a).arg(&eu).args(args).exec().to_string() } };
    eprintln!("WARNING: running WITHOUT the sandbox: {e}");
}
/// Feral GameMode, if installed. The request applies to this process and ends with it; it needs D-Bus, so it comes before the sandbox. CAMADA_GAMEMODE=0 turns it off.
fn gamemode() { if std::env::var("CAMADA_GAMEMODE").is_ok_and(|v| v == "0") { return } use crate::c::*; unsafe { let l = dlopen(c"libgamemode.so.0".as_ptr(), 2); if l.is_null() { return } let p = dlsym(l, c"real_gamemode_request_start".as_ptr()); if p.is_null() { return } let f: unsafe extern "C" fn() -> c_int = std::mem::transmute(p); let antes = nucleos(0); println!("[gamemode] {}", if f() == 0 { "on" } else { "didn't answer" });
    if let Some(m) = antes { std::env::set_var("CAMADA_NUCLEOS", texto(&m)); if nucleos(0).is_some_and(|x| conta(&x) < conta(&m)) { prender(0, &m); println!("[gamemode] it confined the game to a few cores; gave back all {}", conta(&m)) } } } }
// ---- allowed cores (sched_setaffinity). GameMode picks the fastest ones, and on processors with two preferred cores (i9 13900K and the like) the whole game ended up on just those.
type Nucleos = [u64; 16];
extern "C" { fn sched_getaffinity(p: i32, n: usize, m: *mut Nucleos) -> i32; fn sched_setaffinity(p: i32, n: usize, m: *const Nucleos) -> i32; }
fn nucleos(t: i32) -> Option<Nucleos> { let mut m = [0; 16]; (unsafe { sched_getaffinity(t, 128, &mut m) } >= 0 && m != [0; 16]).then_some(m) }
fn prender(t: i32, m: &Nucleos) { unsafe { sched_setaffinity(t, 128, m); } }
fn conta(m: &Nucleos) -> u32 { m.iter().map(|x| x.count_ones()).sum() }
fn texto(m: &Nucleos) -> String { m.iter().map(|x| format!("{x:x}")).collect::<Vec<_>>().join(",") }
fn de_texto(t: &str) -> Option<Nucleos> { let mut m = [0; 16]; for (i, x) in t.split(',').enumerate() { *m.get_mut(i)? = u64::from_str_radix(x, 16).ok()? } (m != [0; 16]).then_some(m) }
/// With the game open: GameMode may confine the threads a little after the request. Only gives back what was there before it; a choice made by the user (taskset) is already part of that.
pub fn soltar_nucleos() { let Some(m) = std::env::var("CAMADA_NUCLEOS").ok().and_then(|t| de_texto(&t)) else { return }; std::thread::spawn(move || for _ in 0..12 { let mut n = 0;
    for t in std::fs::read_dir("/proc/self/task").into_iter().flatten().flatten() { if let Ok(t) = t.file_name().to_string_lossy().parse() { if nucleos(t).is_some_and(|x| conta(&x) < conta(&m)) { prender(t, &m); n += 1 } } } if n > 0 { println!("[gamemode] {n} threads released to {} cores", conta(&m)) } std::thread::sleep(std::time::Duration::from_secs(5)) }); }
#[cfg(test)] mod t { use super::*;
    #[test] fn terminal_variables() { for n in ["PATH", "LC_ALL", "CAMADA_LOG", "MESA_LOADER_DRIVER_OVERRIDE", "__GL_SYNC_TO_VBLANK", "XDG_RUNTIME_DIR", "VK_ICD_FILENAMES", "https_proxy"] { assert!(passa(n), "{n}") } for n in ["GITHUB_TOKEN", "AWS_SECRET_ACCESS_KEY", "SSH_AUTH_SOCK", "DBUS_SESSION_BUS_ADDRESS", "OPENAI_API_KEY", "CAMADA_TOKEN", "PGPASSWORD", "MINHA_COISA"] { assert!(!passa(n), "{n}") } }
    /// On a separate thread: the restriction only applies to it and to what it opens.
    #[test] fn abstract_addresses() { use std::os::{linux::net::SocketAddrExt, unix::net::{SocketAddr, UnixListener, UnixStream}}; let a = SocketAddr::from_abstract_name(format!("camada-teste-{}", std::process::id())).unwrap(); let _l = UnixListener::bind_addr(&a).unwrap(); assert!(UnixStream::connect_addr(&a).is_ok()); let b = a.clone(); std::thread::spawn(move || { if fechar_abstratos() { assert!(UnixStream::connect_addr(&b).is_err()) } else { println!("no Landlock 6 in this kernel") } }).join().unwrap(); assert!(UnixStream::connect_addr(&a).is_ok()); }
    #[test] fn core_list() { let mut m = [0; 16]; m[0] = 0xf00; m[2] = 1; assert_eq!((conta(&m), de_texto(&texto(&m))), (5, Some(m))); assert!(de_texto("0,0").is_none() && de_texto("xyz").is_none()); assert!(nucleos(0).is_some()); } }
/// --test-sandbox: tries to reach what should be out of reach.
pub fn testar(dados: &str) -> i32 {
    let v = |n: &str| std::env::var(n).unwrap_or_default(); let (h, r) = (v("HOME"), v("XDG_RUNTIME_DIR")); let mut ruim = 0; let mut diz = |n: &str, ok: bool| { println!("[sandbox] {} {n}", if ok { "ok   " } else { ruim += 1; "FAIL " }) };
    diz("active", dentro()); /* on the way to the fonts, to the data and to the program itself */ let nosso = |n: &str| matches!(n, ".local" | ".config" | ".icons" | ".fonts"); let visto: Vec<String> = std::fs::read_dir(&h).map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| !nosso(n)).collect()).unwrap_or_default();
    // only the path to the captures folder may show, without its neighbours
    let cap = std::path::PathBuf::from(std::env::var_os("CAMADA_CAPTURAS").unwrap_or_default()); let mut p = std::path::PathBuf::from(&h); let mut so = true; while so && cap.starts_with(&p) && p != cap { let v: Vec<_> = std::fs::read_dir(&p).map(|d| d.flatten().filter(|e| p != Path::new(&h) || !nosso(&e.file_name().to_string_lossy())).map(|e| e.path()).collect()).unwrap_or_default(); so = v.iter().all(|x| cap.starts_with(x)); match v.into_iter().next() { Some(x) => p = x, None => break } }
    diz("empty home folder (except the captures folder)", visto.is_empty() || (so && cap.starts_with(&h))); for d in [".ssh", ".gnupg", ".mozilla", ".config/google-chrome", ".var", "Downloads"] { diz(&format!("no access to ~/{d}"), !Path::new(&h).join(d).exists()) }
    diz("no session D-Bus", !Path::new(&format!("{r}/bus")).exists() && v("DBUS_SESSION_BUS_ADDRESS").is_empty()); diz("no document portal", !Path::new(&format!("{r}/doc")).exists()); diz("no system D-Bus", !Path::new("/run/dbus/system_bus_socket").exists());
    diz("read-only system", ["/usr", "/etc"].iter().all(|d| std::fs::write(format!("{d}/.camada-teste"), "").is_err())); diz("can't see other processes", std::fs::read_dir("/proc").map_or(true, |d| d.flatten().filter(|e| e.file_name().to_string_lossy().bytes().all(|b| b.is_ascii_digit())).count() < 5));
    let t = format!("{dados}/.teste"); diz("can write to the data folder", std::fs::write(&t, "x").is_ok()); let _ = std::fs::remove_file(t);
    if v("DISPLAY").is_empty() { println!("[sandbox] {} X server at the address without a file", if x_abstrato() { "warning: can reach the" } else { "ok    no access to the" }) }
    diz("can talk to the notices helper", crate::ajuda::responde());
    // what has to stay reachable; it may not exist on this computer, so this only informs
    let liga = |p: String| std::os::unix::net::UnixStream::connect(p).is_ok(); println!("[sandbox] sound: {}, Wayland: {}, X11: {}, graphics card: {}, gamepads: {}, internet: {}", liga(format!("{r}/pulse/native")), liga(format!("{r}/{}", v("WAYLAND_DISPLAY"))), !v("DISPLAY").is_empty(), Path::new("/dev/dri").exists(), Path::new("/dev/input").exists(), std::net::ToSocketAddrs::to_socket_addrs(&("www.roblox.com", 443)).is_ok());
    ruim
}
