//! Settings saved by the launcher (ajustes.conf, key=value lines). Each one becomes the matching CAMADA_* variable; a variable already set in the terminal takes priority.
use std::path::{Path, PathBuf};
/// The options' names before the project was in English. Updaters, shortcuts, launchers and scripts out there still use them, so they can't go away.
const OLD_OPTIONS: &[(&str, &str)] = &[
    ("--jogar", "--play"), ("--instalar", "--install"), ("--perfis", "--profiles"), ("--esquecer-sessao", "--forget-session"),
    ("--tela-cheia", "--fullscreen"), ("--voltar-versao", "--rollback"), ("--atualizar", "--update"), ("--atalho-do-jogo", "--game-shortcut"),
    ("--monitores", "--monitors"), ("--sons", "--sounds"), ("--relatorio", "--report"), ("--sem-sandbox", "--no-sandbox"),
    ("--isolamento", "--sandbox-status"), ("--testar-sandbox", "--test-sandbox"), ("--testar-protecao", "--test-protection"), ("--testar-audio", "--test-audio"),
    ("--testar-microfone", "--test-microphone"), ("--testar-captura", "--test-capture"), ("--conferir", "--check"), ("--so-analisar", "--analyze"),
    ("--so-carregar", "--load-only"), ("--ajuda", "--help"), ("--versao", "--version"), ("--ha-versao-nova", "--check-update"),
    ("--sozinho", "--auto"), ("--pasta-de-capturas", "--captures-folder"), ("--ajudante", "--helper"), ("--perfil=", "--profile="),
    ("--plugin-ativar=", "--plugin-enable="), ("--plugin-desativar=", "--plugin-disable="), ("--importar=", "--import="), ("--segundos=", "--seconds=")];
/// The current name of an option; anything else stays as it came.
pub fn option(a: String) -> String { OLD_OPTIONS.iter().find_map(|(old, new)| if old.ends_with('=') { a.strip_prefix(old).map(|v| format!("{new}{v}")) } else { (a == *old).then(|| new.to_string()) }).unwrap_or(a) }
/// English names of the environment variables. The code below only knows the original ones, which work too.
const VARIABLES: &[(&str, &str)] = &[
    ("CAMADA_GRAPHICS", "CAMADA_GRAFICOS"), ("CAMADA_GRAPHICS_PROFILE", "CAMADA_PERFIL_GRAFICO"), ("CAMADA_WINDOW", "CAMADA_JANELA"), ("CAMADA_PRESENT_MODE", "CAMADA_APRESENTACAO"),
    ("CAMADA_SCALE", "CAMADA_ESCALA"), ("CAMADA_FULLSCREEN", "CAMADA_TELA_CHEIA"), ("CAMADA_BACKGROUND_FPS", "CAMADA_FPS_FUNDO"), ("CAMADA_RECONNECT", "CAMADA_RECONECTAR"),
    ("CAMADA_KEYRING", "CAMADA_CHAVEIRO"), ("CAMADA_OVERLAY", "CAMADA_MEDIDOR"), ("CAMADA_CAPTURES", "CAMADA_CAPTURAS"), ("CAMADA_ENCODER", "CAMADA_GRAVADOR"),
    ("CAMADA_RAW_MOUSE", "CAMADA_MOUSE_BRUTO"), ("CAMADA_VIBRATION", "CAMADA_VIBRACAO"), ("CAMADA_MOTION", "CAMADA_MOVIMENTO"), ("CAMADA_SOUND_OUTPUT", "CAMADA_SAIDA"),
    ("CAMADA_SOUND_INPUT", "CAMADA_ENTRADA"), ("CAMADA_MICROPHONE", "CAMADA_MICROFONE"), ("CAMADA_MUTE", "CAMADA_MUDO"), ("CAMADA_NOTICES", "CAMADA_AVISOS"),
    ("CAMADA_NO_UPDATE", "CAMADA_SEM_ATUALIZAR"), ("CAMADA_DATA", "CAMADA_DADOS"), ("CAMADA_OBJECTS", "CAMADA_OBJETOS"), ("CAMADA_HUGE_PAGES", "CAMADA_PAGINAS")];
/// Right at the start: passes each English variable on to the original name and drops it, so that a later stage of the same start (the sandbox, the game) sees a single value.
pub fn variables() { for (new, old) in VARIABLES { if let Some(v) = std::env::var_os(new) { std::env::remove_var(new); if !v.is_empty() { std::env::set_var(old, v.to_str().filter(|_| *new == "CAMADA_GRAPHICS_PROFILE").map_or(v.clone(), |v| profile(v).into())) } } } }
fn profile(v: &str) -> &str { match v { "performance" => "desempenho", "balanced" => "equilibrado", "quality" => "qualidade", v => v } }
const T: [(&str, &str); 24] = [("fps", "CAMADA_FPS"), ("graficos", "CAMADA_GRAFICOS"), ("apresentacao", "CAMADA_APRESENTACAO"), ("escala", "CAMADA_ESCALA"), ("gpu", "CAMADA_GPU"), ("monitor", "CAMADA_MONITOR"), ("tela_cheia", "CAMADA_TELA_CHEIA"), ("fps_fundo", "CAMADA_FPS_FUNDO"), ("medidor", "CAMADA_MEDIDOR"),
    ("gamemode", "CAMADA_GAMEMODE"), ("microfone", "CAMADA_MICROFONE"), ("mouse_bruto", "CAMADA_MOUSE_BRUTO"), ("chaveiro", "CAMADA_CHAVEIRO"), ("reconectar", "CAMADA_RECONECTAR"), ("perfil_grafico", "CAMADA_PERFIL_GRAFICO"), ("janela", "CAMADA_JANELA"), ("sandbox", "CAMADA_QUER_SANDBOX"), ("discord", "CAMADA_DISCORD_ID"), ("vibracao", "CAMADA_VIBRACAO"), ("movimento", "CAMADA_MOVIMENTO"), ("saida_som", "CAMADA_SAIDA"), ("entrada_som", "CAMADA_ENTRADA"), ("avisos", "CAMADA_AVISOS"), ("antiafk", "CAMADA_ANTIAFK")];
pub fn ler(t: &str) -> Vec<(&'static str, String)> { t.lines().filter_map(|l| { let (k, v) = l.split_once('=')?; let v = v.trim(); if v.is_empty() || v == "auto" || v.contains('\0') { return None } T.iter().find(|x| x.0 == k.trim()).map(|x| (x.1, v.to_string())) }).collect() }
pub fn aplicar(base: &Path) { for (k, v) in ler(&std::fs::read_to_string(base.join("ajustes.conf")).unwrap_or_default()) { if std::env::var_os(k).is_none() { std::env::set_var(k, v) } } }
pub fn ligado(v: &str, padrao: bool) -> bool { match std::env::var(v) { Ok(x) if x == "0" => false, Ok(x) if !x.is_empty() => true, _ => padrao } }
/// The user's pictures folder/camada-android, for screenshots and recordings.
pub fn capturas() -> PathBuf { let h = PathBuf::from(std::env::var_os("HOME").unwrap_or_default()); let c = std::env::var_os("XDG_CONFIG_HOME").map_or(h.join(".config"), PathBuf::from);
    let p = std::fs::read_to_string(c.join("user-dirs.dirs")).ok().and_then(|t| t.lines().find_map(|l| l.strip_prefix("XDG_PICTURES_DIR=").map(|x| x.trim_matches('"').replace("$HOME", &h.to_string_lossy())))).map(PathBuf::from).filter(|p| p.is_absolute() && *p != h).unwrap_or(h.join("Pictures")); p.join("camada-android") }
/// Changes the value of an option in Roblox's own settings file.
pub fn opcao(t: &str, nome: &str, v: &str) -> Option<String> { let a = format!("name=\"{nome}\">"); let i = t.find(&a)? + a.len(); let f = i + t[i..].find('<')?; Some(format!("{}{v}{}", &t[..i], &t[f..])) }
/// Graphics profiles: the same options as Roblox's menu (optimization and quality level). Only written when the profile changes, to respect what is chosen inside the game.
pub fn graficos(xml: &str, perfil: &str) -> Option<String> { let (modo, nivel) = match perfil { "desempenho" => ("0", "2"), "equilibrado" => ("1", "0"), "qualidade" => ("2", "10"), _ => return None }; let t = opcao(xml, "SavedQualityLevel", nivel)?; Some(opcao(&t, "GraphicsOptimizationMode", modo).unwrap_or(t)) }
#[cfg(test)] mod t { use super::*;
    #[test] fn old_option_names() { for (a, b) in [("--ajuda", "--help"), ("--versao", "--version"), ("--jogar", "--play"), ("--perfil=a=b", "--profile=a=b"), ("--play", "--play"), ("--ajudaX", "--ajudaX"), ("roblox://x", "roblox://x"), ("--perfil", "--perfil")] { assert_eq!(option(a.into()), b) } }
    #[test] fn names_dont_repeat() { let mut v: Vec<&str> = OLD_OPTIONS.iter().chain(VARIABLES).flat_map(|x| [x.0, x.1]).collect(); let n = v.len(); v.sort(); v.dedup(); assert_eq!(v.len(), n); }
    #[test] fn settings() { assert_eq!(ler("graficos=opengl\n junk\nescala = 1.5\ngpu=auto\nunknown=1\nmedidor="), [("CAMADA_GRAFICOS", "opengl".to_string()), ("CAMADA_ESCALA", "1.5".to_string())]);
        let x = "<token name=\"SavedQualityLevel\">0</token><token name=\"GraphicsOptimizationMode\">1</token>"; assert_eq!(graficos(x, "desempenho").unwrap(), "<token name=\"SavedQualityLevel\">2</token><token name=\"GraphicsOptimizationMode\">0</token>"); assert_eq!(graficos(x, "equilibrado").unwrap(), x); assert!(graficos(x, "manual").is_none()); assert!(graficos("<a/>", "qualidade").is_none()); } }

#[test]
fn fps_and_quality() {
    assert_eq!(ler("fps=240\nfps_fundo=15"), [("CAMADA_FPS", "240".into()), ("CAMADA_FPS_FUNDO", "15".into())]);
    let xml = r#"<token name="SavedQualityLevel">0</token>"#;
    assert_eq!(graficos(xml, "qualidade"), Some(xml.replace(">0<", ">10<")));
    assert_eq!(ler(" gpu =nvidia")[0].1, "nvidia");
}
