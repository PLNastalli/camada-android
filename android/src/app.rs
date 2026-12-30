//! The app's startup order, the same as in the Java code of APK 2.750.2046.
use crate::{android, web, c::*, elf, janela::{self, Ev}, java::{self, *}, jni::{self, *}};
use std::sync::mpsc;
type R = usize;
fn nat(n: &str) -> Option<usize> {
    if let Some(f) = jni::NATIVES.lock().unwrap().as_ref().and_then(|x| x.get(n).copied()) { return Some(f) }
    // the search goes through every symbol in the engine, and the controller's stick comes through here on every movement
    static ACHADOS: std::sync::Mutex<Option<std::collections::HashMap<String, Option<usize>>>> = std::sync::Mutex::new(None); let mut g = ACHADOS.lock().unwrap(); let g = g.get_or_insert_default(); if let Some(r) = g.get(n) { return *r }
    let l = elf::LIB.get()?; let (c, m) = n.rsplit_once('.')?;
    let r = unsafe { l.sym(&format!("Java_{}_{}", c.replace('_', "_1").replace('$', "_00024").replace('/', "_"), m.replace('_', "_1"))) };
    if r.is_none() { eprintln!("[camada] missing native method: {n}") } g.insert(n.into(), r); r
}
/// Calls a native method: (JNIEnv*, class or object, arguments...).
macro_rules! n { ($c:expr, $this:expr; $($a:expr => $t:ty),* ; $r:ty) => {{ if crate::verbose() { eprintln!("[app] {}", $c) }
    match nat($c) { Some(f) => { let f: unsafe extern "C" fn(P, R $(, $t)*) -> $r = std::mem::transmute(f); Some(f(jni::env(), $this $(, $a)*)) } None => None } }} }
const NS: &str = "com/roblox/engine/jni/NativeSettingsInterface";
unsafe fn set(m: &str, a: &[&str]) { let c = format!("{NS}.{m}"); match a.len() { 1 => { n!(&c, class(NS); s(a[0]) => R; ()); } _ => { n!(&c, class(NS); s(a[0]) => R, s(a[1]) => R; ()); } } }
const GA: &str = "com/google/androidgamesdk/GameActivity";
/// The engine only saves the menu options (volume, sensitivity, graphics) when the match ends. Closing the window in the middle of one leaves the match first and waits for the save.
unsafe fn encerrar(act: R, h: i64, files: &str) { if crate::jogo::jogando() { let p = format!("{files}/appData/GlobalBasicSettings_13.xml"); let q = || std::fs::metadata(&p).and_then(|m| m.modified()).ok(); let antes = q(); let t = std::time::Instant::now();
        n!(&format!("{GL}.nativeAppBridgeV2LeaveGame"), class(GL); ; ()); while q() == antes && t.elapsed().as_millis() < 3000 { android::poll_once(20, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()); }
        println!("[7] Roblox options: {} in {:?}", if q() == antes { "the engine didn't save" } else { "saved" }, t.elapsed()) }
    n!(&format!("{GA}.onPauseNative"), act; h => i64; ()); n!(&format!("{GA}.onStopNative"), act; h => i64; ()); std::thread::sleep(std::time::Duration::from_millis(150)) }
/// Applies the profile chosen in the launcher once per change; after that, whatever is changed in Roblox's menu stands.
fn perfil_grafico(d: &crate::java::Dirs) { let q = std::env::var("CAMADA_PERFIL_GRAFICO").unwrap_or_default(); let m = format!("{}/perfil-grafico", d.data); if q == std::fs::read_to_string(&m).unwrap_or_default() { return }
    let p = format!("{}/appData/GlobalBasicSettings_13.xml", d.files); if let Some(n) = std::fs::read_to_string(&p).ok().and_then(|t| crate::ajustes::graficos(&t, &q)) { let tmp = format!("{p}.novo"); if std::fs::write(&tmp, n).and_then(|_| std::fs::rename(&tmp, &p)).is_err() { return } println!("[5] graphics profile: {q}") } else if !matches!(q.as_str(), "" | "manual") { return } let _ = std::fs::write(m, q); }
const GL: &str = "com/roblox/engine/jni/NativeGLInterface";
/// The app's home screen finished opening.
pub static PRONTO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
const IN: &str = "com/roblox/engine/jni/NativeInputInterface";

// ---- calls used by the web module
const WV: &str = "com/roblox/protocols/webview/WebViewProtocol";
pub unsafe fn wv(m: &str) -> String { n!(&format!("{WV}.{m}"), class(WV); ; R).and_then(text).unwrap_or_default() }
pub unsafe fn cookies_get(d: &str) -> String { n!(&format!("{NS}.nativeGetCookiesInNetscapeFormat"), class(NS); s(d) => R; R).and_then(text).unwrap_or_default() }
pub unsafe fn cookies_set(d: &str, c: &str) { n!(&format!("{NS}.nativeSetMultipleCookies"), class(NS); s(d) => R, s(c) => R; ()); }
pub mod bus { use super::*; const MB: &str = "com/roblox/universalapp/messagebus/MessageBus"; fn mb() -> R { static M: std::sync::OnceLock<R> = std::sync::OnceLock::new(); *M.get_or_init(|| fixo(new(MB, K::Obj))) }
    pub unsafe fn assinar_id(i: &str, cb: R) { n!(&format!("{MB}.doSubscribeRaw"), mb(); s(i) => R, cb => R, 0 => u8; R); }
    unsafe fn id(p: &str, m: &str) -> R { n!(&format!("{MB}.getMessageId"), class(MB); s(p) => R, s(m) => R; R).unwrap_or(0) }
    pub unsafe fn assinar(p: &str, m: &str, cb: R) { n!(&format!("{MB}.doSubscribeRaw"), mb(); id(p, m) => R, cb => R, 0 => u8; R); }
    pub unsafe fn responder(p: &str, m: &str, cb: R) { n!(&format!("{MB}.setRequestHandlerRaw"), mb(); s(p) => R, s(m) => R, cb => R; ()); }
    /// Requests with an asynchronous answer, for a protocol.
    pub unsafe fn pedidos(p: &str, m: &str, cb: R) { n!(&format!("{MB}.doSubscribeProtocolMethodRequestRaw"), mb(); s(p) => R, s(m) => R, cb => R, 0 => u8; R); }
    pub unsafe fn resposta(p: &str, m: &str, j: &str) { n!(&format!("{MB}.publishProtocolMethodResponseRaw"), mb(); s(p) => R, s(m) => R, s(j) => R, 0 => c_int, s("{}") => R; ()); }
    pub unsafe fn publicar_id(i: &str, j: &str) { n!(&format!("{MB}.publishRaw"), mb(); s(i) => R, s(j) => R; ()); }
    pub unsafe fn publicar(p: &str, m: &str, j: &str) { n!(&format!("{MB}.publishRaw"), mb(); id(p, m) => R, s(j) => R; ()); }
    pub unsafe fn pronto() { n!(&format!("{WV}.initializeAndroidWebViewProtocol"), class(WV); ; ());
        let c = "com/roblox/universalapp/cookie/JNICookieProtocol"; n!(&format!("{c}.updateOnSetCookieHandler"), new(c, K::Obj); new("com/roblox/universalapp/cookie/CookieProtocol$OnSetCookieHandlerImpl", K::Obj) => R; ()); } }

/// Voice chat (WebRTC): on Android the WebRtcAudioManager constructor tells the engine the audio format. Without that the engine quits the game when joining a place with voice.
/// 48 kHz, mono, 10 ms blocks; echo and noise are left to WebRTC itself, because there is no hardware processing.
pub const WA: &str = "org/webrtc/voiceengine/WebRtcAudioManager";
pub unsafe fn voz(o: R, ptr: i64) { println!("[voice] voice chat audio: 48000 Hz, mono"); n!(&format!("{WA}.nativeCacheAudioParameters"), o; 48000 => c_int, 1 => c_int, 1 => c_int, 0 => u8, 0 => u8, 0 => u8, 0 => u8, 0 => u8, 0 => u8, 0 => u8, 480 => c_int, 480 => c_int, ptr => i64; ()); }

pub unsafe fn onload() -> c_int { let f: unsafe extern "C" fn(P, P) -> c_int = std::mem::transmute(elf::LIB.get().unwrap().sym("JNI_OnLoad").unwrap()); f(jni::vm(), std::ptr::null_mut()) }

/// Hands a link to the engine the way the app does (LinkingProtocol.detectURL).
unsafe fn abrir_link(u: &str) { const L: &str = "com/roblox/universalapp/linking/JNILinkingProtocol"; let g = |m: &str| n!(&format!("{L}.{m}"), class(L); ; R).and_then(text).unwrap_or_default();
    let (id, k) = (g("getDetectURLId"), g("getUrlKey")); if id.is_empty() || k.is_empty() { return } println!("[links] handed to the engine"); bus::publicar_id(&id, &format!("{{\"{k}\":\"{}\"}}", u.replace('\\', "\\\\").replace('"', "\\\""))) }
unsafe fn controle(c: crate::controle::C) { use crate::controle::C::*; match c {
    Entrou { id, tipo, nome, teclas, eixos } => { println!("[gamepad] {nome}"); n!(&format!("{IN}.nativeGamepadConnectEventWithGamepadType"), class(IN); id => c_int, tipo => c_int; ());
        for k in teclas { n!(&format!("{IN}.nativeSetGamepadSupportedKeyWithGamepadType"), class(IN); id => c_int, k => c_int, 1 => u8, tipo => c_int; ()); }
        for x in eixos { for l in if matches!(x, 15 | 16) { &[-1, 1][..] } else { &[-1][..] } { n!(&format!("{IN}.nativeSetGamepadSupportedMotionWithGamepadType"), class(IN); id => c_int, x => c_int, *l => c_int, 1 => u8, tipo => c_int; ()); } } }
    Saiu(id) => { println!("[gamepad] disconnected"); n!(&format!("{IN}.nativeGamepadDisconnectEvent"), class(IN); id => c_int; ()); }
    Botao(id, k, d) => { n!(&format!("{IN}.nativeGamepadButtonEvent"), class(IN); id => c_int, k => c_int, d as c_int => c_int; ()); }
    Eixo(id, x, a, b, c) => { n!(&format!("{IN}.nativeGamepadAxisEvent"), class(IN); id => c_int, x => c_int, a => f32, b => f32, c => f32; ()); } } }
unsafe fn gesto(g: crate::gestos::G) { use crate::gestos::G::*; let seis = |m: &str, e: i32, v: [f32; 6]| { n!(&format!("{IN}.{m}"), class(IN); e => c_int, v[0] => f32, v[1] => f32, v[2] => f32, v[3] => f32, v[4] => f32, v[5] => f32; ()); }; match g {
    Curto(x, y) => { n!(&format!("{IN}.nativePassTapGesture"), class(IN); x => f32, y => f32; ()); } Longo(e, x, y) => { n!(&format!("{IN}.nativePassLongPressGesture"), class(IN); e => c_int, x => f32, y => f32; ()); }
    Arrasto(e, p, v) => { let p = new("[F", K::Prim(p.iter().flat_map(|x| x.to_le_bytes()).collect(), 4)); n!(&format!("{IN}.nativePassPanGestureMultitouch"), class(IN); e => c_int, p => R, v[0] => f32, v[1] => f32, v[2] => f32, v[3] => f32; ()); }
    Pinca(e, v) => seis("nativePassPinchGesture", e, v), Giro(e, v) => seis("nativePassRotateGesture", e, v) } }
/// The engine first hears that there is a sensor, and only then gets the readings.
unsafe fn movimento(m: crate::sensores::Movimento, f: &mut crate::sensores::Fusao) { let g = m.giro.is_some(); if f.avisado != Some(g) { f.avisado = Some(g); n!(&format!("{IN}.nativeSetAccelerometerEnabled"), class(IN); 1 => u8; ()); n!(&format!("{IN}.nativeSetGyroscopeEnabled"), class(IN); g as u8 => u8; ()); }
    for (n, v) in [("nativePassAccelerometerChange", m.acel), ("nativePassGravityChange", m.gravidade)] { n!(&format!("{IN}.{n}"), class(IN); v[0] => f32, v[1] => f32, v[2] => f32; ()); }
    if let Some((d, q)) = m.giro { n!(&format!("{IN}.nativePassGyroscopeChange"), class(IN); d[0] => f32, d[1] => f32, d[2] => f32, q[0] => f32, q[1] => f32, q[2] => f32, q[3] => f32; ()); } }
/// Tells the engine when a gamepad with motors appears or goes away, and sends them the current force. Nothing rumbles while out of focus.
unsafe fn vibrar(c: &mut crate::controle::Controles, antes: &mut bool, foco: bool) { let ha = c.vibram(); let repete = crate::vibra::REPETIR.swap(false, std::sync::atomic::Ordering::SeqCst);
    if ha != *antes || (ha && repete) { if ha != *antes { println!("[gamepad] vibration: {}", if ha { "on" } else { "no gamepad with motors" }) } *antes = ha; n!(&format!("{GL}.nativeUpdateMobileHapticsState"), class(GL); ha as u8 => u8, s(crate::vibra::MOTORES) => R; ()); }
    if ha { c.vibrar(if foco { crate::vibra::agora() } else { (0.0, 0.0) }) } }
pub unsafe fn rodar(segundos: Option<u64>, mut link: Option<String>) {
    let act = activity(); let d = DIRS.get().unwrap(); let am = assets();
    let (tx, rx) = mpsc::channel(); *FILA.lock().unwrap() = Some(tx);
    android::prepare(0); android::vigiar(janela::fd());
    // RobloxApplication.onCreate
    n!("com/roblox/client/JNIAAssetManagerSetup.initNative", 0; am => R; ());
    n!("com/roblox/client/LocalStorageManager.initStorageManagerNativeV3", 0; am => R, s(&d.files) => R, s(&d.cache) => R; ());
    n!("com/roblox/universalapp/linking/JNIBaseUrlProtocol.init", 0; act => R; ());
    n!("com/roblox/universalapp/linking/JNIWebLoginProtocol.init", 0; act => R; ());
    // og.k0.s(); Crashpad is left out: this layer's crashes aren't Roblox's crashes
    set("nativeSetExceptionReasonFilename", &["exception_reason.txt"]);
    set("nativeSetBaseUrl", &["https://www.roblox.com", "https://api.roblox.com"]);
    set("nativeSetRobloxChannel", &[""]); set("nativeOverrideChannelPlatformName2", &["GoogleAndroidApp"]);
    set("nativeSetCacheDirectory", &[&d.cache]); set("nativeSetFilesDirectory", &[&d.files]);
    n!(&format!("{NS}.nativeInitFastLog"), class(NS); ; ()); set("nativeSetRobloxVersion", &[versao()]);
    set("nativeSetExternalDirectory", &[&d.ext]); set("nativeSetBaseDataDirectories", &[&d.data, &d.ext]); set("nativeSetPreferencesFile", &["prefs"]);
    web::restaurar(); web::iniciar(); if crate::vibra::quer() { for m in crate::vibra::PEDIDOS { bus::pedidos("HapticProtocol", m, new(&format!("camada/Vibra{m}"), K::Obj)) } }
    { const S: &str = "com/roblox/universalapp/externalcontentsharing/JNIExternalContentSharingProtocol"; bus::assinar_id(crate::partilha::COPIAR, new("camada/PartilhaCopiar", K::Obj)); for (c, m) in crate::partilha::MENSAGENS { let i = n!(&format!("{S}.{m}"), class(S); ; R).and_then(text).unwrap_or_default(); if !i.is_empty() { bus::assinar_id(&i, new(&format!("camada/Partilha{c}"), K::Obj)) } } }
    // MainGameActivity.onCreate
    let mg = "com/roblox/client/startup/MainGameActivity";
    n!(&format!("{mg}.nativeSetAssetPath"), class(mg); s(&d.assets) => R; ());
    let mut meta = crate::fps::Meta::nova();
    perfil_grafico(&d);
    n!(&format!("{mg}.nativeEnableVersionBFlagCache"), class(mg); 0 => u8; ());
    let h = n!(&format!("{GA}.initializeNativeCode"), act; s(&d.files) => R, s(&d.data) => R, s(&d.ext) => R, am => R, 0 => R, config() => R; i64).unwrap_or(0);
    println!("[5] GameActivity started: {h:#x}"); if h == 0 { return }
    let ga = |m: &str| format!("{GA}.{m}"); let mut medida = (std::time::Instant::now(), 0u64, 0u32);
    // the app reports the monitor's rate at startup; without it the engine assumes a low default
    if let Some((hz, todas)) = janela::taxas() {
        println!("[5] monitor: {hz} Hz"); let v = new("[F", K::Prim(todas.iter().flat_map(|x| x.to_le_bytes()).collect(), 4));
        n!(&format!("{GL}.nativePassCurrentDisplayRefreshRate"), class(GL); hz => f32; ()); n!(&format!("{GL}.nativePassSupportedRefreshRates"), class(GL); v => R; ());
    }
    let ic = new("com/google/androidgamesdk/gametextinput/InputConnection", K::Obj);
    n!(&ga("setInputConnectionNative"), act; h => i64, ic => R; ());
    n!(&ga("onStartNative"), act; h => i64; ()); n!(&ga("onResumeNative"), act; h => i64; ());
    n!(&ga("onSurfaceCreatedNative"), act; h => i64, surface() => R; ());
    let (w, hh) = android::size();
    n!(&ga("onSurfaceChangedNative"), act; h => i64, surface() => R, 1 => c_int, w => c_int, hh => c_int; ());
    n!(&ga("onContentRectChangedNative"), act; h => i64, 0 => c_int, 0 => c_int, w => c_int, hh => c_int; ());
    n!(&ga("onWindowFocusChangedNative"), act; h => i64, 1 => u8; ());
    println!("[6] surface handed to the engine ({w}x{hh})");
    if crate::ajustes::ligado("CAMADA_TELA_CHEIA", false) { janela::tela_cheia() } let (mut alt, mut shift) = (false, false); let mut ensaio = std::env::args().any(|a| a == "--test-capture") as u8; crate::plugins::avisar("sessao", "{\"event\":\"session\",\"state\":\"opened\",\"evento\":\"sessao\",\"estado\":\"abriu\"}");
    use std::io::Write; let _ = std::io::stdout().flush();
    let t0 = std::time::Instant::now(); let (mut mx, mut my) = (0f32, 0f32); let mut salvo = t0; let mut pintado = t0; let mut troca = Troca::default(); let mut caixa: Option<(i64, String, bool, janela::Caixa)> = None; let mut preso: Option<(c_int, c_int, bool)> = None; let mut direito: Option<(c_int, c_int)> = None; let mut caixa_velha = false; let mut compondo = String::new(); let mut apertado = Apertado::default();
    let f = |m: &str| nat(m).unwrap_or(0);
    let key = f(&format!("{GL}.nativePassKeyEvent")); let mv = f(&format!("{IN}.nativePassMouseMove")); let bt = f(&format!("{IN}.nativePassMouseButton")); let wh = f(&format!("{IN}.nativePassMouseWheel")); let lk = f(&format!("{IN}.nativeGetMainWindowIsMouseLockedCenter"));
    let (e, cg, ci) = (jni::env(), class(GL), class(IN)); let mut pronto = false; let antiafk = crate::ajustes::ligado("CAMADA_ANTIAFK", true); let mut afk_prox = t0 + std::time::Duration::from_secs(120);
    let mut controles = crate::controle::Controles::default(); let mut vibram = false; let mut gestos = crate::gestos::Gestos::default(); crate::sensores::iniciar(); let mut fusao = crate::sensores::quer().then(crate::sensores::Fusao::nova); let mut foco = true; let mut boa = false;
    let mut marca = (0u64, t0); loop { let _quadro = jni::Quadro::novo();
        if segundos.is_some_and(|s| t0.elapsed().as_secs() + 4 >= s) && marca.0 == 0 { marca = (crate::egl::QUADROS.load(std::sync::atomic::Ordering::SeqCst), std::time::Instant::now()) }
        // real FPS every 5 s in dados/fps.log (starts over on each run, 2 h at most)
        if medida.0.elapsed().as_secs() >= 5 && medida.2 < 1440 { use std::io::Write; let q = crate::egl::QUADROS.load(std::sync::atomic::Ordering::SeqCst); let p = format!("{}/fps.log", d.data);
            if let Ok(mut a) = std::fs::OpenOptions::new().create(true).write(true).append(medida.2 > 0).truncate(medida.2 == 0).open(p) { let _ = writeln!(a, "{:5} s  {:.0} FPS{}", t0.elapsed().as_secs(), (q - medida.1) as f32 / medida.0.elapsed().as_secs_f32(), if foco { "" } else { "  (background)" }); }
            crate::plugins::avisar("fps", &format!("{{\"event\":\"fps\",\"evento\":\"fps\",\"fps\":{:.0}}}", (q - medida.1) as f32 / medida.0.elapsed().as_secs_f32()));
            medida = (std::time::Instant::now(), q, medida.2 + 1) }
        android::poll_once(4, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
        if segundos.is_some_and(|s| t0.elapsed().as_secs() >= s) { encerrar(act, h, &d.files); web::fechar(); web::salvar(); println!("[7] test time is over; {:.0} FPS in the last seconds", (crate::egl::QUADROS.load(std::sync::atomic::Ordering::SeqCst) - marca.0) as f32 / marca.1.elapsed().as_secs_f32()); return }
        // --test-capture: one screenshot and one short video, with nobody at the keyboard
        if ensaio > 0 && pronto { let s = t0.elapsed().as_secs(); match ensaio { 1 if s >= 14 => { ensaio = 2; crate::captura::foto(); crate::captura::alternar_gravacao() } 2 if s >= 20 => { ensaio = 0; crate::captura::alternar_gravacao() } _ => {} } }
        if pronto {
            if let Some(alvo) = meta.as_mut() {
                if let Some(doc) = alvo.receber() {
                    let resultado = n!(&format!("{GL}.nativeInitClientSettings"), class(GL);
                        s(&doc) => R, s("") => R, s("") => R; c_int);
                    match resultado {
                        Some(0) => println!("[fps] target requested: {} FPS (F8 to measure)", alvo.fps),
                        _ => {
                            eprintln!("[fps] nativeInitClientSettings: {resultado:?}; leaving the game in control");
                            meta = None;
                        }
                    }
                }
            }
        }
        // anti-AFK: a harmless key tap every 2 minutes (right Alt), through the same nativePassKeyEvent that real keys use
        if pronto && antiafk && std::time::Instant::now() >= afk_prox { let agora = std::time::Instant::now(); afk_prox = agora + std::time::Duration::from_secs(120);
            let k: unsafe extern "C" fn(P, R, u8, c_int, c_int, u8) = std::mem::transmute(key); k(e, cg, 1, 100, 58, 0); std::thread::sleep(std::time::Duration::from_millis(12)); k(e, cg, 0, 100, 58, 0) }
        if pronto && salvo.elapsed().as_secs() >= 30 { salvo = std::time::Instant::now(); web::salvar(); crate::jogo::salvar() }
        while let Ok(p) = rx.try_recv() { match p {
            Pedido::Teclado(id, t, manual, c) => { if crate::verbose() { eprintln!("[camada] text field active") } janela::editar(None, ""); janela::editar(Some(&c), &t); caixa = Some((id, t, manual, c)) } Pedido::SemTeclado => { caixa = None; janela::editar(None, "") } Pedido::CaixaMudou => caixa_velha = true,
            Pedido::Iniciar => {
                n!(&format!("{NS}.nativeSetDeviceInfo"), class(NS); device() => R; ());
                n!(&format!("{mg}.nativeAppBridgeSetInitParams"), class(mg); init_params() => R; ());
            }
            Pedido::Web(u, t) => web::abrir(&u, &t), Pedido::WebMuda(u, t, v) => web::mudar(u, t, v), Pedido::WebFim => web::fechar(), Pedido::Sessao => web::salvar(),
            Pedido::WebJs(t) => { n!(&format!("{WV}.signalJavascriptCallback"), class(WV); s(&t) => R; ()); }
            Pedido::WebSaiu(id) => if web::saiu_janela(id) { eprintln!("[web] window closed by the user"); bus::publicar(&wv("getProtocolName"), &wv("getHandleWindowCloseId"), "{}") },
            // as on Android: the web window closes, the engine is told, and only then does it get the link
            Pedido::WebLink(id, u) => if web::e_atual(id) { web::fechar(); bus::publicar(&wv("getProtocolName"), &wv("getHandleWindowCloseId"), "{}"); link = Some(u); janela::chamar() },
            Pedido::Copiar(t, avisa) => { janela::copiar(&t); if avisa { crate::ajuda::avisar("copiado", "") } }
            Pedido::Album(p, e) => { n!(&format!("{GL}.nativeImageSavedToAlbumFinished"), class(GL); s(&p) => R, e.is_empty() as u8 => u8, s(&e) => R; ()); }
            // there is no Google store here, and none is imitated: it opens the official page, and the game hears that this purchase wasn't made
            Pedido::Compra(j, p) => { println!("[store] in-app purchases don't exist here: official Robux page in the browser"); crate::ajuda::robux(); n!(&format!("{GL}.nativeInGamePurchaseFinishedV2"), class(GL); 0 => u8, j => i64, s(&p) => R, s("") => R; ()); }
            Pedido::Vibra(m) => bus::resposta("HapticProtocol", m, if m == "GetMotors" { crate::vibra::MOTORES } else { "{\"supportsHaptics\":true}" }), Pedido::Chamar => janela::chamar(), Pedido::Link(u) => { link = Some(u); janela::chamar() } Pedido::Permissao(m, p) => { println!("[permissions] {m} {p:?}"); bus::resposta("PermissionsProtocol", m, &web::permissao(m, &p)) }
            Pedido::Encerrar => { encerrar(act, h, &d.files); web::fechar(); web::salvar(); cedo(boa, &d.data); println!("[7] closed by the launcher"); return }
            Pedido::Fechar => { web::fechar(); web::salvar(); return } Pedido::Reiniciar => {} } }
        // only forwards input after the engine has drawn something
        if !pronto { pronto = crate::egl::QUADROS.load(std::sync::atomic::Ordering::SeqCst) > 0; if pronto { janela::mostrar_cursor(false) } }
        if link.is_some() && PRONTO.load(std::sync::atomic::Ordering::SeqCst) { abrir_link(&link.take().unwrap()) }
        if pronto { for c in controles.ler(foco) { controle(c) } if crate::vibra::quer() { vibrar(&mut controles, &mut vibram, foco) } if let Some(g) = gestos.tempo(std::time::Instant::now()) { gesto(g) } if let Some(f) = fusao.as_mut().filter(|_| foco) { if let Some(m) = f.passo() { movimento(m, f) } } }
        // 10 s of drawing: this Roblox version works (the automatic rollback uses this)
        if !boa && t0.elapsed().as_secs() >= 10 && crate::egl::QUADROS.load(std::sync::atomic::Ordering::SeqCst) > 100 { boa = true; let _ = std::fs::write(format!("{}/versao-boa", d.data), versao()); }
        let trava = pronto && lk != 0 && { let f: unsafe extern "C" fn(P, R) -> u8 = std::mem::transmute(lk); f(e, ci) != 0 };
        let (w, hh) = android::size(); let quer = if !foco { None } else if trava { Some((w / 2, hh / 2, true)) } else { direito.map(|(x, y)| (x, y, false)) };
        if quer != preso { let antes = preso; preso = quer; if antes.is_some() != quer.is_some() { janela::prender(quer.is_some()) } if crate::verbose() { eprintln!("[mouse] {quer:?}") }
            // when the right button is released, the pointer goes back to where it was pressed, as in Roblox on PC
            if let Some((x, y, _)) = quer.or(antes) { janela::levar(x, y); if quer.is_none() { let z = janela::escala(); (mx, my) = (x as f32 / z, y as f32 / z); let f: unsafe extern "C" fn(P, R, f32, f32, f32, f32) = std::mem::transmute(mv); f(e, ci, mx, my, 0.0, 0.0) } } }
        let passo = troca.passo(std::time::Instant::now(), crate::vulkan::cadeia().is_some(), || crate::vulkan::cadeia() == Some(android::size()) && crate::jogo::cena(android::size()));
        if passo == Passo::Seguiu { println!("[window] {}x{} without rebuilding the screen", android::size().0, android::size().1) }
        if matches!(passo, Passo::Avisar | Passo::Refazer) { let (w, hh) = android::size();
            if passo == Passo::Refazer { println!("[window] {w}x{hh}: rebuilding the screen"); n!(&ga("onSurfaceDestroyedNative"), act; h => i64; ()); n!(&ga("onSurfaceCreatedNative"), act; h => i64, surface() => R; ()); }
            n!(&ga("onSurfaceChangedNative"), act; h => i64, surface() => R, 1 => c_int, w => c_int, hh => c_int; ());
            n!(&ga("onContentRectChangedNative"), act; h => i64, 0 => c_int, 0 => c_int, w => c_int, hh => c_int; ()); n!(&ga("onConfigurationChangedNative"), act; h => i64, config() => R; ()); }
        // redraws the text box: its content is lost if the window leaves the screen
        // the field can move or grow after getting focus (the search box opens with an animation); the engine says so and Android reads its place again
        if let Some((_, b, _, c)) = &mut caixa { if caixa_velha || pintado.elapsed().as_millis() >= 250 { let n = n!(&format!("{GL}.nativeGetTextBoxInfo"), cg; ; R).and_then(crate::java::caixa); if let Some(n) = n.filter(|n| n != c && { let (w, h) = android::size(); n.cabe(w, h) }) { janela::editar(None, ""); janela::editar(Some(&n), b); *c = n } } } caixa_velha = false;
        if caixa.is_none() { compondo.clear() } janela::ime(caixa.as_ref().filter(|_| foco).map(|c| &c.3));
        if let Some((_, b, _, c)) = &caixa { if pintado.elapsed().as_millis() >= 250 { pintado = std::time::Instant::now(); janela::editar(Some(c), &format!("{b}{compondo}")) } }
        let z = janela::escala(); for ev in janela::eventos() {
            // without focus, the release event goes to another window: the engine would keep walking or turning the camera
            macro_rules! soltar { () => {{ direito = None; for (scan, k) in std::mem::take(&mut apertado.teclas) { let f: unsafe extern "C" fn(P, R, u8, c_int, c_int, u8) = std::mem::transmute(key); f(e, cg, 0, scan, k, 0) }
                for b in std::mem::take(&mut apertado.botoes) { let f: unsafe extern "C" fn(P, R, f32, f32, u8, c_int) = std::mem::transmute(bt); f(e, ci, mx, my, 0, b) } }} }
            match ev {
                Ev::Close => { encerrar(act, h, &d.files); web::fechar(); web::salvar(); cedo(boa, &d.data); println!("[7] window closed"); return }
                Ev::Size(..) => troca.mudou(std::time::Instant::now()),
                Ev::Focus(on) => { foco = on; (alt, shift) = (false, false); if !on { soltar!() } crate::jogo::FOCO.store(on, std::sync::atomic::Ordering::SeqCst); n!(&ga("onWindowFocusChangedNative"), act; h => i64, on as u8 => u8; ()); }
                Ev::Solta => soltar!(),
                Ev::Cola(t) => if let Some((id, buf, manual, c)) = &mut caixa { if texto(*id, buf, *manual, 0, &t, 0) { caixa = None; janela::editar(None, "") } else { janela::editar(Some(c), buf) } },
                // text being composed only shows in the box; the game gets the finished text
                Ev::Escreve(t) => if let Some((id, buf, manual, c)) = &mut caixa { compondo.clear(); if texto(*id, buf, *manual, 0, &t, 0) { caixa = None; janela::editar(None, "") } else { janela::editar(Some(c), buf) } },
                Ev::Compondo(t) => if let Some((_, buf, _, c)) = &caixa { if compondo != t { compondo = t; janela::editar(Some(c), &format!("{buf}{compondo}")) } },
                Ev::Apaga(n) => if let Some((id, buf, _, c)) = &mut caixa { apagar(buf, n); passa(*id, buf, 0); janela::editar(Some(c), buf) },
                _ if !pronto => {}
                Ev::Move(x, y) => { let f: unsafe extern "C" fn(P, R, f32, f32, f32, f32) = std::mem::transmute(mv); let (x, y) = (x as f32 / z, y as f32 / z);
                    if let Some((ax, ay, centro)) = preso { let (cx, cy) = (ax as f32 / z, ay as f32 / z); if (x, y) != (cx, cy) { if !janela::bruto() { (mx, my) = anda((mx, my), (cx, cy), (x - cx, y - cy), centro, z); f(e, ci, mx, my, x - cx, y - cy) } janela::levar(ax, ay); } }
                    else { f(e, ci, x, y, x - mx, y - my); (mx, my) = (x, y) } }
                // locked pointer: only the movement (Wayland, or raw mouse on X11)
                Ev::Rel(dx, dy) => if let Some((ax, ay, centro)) = preso { let f: unsafe extern "C" fn(P, R, f32, f32, f32, f32) = std::mem::transmute(mv); (mx, my) = anda((mx, my), (ax as f32 / z, ay as f32 / z), (dx, dy), centro, z); f(e, ci, mx, my, dx, dy) },
                Ev::Toque(id, x, y, est) => { let (w, h) = android::size(); n!(&format!("{IN}.nativePassInput"), class(IN); id => c_int, x / z => f32, y / z => f32, est => c_int, (w as f32 / z) as c_int => c_int, (h as f32 / z) as c_int => c_int; ()); for g in gestos.toque(id, x / z, y / z, est, std::time::Instant::now()) { gesto(g) } }
                Ev::Button { down, b, x, y } => match b {
                    4 | 5 => if down { let f: unsafe extern "C" fn(P, R, f32, f32, f32) = std::mem::transmute(wh); f(e, ci, x as f32 / z, y as f32 / z, if b == 4 { 1.0 } else { -1.0 }) },
                    1..=3 => { // Android: 1 = left, 2 = right, 4 = middle; the app passes (button - 1)
                        // turning the camera: without holding the pointer, it left the window and the camera stopped at the edge
                        if b == 3 { direito = down.then_some((x as c_int, y as c_int)) }
                        let (bx, by) = if preso.is_some_and(|p| !p.2) { (mx, my) } else { (x as f32 / z, y as f32 / z) };
                        let f: unsafe extern "C" fn(P, R, f32, f32, u8, c_int) = std::mem::transmute(bt); let b = [0, 3, 1][b as usize - 1]; if apertado.botao(b, down) { f(e, ci, bx, by, down as u8, b) } }
                    _ => {} },
                // released with the code it was pressed with, even if Shift changed or a text box opened in between
                Ev::Key { down: false, base, scan, .. } => { match base { 0xffe9 => alt = false, 0xffe1 | 0xffe2 => shift = false, _ => {} }
                    if let Some(k) = apertado.solta(scan) { let f: unsafe extern "C" fn(P, R, u8, c_int, c_int, u8) = std::mem::transmute(key); f(e, cg, 0, scan, k, 0) } }
                Ev::Key { sym: 0xffc8, down, rep, .. } => if down && !rep { janela::tela_cheia() },
                // Alt+Enter: full screen; F8: overlay; F12: screenshot; Shift+F12: recording
                Ev::Key { sym: 0xff0d, down, rep, .. } if alt => if down && !rep { janela::tela_cheia() },
                Ev::Key { sym: 0xffc5, down, rep, .. } => if down && !rep { crate::painel::alternar() },
                Ev::Key { sym: 0xffc9, down, rep, .. } => if down && !rep { if shift { crate::captura::alternar_gravacao() } else { crate::captura::foto() } },
                Ev::Key { sym, base, scan, rep, text, state, .. } => {
                    match base { 0xffe9 => alt = true, 0xffe1 | 0xffe2 => shift = true, _ => {} }
                    if caixa.is_some() && base == 0x76 && state & 4 != 0 { if !rep { janela::colar() } continue }
                    if let Some((id, buf, manual, c)) = &mut caixa { if texto(*id, buf, *manual, sym, &text, state) { caixa = None; janela::editar(None, "") } else { janela::editar(Some(c), buf) } continue }
                    let k = codigo(base, sym, scan, shift); if k != 0 && apertado.aperta(scan, k) { let f: unsafe extern "C" fn(P, R, u8, c_int, c_int, u8) = std::mem::transmute(key); f(e, cg, 1, scan, k, rep as u8) } }
            }
        }
    }
}
/// Closed by choice before the 10 s, with the game already on screen: the automatic rollback doesn't count it as a failure.
fn cedo(boa: bool, dados: &str) { if !boa && crate::egl::QUADROS.load(std::sync::atomic::Ordering::SeqCst) > 0 { let _ = std::fs::write(format!("{dados}/fechou"), ""); } }
/// What to do after the window changes size.
#[derive(Debug, PartialEq)] enum Passo { Nada, Avisar, Seguiu, Refazer }
/// Dragging the edge produces many sizes: it waits for 250 ms of stillness. With Vulkan the engine rebuilds the image at the new size by itself, so telling it is enough. Taking the surface away and giving it back, as in a screen rotation, makes it shut the graphics card down,
/// recompile the shaders and reload the textures: the screen flickers. That is left for OpenGL, where the engine ignores the notice, and for when it doesn't follow within 1.5 s.
#[derive(Default)] struct Troca { mudou: Option<std::time::Instant>, avisou: Option<std::time::Instant> }
impl Troca {
    fn mudou(&mut self, t: std::time::Instant) { *self = Troca { mudou: Some(t), avisou: None } }
    fn passo(&mut self, agora: std::time::Instant, vulkan: bool, seguiu: impl Fn() -> bool) -> Passo { let passou = |t: std::time::Instant| agora.duration_since(t).as_millis();
        if let Some(t) = self.mudou { if passou(t) < 250 { return Passo::Nada } self.mudou = None; if !vulkan { return Passo::Refazer } self.avisou = Some(agora); return Passo::Avisar }
        let Some(t) = self.avisou else { return Passo::Nada }; let r = if seguiu() { Passo::Seguiu } else if passou(t) >= 1500 { Passo::Refazer } else { return Passo::Nada }; self.avisou = None; r }
}
/// Position told to the engine while the pointer is locked: still at the center, or moving inside the window while the right button is held.
fn anda(m: (f32, f32), a: (f32, f32), d: (f32, f32), centro: bool, z: f32) -> (f32, f32) { if centro { return a } let (w, h) = android::size(); ((m.0 + d.0).clamp(0.0, (w - 1).max(0) as f32 / z), (m.1 + d.1).clamp(0.0, (h - 1).max(0) as f32 / z)) }
/// Removes at least `n` bytes from the end, without splitting a letter.
fn apagar(b: &mut String, n: usize) { let mut f = b.len().saturating_sub(n); while !b.is_char_boundary(f) { f -= 1 } b.truncate(f) }
/// Simple editing of the active text box: the whole content is sent again on each key. Returns true when editing ends.
unsafe fn passa(id: i64, b: &str, fim: u8) { let n = b.encode_utf16().count() as c_int; n!(&format!("{GL}.syncTextboxTextAndCursorPosition2"), class(GL); s(b) => R, n => c_int; ()); n!(&format!("{GL}.nativePassText"), class(GL); id => i64, s(b) => R, fim => u8, n => c_int; ()); }
unsafe fn texto(id: i64, b: &mut String, manual: bool, sym: u32, t: &str, state: u32) -> bool {
    match sym { 0xff08 => { b.pop(); } 0xff0d | 0xff8d => { n!(&format!("{GL}.nativeReturnPressedFromOnScreenKeyboard"), class(GL); id => i64; ()); if !manual { passa(id, b, 1); } return !manual } 0xff1b => { n!(&format!("{GL}.nativeReleaseFocus"), class(GL); id => i64; ()); return true }
        _ if t.is_empty() || state & 4 != 0 => return false, _ => b.push_str(t) }
    passa(id, b, 0); false
}
/// What the engine believes is pressed: keys (physical code, KEYCODE) and mouse buttons.
#[derive(Default)] struct Apertado { teclas: Vec<(c_int, c_int)>, botoes: Vec<c_int> }
impl Apertado {
    /// false: the key is already held with another code (the layout changed in the middle of a repeat).
    fn aperta(&mut self, scan: c_int, k: c_int) -> bool { match self.teclas.iter().find(|t| t.0 == scan) { Some(t) => t.1 == k, None => { self.teclas.push((scan, k)); true } } }
    fn solta(&mut self, scan: c_int) -> Option<c_int> { let i = self.teclas.iter().position(|t| t.0 == scan)?; Some(self.teclas.remove(i).1) }
    /// false: releasing a button the engine already considers released.
    fn botao(&mut self, b: c_int, down: bool) -> bool { let tinha = self.botoes.contains(&b); self.botoes.retain(|x| *x != b); if down { self.botoes.push(b) } down || tinha }
}
/// Key -> Android's KeyEvent.KEYCODE_*. The symbol without Shift is used; where it doesn't exist on Android (Cyrillic, ç, accents), the physical position, as in Roblox on PC.
/// The top-row numbers always go by position, because French keyboards need Shift for them. So does the numeric keypad, except with Num Lock off.
fn codigo(base: u32, sym: u32, scan: c_int, shift: bool) -> c_int {
    let num = match scan { 55 => 155, 71..=73 => scan + 80, 74 => 156, 75..=77 => scan + 73, 78 => 157, 79..=81 => scan + 66, 82 => 144, 83 => 158, 96 => 160, 98 => 154, 117 => 161, 121 => 159, _ => 0 };
    if num != 0 { return if (0xff95..=0xff9f).contains(&sym) && !shift { [122, 21, 19, 22, 20, 92, 93, 123, 149, 124, 112][sym as usize - 0xff95] } else { num } }
    match scan { 2..=10 => return scan + 6, 11 => return 7, _ => {} } match tecla(base) { 0 => {} k => return k }
    match scan { 16..=25 => b"qwertyuiop"[scan as usize - 16] as c_int - 68, 30..=38 => b"asdfghjkl"[scan as usize - 30] as c_int - 68, 44..=50 => b"zxcvbnm"[scan as usize - 44] as c_int - 68,
        12 => 69, 13 => 70, 26 => 71, 27 => 72, 39 => 74, 40 => 75, 41 => 68, 43 | 86 => 73, 51 => 55, 52 => 56, 53 | 89 => 76, _ => 0 } }
/// X11 keysym -> Android's KeyEvent.KEYCODE_*.
pub fn tecla(k: u32) -> c_int { match k {
    0x30..=0x39 => k as c_int - 0x30 + 7, 0x61..=0x7a => k as c_int - 0x61 + 29, 0x41..=0x5a => k as c_int - 0x41 + 29,
    0xff52 => 19, 0xff54 => 20, 0xff51 => 21, 0xff53 => 22, 0x20 => 62, 0xff0d => 66, 0xff8d => 160, 0xff08 => 67, 0xffff => 112, 0xff09 | 0xfe20 => 61, 0xff1b => 111,
    0xffe1 => 59, 0xffe2 => 60, 0xffe3 => 113, 0xffe4 => 114, 0xffe9 => 57, 0xffea | 0xfe03 => 58, 0x2c => 55, 0x2e => 56, 0x2d => 69, 0x3d => 70, 0x5b => 71, 0x5d => 72, 0x5c => 73, 0x3b => 74, 0x27 => 75, 0x2f => 76, 0x60 => 68,
    0xff55 => 92, 0xff56 => 93, 0xff50 => 122, 0xff57 => 123, 0xff63 => 124, 0xffe5 => 115, 0xff7f => 143, 0xff14 => 116, 0xff13 => 121, 0xffbe..=0xffc9 => k as c_int - 0xffbe + 131, _ => 0 } }
#[cfg(test)] mod t { use super::{Passo::*, Troca}; use std::time::{Duration, Instant};
    #[test] fn size_change() { let t = Instant::now(); let em = |ms| t + Duration::from_millis(ms); let mut x = Troca::default(); assert_eq!(x.passo(t, true, || true), Nada);
        // Vulkan: several sizes in a row become a single notice, and the screen isn't rebuilt
        x.mudou(em(0)); x.mudou(em(200)); assert_eq!((x.passo(em(300), true, || false), x.passo(em(450), true, || false), x.passo(em(460), true, || false), x.passo(em(500), true, || true)), (Nada, Avisar, Nada, Seguiu)); assert_eq!(x.passo(em(9000), true, || false), Nada);
        // the engine didn't follow: rebuilds only once
        x.mudou(em(0)); assert_eq!((x.passo(em(250), true, || false), x.passo(em(1700), true, || false), x.passo(em(1750), true, || false), x.passo(em(1800), true, || false)), (Avisar, Nada, Refazer, Nada));
        // a new size in the middle of the wait starts everything over
        x.mudou(em(0)); x.passo(em(250), true, || false); x.mudou(em(1740)); assert_eq!((x.passo(em(1750), true, || true), x.passo(em(1990), true, || false)), (Nada, Avisar));
        // OpenGL: always rebuilds
        x.mudou(em(0)); assert_eq!((x.passo(em(250), false, || true), x.passo(em(260), false, || true)), (Refazer, Nada)); }
    #[test] fn keys() { use super::tecla; assert_eq!((tecla(0x77), tecla(0x57), tecla(0x20), tecla(0xffbe), tecla(0x31)), (51, 51, 62, 131, 8));
        use super::codigo as c; assert_eq!((c(0x31, 0x21, 2, true), c(0x26, 0x26, 2, false), c(0x77, 0x57, 17, true)), (8, 8, 51)); // 1 with Shift, 1 on a French layout, W with Shift
        assert_eq!((c(0x6c3, 0x6c3, 17, false), c(0x6c6, 0x6e6, 30, true), c(0xe7, 0xe7, 39, false), c(0xfe53, 0xfe53, 40, false)), (51, 29, 74, 75)); // Russian, ç and tilde
        assert_eq!((c(0x61, 0x61, 16, false), c(0x2f, 0x2f, 89, false), c(0x2f, 0x3f, 89, true)), (29, 76, 76)); // the French A and the ABNT2 slash
        assert_eq!((c(0xff9c, 0xffb1, 79, false), c(0xff97, 0xff97, 72, false), c(0xff97, 0xff97, 72, true), c(0xff63, 0xff63, 110, false), c(0xffe5, 0xffe5, 58, false)), (145, 19, 152, 124, 115)); } // numeric keypad, Insert and Caps Lock
    #[test] fn deletes_whole_letters() { let mut b = "aé日本".to_string(); super::apagar(&mut b, 3); assert_eq!(b, "aé日"); super::apagar(&mut b, 1); assert_eq!(b, "aé"); super::apagar(&mut b, 99); assert_eq!(b, ""); }
    #[test] fn held_keys() { let mut a = super::Apertado::default(); assert!(a.aperta(2, 8) && a.aperta(2, 8) && !a.aperta(2, 9)); assert_eq!((a.solta(2), a.solta(2)), (Some(8), None));
        assert!(!a.botao(0, false) && a.botao(0, true) && a.botao(0, false) && !a.botao(0, false)); } }
#[allow(unused)] fn _u() { let _ = java::uptime; }
