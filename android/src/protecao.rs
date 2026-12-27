//! Proteção contra executores (injetores de script) e outras trapaças: o programa oficial só abre o motor da Roblox (prova.rs), sem código de terceiros junto, e fecha o processo do jogo a outros programas.
//! Vale em todos os modos e não tem opção nem variável que desligue. Não mexe no Roblox nem no anti-cheat dele, não olha outros programas do computador e não envia nada.
use crate::c::*;
use std::path::Path;
/// Pastas que só o administrador do computador escreve. Ferramentas instaladas pelo sistema (MangoHud, GameMode, OBS, drivers) vivem aqui.
const SISTEMA: [&str; 15] = ["/usr", "/lib", "/lib32", "/lib64", "/bin", "/sbin", "/etc", "/opt", "/nix", "/gnu", "/app", "/var/lib", "/run/opengl-driver", "/run/current-system", "/run/host"];
fn do_sistema(p: &str) -> bool { !p.split('/').any(|x| x == "..") && SISTEMA.iter().any(|s| p.strip_prefix(s).is_some_and(|r| r.is_empty() || r.starts_with('/'))) }
/// Variáveis que fazem o carregador, o Vulkan, o OpenGL, o GTK ou a libcrypto abrirem código. Em `NOMES`, um nome sem barra é procurado nas pastas do sistema.
const NOMES: [&str; 4] = ["LD_PRELOAD", "GTK_MODULES", "GTK3_MODULES", "GIO_USE_VFS"];
const PASTAS: [&str; 31] = ["LD_LIBRARY_PATH", "XDG_DATA_DIRS", "XDG_CONFIG_DIRS", "VK_ICD_FILENAMES", "VK_DRIVER_FILES", "VK_ADD_DRIVER_FILES", "VK_LAYER_PATH", "VK_ADD_LAYER_PATH", "VK_IMPLICIT_LAYER_PATH", "VK_ADD_IMPLICIT_LAYER_PATH",
    "__EGL_VENDOR_LIBRARY_DIRS", "__EGL_VENDOR_LIBRARY_FILENAMES", "__EGL_EXTERNAL_PLATFORM_CONFIG_DIRS", "__EGL_EXTERNAL_PLATFORM_CONFIG_FILENAMES", "LIBGL_DRIVERS_PATH", "GBM_BACKENDS_PATH", "LIBVA_DRIVERS_PATH", "VDPAU_DRIVER_PATH", "GCONV_PATH", "LOCPATH",
    "GTK_PATH", "GTK_EXE_PREFIX", "GTK_IM_MODULE_FILE", "GDK_PIXBUF_MODULE_FILE", "GIO_EXTRA_MODULES", "OPENSSL_CONF", "OPENSSL_MODULES", "OPENSSL_ENGINES", "PIPEWIRE_MODULE_DIR", "SPA_PLUGIN_DIR", "WEBKIT_INJECTED_BUNDLE_PATH"];
const NUNCA: [&str; 2] = ["LD_AUDIT", "WEBKIT_EXEC_PATH"];
/// O valor que fica: None tira a variável.
fn limpo(k: &str, v: &str) -> Option<String> {
    if NUNCA.contains(&k) { return None } let nomes = NOMES.contains(&k); if !nomes && !PASTAS.contains(&k) { return Some(v.into()) }
    // o carregador também aceita $LIB e parecidos no meio do caminho, que o MangoHud e o OBS usam; $ORIGIN aponta para a pasta do programa
    let ok = |x: &str| if x.contains('/') { do_sistema(x) && !x.contains("ORIGIN") } else { nomes && !x.is_empty() };
    let sep = |c: char| c == ':' || k == "LD_PRELOAD" && c.is_whitespace(); let r = v.split(sep).filter(|x| ok(x)).collect::<Vec<_>>().join(":"); (!r.is_empty()).then_some(r)
}
/// Primeira coisa do programa. O que o carregador já pôs aqui dentro não sai mais, então nesse caso ele se reabre com o ambiente limpo.
pub fn ambiente() {
    use std::os::unix::process::CommandExt; const VOLTA: &str = "CAMADA_REABERTO"; let volta = std::env::var_os(VOLTA).is_some(); std::env::remove_var(VOLTA); let mut fora = vec![];
    for k in NOMES.iter().chain(&PASTAS).chain(&NUNCA) { let Some(v) = std::env::var_os(k) else { continue }; let v = v.to_string_lossy().into_owned(); let novo = limpo(k, &v); if novo.as_ref() == Some(&v) { continue } match novo { Some(x) => std::env::set_var(k, x), None => std::env::remove_var(k) } if !v.is_empty() && !k.starts_with("XDG_") { fora.push(*k) } }
    if !fora.is_empty() && !volta { eprintln!("[proteção] ignorado o que não foi instalado pelo sistema: {}", fora.join(", ")) } if !fora.iter().any(|k| k.starts_with("LD_")) { return } if volta { eprintln!("erro: outro programa está pondo código dentro do camada-android ({}); ele não abre assim", fora.join(", ")); std::process::exit(1) }
    let mut a = std::env::args_os(); let nome = a.next().unwrap_or_default(); let e = std::process::Command::new("/proc/self/exe").arg0(nome).args(a).env(VOLTA, "1").exec(); eprintln!("erro: não consegui reabrir o programa: {e}"); std::process::exit(1)
}
/// Bibliotecas já carregadas que não são do sistema nem este programa. `mapa`: /proc/self/maps.
fn estranhas(mapa: &str, eu: &str) -> Vec<String> { let mut v: Vec<String> = mapa.lines().filter_map(|l| { let mut c = l.splitn(6, ' '); let (x, p) = (c.nth(1)?.contains('x'), c.nth(3)?.trim_start()); (x && p.starts_with('/') && p != eu && !do_sistema(p)).then(|| p.to_string()) }).collect(); v.dedup(); v }
fn carregadas() -> Vec<String> { use std::os::unix::fs::MetadataExt; let eu = std::env::current_exe().unwrap_or_default(); let dono = std::fs::metadata("/proc/self").map_or(0, |m| m.uid());
    // sistemas com pastas fora do comum: serve o que não é do próprio usuário
    estranhas(&std::fs::read_to_string("/proc/self/maps").unwrap_or_default(), &eu.to_string_lossy()).into_iter().filter(|p| dono == 0 || std::fs::metadata(p).map_or(true, |m| m.uid() == dono)).collect() }
extern "C" { fn prctl(o: c_int, ...) -> c_int; }
/// Como o Android faz com os aplicativos de loja: os outros programas do usuário, e os que rodam no mesmo isolamento, não leem nem escrevem a memória deste, e nada dele vai para um despejo de memória (que levaria a sessão junto).
/// Quem cria um isolamento tem mais direitos sobre o que roda nele, então de fora do bwrap isso vale só em parte. O relatório de falha é escrito pelo próprio programa e continua igual.
fn fechar() -> bool { unsafe { prctl(4, 0usize, 0usize, 0usize, 0usize) == 0 && prctl(3, 0usize, 0usize, 0usize, 0usize) == 0 } }
/// Logo antes de carregar o motor, no processo do jogo.
pub fn antes_do_motor(lib: &Path) -> Result<(), String> {
    let v = carregadas(); if !v.is_empty() { return Err(format!("há código de fora do sistema dentro do programa: {}", v.join(", "))) } if !fechar() { return Err("não consegui fechar o processo a outros programas".into()) } crate::prova::motor(lib)
}
/// --testar-protecao: tenta, de dentro do isolamento, o que não pode funcionar. A publicação de versões depende deste teste.
pub fn testar(dados: &Path) -> i32 {
    let mut ruim = 0; let mut diz = |n: &str, ok: bool| { println!("[proteção] {} {n}", if ok { "ok   " } else { ruim += 1; "FALHA" }) };
    diz("nada de fora do sistema dentro do programa", carregadas().is_empty() && NOMES.iter().chain(&PASTAS).chain(&NUNCA).all(|k| std::env::var(k).map_or(true, |v| limpo(k, &v).as_ref() == Some(&v))));
    let abriu = || std::process::Command::new("/bin/sh").args(["-c", "( : <>/proc/$PPID/mem ) 2>/dev/null"]).status().map_or(true, |s| s.success()); diz("outro programa ao lado não alcança a memória do jogo", fechar() && !abriu());
    let d = dados.join(".teste-protecao"); let l = d.join("libroblox.so"); let _ = std::fs::create_dir_all(&d); let _ = std::fs::write(&l, b"\x7fELF\x02\x01"); diz("motor sem a assinatura da Roblox é recusado", antes_do_motor(&l).is_err()); let _ = std::fs::write(d.join(crate::prova::ARQ), "CAMADA-PROVA-1\n"); diz("prova falsa é recusada", antes_do_motor(&l).is_err()); let _ = std::fs::remove_dir_all(&d); ruim
}
#[cfg(test)] mod t { use super::*;
    #[test] fn so_o_que_e_do_sistema() { let l = |k: &str, v: &str| limpo(k, v);
        // o que as ferramentas de sempre usam continua valendo
        for v in ["libgamemodeauto.so.0", "/usr/$LIB/mangohud/libMangoHud_shim.so", "/usr/lib/mangohud/libMangoHud_opengl.so:/usr/lib/mangohud/libMangoHud_dlsym.so", "/usr/$LIB/obs_glcapture/libobs_glcapture.so"] { assert_eq!(l("LD_PRELOAD", v).as_deref(), Some(v)); }
        assert_eq!(l("VK_ICD_FILENAMES", "/usr/share/vulkan/icd.d/nvidia_icd.json").as_deref(), Some("/usr/share/vulkan/icd.d/nvidia_icd.json")); assert_eq!(l("LD_LIBRARY_PATH", "/run/opengl-driver/lib:/nix/store/x/lib").as_deref(), Some("/run/opengl-driver/lib:/nix/store/x/lib")); assert_eq!(l("LANG", "/home/a").as_deref(), Some("/home/a"));
        for v in ["/home/a/x.so", "/tmp/x.so", "./x.so", "/usr/../home/a/x.so", "/usrx/x.so", "$ORIGIN/x.so", "/usr/$ORIGIN/x.so", "", " : "] { assert_eq!(l("LD_PRELOAD", v), None, "{v}"); } assert_eq!(l("LD_PRELOAD", "/home/a/x.so libgamemodeauto.so.0:/tmp/y.so").as_deref(), Some("libgamemodeauto.so.0"));
        for v in ["lib", ".", "", "/home/a/lib", "/usr/lib/../../tmp"] { assert_eq!(l("LD_LIBRARY_PATH", v), None, "{v}"); } assert_eq!(l("LD_LIBRARY_PATH", ":/usr/lib:/home/a").as_deref(), Some("/usr/lib")); assert_eq!(l("LD_AUDIT", "/usr/lib/x.so"), None); }
    #[test] fn bibliotecas_carregadas() { let m = "7f0-7f1 r-xp 00000000 08:01 12                         /usr/lib/libc.so.6\n7f1-7f2 r--p 00000000 08:01 13                         /home/a/dados.bin\n7f2-7f3 r-xp 00000000 00:00 0 \n7f3-7f4 r-xp 00000000 00:00 0                          [vdso]\n7f4-7f5 r-xp 00000000 08:01 14                         /home/a/meu programa\n7f5-7f6 r-xp 00000000 08:01 15                         /home/a/x y.so\n7f6-7f7 rwxp 00001000 08:01 15                         /home/a/x y.so\n";
        assert_eq!(estranhas(m, "/home/a/meu programa"), ["/home/a/x y.so"]); }
}
