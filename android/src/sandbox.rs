//! Isola o Roblox com o bubblewrap (bwrap): ele só enxerga o sistema em modo leitura, os arquivos do jogo e a pasta de dados da camada.
use std::{os::unix::process::CommandExt, path::{Path, PathBuf}, process::{Command, Stdio}};
pub fn dentro() -> bool { std::env::var_os("CAMADA_SANDBOX").is_some() || Path::new("/.flatpak-info").exists() }
/// `ler`: pastas só para leitura; `gravar`: a pasta de dados.
fn argumentos(ler: &[PathBuf], gravar: &Path) -> Vec<String> {
    let mut a: Vec<String> = ["--unshare-pid", "--unshare-uts", "--unshare-cgroup-try", "--proc", "/proc", "--dev", "/dev", "--ro-bind", "/sys", "/sys", "--tmpfs", "/tmp", "--tmpfs", "/run"].map(String::from).to_vec();
    // sem isto um programa poderia digitar no seu terminal; os kernels novos já bloqueiam, e assim o Ctrl+C continua funcionando
    if std::fs::read_to_string("/proc/sys/dev/tty/legacy_tiocsti").map_or(true, |x| x.trim() != "0") { a.push("--new-session".into()) }
    let mut p = |t: &str, x: &str| a.extend([t.into(), x.into(), x.to_string()]); p("--ro-bind", "/usr"); p("--ro-bind", "/etc");
    for d in ["/bin", "/sbin", "/lib", "/lib32", "/lib64", "/nix", "/gnu", "/opt/nvidia", "/var/cache/fontconfig", "/run/systemd/resolve", "/run/NetworkManager/resolv.conf", "/run/opengl-driver", "/run/udev/data"] { p("--ro-bind-try", d) }
    p("--dev-bind-try", "/dev/dri"); p("--dev-bind-try", "/dev/input"); if let Ok(d) = std::fs::read_dir("/dev") { for e in d.flatten() { let n = e.file_name().to_string_lossy().into_owned(); if n.starts_with("nvidia") || n == "kfd" { p("--dev-bind-try", &format!("/dev/{n}")) } } }
    let v = |n: &str| std::env::var(n).ok().filter(|x| !x.is_empty());
    if let Some(h) = v("HOME") { a.extend(["--tmpfs".into(), h.clone()]); for d in [".local/share/fonts", ".fonts", ".config/fontconfig", ".icons", ".local/share/icons", ".config/pulse/cookie"] { a.extend(["--ro-bind-try".into(), format!("{h}/{d}"), format!("{h}/{d}")]) } }
    let mut t = |x: String| a.extend(["--ro-bind-try".into(), x.clone(), x]);
    // só a tela em uso: com o Wayland nativo o servidor X fica de fora
    let x11 = std::env::var("CAMADA_JANELA").is_ok_and(|j| j == "x11") || v("WAYLAND_DISPLAY").is_none(); if x11 { t("/tmp/.X11-unix".into()); if let Some(x) = v("XAUTHORITY") { t(x) } }
    if let Some(r) = v("XDG_RUNTIME_DIR") { if let (Some(w), false) = (v("WAYLAND_DISPLAY"), x11) { t(if w.starts_with('/') { w } else { format!("{r}/{w}") }) } t(format!("{r}/pulse")); t(format!("{r}/pipewire-0")); if v("CAMADA_DISCORD_ID").is_some() { for i in 0..3 { t(format!("{r}/discord-ipc-{i}")); t(format!("{r}/app/com.discordapp.Discord/discord-ipc-{i}")) } } }
    for d in ler { let d = d.to_string_lossy().into_owned(); a.extend(["--ro-bind".into(), d.clone(), d]) } let g = gravar.to_string_lossy().into_owned(); a.extend(["--bind".into(), g.clone(), g, "--chdir".into(), "/".into()]);
    if let Some(c) = v("CAMADA_CAPTURAS").filter(|c| std::fs::create_dir_all(c).is_ok()) { a.extend(["--bind-try".into(), c.clone(), c]) }
    let outra = if x11 { "WAYLAND_DISPLAY" } else { "DISPLAY" }; for (e, _) in std::env::vars_os() { let e = e.to_string_lossy().into_owned(); if e == outra || !passa(&e) { a.extend(["--unsetenv".into(), e]) } } a.extend(["--setenv".into(), "CAMADA_SANDBOX".into(), "1".into()]); a
}
/// Variáveis do terminal que o jogo pode ver. O resto fica de fora: é comum haver chaves e senhas de outros programas ali.
fn passa(n: &str) -> bool { let u = n.to_ascii_uppercase(); if ["TOKEN", "SECRET", "PASSW", "SENHA", "CREDENTIAL", "APIKEY", "API_KEY", "PRIVATE"].iter().any(|x| u.contains(x)) { return false }
    matches!(n, "PATH" | "HOME" | "USER" | "LOGNAME" | "LANG" | "LANGUAGE" | "TZ" | "TERM" | "DISPLAY" | "XAUTHORITY" | "XMODIFIERS" | "LD_LIBRARY_PATH" | "LD_PRELOAD" | "APPDIR" | "APPIMAGE" | "http_proxy" | "https_proxy" | "all_proxy" | "no_proxy" | "HTTP_PROXY" | "HTTPS_PROXY" | "ALL_PROXY" | "NO_PROXY" | "MANGOHUD" | "DXVK_HUD" | "ENABLE_VKBASALT" | "DRI_PRIME" | "SSL_CERT_FILE" | "SSL_CERT_DIR")
        || ["CAMADA_", "LC_", "XDG_", "WAYLAND_", "XCURSOR_", "XKB_", "GDK_", "GTK_", "GSK_", "GIO_", "GSETTINGS_", "GST_", "WEBKIT_", "FONTCONFIG_", "PANGO_", "MESA_", "LIBGL_", "LIBVA_", "VDPAU_", "GALLIUM_", "EGL_", "__EGL_", "__GL_", "__GLX_", "__NV_", "__VK_", "NVIDIA_", "NV_", "VK_", "RADV_", "AMD_", "ACO_", "ANV_", "INTEL_", "ZINK_", "NVK_", "PULSE_", "PIPEWIRE_", "ALSA_", "MANGOHUD_", "VKBASALT_", "GAMEMODE", "NIX_", "GUIX_", "LOCALE_ARCHIVE"].iter().any(|p| n.starts_with(p)) }
/// Um servidor X também atende num endereço que não é um arquivo, e o isolamento só esconde arquivos. O Landlock (Linux 6.12 em diante) fecha esse caminho; `true` se deu certo.
/// Chamada logo no começo, antes de existirem outras threads: vale para tudo o que for aberto depois.
pub fn fechar_abstratos() -> bool { use crate::c::*; extern "C" { fn prctl(o: c_int, ...) -> c_int; fn close(f: c_int) -> c_int; } unsafe { if syscall(444, std::ptr::null::<u8>(), 0usize, 1u32) < 6 { return false } let a = [0u64, 0, 1]; let f = syscall(444, a.as_ptr(), 24usize, 0u32) as c_int; if f < 0 { return false } let r = prctl(38, 1u64, 0u64, 0u64, 0u64) == 0 && syscall(446, f, 0u32) == 0; close(f); r } }
/// Algum servidor X deste computador atende daqui pelo endereço sem arquivo?
fn x_abstrato() -> bool { use std::os::{linux::net::SocketAddrExt, unix::net::{SocketAddr, UnixStream}}; (0..32).any(|n| SocketAddr::from_abstract_name(format!("/tmp/.X11-unix/X{n}")).is_ok_and(|a| UnixStream::connect_addr(&a).is_ok())) }
fn motivo(e: &str) -> String { let ubuntu = std::fs::read_to_string("/proc/sys/kernel/apparmor_restrict_unprivileged_userns").is_ok_and(|t| t.trim() == "1");
    if ubuntu && (e.contains("uid map") || e.contains("ermission denied") || e.contains("not permitted")) { "o Ubuntu está bloqueando o bubblewrap. O README mostra como liberar.".into() } else { format!("o bwrap falhou ({}).", e.trim().trim_start_matches("bwrap: ")) } }
fn provar(a: &[String]) -> Result<(), String> { match Command::new("bwrap").args(a).arg("/bin/true").stdout(Stdio::null()).stderr(Stdio::piped()).output() { Err(_) => Err("o bubblewrap não está instalado (pacote bubblewrap).".into()), Ok(o) if !o.status.success() => Err(motivo(&String::from_utf8_lossy(&o.stderr))), Ok(_) => Ok(()) } }
/// --isolamento: para o launcher avisar antes de abrir o jogo.
pub fn conferir() -> Result<(), String> { if dentro() { return Ok(()) } let d = std::env::temp_dir(); provar(&argumentos(&[], &d)) }
/// Reabre o programa dentro do isolamento. Só volta se não for possível.
pub fn entrar(ler: &[PathBuf], gravar: &Path, args: &[String]) {
    let Ok(eu) = std::env::current_exe() else { return }; let mut l = ler.to_vec(); l.push(eu.clone()); let a = argumentos(&l, gravar);
    crate::ajuda::iniciar(); crate::plugins::iniciar(&crate::pacote::base()); gamemode();
    let e = match provar(&a) { Err(e) => e, Ok(()) => { /* depois dos plugins, para que nenhum herde a chave */ crate::chaveiro::preparar(gravar); crate::atualiza::levar_trava(); crate::links::passar(); crate::ajuda::passar(); Command::new("bwrap").args(&a).arg(&eu).args(args).exec().to_string() } };
    eprintln!("AVISO: rodando SEM isolamento: {e}");
}
/// Feral GameMode, se instalado. O pedido vale para este processo e acaba com ele; precisa do D-Bus, então vem antes do isolamento. CAMADA_GAMEMODE=0 desliga.
fn gamemode() { if std::env::var("CAMADA_GAMEMODE").is_ok_and(|v| v == "0") { return } use crate::c::*; unsafe { let l = dlopen(c"libgamemode.so.0".as_ptr(), 2); if l.is_null() { return } let p = dlsym(l, c"real_gamemode_request_start".as_ptr()); if p.is_null() { return } let f: unsafe extern "C" fn() -> c_int = std::mem::transmute(p); let antes = nucleos(0); println!("[gamemode] {}", if f() == 0 { "ligado" } else { "não respondeu" });
    if let Some(m) = antes { std::env::set_var("CAMADA_NUCLEOS", texto(&m)); if nucleos(0).is_some_and(|x| conta(&x) < conta(&m)) { prender(0, &m); println!("[gamemode] prendeu o jogo em poucos núcleos; devolvi os {}", conta(&m)) } } } }
// ---- núcleos permitidos (sched_setaffinity). O GameMode escolhe os de maior frequência, e em processadores com dois núcleos favoritos (i9 13900K e parecidos) o jogo inteiro acabava só neles.
type Nucleos = [u64; 16];
extern "C" { fn sched_getaffinity(p: i32, n: usize, m: *mut Nucleos) -> i32; fn sched_setaffinity(p: i32, n: usize, m: *const Nucleos) -> i32; }
fn nucleos(t: i32) -> Option<Nucleos> { let mut m = [0; 16]; (unsafe { sched_getaffinity(t, 128, &mut m) } >= 0 && m != [0; 16]).then_some(m) }
fn prender(t: i32, m: &Nucleos) { unsafe { sched_setaffinity(t, 128, m); } }
fn conta(m: &Nucleos) -> u32 { m.iter().map(|x| x.count_ones()).sum() }
fn texto(m: &Nucleos) -> String { m.iter().map(|x| format!("{x:x}")).collect::<Vec<_>>().join(",") }
fn de_texto(t: &str) -> Option<Nucleos> { let mut m = [0; 16]; for (i, x) in t.split(',').enumerate() { *m.get_mut(i)? = u64::from_str_radix(x, 16).ok()? } (m != [0; 16]).then_some(m) }
/// Com o jogo aberto: o GameMode pode prender as threads um pouco depois do pedido. Só devolve o que havia antes dele; uma escolha do usuário (taskset) já vem nessa conta.
pub fn soltar_nucleos() { let Some(m) = std::env::var("CAMADA_NUCLEOS").ok().and_then(|t| de_texto(&t)) else { return }; std::thread::spawn(move || for _ in 0..12 { let mut n = 0;
    for t in std::fs::read_dir("/proc/self/task").into_iter().flatten().flatten() { if let Ok(t) = t.file_name().to_string_lossy().parse() { if nucleos(t).is_some_and(|x| conta(&x) < conta(&m)) { prender(t, &m); n += 1 } } } if n > 0 { println!("[gamemode] {n} threads soltas para {} núcleos", conta(&m)) } std::thread::sleep(std::time::Duration::from_secs(5)) }); }
#[cfg(test)] mod t { use super::*;
    #[test] fn variaveis_do_terminal() { for n in ["PATH", "LC_ALL", "CAMADA_LOG", "MESA_LOADER_DRIVER_OVERRIDE", "__GL_SYNC_TO_VBLANK", "XDG_RUNTIME_DIR", "VK_ICD_FILENAMES", "https_proxy"] { assert!(passa(n), "{n}") } for n in ["GITHUB_TOKEN", "AWS_SECRET_ACCESS_KEY", "SSH_AUTH_SOCK", "DBUS_SESSION_BUS_ADDRESS", "OPENAI_API_KEY", "CAMADA_TOKEN", "PGPASSWORD", "MINHA_COISA"] { assert!(!passa(n), "{n}") } }
    /// Numa thread à parte: a restrição vale só para ela e o que ela abrir.
    #[test] fn enderecos_abstratos() { use std::os::{linux::net::SocketAddrExt, unix::net::{SocketAddr, UnixListener, UnixStream}}; let a = SocketAddr::from_abstract_name(format!("camada-teste-{}", std::process::id())).unwrap(); let _l = UnixListener::bind_addr(&a).unwrap(); assert!(UnixStream::connect_addr(&a).is_ok()); let b = a.clone(); std::thread::spawn(move || { if fechar_abstratos() { assert!(UnixStream::connect_addr(&b).is_err()) } else { println!("sem Landlock 6 neste kernel") } }).join().unwrap(); assert!(UnixStream::connect_addr(&a).is_ok()); }
    #[test] fn lista_de_nucleos() { let mut m = [0; 16]; m[0] = 0xf00; m[2] = 1; assert_eq!((conta(&m), de_texto(&texto(&m))), (5, Some(m))); assert!(de_texto("0,0").is_none() && de_texto("xyz").is_none()); assert!(nucleos(0).is_some()); } }
/// --testar-sandbox: tenta alcançar o que deveria estar fora do alcance.
pub fn testar(dados: &str) -> i32 {
    let v = |n: &str| std::env::var(n).unwrap_or_default(); let (h, r) = (v("HOME"), v("XDG_RUNTIME_DIR")); let mut ruim = 0; let mut diz = |n: &str, ok: bool| { println!("[sandbox] {} {n}", if ok { "ok   " } else { ruim += 1; "FALHA" }) };
    diz("ativo", dentro()); let visto: Vec<String> = std::fs::read_dir(&h).map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| !matches!(n.as_str(), ".local" | ".config" | ".icons" | ".fonts")).collect()).unwrap_or_default();
    // só pode aparecer o caminho até a pasta de capturas, sem os vizinhos dela
    let cap = std::path::PathBuf::from(std::env::var_os("CAMADA_CAPTURAS").unwrap_or_default()); let mut p = std::path::PathBuf::from(&h); let mut so = true; while so && cap.starts_with(&p) && p != cap { let v: Vec<_> = std::fs::read_dir(&p).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default(); so = v.iter().all(|x| cap.starts_with(x)); match v.into_iter().next() { Some(x) => p = x, None => break } }
    diz("pasta pessoal vazia (fora a pasta de capturas)", visto.is_empty() || (so && cap.starts_with(&h))); for d in [".ssh", ".gnupg", ".mozilla", ".config/google-chrome", ".var", "Downloads"] { diz(&format!("sem acesso a ~/{d}"), !Path::new(&h).join(d).exists()) }
    diz("sem D-Bus da sessão", !Path::new(&format!("{r}/bus")).exists() && v("DBUS_SESSION_BUS_ADDRESS").is_empty()); diz("sem portal de documentos", !Path::new(&format!("{r}/doc")).exists()); diz("sem D-Bus do sistema", !Path::new("/run/dbus/system_bus_socket").exists());
    diz("sistema só para leitura", ["/usr", "/etc"].iter().all(|d| std::fs::write(format!("{d}/.camada-teste"), "").is_err())); diz("não vê outros processos", std::fs::read_dir("/proc").map_or(true, |d| d.flatten().filter(|e| e.file_name().to_string_lossy().bytes().all(|b| b.is_ascii_digit())).count() < 5));
    let t = format!("{dados}/.teste"); diz("grava na pasta de dados", std::fs::write(&t, "x").is_ok()); let _ = std::fs::remove_file(t);
    if v("DISPLAY").is_empty() { println!("[sandbox] {} servidor X pelo endereço sem arquivo", if x_abstrato() { "aviso: alcança o" } else { "ok    sem acesso ao" }) }
    diz("fala com o ajudante dos avisos", crate::ajuda::responde());
    // o que precisa continuar alcançável; pode não existir neste computador, então só informa
    let liga = |p: String| std::os::unix::net::UnixStream::connect(p).is_ok(); println!("[sandbox] som: {}, Wayland: {}, X11: {}, placa de vídeo: {}, controles: {}, internet: {}", liga(format!("{r}/pulse/native")), liga(format!("{r}/{}", v("WAYLAND_DISPLAY"))), !v("DISPLAY").is_empty(), Path::new("/dev/dri").exists(), Path::new("/dev/input").exists(), std::net::ToSocketAddrs::to_socket_addrs(&("www.roblox.com", 443)).is_ok());
    ruim
}
