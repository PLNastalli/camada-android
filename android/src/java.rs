//! Behaviour of the Java/Android/Roblox classes the engine uses.
use crate::{android, jni::{self, *}};
use std::sync::{Mutex, OnceLock, mpsc};
/// Version of the APK in use; the default is for the development apk/ folder.
pub static VERSAO: OnceLock<String> = OnceLock::new();
pub fn versao() -> &'static str { VERSAO.get().map_or("2.750.2046", |v| v) }
pub struct Dirs { pub data: String, pub files: String, pub cache: String, pub ext: String, pub assets: String }
pub static DIRS: OnceLock<Dirs> = OnceLock::new();
/// Requests from the engine to the main thread.
#[derive(Debug)] pub enum Pedido { Iniciar, Encerrar, Teclado(i64, String, bool, crate::janela::Caixa), SemTeclado, CaixaMudou, Web(String, String), WebMuda(Option<String>, Option<String>, Option<bool>), WebJs(String), WebFim, WebSaiu(u32), WebLink(u32, String), Sessao, Reiniciar, Fechar, Link(String), Chamar, Permissao(&'static str, Vec<String>), Vibra(&'static str), /* text; did the person ask to share? */ Copiar(String, bool), /* image and error, empty if it was saved */ Album(String, String), /* player, product */ Compra(i64, String) }
pub static FILA: Mutex<Option<mpsc::Sender<Pedido>>> = Mutex::new(None);
pub fn pede(p: Pedido) { if let Some(f) = &*FILA.lock().unwrap() { let _ = f.send(p); } }
static UNK: Mutex<Option<std::collections::BTreeSet<String>>> = Mutex::new(None);
static STATICS: OnceLock<usize> = OnceLock::new();

pub fn activity() -> usize { static A: OnceLock<usize> = OnceLock::new(); *A.get_or_init(|| fixo(new("com/roblox/client/startup/MainGameActivity", K::Obj))) }
pub fn surface() -> usize { static A: OnceLock<usize> = OnceLock::new(); *A.get_or_init(|| fixo(new("android/view/Surface", K::Obj))) }
pub fn assets() -> usize { static A: OnceLock<usize> = OnceLock::new(); *A.get_or_init(|| fixo(new("android/content/res/AssetManager", K::Obj))) }
fn helper() -> usize { static A: OnceLock<usize> = OnceLock::new(); *A.get_or_init(|| fixo(new("com/roblox/client/startup/NativeHelper", K::Obj))) }
fn st(t: &str) -> V { V::L(s(t)) }
fn mem_mb() -> i64 { std::fs::read_to_string("/proc/meminfo").ok().and_then(|t| t.split_whitespace().nth(1)?.parse::<i64>().ok()).unwrap_or(4 << 20) / 1024 }
/// The device is described as what it is: a Linux PC, not a phone.
pub fn device() -> usize {
    static D: OnceLock<usize> = OnceLock::new();
    *D.get_or_init(|| { let (w, h) = android::size();
        fixo(with("com/roblox/engine/jni/model/DeviceParams", &[("osVersion", st("34")), ("deviceName", st("Linux PC")), ("appVersion", st(versao())), ("country", st(&android::locale().1)), ("manufacturer", st("camada-android")),
            ("deviceTotalMemoryMB", V::I(mem_mb())), ("displayResolution", st(&format!("{w}x{h}"))), ("displayPhysicalWidthPixels", V::I(w as i64)), ("displayPhysicalHeightPixels", V::I(h as i64)), ("networkType", st("WiFi")),
            ("lowMemoryKillerBackgroundAppThreshold", V::I(0)), ("lowMemoryKillerForegroundAppThreshold", V::I(0)), ("memoryClass", V::I(512)), ("largeMemoryClass", V::I(1024)), ("isLowRamDevice", V::I(0)), ("isChrome", V::I(0)),
            ("appBuildVariant", st("googleProdRelease")), ("cpu64Bit", V::I(1)), ("deviceSku", st("")), ("socModel", st("")), ("testDeviceName", st(""))])) })
}
pub fn agent() -> String { let ((w, h), v) = (android::size(), versao()); format!("Mozilla/5.0 ({}MB; {w}x{h}; {w}x{h}; {w}x{h}; camada-android Linux PC; 14) AppleWebKit/537.36 (KHTML, like Gecko)  ROBLOX Android App {v} Tablet Hybrid()  GooglePlayStore RobloxApp/{v} (GlobalDist; GooglePlayStore)", mem_mb()) }
pub fn init_params() -> usize {
    let (w, h) = android::size(); let mm = |p: i32| V::I((p as f32 * 25.4 / 96.0) as i64);
    let pp = with("com/roblox/engine/jni/model/PlatformParams", &[("assetFolderPath", st(&DIRS.get().unwrap().assets)), ("isTouchDevice", V::I(crate::janela::tem_toque() as i64)), ("isMouseDevice", V::I(1)), ("isKeyboardDevice", V::I(1)), ("dpiScale", V::F(crate::janela::escala())), ("viewportWidthMm", mm(w)), ("viewportHeightMm", mm(h))]);
    with("com/roblox/engine/jni/autovalue/InitParams", &[("platformParams", V::L(pp)), ("deviceParams", V::L(device())), ("baseURL", st("https://www.roblox.com")), ("userAgent", st(&agent())), ("isTablet", V::I(1)), ("isPotato", V::I(0)), ("isVrDevice", V::I(0)), ("vrContext", V::L(0)), ("pioneerPlaceId", V::I(0)), ("buildVariant", st("googleProdRelease"))])
}
pub fn config() -> usize {
    let (w, h) = android::size(); let (l, c) = android::locale();
    let loc = with("java/util/Locale", &[("language", st(&l)), ("country", st(&c))]);
    with("android/content/res/Configuration", &[("colorMode", V::I(5)), ("densityDpi", V::I((160.0 * crate::janela::escala()) as i64)), ("fontScale", V::F(1.0)), ("fontWeightAdjustment", V::I(0)), ("hardKeyboardHidden", V::I(1)), ("keyboard", V::I(2)), ("keyboardHidden", V::I(1)), ("mcc", V::I(0)), ("mnc", V::I(0)),
        ("navigation", V::I(1)), ("navigationHidden", V::I(2)), ("orientation", V::I(2)), ("screenHeightDp", V::I((h as f32 / crate::janela::escala()) as i64)), ("screenLayout", V::I(0x264)), ("screenWidthDp", V::I((w as f32 / crate::janela::escala()) as i64)), ("smallestScreenWidthDp", V::I((w.min(h) as f32 / crate::janela::escala()) as i64)), ("touchscreen", V::I(if crate::janela::tem_toque() { 3 } else { 1 })), ("uiMode", V::I(0x21)), ("locale", V::L(loc))])
}
fn file(p: &str) -> V { V::L(with("java/io/File", &[("path", st(p))])) }

pub fn alloc(c: &str) -> usize { new(c, match c { "java/util/ArrayList" | "java/util/LinkedList" => K::Arr(vec![]), "java/util/HashMap" | "java/util/LinkedHashMap" => K::Map(vec![]), _ => K::Obj }) }
pub fn construct(c: &str, m: &M, a: &[V]) -> usize {
    if crate::verbose() { eprintln!("[java] new {c}{} ({})", m.sig, a.iter().map(|v| show(*v)).collect::<Vec<_>>().join(", ")); }
    if c == "java/lang/String" { if let (Some(o), "([BLjava/lang/String;)V" | "([B)V") = (a.first().and_then(|v| obj(v.l())), m.sig.as_str()) { if let K::Prim(b, _) = &*o.k.lock().unwrap() { return s(&String::from_utf8_lossy(b)) } } }
    let o = alloc(c); let ob = obj(o).unwrap();
    if c == crate::app::WA { unsafe { crate::app::voz(o, a.first().map_or(0, |v| v.i())) } }
    if let ("java/lang/Integer" | "java/lang/Long" | "java/lang/Double" | "java/lang/Float" | "java/lang/Boolean", Some(v)) = (c, a.first()) { poe(ob, "value", *v); }
    for (i, v) in a.iter().enumerate() { poe(ob, &format!("arg{i}"), *v) }
    if c.ends_with("model/NativeTextBoxInfo") { for (n, v) in ["x", "y", "width", "height", "fontSize"].iter().zip(a) { poe(ob, n, *v) } }
    o
}
pub fn field(o: usize, m: &M) -> Option<V> {
    let k = (m.class.as_str(), m.name.as_str());
    match k {
        ("android/os/Build$VERSION", "SDK_INT") => return Some(V::I(34)),
        ("android/os/Build$VERSION", "RELEASE") => return Some(st("14")),
        ("android/os/Build", "MANUFACTURER" | "BRAND") => return Some(st("camada-android")),
        ("android/os/Build", _) if m.sig == "Ljava/lang/String;" => return Some(st("Linux PC")),
        _ => {} }
    desconhecido(&format!("field {}.{}:{} (on {})", m.class, m.name, m.sig, cname(o))); None
}
fn desconhecido(t: &str) { let mut u = UNK.lock().unwrap(); let u = u.get_or_insert_default(); if !u.contains(t) { u.insert(t.into()); eprintln!("[java] no answer of its own: {t}") } }

pub fn call(o: usize, m: &M, a: &[V]) -> Option<V> {
    let r = call2(o, m, a);
    if crate::verbose() && !m.name.contains("TextBox") { eprintln!("[java] {}.{}({}) -> {}", m.class, m.name, a.iter().map(|v| show(*v)).collect::<Vec<_>>().join(", "), r.map(show).unwrap_or("?".into())); }
    if r.is_none() { desconhecido(&format!("{}.{}{}", m.class, m.name, m.sig)); if m.sig.ends_with(")Ljava/lang/String;") { return Some(st("")) }
        // object without an answer of its own: returns an empty object of that class (always the same one per method)
        if let Some(c) = m.sig.rsplit_once(")L").map(|x| x.1.trim_end_matches(';')) { static G: Mutex<Option<std::collections::HashMap<String, usize>>> = Mutex::new(None);
            return Some(V::L(*G.lock().unwrap().get_or_insert_default().entry(format!("{}.{}{}", m.class, m.name, m.sig)).or_insert_with(|| fixo(alloc(if c == "java/util/List" { "java/util/ArrayList" } else if c == "java/util/Map" { "java/util/HashMap" } else { c }))))) } }
    r
}
fn call2(o: usize, m: &M, a: &[V]) -> Option<V> {
    let ok = Some(V::I(0)); let nil = Some(V::L(0));
    let arg = |i: usize| a.get(i).copied().unwrap_or(V::L(0)); let t = |i: usize| text(arg(i).l()).unwrap_or_default();
    let d = DIRS.get();
    if let Some(p) = classe(o).strip_prefix("camada/Vibra").and_then(|p| crate::vibra::PEDIDOS.into_iter().find(|x| *x == p)).filter(|_| m.name == "run") { if p == "SupportsHaptics" || p == "GetMotors" { pede(Pedido::Vibra(p)) } else { crate::vibra::mensagem(p, &t(0)) } return if m.ret == b'V' { ok } else { Some(st("")) } }
    if let Some(p) = classe(o).strip_prefix("camada/Partilha").filter(|_| m.name == "run") { crate::partilha::mensagem(p, &t(0)); return if m.ret == b'V' { ok } else { Some(st("")) } }
    if m.name == "run" && classe(o).starts_with("camada/") { return crate::web::mensagem(classe(o), arg(0).l()).map(|t| if m.ret == b'V' { V::I(0) } else { st(&t) }) }
    if m.name == "onSetCookie" { crate::web::cookies(arg(0).l(), arg(1).l()); return ok }
    // generic objects: AutoValue getters read the field of the same name
    if a.is_empty() && !m.st { if let Some(v) = obj(o).and_then(|x| x.f.lock().unwrap().get(&m.name).copied()) { return Some(v) } }
    // context getters work for any Context/Activity
    if !m.st { match m.name.as_str() {
        "getClassLoader" => return Some(V::L(new("java/lang/ClassLoader", K::Obj))),
        "getApplicationContext" | "getApplication" | "getBaseContext" => return Some(V::L(activity())),
        "getAssets" => return Some(V::L(assets())),
        "getPackageName" => return Some(st("com.roblox.client")),
        "getFilesDir" => return Some(file(&d?.files)), "getCacheDir" => return Some(file(&d?.cache)), "getExternalFilesDir" => return Some(file(&d?.ext)), "getDataDir" => return Some(file(&d?.data)),
        "getAbsolutePath" | "getPath" | "toString" if classe(o) == "java/io/File" => return obj(o)?.f.lock().unwrap().get("path").copied(),
        "hashCode" => return Some(V::I(o as i32 as i64)), "equals" => return Some(V::I((o == arg(0).l() || (text(o).is_some() && text(o) == text(arg(0).l()))) as i64)),
        "getClass" => return Some(V::L(class(&cname(o)))),
        _ => {} } }
    match (m.class.as_str(), m.name.as_str()) {
        (crate::app::WA, "init" | "isCommunicationModeEnabled") | ("org/webrtc/voiceengine/AppAudioManagerBase", "hasInstance") => return Some(V::I(1)),
        (crate::app::WA, "dispose" | "isDeviceBlacklistedForOpenSLESUsage") | ("org/webrtc/voiceengine/AppAudioManagerBase", "startCommunication" | "stopCommunication" | "setCommunicationMute" | "dispose") => return ok,
        ("java/lang/ClassLoader" | "dalvik/system/BaseDexClassLoader", "loadClass" | "findClass") => return Some(V::L(class(&t(0)))),
        ("java/lang/Class", "getName" | "getCanonicalName") => return Some(st(&cname(o).replace('/', "."))),
        ("java/lang/Class", "getSimpleName") => return Some(st(cname(o).rsplit('/').next()?)),
        ("java/lang/Class", "getClassLoader") => return Some(V::L(new("java/lang/ClassLoader", K::Obj))),
        ("java/lang/Class", "forName") => return Some(V::L(class(&t(0)))),
        ("java/lang/String", "getBytes") => return Some(V::L(bytes(text(o)?.as_bytes()))),
        ("java/lang/String", "length") => return Some(V::I(text(o)?.encode_utf16().count() as i64)),
        ("java/lang/Integer" | "java/lang/Long" | "java/lang/Double" | "java/lang/Float" | "java/lang/Boolean" | "java/lang/Number", n) => {
            if n == "valueOf" { return Some(V::L(with(&m.class, &[("value", arg(0))]))) }
            if n.ends_with("Value") { return obj(o)?.f.lock().unwrap().get("value").copied() } }
        ("android/content/res/Configuration", "getLocales") => return Some(V::L(new("android/os/LocaleList", K::Arr(vec![obj(o)?.f.lock().unwrap().get("locale").copied()?.l()])))),
        ("android/content/res/Resources", "getConfiguration") => return Some(V::L(config())),
        ("android/content/res/Resources", "getDisplayMetrics") => { let (w, h) = android::size(); return Some(V::L(with("android/util/DisplayMetrics", &[("density", V::F(crate::janela::escala())), ("scaledDensity", V::F(crate::janela::escala())), ("densityDpi", V::I((160.0 * crate::janela::escala()) as i64)), ("widthPixels", V::I(w as i64)), ("heightPixels", V::I(h as i64)), ("xdpi", V::F(96.0)), ("ydpi", V::F(96.0))]))) }
        ("org/fmod/AudioDevice", "init") => return Some(V::I(crate::sles::trilha_abrir(o, arg(0).i(), arg(1).i()) as i64)),
        ("org/fmod/AudioDevice", "write") => { crate::sles::trilha_tocar(o, arg(0).l(), arg(1).i()); return ok }
        ("org/fmod/AudioDevice", "close") => { crate::sles::trilha_fechar(o); return ok }
        ("org/fmod/FMOD", n) => match n { "checkInit" => return Some(V::I(1)), "getAssetManager" => return Some(V::L(assets())), "getOutputSampleRate" => return Some(V::I(48000)), "getOutputBlockSize" => return Some(V::I(1024)),
            // low latency = OpenSL ES output, the only one offered here where FMOD also records: without it voice chat finds no microphone. CAMADA_AUDIO=audiotrack goes back to the old output, playback only
            "supportsLowLatency" | "lowLatencyFlag" => return Some(V::I(!std::env::var("CAMADA_AUDIO").is_ok_and(|v| v.eq_ignore_ascii_case("audiotrack")) as i64)),
            "supportsAAudio" | "proAudioFlag" | "isBluetoothOn" => return ok, _ => {} },
        ("com/roblox/platform/util/DeviceUtils", "getScreenPhysicalSizeInMillimeters") => { let (w, h) = android::size(); return Some(V::L(with("android/graphics/Point", &[("x", V::I((w as f32 * 25.4 / 96.0) as i64)), ("y", V::I((h as f32 * 25.4 / 96.0) as i64))]))) }
        ("com/roblox/client/LocalStorageManager", "getAllocatableBytes") => return Some(V::I(livre(&DIRS.get().map_or("/".into(), |d| d.files.clone())))),
        ("java/util/Locale", "getScript" | "getVariant") => return Some(st("")),
        ("java/util/Locale", "getDefault") => { let (l, c) = android::locale(); return Some(V::L(with("java/util/Locale", &[("language", st(&l)), ("country", st(&c))]))) }
        ("java/util/Locale", "getLanguage") => return Some(st(&android::locale().0)), ("java/util/Locale", "getCountry") => return Some(st(&android::locale().1)),
        ("java/util/Locale", "toLanguageTag") => { let (l, c) = android::locale(); return Some(st(&format!("{l}-{c}"))) }
        ("java/lang/System", "currentTimeMillis") => return Some(V::I(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64)),
        ("android/os/SystemClock", "elapsedRealtime" | "uptimeMillis") | ("com/roblox/universalapp/logging/LoggingProtocol", "getProcessTimestamp") => return Some(V::I(uptime())),
        ("com/roblox/engine/jni/NativeGLJavaInterface", n) => return gl_java(n, a, &t),
        ("com/roblox/engine/jni/user/NativeUserJavaInterface", n) => return Some(match n { "getUserId" => V::I(crate::web::usuario().get("userId").n().unwrap_or(-1)), "getUsername" => st(crate::web::usuario().get("username").t()), "getDisplayName" => st(crate::web::usuario().get("displayName").t()), "getTheme" => st("dark"), "getIsUnder13" => V::I(crate::web::menor_de_13(&crate::web::usuario()) as i64), "getHasRobloxSubscription" | "getMembershipType" => V::I(0), _ => st("") }),
        ("com/roblox/engine/jni/locale/NativeLocaleJavaInterface", _) => { let (l, c) = android::locale(); return Some(st(&format!("{l}_{c}").to_lowercase())) }
        ("com/roblox/client/startup/MainGameActivity" | "com/google/androidgamesdk/GameActivity", n) => match n {
            "getNativeHelper" => return Some(V::L(helper())), "bootstrapTheApp" => { pede(Pedido::Iniciar); return ok } "syncCookiesFromEngine" => { pede(Pedido::Sessao); return ok } "requestOrientationAsDefault" | "setWindowFlags" | "setImeEditorInfoFields" | "setImeEditorInfo" => return ok,
            "getWindowInsets" | "getWaterfallInsets" => return nil, "getAppUpgradeKey" => return Some(st("")),
            "openWebActivity" => { pede(Pedido::Web(t(0), t(1))); return ok } "showLeaveAppPrompt" | "finish" => { pede(Pedido::Fechar); return ok }
            _ => {} },
        ("com/roblox/client/startup/NativeHelper", n) => return helper_call(n, a, &t),
        _ => {}
    }
    // collections
    if let Some(x) = obj(o) { let mut k = x.k.lock().unwrap(); match (&mut *k, m.name.as_str()) {
        (K::Arr(v), "size") => return Some(V::I(v.len() as i64)), (K::Arr(v), "isEmpty") => return Some(V::I(v.is_empty() as i64)),
        (K::Arr(v), "get") => return Some(V::L(v.get(arg(0).i() as usize).copied().unwrap_or(0))),
        (K::Arr(v), "add") => { segura(arg(0).l()); v.push(arg(0).l()); return Some(V::I(1)) }
        (K::Arr(v), "toArray") => return Some(V::L(new("[Ljava/lang/Object;", K::Arr(v.clone())))),
        (K::Arr(v), "iterator") => { let l = v.clone(); return Some(V::L({ let i = new("java/util/Iterator", K::Arr(l)); obj(i)?.f.lock().unwrap().insert("#".into(), V::I(0)); i })) }
        (K::Arr(v), "hasNext") => return Some(V::I((x.f.lock().unwrap().get("#")?.i() < v.len() as i64) as i64)),
        (K::Arr(v), "next") => { let mut f = x.f.lock().unwrap(); let i = f.get("#")?.i(); f.insert("#".into(), V::I(i + 1)); return Some(V::L(v.get(i as usize).copied().unwrap_or(0))) }
        (K::Map(v), "size") => return Some(V::I(v.len() as i64)),
        (K::Map(v), "put") => { let kt = text(arg(0).l()); if let Some(e) = v.iter_mut().find(|e| e.0 == arg(0).l() || (kt.is_some() && text(e.0) == kt)) { let old = e.1; segura(arg(1).l()); e.1 = arg(1).l(); solta(old); return Some(V::L(old)) } segura(arg(0).l()); segura(arg(1).l()); v.push((arg(0).l(), arg(1).l())); return nil }
        (K::Map(v), "get") => { let kt = text(arg(0).l()); return Some(V::L(v.iter().find(|e| e.0 == arg(0).l() || (kt.is_some() && text(e.0) == kt)).map(|e| e.1).unwrap_or(0))) }
        (K::Map(v), "entrySet") => return Some(V::L(new("java/util/HashSet", K::Arr(v.iter().map(|(a, b)| with("java/util/Map$Entry", &[("getKey", V::L(*a)), ("getValue", V::L(*b))])).collect())))),
        (K::Map(v), "keySet") => return Some(V::L(new("java/util/HashSet", K::Arr(v.iter().map(|e| e.0).collect())))),
        _ => {} } }
    #[cfg(test)] if m.name == "eco" { return Some(V::F(a.iter().map(|v| match v { V::I(i) => *i as f32, V::F(f) => *f, V::D(d) => *d as f32, _ => 0. }).sum())) }
    None
}
/// Real free space for non-administrators, in bytes.
fn livre(p: &str) -> i64 { extern "C" { fn statvfs(p: *const std::ffi::c_char, o: *mut [u64; 16]) -> std::ffi::c_int; } let mut o = [0u64; 16]; let Ok(c) = std::ffi::CString::new(p) else { return 0 }; if unsafe { statvfs(c.as_ptr(), &mut o) } != 0 { return 8 << 30 } (o[1] as i64).saturating_mul(o[4] as i64) }
/// CLOCK_BOOTTIME, in milliseconds. /proc/uptime gives the same value, but in steps of 10 ms.
pub fn uptime() -> i64 { extern "C" { fn clock_gettime(c: std::ffi::c_int, t: *mut [i64; 2]) -> std::ffi::c_int; } let mut t = [0; 2]; unsafe { clock_gettime(7, &mut t); } t[0] * 1000 + t[1] / 1_000_000 }
fn gl_java(n: &str, a: &[V], t: &dyn Fn(usize) -> String) -> Option<V> {
    let ok = Some(V::I(0));
    match n {
        "getDeviceStaticParams" => Some(V::L(device())),
        "getImplementation" => Some(V::L(*STATICS.get_or_init(|| fixo(new("com/roblox/engine/jni/EngineJavaCallback2", K::Obj))))),
        "showKeyboard" => { pede(teclado(a)); ok } "hideKeyboard" => { pede(Pedido::SemTeclado); ok } "onLuaTextBoxPropertyChangedCallback" => { pede(Pedido::CaixaMudou); ok }
        "openNativeOverlay" => { pede(Pedido::Web(t(1), t(0))); ok }
        "exitGameWithError" => { eprintln!("[engine] left the game with error {}", a.first()?.i()); ok }
        // the app's Robux button; on Android the store is a page, here it opens in the browser
        "onDataModelNotificationCallback" if t(0) == "PURCHASE_ROBUX" => { println!("[store] official Robux page in the browser"); crate::ajuda::robux(); ok }
        "onAppBridgeNotification" | "onDataModelNotificationCallback" => { eprintln!("[engine] {n}: {} {}", t(0), t(1).chars().take(200).collect::<String>()); ok }
        "gameLoadedCallback" => { crate::vibra::REPETIR.store(true, std::sync::atomic::Ordering::SeqCst); ok } "gameDidLeave" => { crate::vibra::parar(); ok }
        "getWebViewUserAgent" | "getMobileAdvertisingId" | "listenToMotionEvents" | "onLuaTextBoxChangedCallback" | "screenOrientationChanged" | "onExtendedAnalyticsRecvCallback" | "onAppShellReloadNeeded" => ok,
        "saveImageToAlbum" => { crate::partilha::album(t(0)); ok }
        n if n.starts_with("promptNativePurchase") => { pede(Pedido::Compra(a.first()?.i(), t(1))); ok }
        _ => None,
    }
}
/// Place and look of a NativeTextBoxInfo. The longest constructor has the field's inner margins in its last four arguments.
pub fn caixa(o: usize) -> Option<crate::janela::Caixa> {
    let f = obj(o)?.f.lock().unwrap(); let n = |i: usize| match f.get(&format!("arg{i}")) { Some(V::F(x)) => *x as f64, Some(v) => v.i() as f64, None => 0.0 };
    let z = crate::janela::escala() as f64; let (esq, cima, dir, baixo) = (n(15).max(0.0), n(16).max(0.0), n(17).max(0.0), n(18).max(0.0));
    // types 5 and 9: password and new password; the eye changes them to 6 and 10
    Some(crate::janela::Caixa { x: ((n(0) + esq) * z) as i32, y: ((n(1) + cima) * z) as i32, w: ((n(2) - esq - dir) * z) as i32, h: ((n(3) - cima - baixo) * z) as i32, fonte: n(4) * z, cor: n(8) as i64 as u32, senha: matches!(n(10) as i32, 5 | 9) })
}
/// (id, show, current text in bytes, NativeTextBoxInfo)
fn teclado(a: &[V]) -> Pedido {
    let t = a.iter().find_map(|v| obj(v.l()).and_then(|o| if let K::Prim(b, 1) = &*o.k.lock().unwrap() { Some(String::from_utf8_lossy(b).trim_end_matches('\0').to_string()) } else { None })).unwrap_or_default();
    let manual = a.last().and_then(|v| obj(v.l())).and_then(|o| o.f.lock().unwrap().get("arg12").map(|v| v.i() != 0)).unwrap_or(false);
    let c = a.last().and_then(|v| caixa(v.l())).unwrap_or_default();
    Pedido::Teclado(a.first().map_or(0, |v| v.i()), t, manual, c)
}
fn helper_call(n: &str, a: &[V], t: &dyn Fn(usize) -> String) -> Option<V> {
    let ok = Some(V::I(0));
    match n {
        "gameActivity_getShellFlagKeys" => return Some(V::L(new("[Ljava/lang/String;", K::Arr(vec![])))),
        "gameActivity_showKeyboard" => pede(teclado(a)), "gameActivity_onLuaTextBoxChanged" => return ok, "gameActivity_onLuaTextBoxPropertyChanged" => pede(Pedido::CaixaMudou), "gameActivity_onDidLogInReceived" | "gameActivity_onDidSignUp" => { crate::web::entrou(&t(0)); pede(Pedido::Sessao); return ok } "gameActivity_onDidLogOutReceived" => { crate::web::saiu(); return ok } "gameActivity_hideKeyboard" => pede(Pedido::SemTeclado),
        "gameActivity_onRestartLuaApp" => pede(Pedido::Reiniciar),
        // real screens; before them (account router, startup) a link would be lost
        "gameActivity_onAppReady" => if !matches!(crate::jni::text(a.first().map_or(0, |v| v.l())).as_deref(), None | Some("PlatformAccountRouter" | "Startup")) { crate::app::PRONTO.store(true, std::sync::atomic::Ordering::SeqCst) },
        _ if n.starts_with("gameActivity_") => {} _ => return None }
    eprintln!("[engine] {} {}", &n[13..], a.iter().map(|v| show(*v)).collect::<Vec<_>>().join(", ")); let _ = t; let _ = jni::class; ok
}

#[cfg(test)] mod voz { use super::*; use crate::c::*;
    static VISTO: Mutex<Vec<i64>> = Mutex::new(vec![]);
    #[allow(clippy::too_many_arguments)] unsafe extern "C" fn guarda(_: P, _: usize, sr: c_int, sai: c_int, ent: c_int, a: u8, b: u8, c: u8, d: u8, e: u8, f: u8, g: u8, bs: c_int, be: c_int, p: i64) { *VISTO.lock().unwrap() = vec![sr as i64, sai as i64, ent as i64, (a | b | c | d | e | f | g) as i64, bs as i64, be as i64, p]; }
    /// Joining a game with voice chat: the constructor gives the engine the audio format and init() answers that it worked (with false the engine quits).
    #[test] fn voice_chat() { unsafe { jni::init() } let wa = crate::app::WA; jni::NATIVES.lock().unwrap().get_or_insert_default().insert(format!("{wa}.nativeCacheAudioParameters"), guarda as *const () as usize);
        let m = |n: &str, s: &str| M { class: wa.into(), name: n.into(), sig: s.into(), st: false, args: vec![], ret: b'Z' }; let o = construct(wa, &m("<init>", "(J)V"), &[V::I(0x1234_5678_9abc)]);
        assert_eq!(*VISTO.lock().unwrap(), [48000, 1, 1, 0, 480, 480, 0x1234_5678_9abc]); assert_eq!(call(o, &m("init", "()Z"), &[]).unwrap().i(), 1); assert_eq!(call(o, &m("isDeviceBlacklistedForOpenSLESUsage", "()Z"), &[]).unwrap().i(), 0); } }
