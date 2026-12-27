//! Ponte Vulkan: o motor fala com o libvulkan do sistema; só o que envolve a janela do Android é traduzido.
use crate::{c::*, egl::QUADROS, janela};
use std::sync::{atomic::{AtomicU64, AtomicUsize, Ordering::SeqCst}, OnceLock};
type U = u32;
const ANDROID: &str = "VK_KHR_android_surface";
fn lib() -> Option<usize> { static L: OnceLock<usize> = OnceLock::new(); let l = *L.get_or_init(|| unsafe { dlopen(c"libvulkan.so.1".as_ptr(), 2) as usize }); (l != 0).then_some(l) }
/// CAMADA_GRAFICOS=opengl faz o motor usar o OpenGL ES.
pub fn ativo() -> bool { !std::env::var("CAMADA_GRAFICOS").is_ok_and(|v| v.eq_ignore_ascii_case("opengl")) && lib().is_some() }
unsafe fn real(n: &std::ffi::CStr) -> usize { lib().map_or(0, |l| dlsym(l as P, n.as_ptr()) as usize) }
macro_rules! f { ($n:literal, ($($a:ty),*) -> $r:ty) => {{ static P: OnceLock<usize> = OnceLock::new(); std::mem::transmute::<usize, unsafe extern "C" fn($($a),*) -> $r>(*P.get_or_init(|| real($n))) }} }
fn extensao() -> &'static std::ffi::CStr { if janela::wayland().is_some() { c"VK_KHR_wayland_surface" } else { c"VK_KHR_xlib_surface" } }
/// Placa e superfície da última consulta: servem para saber o que a tela aceita ao criar a swapchain.
static PLACA: AtomicUsize = AtomicUsize::new(0);
static GIPA_DEV: AtomicUsize = AtomicUsize::new(0);

/// VkExtensionProperties: nome[256] + versão. A extensão de janela do Linux aparece com o nome da do Android.
unsafe extern "C" fn ext_inst(camada: S, n: *mut U, o: *mut [u8; 260]) -> c_int {
    let r = f!(c"vkEnumerateInstanceExtensionProperties", (S, *mut U, *mut [u8; 260]) -> c_int)(camada, n, o);
    if !o.is_null() && r >= 0 { for e in std::slice::from_raw_parts_mut(o, *n as usize) { if txt(e.as_ptr() as S).as_str() == extensao().to_str().unwrap() { e[..256].fill(0); e[..ANDROID.len()].copy_from_slice(ANDROID.as_bytes()) } } } r
}
#[repr(C)] #[derive(Clone, Copy)] struct Inst { t: U, next: P, flags: U, app: P, nl: U, l: *const S, ne: U, e: *const S }
unsafe extern "C" fn criar_inst(c: *const Inst, a: P, o: *mut usize) -> c_int {
    let mut c = *c; let mut e: Vec<S> = if c.ne == 0 { vec![] } else { std::slice::from_raw_parts(c.e, c.ne as usize).to_vec() }; for x in &mut e { if txt(*x) == ANDROID { *x = extensao().as_ptr() } } c.e = e.as_ptr();
    let r = f!(c"vkCreateInstance", (*const Inst, P, *mut usize) -> c_int)(&c, a, o); if r != 0 { eprintln!("[vulkan] vkCreateInstance: {r}") } r
}
/// Há uma placa que desenha e também mostra nesta tela? Sem isso o motor quebra em vez de passar para o OpenGL ES. Só vale depois que a janela existe.
pub fn mostra() -> bool { static M: OnceLock<bool> = OnceLock::new(); ativo() && *M.get_or_init(|| { let r = unsafe { sondar() }.unwrap_or(false); if !r { println!("[vulkan] nenhuma placa consegue mostrar nesta tela; usando OpenGL ES") } r }) }
unsafe fn sondar() -> Option<bool> {
    let ext = [c"VK_KHR_surface".as_ptr(), extensao().as_ptr()]; let c = Inst { t: 1, next: std::ptr::null_mut(), flags: 0, app: std::ptr::null_mut(), nl: 0, l: std::ptr::null(), ne: 2, e: ext.as_ptr() }; let z = std::ptr::null_mut(); let mut i = 0usize;
    if f!(c"vkCreateInstance", (*const Inst, P, *mut usize) -> c_int)(&c, z, &mut i) != 0 { return None } let mut s = 0u64; let mut ok = None;
    if criar_sup(i, z, z, &mut s) == 0 { let mut g = [0usize; 16]; let mut n = 16; placas(i, &mut n, g.as_mut_ptr());
        // o motor escolhe a placa dedicada, se houver; é ela que precisa servir (tipo 2, em VkPhysicalDeviceProperties + 16)
        let tipo = |g: usize| { let mut b = [0u8; 2048]; f!(c"vkGetPhysicalDeviceProperties", (usize, *mut u8) -> ())(g, b.as_mut_ptr()); b[16] }; let g = &g[..n as usize]; let g = *g.iter().find(|g| tipo(**g) == 2).or(g.first())?;
        let mut q = [[0u32; 6]; 16]; let mut m = 16; f!(c"vkGetPhysicalDeviceQueueFamilyProperties", (usize, *mut U, *mut [U; 6]) -> ())(g, &mut m, q.as_mut_ptr());
        ok = Some((0..m).any(|k| { let mut v = 0; q[k as usize][0] & 1 != 0 && f!(c"vkGetPhysicalDeviceSurfaceSupportKHR", (usize, U, u64, *mut U) -> c_int)(g, k, s, &mut v) == 0 && v != 0 })); f!(c"vkDestroySurfaceKHR", (usize, u64, P) -> ())(i, s, z); }
    f!(c"vkDestroyInstance", (usize, P) -> ())(i, z); ok
}
#[repr(C)] struct SupX { t: U, next: P, flags: U, dpy: P, w: usize }
unsafe extern "C" fn criar_sup(i: usize, _: P, a: P, o: *mut u64) -> c_int {
    let (t, d, w) = match janela::wayland() { Some((d, s)) => (1000006000, d, s), None => (1000004000, janela::dpy(), crate::android::WIN.xid.load(SeqCst) as usize) };
    let c = SupX { t, next: std::ptr::null_mut(), flags: 0, dpy: d, w }; let n = if t == 1000006000 { c"vkCreateWaylandSurfaceKHR" } else { c"vkCreateXlibSurfaceKHR" };
    let p = f!(c"vkGetInstanceProcAddr", (usize, S) -> usize)(i, n.as_ptr()); if p == 0 { eprintln!("[vulkan] {} ausente", n.to_string_lossy()); return -7 }
    let r = std::mem::transmute::<usize, unsafe extern "C" fn(usize, *const SupX, P, *mut u64) -> c_int>(p)(i, &c, a, o); println!("[vulkan] superfície {}: {r}", if t == 1000006000 { "Wayland" } else { "X11" }); r
}
/// No Wayland o tamanho da superfície é indefinido (!0); no Android ele sempre existe.
unsafe extern "C" fn capacidades(g: usize, s: u64, o: *mut [U; 13]) -> c_int {
    PLACA.store(g, SeqCst); let r = f!(c"vkGetPhysicalDeviceSurfaceCapabilitiesKHR", (usize, u64, *mut [U; 13]) -> c_int)(g, s, o);
    if r == 0 { let c = &mut *o; if c[2] == !0 { let (w, h) = crate::android::size(); c[2] = w as U; c[3] = h as U; } } r
}
/// Ordem de preferência: immediate = 0, mailbox = 1, fifo = 2, fifo relaxed = 3. O fifo sempre existe.
fn modos(m: Option<&str>, vsync: bool) -> &'static [U] { match m.map(|m| m.to_ascii_lowercase()).as_deref() { Some("immediate") => &[0, 1], Some("mailbox") => &[1, 0], Some("fifo") => &[2], Some("fifo-relaxed") => &[3, 2], _ => if vsync { &[2] } else { &[1, 0] } } }
#[repr(C)] #[derive(Clone, Copy)] struct Cadeia { t: U, next: P, flags: U, sup: u64, min: U, fmt: U, cor: U, w: U, h: U, cam: U, uso: U, modo: U, nq: U, q: P, giro: U, alfa: U, apres: U, corta: U, velha: u64 }
unsafe extern "C" fn criar_cadeia(d: usize, c: *const Cadeia, a: P, o: *mut u64) -> c_int {
    let mut c = *c; let g = PLACA.load(SeqCst);
    if g != 0 { let mut k = [0; 13]; capacidades(g, c.sup, &mut k); if k[12] & 3 == 3 { c.uso |= 3 /* copiar de e para: captura e medidor */ } if k[11] & c.alfa == 0 { c.alfa = k[11] & k[11].wrapping_neg() } if k[9] & c.giro == 0 { c.giro = k[10] }
        // sem vsync quem marca o ritmo é o limite de FPS do próprio Roblox; CAMADA_VSYNC=1 devolve o vsync
        let (ap, vs) = (std::env::var("CAMADA_APRESENTACAO").ok(), std::env::var("CAMADA_VSYNC").is_ok_and(|v| v == "1")); let quer = modos(ap.as_deref(), vs);
        // o motor às vezes já pede immediate; uma escolha do usuário vale sempre
        if ap.is_some() || vs || c.apres == 2 { let mut m = [0; 16]; let mut n = 16; f!(c"vkGetPhysicalDeviceSurfacePresentModesKHR", (usize, u64, *mut U, *mut U) -> c_int)(g, c.sup, &mut n, m.as_mut_ptr());
            if let Some(x) = quer.iter().copied().find(|x| m[..n as usize].contains(x)) { c.apres = x; if x == 1 && (k[1] == 0 || k[1] >= 3) { c.min = c.min.max(3) } } } }
    let r = do_dev(c"vkCreateSwapchainKHR", d).map_or(-7, |p| std::mem::transmute::<usize, unsafe extern "C" fn(usize, *const Cadeia, P, *mut u64) -> c_int>(p)(d, &c, a, o));
    if r == 0 { crate::quadro::cadeia(d, *o, c.fmt, c.w, c.h, c.uso & 3 == 3) }
    println!("[vulkan] swapchain {}x{} com {} imagens, {}: {r}", c.w, c.h, c.min, ["sem vsync (immediate)", "sem vsync (mailbox)", "vsync", "vsync frouxo"].get(c.apres as usize).unwrap_or(&"?")); r
}
pub unsafe fn do_dev(n: &std::ffi::CStr, d: usize) -> Option<usize> { let p = f!(c"vkGetDeviceProcAddr", (usize, S) -> usize)(d, n.as_ptr()); (p != 0).then_some(p) }
unsafe extern "C" fn apresentar(q: usize, i: P) -> c_int {
    static P1: AtomicUsize = AtomicUsize::new(0); let mut p = P1.load(SeqCst); if p == 0 { p = do_dev(c"vkQueuePresentKHR", GIPA_DEV.load(SeqCst)).unwrap_or_else(|| real(c"vkQueuePresentKHR")); P1.store(p, SeqCst) }
    crate::painel::quadro(); crate::jogo::ritmo(); let r = match crate::quadro::vulkan(q, i) { Some(s) => crate::quadro::apresentar(p, q, i, s), None => std::mem::transmute::<usize, unsafe extern "C" fn(usize, P) -> c_int>(p)(q, i) };
    if QUADROS.fetch_add(1, SeqCst) == 0 { let g = PLACA.load(SeqCst); let mut b = [0u8; 2048]; if g != 0 { f!(c"vkGetPhysicalDeviceProperties", (usize, *mut u8) -> ())(g, b.as_mut_ptr()) } let v = u32::from_le_bytes(b[..4].try_into().unwrap()); println!("[vulkan] primeiro quadro; GPU: {} / Vulkan {}.{}.{}", txt(b[20..].as_ptr() as S), v >> 22 & 127, v >> 12 & 1023, v & 4095) }
    // VK_SUBOPTIMAL_KHR não é erro: o motor recria a swapchain quando recebe o novo tamanho da janela
    if r == 1000001003 { 0 } else { static E: AtomicU64 = AtomicU64::new(0); if r != 0 && E.fetch_add(1, SeqCst) < 5 { eprintln!("[vulkan] vkQueuePresentKHR: {r}") } r }
}
/// VK_SUBOPTIMAL_KHR ("funciona, mas a janela mudou") vem junto com uma imagem válida. O Android não o devolve aqui, e o motor o trata como erro e cai:
/// acontecia ao entrar ou sair da exibição direta em tela cheia.
unsafe extern "C" fn pegar(d: usize, sw: u64, t: u64, s: u64, c: u64, i: *mut U) -> c_int { static A: AtomicUsize = AtomicUsize::new(0); let mut p = A.load(SeqCst); if p == 0 { p = do_dev(c"vkAcquireNextImageKHR", d).unwrap_or_else(|| real(c"vkAcquireNextImageKHR")); A.store(p, SeqCst) }
    sem_aviso(std::mem::transmute::<usize, unsafe extern "C" fn(usize, u64, u64, u64, u64, *mut U) -> c_int>(p)(d, sw, t, s, c, i)) }
unsafe extern "C" fn pegar2(d: usize, q: P, i: *mut U) -> c_int { static A: AtomicUsize = AtomicUsize::new(0); let mut p = A.load(SeqCst); if p == 0 { p = do_dev(c"vkAcquireNextImage2KHR", d).unwrap_or_else(|| real(c"vkAcquireNextImage2KHR")); A.store(p, SeqCst) }
    sem_aviso(std::mem::transmute::<usize, unsafe extern "C" fn(usize, P, *mut U) -> c_int>(p)(d, q, i)) }
fn sem_aviso(r: c_int) -> c_int { if r == 1000001003 { 0 } else { r } }
unsafe extern "C" fn fila1(d: usize, f: U, i: U, o: *mut usize) { if let Some(p) = do_dev(c"vkGetDeviceQueue", d) { std::mem::transmute::<usize, unsafe extern "C" fn(usize, U, U, *mut usize)>(p)(d, f, i, o); crate::quadro::fila(*o, f) } }
unsafe extern "C" fn fila2(d: usize, i: *const [U; 8], o: *mut usize) { if let Some(p) = do_dev(c"vkGetDeviceQueue2", d) { std::mem::transmute::<usize, unsafe extern "C" fn(usize, *const [U; 8], *mut usize)>(p)(d, i, o); crate::quadro::fila(*o, (*i)[5]) } }
unsafe fn ficha(g: usize) -> (String, u8) { let mut b = [0u8; 2048]; f!(c"vkGetPhysicalDeviceProperties", (usize, *mut u8) -> ())(g, b.as_mut_ptr()); (txt(b[20..].as_ptr() as S), b[16]) }
/// CAMADA_GPU: "dedicada", "integrada" ou parte do nome. O motor só enxerga a placa escolhida; se ela não existir, vê todas.
unsafe extern "C" fn placas(i: usize, n: *mut U, o: *mut usize) -> c_int { let r = f!(c"vkEnumeratePhysicalDevices", (usize, *mut U, *mut usize) -> c_int); let Some(q) = std::env::var("CAMADA_GPU").ok().filter(|q| !q.is_empty() && q != "auto").map(|q| q.to_lowercase()) else { return r(i, n, o) };
    let mut g = [0usize; 16]; let mut m = 16; r(i, &mut m, g.as_mut_ptr()); let Some(e) = g[..m as usize].iter().find(|g| { let (nome, t) = ficha(**g); match q.as_str() { "dedicada" => t == 2, "integrada" => t == 1, q => nome.to_lowercase().contains(q) } }) else { return r(i, n, o) };
    if o.is_null() { *n = 1; return 0 } if *n == 0 { return 5 } *o = *e; *n = 1; 0 }
// VkPhysicalDeviceMemoryProperties: nTipos, tipos[32], nHeaps, heaps[16] { u64 tamanho, u32 marcas }
const HEAPS: usize = 4 + 32 * 8 + 4;
/// Metade disto ainda cabe em 32 bits com sinal.
const TETO: u64 = 4095 << 20;
/// Até o Roblox 2.749, numa placa com 16 GB, o motor fica com só 64 MiB para texturas (`caps.videoMemory = 67108864`), o que deve explicar o chão e a grama borrados.
/// Ele reserva metade da memória da placa: 8 GB não cabem em 32 bits, e 64 MiB parece ser o mínimo para onde a conta cai. O 2.750 já calcula certo, na mesma conta e na mesma placa.
/// Para as versões antigas, a camada informa no máximo 4 GB, e o motor deve ficar com 2 GB.
fn antigo(v: &str) -> bool { crate::pacote::versao(v) < vec![2, 750] }
unsafe fn teto(m: *mut u8) { let n = (*(m.add(HEAPS - 4) as *const U)).min(16) as usize; for i in 0..n { let h = m.add(HEAPS + i * 16) as *mut u64; if *(h.add(1) as *const U) & 1 != 0 && *h > TETO { static D: std::sync::Once = std::sync::Once::new(); D.call_once(|| println!("[vulkan] Roblox {}: informando 4 GB de memória de vídeo em vez de {} MB", crate::java::versao(), *h >> 20)); *h = TETO } } }
unsafe extern "C" fn mem1(g: usize, m: *mut u8) { f!(c"vkGetPhysicalDeviceMemoryProperties", (usize, *mut u8) -> ())(g, m); teto(m) }
unsafe extern "C" fn mem2(g: usize, m: *mut u8) { f!(c"vkGetPhysicalDeviceMemoryProperties2", (usize, *mut u8) -> ())(g, m); teto(m.add(16)) }
static MEM: OnceLock<Vec<U>> = OnceLock::new();
/// Propriedades de cada tipo de memória da placa em uso.
pub fn memoria() -> &'static [U] { MEM.get_or_init(|| unsafe { let g = PLACA.load(SeqCst); if g == 0 { return vec![] } let mut b = [0u32; 160]; f!(c"vkGetPhysicalDeviceMemoryProperties", (usize, *mut U) -> ())(g, b.as_mut_ptr()); (0..b[0].min(32) as usize).map(|i| b[1 + i * 2]).collect() }) }
/// --gpus: uma por linha, nome e tipo separados por tabulação.
pub unsafe fn listar() { if lib().is_none() { return } let c = Inst { t: 1, next: std::ptr::null_mut(), flags: 0, app: std::ptr::null_mut(), nl: 0, l: std::ptr::null(), ne: 0, e: std::ptr::null() }; let mut i = 0usize; if f!(c"vkCreateInstance", (*const Inst, P, *mut usize) -> c_int)(&c, std::ptr::null_mut(), &mut i) != 0 { return } let mut g = [0usize; 16]; let mut n = 16; f!(c"vkEnumeratePhysicalDevices", (usize, *mut U, *mut usize) -> c_int)(i, &mut n, g.as_mut_ptr());
    for x in &g[..n as usize] { let (nome, t) = ficha(*x); println!("{nome}\t{}", ["outra", "integrada", "dedicada", "virtual", "processador"].get(t as usize).unwrap_or(&"outra")) } }
unsafe extern "C" fn gipa(i: usize, n: S) -> usize { let t = txt(n); if let Some(p) = nosso(&t) { return p } f!(c"vkGetInstanceProcAddr", (usize, S) -> usize)(i, n) }
unsafe extern "C" fn gdpa(d: usize, n: S) -> usize { let t = txt(n); if let "vkCreateSwapchainKHR" | "vkQueuePresentKHR" | "vkAcquireNextImageKHR" | "vkAcquireNextImage2KHR" | "vkGetDeviceQueue" | "vkGetDeviceQueue2" = t.as_str() { GIPA_DEV.store(d, SeqCst); return nosso(&t).unwrap() } f!(c"vkGetDeviceProcAddr", (usize, S) -> usize)(d, n) }
fn nosso(n: &str) -> Option<usize> { Some(match n { "vkGetInstanceProcAddr" => gipa as *const () as usize, "vkGetDeviceProcAddr" => gdpa as *const () as usize, "vkCreateInstance" => criar_inst as *const () as usize, "vkEnumerateInstanceExtensionProperties" => ext_inst as *const () as usize,
    "vkCreateAndroidSurfaceKHR" => criar_sup as *const () as usize, "vkGetPhysicalDeviceSurfaceCapabilitiesKHR" => capacidades as *const () as usize, "vkCreateSwapchainKHR" => criar_cadeia as *const () as usize, "vkQueuePresentKHR" => apresentar as *const () as usize, "vkAcquireNextImageKHR" => pegar as *const () as usize, "vkAcquireNextImage2KHR" => pegar2 as *const () as usize, "vkGetDeviceQueue" => fila1 as *const () as usize, "vkGetDeviceQueue2" => fila2 as *const () as usize, "vkEnumeratePhysicalDevices" => placas as *const () as usize,
    "vkGetPhysicalDeviceMemoryProperties" if antigo(crate::java::versao()) => mem1 as *const () as usize, "vkGetPhysicalDeviceMemoryProperties2" | "vkGetPhysicalDeviceMemoryProperties2KHR" if antigo(crate::java::versao()) && unsafe { real(c"vkGetPhysicalDeviceMemoryProperties2") } != 0 => mem2 as *const () as usize, _ => return None }) }
pub fn get(n: &str) -> Option<usize> { if !n.starts_with("vk") || !ativo() { return None } nosso(n).or_else(|| { let c = std::ffi::CString::new(n).ok()?; let p = unsafe { real(&c) }; (p != 0).then_some(p) }) }
#[cfg(test)] mod t { use super::*; #[test] fn estruturas() { assert_eq!((std::mem::size_of::<Inst>(), std::mem::size_of::<Cadeia>(), std::mem::size_of::<SupX>()), (64, 104, 40)); assert_eq!((std::mem::offset_of!(Cadeia, alfa), std::mem::offset_of!(Cadeia, apres), std::mem::offset_of!(Cadeia, velha)), (84, 88, 96)); assert!(get("eglX").is_none()); assert_eq!((sem_aviso(1000001003), sem_aviso(0), sem_aviso(-1000001004), sem_aviso(2)), (0, 0, -1000001004, 2)); }
    #[test] fn memoria_de_versao_antiga() { assert!(antigo("2.749.1427") && antigo("2.9") && !antigo("2.750.2046") && !antigo("2.751.1") && !antigo("3.1"));
        // três áreas: placa de 16 GB, memória do PC e a janela pequena da placa. Só a primeira muda
        let mut b = [0u64; 65]; let p = b.as_mut_ptr() as *mut u8; let gb = 17094934528u64; unsafe { *(p.add(HEAPS - 4) as *mut U) = 3; for (i, (t, m)) in [(gb, 1u32), (25101416448, 0), (224 << 20, 1), (gb, 1)].into_iter().enumerate() { let h = p.add(HEAPS + i * 16) as *mut u64; *h = t; *(h.add(1) as *mut U) = m }
            teto(p); let v: Vec<u64> = (0..4).map(|i| *(p.add(HEAPS + i * 16) as *const u64)).collect(); assert_eq!(v, [TETO, 25101416448, 224 << 20, gb]); assert!(i32::try_from(TETO / 2).is_ok() && i32::try_from(gb / 2).is_err()); } } }
