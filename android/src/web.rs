//! Session (cookies and user) and web windows. The page runs in a separate process (this same program with --webview), with WebKitGTK.
use crate::{c::*, java::{self, Pedido}, jni::{obj, new, text, K}};
use std::{io::{BufRead, Write}, sync::Mutex};

// ---- JSON
#[derive(Debug, PartialEq, Clone)] pub enum J { Nada, B(bool), N(f64), T(String), L(Vec<J>), O(Vec<(String, J)>) }
impl J {
    pub fn get(&self, k: &str) -> &J { if let J::O(v) = self { if let Some(e) = v.iter().find(|e| e.0 == k) { return &e.1 } } &J::Nada }
    pub fn t(&self) -> &str { if let J::T(t) = self { t } else { "" } }
    pub fn n(&self) -> Option<i64> { match self { J::N(n) => Some(*n as i64), J::T(t) => t.parse().ok(), _ => None } }
}
pub fn json(t: &str) -> J { let c: Vec<char> = t.chars().collect(); let mut i = 0; valor(&c, &mut i, 0).unwrap_or(J::Nada) }
fn esp(c: &[char], i: &mut usize) { while c.get(*i).is_some_and(|x| x.is_whitespace()) { *i += 1 } }
fn valor(c: &[char], i: &mut usize, prof: u32) -> Option<J> {
    if prof > 64 { return None } esp(c, i);
    match c.get(*i)? {
        '"' => Some(J::T(texto(c, i)?)),
        '{' => { *i += 1; let mut v = vec![]; loop { esp(c, i); match c.get(*i)? { '}' => { *i += 1; return Some(J::O(v)) } ',' => *i += 1, _ => { let k = texto(c, i)?; esp(c, i); if *c.get(*i)? != ':' { return None } *i += 1; v.push((k, valor(c, i, prof + 1)?)) } } } }
        '[' => { *i += 1; let mut v = vec![]; loop { esp(c, i); match c.get(*i)? { ']' => { *i += 1; return Some(J::L(v)) } ',' => *i += 1, _ => v.push(valor(c, i, prof + 1)?) } } }
        _ => { let a = *i; while c.get(*i).is_some_and(|x| x.is_alphanumeric() || "+-.".contains(*x)) { *i += 1 } match c[a..*i].iter().collect::<String>().as_str() { "true" => Some(J::B(true)), "false" => Some(J::B(false)), "null" => Some(J::Nada), n => n.parse().ok().map(J::N) } }
    }
}
fn texto(c: &[char], i: &mut usize) -> Option<String> {
    if *c.get(*i)? != '"' { return None } *i += 1; let mut u: Vec<u16> = vec![]; let mut b = [0; 2];
    loop { let x = *c.get(*i)?; *i += 1; match x { '"' => return Some(String::from_utf16_lossy(&u)),
        '\\' => { let e = *c.get(*i)?; *i += 1; match e { 'n' => u.push(10), 't' => u.push(9), 'r' => u.push(13), 'b' => u.push(8), 'f' => u.push(12),
            'u' => { u.push(u16::from_str_radix(&c.get(*i..*i + 4)?.iter().collect::<String>(), 16).ok()?); *i += 4 } e => u.extend_from_slice(e.encode_utf16(&mut b)) } }
        x => u.extend_from_slice(x.encode_utf16(&mut b)) } }
}

// ---- session
const DOM: &str = "https://www.roblox.com";
fn arq(n: &str) -> String { format!("{}/{n}", java::DIRS.get().unwrap().data) }
/// Written with owner-only permission: it holds the user's session.
fn grava(n: &str, t: &[u8]) {
    use std::os::unix::fs::OpenOptionsExt; let tmp = arq(&format!("{n}.novo"));
    let r = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&tmp).and_then(|mut f| f.write_all(t)).and_then(|_| std::fs::rename(&tmp, arq(n)));
    if let Err(e) = r { eprintln!("[session] couldn't save {n}: {e}") }
}
/// The engine's Netscape format ("domain\tT\tpath\tT\texpiry\tname\tvalue; ...") -> "name=value; ...".
pub fn netscape(t: &str) -> String {
    t.split(';').filter_map(|c| { let p: Vec<&str> = c.trim().split('\t').collect(); (matches!(p.len(), 6 | 7) && p[0].trim_start_matches("#HttpOnly_").ends_with("roblox.com")).then(|| format!("{}={}", p[5], p.get(6).unwrap_or(&""))) }).collect::<Vec<_>>().join("; ")
}
pub unsafe fn restaurar() { let d = std::fs::read(arq("cookies")).unwrap_or_default(); let c = crate::chaveiro::abrir(&d).unwrap_or_else(|| { println!("[session] without the key from the keyring; you will have to log in again"); String::new() }); crate::app::cookies_set(DOM, c.trim()); }
pub unsafe fn salvar() { static U: Mutex<String> = Mutex::new(String::new()); let c = netscape(&crate::app::cookies_get(DOM)); let mut u = U.lock().unwrap(); if !c.is_empty() && *u != c { if let Some(f) = crate::chaveiro::fechar(&c) { grava("cookies", &f); *u = c; } } }
static USUARIO: Mutex<Option<J>> = Mutex::new(None);
pub fn usuario() -> J { USUARIO.lock().unwrap().get_or_insert_with(|| std::fs::read_to_string(arq("usuario.json")).map(|t| json(&t)).unwrap_or(J::Nada)).clone() }
/// Only what the login itself reported; without it, the engine gets "no", as before.
pub fn menor_de_13(j: &J) -> bool { ["isUnder13", "IsUnder13", "under13"].iter().any(|k| matches!(j.get(k), J::B(true)) || j.get(k).t() == "true") }
pub fn entrou(t: &str) { let j = json(t); if j.get("userId").n().is_some() { eprintln!("[session] signed in"); if usuario().get("userId").n() != j.get("userId").n() { esquecer_cache(&arq("")) } grava("usuario.json", t.as_bytes()); *USUARIO.lock().unwrap() = Some(j); } else { eprintln!("[session] sign-in notice without userId") } }
/// Files from the website, kept so that pages open quickly. They belong to a single account: they go away when it signs out or changes.
pub fn esquecer_cache(dados: &str) { let _ = std::fs::remove_dir_all(format!("{dados}/cache-web")); }
pub fn saiu() { eprintln!("[session] signed out"); esquecer_cache(&arq("")); for n in ["usuario.json", "cookies"] { let _ = std::fs::remove_file(arq(n)); } *USUARIO.lock().unwrap() = Some(J::Nada); }

// ---- message bus (the app's side)
struct Ids { url: String, titulo: String, visivel: String, ok: String }
static IDS: Mutex<Option<Ids>> = Mutex::new(None);
pub unsafe fn iniciar() {
    use crate::app::{bus, wv}; let p = wv("getProtocolName"); if p.is_empty() { return }
    *IDS.lock().unwrap() = Some(Ids { url: wv("getUrlKey"), titulo: wv("getTitleKey"), visivel: wv("getIsVisibleKey"), ok: wv("getAvailableKey") });
    bus::responder(&p, &wv("getIsAvailableId"), new("camada/WebDisponivel", K::Obj));
    for (id, c) in [("getOpenWindowId", "camada/WebAbrir"), ("getMutateWindowId", "camada/WebMudar"), ("getCloseWindowId", "camada/WebFechar")] { bus::assinar(&p, &wv(id), new(c, K::Obj)); }
    for m in PERM { bus::pedidos("PermissionsProtocol", m, new(&format!("camada/Perm{m}"), K::Obj)); }
    bus::pronto(); eprintln!("[web] web window protocol registered");
}
const PERM: [&str; 5] = ["PermissionsRequest", "HasPermissions", "SupportsPermissions", "ShouldShowPermissionUpsell", "ShouldShowRequestPermissionRationale"];
/// Answers to Android's permission requests. Microphone: yes, unless CAMADA_MICROFONE=0. Camera, contacts and notifications don't exist here.
pub fn permissao(m: &str, p: &[String]) -> String {
    let lista = |v: &[&String]| v.iter().map(|x| format!("\"{}\"", x.replace(['"', '\\'], ""))).collect::<Vec<_>>().join(",");
    match m { "SupportsPermissions" => "{\"permissions\":[\"MICROPHONE_ACCESS\",\"LOCAL_NETWORK\",\"WRITE_MEDIA_STORAGE\"]}".into(), "PermissionsRequest" | "HasPermissions" => {
        let falta: Vec<&String> = p.iter().filter(|x| !match x.as_str() { "MICROPHONE_ACCESS" => crate::sles::microfone(), "LOCAL_NETWORK" | "WRITE_MEDIA_STORAGE" => true, _ => false }).collect();
        format!("{{\"status\":\"{}\",\"missingPermissions\":[{}]}}", if falta.is_empty() { "AUTHORIZED" } else { "DENIED" }, lista(&falta)) }
        _ => "{\"upsellStatus\":\"HIDE\",\"hiddenUpsellPermissions\":[]}".into() }
}
/// Messages from the engine; arrive on any thread.
pub fn mensagem(classe: &str, dados: usize) -> Option<String> {
    if let Some(m) = classe.strip_prefix("camada/Perm").and_then(|m| PERM.into_iter().find(|x| *x == m)) { let v = match json(&text(dados).unwrap_or_default()).get("permissions") { J::L(v) => v.iter().map(|x| x.t().to_string()).collect(), _ => vec![] }; java::pede(Pedido::Permissao(m, v)); return Some(String::new()) }
    let g = IDS.lock().unwrap(); let i = g.as_ref()?; let j = json(&text(dados).unwrap_or_default());
    match classe { "camada/WebDisponivel" => return Some(format!("{{\"{}\":true}}", i.ok)),
        // changing only shows, hides or renames the window: reloading the page would ruin a verification in progress
        "camada/WebMudar" => { let t = |k: &str| match j.get(k) { J::T(t) if !t.is_empty() => Some(t.clone()), _ => None }; java::pede(Pedido::WebMuda(t(&i.url), t(&i.titulo), if let J::B(b) = j.get(&i.visivel) { Some(*b) } else { None })) }
        "camada/WebAbrir" => { let u = j.get(&i.url).t().to_string(); if !u.is_empty() { java::pede(Pedido::Web(u, j.get(&i.titulo).t().to_string())) } }
        "camada/WebFechar" => java::pede(Pedido::WebFim), _ => {} } Some(String::new())
}
/// Cookies the engine sends to the page: ([Set-Cookie...], url).
pub fn cookies(lista: usize, url: usize) {
    let u = text(url).unwrap_or_default(); let v: Vec<String> = match obj(lista).map(|o| o.k.lock().unwrap()).as_deref() { Some(K::Arr(v)) => v.iter().filter_map(|c| text(*c)).collect(), _ => return };
    let mut j = JANELA.lock().unwrap(); if let Some(j) = &mut *j { for c in v { j.manda(&["cookie", &u, &c]) } }
}
struct Janela { url: String, p: std::process::Child, i: std::process::ChildStdin }
impl Janela { fn manda(&mut self, p: &[&str]) { let _ = writeln!(self.i, "{}", p.iter().map(|x| x.replace(['\n', '\t', '\r'], " ")).collect::<Vec<_>>().join("\t")); } }
/// Log of the web windows (dados/web.log), to understand failures. Only steps, progress and response codes: never passwords, cookies, address parameters or content.
fn diario(t: &str) {
    use std::os::unix::fs::OpenOptionsExt; static T0: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    let t0 = T0.get_or_init(|| { let _ = std::fs::remove_file(arq("web.log")); std::time::Instant::now() });
    if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).mode(0o600).open(arq("web.log")) { let _ = writeln!(f, "{:8.2} {}", t0.elapsed().as_secs_f32(), t.chars().take(300).collect::<String>()); }
}
/// Only the name of the action the page sent to the app, without the data.
fn acao(t: &str) -> String { let j = json(t); let p = j.get("params").get("params"); let (f, d) = (p.get("feature").t(), p.get("data")); let e = d.get("errorCode").n().map(|n| format!(" error={n}")).unwrap_or_default(); format!("{} {f} {}{e}", j.get("functionName").t(), d.get("challengeType").t()) }
static JANELA: Mutex<Option<Janela>> = Mutex::new(None);
pub fn permitido(u: &str) -> bool { let h = u.strip_prefix("https://").and_then(|r| r.split(['/', '?', '#']).next()).unwrap_or(""); (h == "roblox.com" || h.ends_with(".roblox.com")) && !h.contains(['@', ':', '\\']) }
pub unsafe fn abrir(url: &str, titulo: &str) {
    let url = if url.starts_with('/') { format!("{DOM}{url}") } else { url.to_string() };
    if !permitido(&url) { eprintln!("[web] address ignored: {url}"); return }
    fechar(); let Ok(exe) = std::env::current_exe() else { return };
    // what the page stores (localStorage and the like) only lasts while the window is open
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0); let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst); if n == 0 { let _ = std::fs::remove_dir_all(arq("web-tmp")); } let tmp = arq(&format!("web-tmp/{n}"));
    let mut p = match std::process::Command::new(exe).arg("--webview").env("GDK_BACKEND", if crate::janela::wayland().is_some() { "wayland" } else { "x11" }).env("CAMADA_WEB_CACHE", arq("cache-web")).env("CAMADA_WEB_TMP", &tmp).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn() { Ok(p) => p, Err(e) => { eprintln!("[web] {e}"); return } };
    let (i, o) = (p.stdin.take().unwrap(), p.stdout.take().unwrap()); let id = p.id(); let mut j = Janela { url: url.clone(), p, i };
    // cookies go through standard input, never on the command line
    j.manda(&["ua", &java::agent()]); for c in netscape(&crate::app::cookies_get(DOM)).split("; ").filter(|c| !c.is_empty()) { j.manda(&["cookie", DOM, &format!("{c}; Domain=.roblox.com; Path=/; Secure")]); }
    j.manda(&["abrir", &url, if titulo.is_empty() { "Roblox" } else { titulo }]); *JANELA.lock().unwrap() = Some(j); eprintln!("[web] window opened: {}", url.split(['?', '#']).next().unwrap()); diario(&format!("window opened: {}", url.split(['?', '#']).next().unwrap()));
    std::thread::spawn(move || { for l in std::io::BufReader::new(o).lines().map_while(Result::ok) { match l.split_once('\t') { Some(("link", t)) => pedir_link(id, crate::links::da_pagina(t)), Some(("js", t)) if crate::links::da_ponte(t).is_some() => pedir_link(id, crate::links::da_ponte(t).flatten()), Some(("js", t)) => { diario(&format!("action: {}", acao(t))); java::pede(Pedido::WebJs(t.into())) } Some(("diario", t)) => diario(t), _ => eprintln!("[web] {l}") } } java::pede(Pedido::WebSaiu(id)); let _ = std::fs::remove_dir_all(tmp); });
}
/// The page asked to join a match: it goes to the engine, which already knows how to join servers, private or not.
fn pedir_link(id: u32, l: Option<String>) { diario(if l.is_some() { "the page asked to join a match" } else { "the page asked for a match with data this program doesn't recognise" }); if let Some(u) = l { java::pede(Pedido::WebLink(id, u)) } }
pub unsafe fn mudar(url: Option<String>, titulo: Option<String>, visivel: Option<bool>) {
    let mut g = JANELA.lock().unwrap(); let Some(j) = &mut *g else { return };
    diario(&format!("the app asked for a change: address {} visible {visivel:?}", match &url { None => "not given", Some(u) if *u == j.url => "same", _ => "different" }));
    if let Some(t) = &titulo { j.manda(&["titulo", t]) } if let Some(v) = visivel { j.manda(&["visivel", if v { "1" } else { "0" }]) }
    if let Some(u) = url.map(|u| if u.starts_with('/') { format!("{DOM}{u}") } else { u }) { if u != j.url && permitido(&u) { j.manda(&["ir", &u]); j.url = u } }
}
pub fn fechar() { if let Some(mut j) = JANELA.lock().unwrap().take() { diario("the app closed the window"); j.manda(&["fechar"]); drop(j.i); std::thread::spawn(move || { let _ = j.p.wait(); }); } }
pub fn e_atual(id: u32) -> bool { JANELA.lock().unwrap().as_ref().is_some_and(|j| j.p.id() == id) }
/// The process ended. Returns true if the user closed the window.
pub fn saiu_janela(id: u32) -> bool { let mut g = JANELA.lock().unwrap(); if g.as_ref().is_some_and(|j| j.p.id() == id) { if let Some(mut j) = g.take() { diario(&format!("the window closed by itself or by the user: {:?}", j.p.wait())); } true } else { false } }

// ---- the page's process
macro_rules! g { ($l:expr, $n:literal, ($($t:ty),*) -> $r:ty) => {{ let p = dlsym($l, concat!($n, "\0").as_ptr() as S); if p.is_null() { eprintln!("[web] missing function: {}", $n); _exit(1) } std::mem::transmute::<P, unsafe extern "C" fn($($t),*) -> $r>(p) }} }
static ENTRA: Mutex<Vec<String>> = Mutex::new(vec![]);
struct Pag { wk: P, sp: P, gl: P, w: P, v: P, ck: P }
fn senha() -> &'static str { static S: std::sync::OnceLock<String> = std::sync::OnceLock::new(); S.get_or_init(|| std::fs::read_to_string("/proc/sys/kernel/random/uuid").unwrap_or_default().trim().to_string()) }
unsafe extern "C" fn js(_: P, r: P, d: P) { let l = &*(d as *const Pag); if !permitido(&atual(l)) { return } let jv = g!(l.wk, "webkit_javascript_result_get_js_value", (P) -> P)(r); let s = g!(l.wk, "jsc_value_to_string", (P) -> S)(jv); if let Some(t) = txt(s).strip_prefix(senha()) { println!("js\t{}", t.replace(['\n', '\r'], " ")) } g!(l.gl, "g_free", (S) -> ())(s); }
fn z() -> P { std::ptr::null_mut() }
/// The page crashed: closes the window, so that the app goes back to the previous screen instead of staying on a frozen image.
unsafe extern "C" fn morreu(_: P, m: c_int, _: P) { println!("diario\tthe page's process died: reason {m}"); fim(z(), z()) }
unsafe extern "C" fn fim(_: P, _: P) { use std::io::Write; let _ = std::io::stdout().flush(); _exit(0) }
unsafe extern "C" fn carga(_: P, e: c_int, _: P) { match e { 0 => println!("diario\trequesting the page"), 2 => println!("diario\tthe website answered"), 3 => println!("diario\tpage loaded"), _ => {} } }
/// Address of the open page.
unsafe fn atual(l: &Pag) -> String { let u = g!(l.wk, "webkit_web_view_get_uri", (P) -> S)(l.v); if u.is_null() { String::new() } else { txt(u) } }
/// Before each navigation. On Android, the app is the one that handles links for joining matches; WebKit would try to open them as a page ("The URL can't be shown").
/// Only a request to join a match leaves here, and only from a Roblox page. Other addresses that aren't websites are ignored: nothing is opened or run.
unsafe extern "C" fn decidir(_: P, d: P, tipo: c_int, l: P) -> c_int { if tipo > 1 { return 0 } let l = &*(l as *const Pag);
    let u = g!(l.wk, "webkit_uri_request_get_uri", (P) -> S)(g!(l.wk, "webkit_navigation_action_get_request", (P) -> P)(g!(l.wk, "webkit_navigation_policy_decision_get_navigation_action", (P) -> P)(d))); if u.is_null() { return 0 } let (u, pagina) = (txt(u), atual(l));
    // the address requested by the app itself is opened as it came
    let link = if permitido(&pagina) && pagina != u { crate::links::da_pagina(&u) } else { None }; let site = ["https:", "http:", "about:", "blob:", "data:"].iter().any(|e| u.starts_with(e)); if site && link.is_none() { return 0 }
    match link { Some(x) => println!("link\t{x}"), None => println!("diario\taddress ignored, of type {}", u.split(':').next().unwrap_or("").chars().take(20).collect::<String>()) } g!(l.wk, "webkit_policy_decision_ignore", (P) -> ())(d); 1 }
/// Disk cache: Roblox's servers page loads more than 100 files, which without this would be downloaded again every time. Cookies stay in memory only.
unsafe fn contexto(wk: P) -> P { let c = |n: &str| std::env::var(n).ok().and_then(|v| std::ffi::CString::new(v).ok()); let (Some(c), Some(t)) = (c("CAMADA_WEB_CACHE"), c("CAMADA_WEB_TMP")) else { return g!(wk, "webkit_web_context_new_ephemeral", () -> P)() };
    let f = dlsym(wk, c"webkit_website_data_manager_new".as_ptr()); if f.is_null() { return g!(wk, "webkit_web_context_new_ephemeral", () -> P)() } let f: unsafe extern "C" fn(S, ...) -> P = std::mem::transmute(f);
    let m = f(c"base-cache-directory".as_ptr(), c.as_ptr(), c"base-data-directory".as_ptr(), t.as_ptr(), z()); g!(wk, "webkit_website_data_manager_set_persistent_credential_storage_enabled", (P, c_int) -> ())(m, 0); g!(wk, "webkit_web_context_new_with_website_data_manager", (P) -> P)(m) }
unsafe extern "C" fn passo(d: P) -> c_int {
    let l = &*(d as *const Pag); for t in std::mem::take(&mut *ENTRA.lock().unwrap()) { let p: Vec<&str> = t.split('\t').collect(); let c = |i: usize| std::ffi::CString::new(p.get(i).copied().unwrap_or("")).unwrap_or_default();
        match p[0] {
            "ua" => { let s = g!(l.wk, "webkit_web_view_get_settings", (P) -> P)(l.v); g!(l.wk, "webkit_settings_set_user_agent", (P, S) -> ())(s, c(1).as_ptr()) }
            "cookie" => { let u = g!(l.gl, "g_uri_parse", (S, c_int, P) -> P)(c(1).as_ptr(), 0, std::ptr::null_mut()); if !u.is_null() { let k = g!(l.sp, "soup_cookie_parse", (S, P) -> P)(c(2).as_ptr(), u); if !k.is_null() { g!(l.wk, "webkit_cookie_manager_add_cookie", (P, P, P, P, P) -> ())(l.ck, k, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()); g!(l.sp, "soup_cookie_free", (P) -> ())(k) } } }
            "abrir" => { g!(l.wk, "gtk_window_set_title", (P, S) -> ())(l.w, c(2).as_ptr()); g!(l.wk, "webkit_web_view_load_uri", (P, S) -> ())(l.v, c(1).as_ptr()); g!(l.wk, "gtk_widget_show_all", (P) -> ())(l.w) }
            "titulo" => g!(l.wk, "gtk_window_set_title", (P, S) -> ())(l.w, c(1).as_ptr()),
            "visivel" => if p.get(1) == Some(&"1") { g!(l.wk, "gtk_window_present", (P) -> ())(l.w) } else { g!(l.wk, "gtk_window_iconify", (P) -> ())(l.w) },
            "ir" => g!(l.wk, "webkit_web_view_load_uri", (P, S) -> ())(l.v, c(1).as_ptr()),
            "fechar" => fim(d, d), _ => {} } }
    0
}
pub unsafe fn processo() -> ! {
    // the captcha's WebGL crashes the NVIDIA driver (division by zero in libnvidia-eglcore): this window draws through Mesa, in software. The game stays on the graphics card.
    // Without the NVIDIA driver, as on AMD and Intel, it uses the graphics card normally
    let mesa = "/usr/share/glvnd/egl_vendor.d/50_mesa.json"; if std::path::Path::new("/dev/nvidiactl").exists() && std::path::Path::new(mesa).exists() { std::env::set_var("__EGL_VENDOR_LIBRARY_FILENAMES", mesa); std::env::set_var("LIBGL_ALWAYS_SOFTWARE", "1"); std::env::set_var("__GLX_VENDOR_LIBRARY_NAME", "mesa"); }
    let ab = |n: &std::ffi::CStr| { let l = dlopen(n.as_ptr(), 0x102); if l.is_null() { eprintln!("[web] {} isn't installed", n.to_string_lossy()); _exit(1) } l };
    let (sp, wk, gl) = (ab(c"libsoup-3.0.so.0"), ab(c"libwebkit2gtk-4.1.so.0"), ab(c"libgobject-2.0.so.0")); let z = std::ptr::null_mut();
    // without this GTK uses the program's name, which is the launcher's identity in the taskbar
    let id = std::ffi::CString::new(crate::janela::classe()).unwrap(); g!(gl, "g_set_prgname", (S) -> ())(id.as_ptr()); g!(wk, "gdk_set_program_class", (S) -> ())(id.as_ptr());
    if g!(wk, "gtk_init_check", (P, P) -> c_int)(z, z) == 0 { eprintln!("[web] no display server"); _exit(1) }
    let w = g!(wk, "gtk_window_new", (c_int) -> P)(0); g!(wk, "gtk_window_set_default_size", (P, c_int, c_int) -> ())(w, 520, 720);
    let ctx = contexto(wk); let ck = g!(wk, "webkit_web_context_get_cookie_manager", (P) -> P)(ctx);
    let v = g!(wk, "webkit_web_view_new_with_context", (P) -> P)(ctx); let m = g!(wk, "webkit_web_view_get_user_content_manager", (P) -> P)(v);
    // the app's own bridge, only on Roblox pages and only in the main frame
    // the password tells the Roblox page apart from other websites' frames inside it, which can also see the channel
    let src = std::ffi::CString::new(format!("window.__globalRobloxAndroidBridge__={{executeRoblox:function(s){{window.webkit.messageHandlers.camada.postMessage('{}'+String(s))}}}};", senha())).unwrap(); let ok = [c"https://roblox.com/*".as_ptr(), c"https://*.roblox.com/*".as_ptr(), std::ptr::null()];
    let sc = g!(wk, "webkit_user_script_new", (S, c_int, c_int, *const S, *const S) -> P)(src.as_ptr(), 1, 0, ok.as_ptr(), std::ptr::null()); g!(wk, "webkit_user_content_manager_add_script", (P, P) -> ())(m, sc);
    let p = Box::leak(Box::new(Pag { wk, sp, gl, w, v, ck })) as *mut Pag as P; let con = g!(gl, "g_signal_connect_data", (P, S, P, P, P, c_int) -> u64);
    con(m, c"script-message-received::camada".as_ptr(), js as *const () as P, p, z, 0); g!(wk, "webkit_user_content_manager_register_script_message_handler", (P, S) -> c_int)(m, c"camada".as_ptr());
    con(v, c"decide-policy".as_ptr(), decidir as *const () as P, p, z, 0); con(v, c"web-process-terminated".as_ptr(), morreu as *const () as P, p, z, 0);
    con(w, c"destroy".as_ptr(), fim as *const () as P, p, z, 0); con(v, c"load-changed".as_ptr(), carga as *const () as P, p, z, 0); g!(wk, "gtk_container_add", (P, P) -> ())(w, v);
    // g_timeout_add works from any thread: GTK only wakes up when there is a message
    let (chama, pag) = (g!(gl, "g_timeout_add", (u32, unsafe extern "C" fn(P) -> c_int, usize) -> u32), p as usize); let poe = move |l: String| { ENTRA.lock().unwrap().push(l); unsafe { chama(0, passo, pag); } };
    std::thread::spawn(move || { for l in std::io::stdin().lock().lines().map_while(Result::ok) { poe(l) } poe("fechar".into()) }); g!(wk, "gtk_main", () -> ())(); _exit(0)
}
#[cfg(test)] mod t { use super::*;
    #[test] fn login_age() { for (t, x) in [("{\"userId\":1,\"isUnder13\":true}", true), ("{\"userId\":1,\"under13\":\"true\"}", true), ("{\"isUnder13\":false}", false), ("{\"userId\":1}", false)] { assert_eq!(menor_de_13(&json(t)), x, "{t}") } }
    #[test] fn basic_json() { let j = json(r#"{"url":"https:\/\/a\u00e9\n","v":true,"o":{"userId":123},"l":[1,"x",null]}"#); assert_eq!((j.get("url").t(), j.get("v"), j.get("o").get("userId").n()), ("https://aé\n", &J::B(true), Some(123))); assert_eq!(json("{\"a\":"), J::Nada); assert_eq!(json(&"[".repeat(9999)), J::Nada); }
    #[test] fn permissions() { let p = |m, v: &[&str]| json(&permissao(m, &v.iter().map(|x| x.to_string()).collect::<Vec<_>>())); let j = p("PermissionsRequest", &["MICROPHONE_ACCESS"]); assert_eq!((j.get("status").t(), j.get("missingPermissions")), ("AUTHORIZED", &J::L(vec![])));
        let j = p("HasPermissions", &["CAMERA_ACCESS", "MICROPHONE_ACCESS"]); assert_eq!((j.get("status").t(), j.get("missingPermissions")), ("DENIED", &J::L(vec![J::T("CAMERA_ACCESS".into())]))); assert_eq!(p("ShouldShowPermissionUpsell", &[]).get("upsellStatus").t(), "HIDE"); }
    #[test] fn addresses() { for (u, r) in [("https://www.roblox.com/login", true), ("https://roblox.com", true), ("http://www.roblox.com", false), ("https://roblox.com.mal.com/", false), ("https://a@mal.com/.roblox.com", false), ("https://mal.com\\.roblox.com", false), ("https://xroblox.com", false)] { assert_eq!(permitido(u), r, "{u}") } }
    #[test] fn cookies_netscape() { assert_eq!(netscape(".roblox.com\tTRUE\t/\tTRUE\t0\tA\tb=c; #HttpOnly_.roblox.com\tTRUE\t/\tTRUE\t9\tS\tx; .mal.com\tTRUE\t/\tTRUE\t0\tQ\t1; junk"), "A=b=c; S=x"); } }
