//! Protection against executors (script injectors) and other cheats: the official program only opens Roblox's engine (prova.rs), with no third-party code alongside it, and closes the game's process to other programs.
//! Works in every mode and has no option or variable that turns it off. It doesn't touch Roblox or its anti-cheat, doesn't look at other programs on the computer and sends nothing.
use crate::c::*;
use std::path::Path;
/// Folders only the computer's administrator can write to. Tools installed by the system (MangoHud, GameMode, OBS, drivers) live here.
const SISTEMA: [&str; 15] = ["/usr", "/lib", "/lib32", "/lib64", "/bin", "/sbin", "/etc", "/opt", "/nix", "/gnu", "/app", "/var/lib", "/run/opengl-driver", "/run/current-system", "/run/host"];
fn do_sistema(p: &str) -> bool { !p.split('/').any(|x| x == "..") && SISTEMA.iter().any(|s| p.strip_prefix(s).is_some_and(|r| r.is_empty() || r.starts_with('/'))) }
/// Variables that make the loader, Vulkan, OpenGL, GTK or libcrypto open code. In `NOMES`, a name without a slash is looked up in the system's folders.
const NOMES: [&str; 4] = ["LD_PRELOAD", "GTK_MODULES", "GTK3_MODULES", "GIO_USE_VFS"];
const PASTAS: [&str; 31] = ["LD_LIBRARY_PATH", "XDG_DATA_DIRS", "XDG_CONFIG_DIRS", "VK_ICD_FILENAMES", "VK_DRIVER_FILES", "VK_ADD_DRIVER_FILES", "VK_LAYER_PATH", "VK_ADD_LAYER_PATH", "VK_IMPLICIT_LAYER_PATH", "VK_ADD_IMPLICIT_LAYER_PATH",
    "__EGL_VENDOR_LIBRARY_DIRS", "__EGL_VENDOR_LIBRARY_FILENAMES", "__EGL_EXTERNAL_PLATFORM_CONFIG_DIRS", "__EGL_EXTERNAL_PLATFORM_CONFIG_FILENAMES", "LIBGL_DRIVERS_PATH", "GBM_BACKENDS_PATH", "LIBVA_DRIVERS_PATH", "VDPAU_DRIVER_PATH", "GCONV_PATH", "LOCPATH",
    "GTK_PATH", "GTK_EXE_PREFIX", "GTK_IM_MODULE_FILE", "GDK_PIXBUF_MODULE_FILE", "GIO_EXTRA_MODULES", "OPENSSL_CONF", "OPENSSL_MODULES", "OPENSSL_ENGINES", "PIPEWIRE_MODULE_DIR", "SPA_PLUGIN_DIR", "WEBKIT_INJECTED_BUNDLE_PATH"];
const NUNCA: [&str; 2] = ["LD_AUDIT", "WEBKIT_EXEC_PATH"];
/// The value that stays: None removes the variable.
fn limpo(k: &str, v: &str) -> Option<String> {
    if NUNCA.contains(&k) { return None } let nomes = NOMES.contains(&k); if !nomes && !PASTAS.contains(&k) { return Some(v.into()) }
    // the loader also accepts $LIB and the like in the middle of a path, which MangoHud and OBS use; $ORIGIN points to the program's folder
    let ok = |x: &str| if x.contains('/') { do_sistema(x) && !x.contains("ORIGIN") } else { nomes && !x.is_empty() };
    let sep = |c: char| c == ':' || k == "LD_PRELOAD" && c.is_whitespace(); let r = v.split(sep).filter(|x| ok(x)).collect::<Vec<_>>().join(":"); (!r.is_empty()).then_some(r)
}
/// The program's very first step. What the loader already put in here can't be removed, so in that case it starts itself again with a clean environment.
pub fn ambiente() {
    use std::os::unix::process::CommandExt; const VOLTA: &str = "CAMADA_REABERTO"; let volta = std::env::var_os(VOLTA).is_some(); std::env::remove_var(VOLTA); let mut fora = vec![];
    for k in NOMES.iter().chain(&PASTAS).chain(&NUNCA) { let Some(v) = std::env::var_os(k) else { continue }; let v = v.to_string_lossy().into_owned(); let novo = limpo(k, &v); if novo.as_ref() == Some(&v) { continue } match novo { Some(x) => std::env::set_var(k, x), None => std::env::remove_var(k) } if !v.is_empty() && !k.starts_with("XDG_") { fora.push(*k) } }
    if !fora.is_empty() && !volta { eprintln!("[protection] ignored what wasn't installed by the system: {}", fora.join(", ")) } if !fora.iter().any(|k| k.starts_with("LD_")) { return } if volta { eprintln!("error: another program is putting code inside camada-android ({}); it doesn't open like this", fora.join(", ")); std::process::exit(1) }
    let mut a = std::env::args_os(); let nome = a.next().unwrap_or_default(); let e = std::process::Command::new("/proc/self/exe").arg0(nome).args(a).env(VOLTA, "1").exec(); eprintln!("error: couldn't start the program again: {e}"); std::process::exit(1)
}
/// Libraries already loaded that are neither the system's nor this program. `mapa`: /proc/self/maps.
fn estranhas(mapa: &str, eu: &str) -> Vec<String> { let mut v: Vec<String> = mapa.lines().filter_map(|l| { let mut c = l.splitn(6, ' '); let (x, p) = (c.nth(1)?.contains('x'), c.nth(3)?.trim_start()); (x && p.starts_with('/') && p != eu && !do_sistema(p)).then(|| p.to_string()) }).collect(); v.dedup(); v }
fn carregadas() -> Vec<String> { use std::os::unix::fs::MetadataExt; let eu = std::env::current_exe().unwrap_or_default(); let dono = std::fs::metadata("/proc/self").map_or(0, |m| m.uid());
    // systems with unusual folders: anything that doesn't belong to the user is fine
    estranhas(&std::fs::read_to_string("/proc/self/maps").unwrap_or_default(), &eu.to_string_lossy()).into_iter().filter(|p| dono == 0 || std::fs::metadata(p).map_or(true, |m| m.uid() == dono)).collect() }
extern "C" { fn prctl(o: c_int, ...) -> c_int; }
/// As Android does with store apps: the user's other programs, and those running in the same sandbox, can't read or write this one's memory, and none of it goes to a memory dump (which would take the session along).
/// Whoever creates a sandbox has more rights over what runs in it, so from outside bwrap this only holds in part. The crash report is written by the program itself and stays the same.
fn fechar() -> bool { unsafe { prctl(4, 0usize, 0usize, 0usize, 0usize) == 0 && prctl(3, 0usize, 0usize, 0usize, 0usize) == 0 } }
/// Right before loading the engine, in the game's process.
pub fn antes_do_motor(lib: &Path) -> Result<(), String> {
    let v = carregadas(); if !v.is_empty() { return Err(format!("there is code from outside the system inside the program: {}", v.join(", "))) } if !fechar() { return Err("couldn't close the process to other programs".into()) } crate::prova::motor(lib)
}
/// --test-protection: tries, from inside the sandbox, what must not work. Publishing a version depends on this test.
pub fn testar(dados: &Path) -> i32 {
    let mut ruim = 0; let mut diz = |n: &str, ok: bool| { println!("[protection] {} {n}", if ok { "ok   " } else { ruim += 1; "FAIL " }) };
    diz("nothing from outside the system inside the program", carregadas().is_empty() && NOMES.iter().chain(&PASTAS).chain(&NUNCA).all(|k| std::env::var(k).map_or(true, |v| limpo(k, &v).as_ref() == Some(&v))));
    let abriu = || std::process::Command::new("/bin/sh").args(["-c", "( : <>/proc/$PPID/mem ) 2>/dev/null"]).status().map_or(true, |s| s.success()); diz("another program next to it can't reach the game's memory", fechar() && !abriu());
    let d = dados.join(".teste-protecao"); let l = d.join("libroblox.so"); let _ = std::fs::create_dir_all(&d); let _ = std::fs::write(&l, b"\x7fELF\x02\x01"); diz("an engine without Roblox's signature is refused", antes_do_motor(&l).is_err()); let _ = std::fs::write(d.join(crate::prova::ARQ), "CAMADA-PROVA-1\n"); diz("a fake proof is refused", antes_do_motor(&l).is_err()); let _ = std::fs::remove_dir_all(&d); ruim
}
#[cfg(test)] mod t { use super::*;
    #[test] fn only_what_belongs_to_the_system() { let l = |k: &str, v: &str| limpo(k, v);
        // what the usual tools use still works
        for v in ["libgamemodeauto.so.0", "/usr/$LIB/mangohud/libMangoHud_shim.so", "/usr/lib/mangohud/libMangoHud_opengl.so:/usr/lib/mangohud/libMangoHud_dlsym.so", "/usr/$LIB/obs_glcapture/libobs_glcapture.so"] { assert_eq!(l("LD_PRELOAD", v).as_deref(), Some(v)); }
        assert_eq!(l("VK_ICD_FILENAMES", "/usr/share/vulkan/icd.d/nvidia_icd.json").as_deref(), Some("/usr/share/vulkan/icd.d/nvidia_icd.json")); assert_eq!(l("LD_LIBRARY_PATH", "/run/opengl-driver/lib:/nix/store/x/lib").as_deref(), Some("/run/opengl-driver/lib:/nix/store/x/lib")); assert_eq!(l("LANG", "/home/a").as_deref(), Some("/home/a"));
        for v in ["/home/a/x.so", "/tmp/x.so", "./x.so", "/usr/../home/a/x.so", "/usrx/x.so", "$ORIGIN/x.so", "/usr/$ORIGIN/x.so", "", " : "] { assert_eq!(l("LD_PRELOAD", v), None, "{v}"); } assert_eq!(l("LD_PRELOAD", "/home/a/x.so libgamemodeauto.so.0:/tmp/y.so").as_deref(), Some("libgamemodeauto.so.0"));
        for v in ["lib", ".", "", "/home/a/lib", "/usr/lib/../../tmp"] { assert_eq!(l("LD_LIBRARY_PATH", v), None, "{v}"); } assert_eq!(l("LD_LIBRARY_PATH", ":/usr/lib:/home/a").as_deref(), Some("/usr/lib")); assert_eq!(l("LD_AUDIT", "/usr/lib/x.so"), None); }
    #[test] fn loaded_libraries() { let m = "7f0-7f1 r-xp 00000000 08:01 12                         /usr/lib/libc.so.6\n7f1-7f2 r--p 00000000 08:01 13                         /home/a/dados.bin\n7f2-7f3 r-xp 00000000 00:00 0 \n7f3-7f4 r-xp 00000000 00:00 0                          [vdso]\n7f4-7f5 r-xp 00000000 08:01 14                         /home/a/my program\n7f5-7f6 r-xp 00000000 08:01 15                         /home/a/x y.so\n7f6-7f7 rwxp 00001000 08:01 15                         /home/a/x y.so\n";
        assert_eq!(estranhas(m, "/home/a/my program"), ["/home/a/x y.so"]); }
}
