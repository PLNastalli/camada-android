//! Ajustes gravados pelo launcher (ajustes.conf, linhas chave=valor). Cada um vira a variável CAMADA_* correspondente; uma variável já definida no terminal vale mais.
use std::path::{Path, PathBuf};
const T: [(&str, &str); 23] = [("fps", "CAMADA_FPS"), ("graficos", "CAMADA_GRAFICOS"), ("apresentacao", "CAMADA_APRESENTACAO"), ("escala", "CAMADA_ESCALA"), ("gpu", "CAMADA_GPU"), ("monitor", "CAMADA_MONITOR"), ("tela_cheia", "CAMADA_TELA_CHEIA"), ("fps_fundo", "CAMADA_FPS_FUNDO"), ("medidor", "CAMADA_MEDIDOR"),
    ("gamemode", "CAMADA_GAMEMODE"), ("microfone", "CAMADA_MICROFONE"), ("mouse_bruto", "CAMADA_MOUSE_BRUTO"), ("chaveiro", "CAMADA_CHAVEIRO"), ("reconectar", "CAMADA_RECONECTAR"), ("perfil_grafico", "CAMADA_PERFIL_GRAFICO"), ("janela", "CAMADA_JANELA"), ("sandbox", "CAMADA_QUER_SANDBOX"), ("discord", "CAMADA_DISCORD_ID"), ("vibracao", "CAMADA_VIBRACAO"), ("movimento", "CAMADA_MOVIMENTO"), ("saida_som", "CAMADA_SAIDA"), ("entrada_som", "CAMADA_ENTRADA"), ("avisos", "CAMADA_AVISOS")];
pub fn ler(t: &str) -> Vec<(&'static str, String)> { t.lines().filter_map(|l| { let (k, v) = l.split_once('=')?; let v = v.trim(); if v.is_empty() || v == "auto" || v.contains('\0') { return None } T.iter().find(|x| x.0 == k.trim()).map(|x| (x.1, v.to_string())) }).collect() }
pub fn aplicar(base: &Path) { for (k, v) in ler(&std::fs::read_to_string(base.join("ajustes.conf")).unwrap_or_default()) { if std::env::var_os(k).is_none() { std::env::set_var(k, v) } } }
pub fn ligado(v: &str, padrao: bool) -> bool { match std::env::var(v) { Ok(x) if x == "0" => false, Ok(x) if !x.is_empty() => true, _ => padrao } }
/// Pasta de imagens do usuário/camada-android, para capturas e gravações.
pub fn capturas() -> PathBuf { let h = PathBuf::from(std::env::var_os("HOME").unwrap_or_default()); let c = std::env::var_os("XDG_CONFIG_HOME").map_or(h.join(".config"), PathBuf::from);
    let p = std::fs::read_to_string(c.join("user-dirs.dirs")).ok().and_then(|t| t.lines().find_map(|l| l.strip_prefix("XDG_PICTURES_DIR=").map(|x| x.trim_matches('"').replace("$HOME", &h.to_string_lossy())))).map(PathBuf::from).filter(|p| p.is_absolute() && *p != h).unwrap_or(h.join("Pictures")); p.join("camada-android") }
/// Troca o valor de uma opção do arquivo de ajustes do próprio Roblox.
pub fn opcao(t: &str, nome: &str, v: &str) -> Option<String> { let a = format!("name=\"{nome}\">"); let i = t.find(&a)? + a.len(); let f = i + t[i..].find('<')?; Some(format!("{}{v}{}", &t[..i], &t[f..])) }
/// Perfis gráficos: as mesmas opções do menu do Roblox (otimização e nível de qualidade). Só escreve quando o perfil muda, para respeitar o que for escolhido dentro do jogo.
pub fn graficos(xml: &str, perfil: &str) -> Option<String> { let (modo, nivel) = match perfil { "desempenho" => ("0", "2"), "equilibrado" => ("1", "0"), "qualidade" => ("2", "10"), _ => return None }; let t = opcao(xml, "SavedQualityLevel", nivel)?; Some(opcao(&t, "GraphicsOptimizationMode", modo).unwrap_or(t)) }
#[cfg(test)] mod t { use super::*;
    #[test] fn ajustes() { assert_eq!(ler("graficos=opengl\n lixo\nescala = 1.5\ngpu=auto\ndesconhecido=1\nmedidor="), [("CAMADA_GRAFICOS", "opengl".to_string()), ("CAMADA_ESCALA", "1.5".to_string())]);
        let x = "<token name=\"SavedQualityLevel\">0</token><token name=\"GraphicsOptimizationMode\">1</token>"; assert_eq!(graficos(x, "desempenho").unwrap(), "<token name=\"SavedQualityLevel\">2</token><token name=\"GraphicsOptimizationMode\">0</token>"); assert_eq!(graficos(x, "equilibrado").unwrap(), x); assert!(graficos(x, "manual").is_none()); assert!(graficos("<a/>", "qualidade").is_none()); } }

#[test]
fn fps_e_qualidade() {
    assert_eq!(ler("fps=240\nfps_fundo=15"), [("CAMADA_FPS", "240".into()), ("CAMADA_FPS_FUNDO", "15".into())]);
    let xml = r#"<token name="SavedQualityLevel">0</token>"#;
    assert_eq!(graficos(xml, "qualidade"), Some(xml.replace(">0<", ">10<")));
    assert_eq!(ler(" gpu =nvidia")[0].1, "nvidia");
}
