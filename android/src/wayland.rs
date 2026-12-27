//! Native Wayland window, with dlopen and no generated code: the interfaces outside the core protocol are described here.
//! Everything runs on the main thread; EGL and Vulkan use event queues of their own.
use crate::{android::WIN, c::*, janela::{Caixa, Ev}};
use std::{ffi::CStr, sync::{atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst}, OnceLock}, time::{Duration, Instant}};
macro_rules! x { ($l:literal $s:ident $c:ident; $($n:ident($($a:ty),*) -> $r:ty;)*) => { #[allow(non_snake_case)] struct $s { $($n: unsafe extern "C" fn($($a),*) -> $r,)* }
    unsafe fn $c() -> Option<$s> { let h = dlopen($l.as_ptr(), 2); if h.is_null() { return None } Some($s { $($n: { let p = dlsym(h, concat!(stringify!($n), "\0").as_ptr() as S); if p.is_null() { return None } std::mem::transmute(p) },)* }) } } }
type Disp = unsafe extern "C" fn(*const c_void, P, u32, P, *const u64) -> c_int;
x! { c"libwayland-client.so.0" L carrega; wl_display_connect(S) -> P; wl_display_get_fd(P) -> c_int; wl_display_roundtrip(P) -> c_int; wl_display_dispatch_pending(P) -> c_int; wl_display_prepare_read(P) -> c_int; wl_display_read_events(P) -> c_int; wl_display_cancel_read(P) -> (); wl_display_flush(P) -> c_int; wl_display_get_error(P) -> c_int; wl_display_disconnect(P) -> ();
    wl_proxy_marshal_array_flags(P, u32, P, u32, u32, *mut u64) -> P; wl_proxy_add_dispatcher(P, Disp, usize, P) -> c_int; wl_proxy_get_version(P) -> u32; wl_proxy_destroy(P) -> (); }
x! { c"libxkbcommon.so.0" K teclado; xkb_context_new(c_int) -> P; xkb_keymap_new_from_string(P, S, c_int, c_int) -> P; xkb_keymap_unref(P) -> (); xkb_state_new(P) -> P; xkb_state_unref(P) -> (); xkb_state_update_mask(P, u32, u32, u32, u32, u32, u32) -> c_int; xkb_state_key_get_one_sym(P, u32) -> u32; xkb_state_key_get_utf8(P, u32, *mut u8, usize) -> c_int;
    xkb_state_mod_name_is_active(P, S, c_int) -> c_int; xkb_state_key_get_layout(P, u32) -> u32; xkb_keymap_key_get_syms_by_level(P, u32, u32, u32, *mut *const u32) -> c_int; xkb_keysym_to_utf8(u32, *mut u8, usize) -> c_int; xkb_keymap_key_repeats(P, u32) -> c_int; xkb_compose_table_new_from_locale(P, S, c_int) -> P; xkb_compose_state_new(P, c_int) -> P; xkb_compose_state_feed(P, u32) -> c_int; xkb_compose_state_get_status(P) -> c_int; xkb_compose_state_get_utf8(P, *mut u8, usize) -> c_int; xkb_compose_state_reset(P) -> (); }
extern "C" { fn poll(f: *mut [c_int; 2], n: u64, t: c_int) -> c_int; fn close(f: c_int) -> c_int; fn ftruncate(f: c_int, n: i64) -> c_int; }

#[repr(C)] struct Msg { nome: S, ass: S, tipos: *const P }
#[repr(C)] struct Iface { nome: S, ver: c_int, nm: c_int, m: *const Msg, ne: c_int, e: *const Msg }
/// Each message is "name signature". The types stay null: libwayland only requires them for events that create objects, and none of these does.
fn iface(nome: &'static CStr, ver: c_int, m: &[&str], e: &[&str]) -> P {
    static NULOS: AtomicUsize = AtomicUsize::new(0); let z = { let p = NULOS.load(SeqCst); if p != 0 { p } else { let p = Box::leak(Box::new([0usize; 8])).as_ptr() as usize; NULOS.store(p, SeqCst); p } };
    let f = |l: &[&str]| { let v: Vec<Msg> = l.iter().map(|t| { let (n, a) = t.split_once(' ').unwrap_or((t, "")); let c = |x: &str| std::ffi::CString::new(x).unwrap().into_raw() as S; Msg { nome: c(n), ass: c(a), tipos: z as *const P } }).collect(); Box::leak(v.into_boxed_slice()).as_ptr() };
    Box::leak(Box::new(Iface { nome: nome.as_ptr(), ver, nm: m.len() as c_int, m: f(m), ne: e.len() as c_int, e: f(e) })) as *mut Iface as P
}
/// Who receives each event.
#[derive(Clone, Copy, PartialEq)] #[repr(usize)] enum Q { Registro = 1, Base, Sup, Janela, Assento, Ponteiro, Teclado, Relativo, Trava, Escala, Saida, Buffer, Nada, Toque, Dados, Oferta, Ime, Fonte }
struct Est { l: L, k: K, dpy: P, sup: usize, shm: P, comp: P, sub: P, base: P, decor: P, assento: P, restr: P, rel: P, vp: P, frac: P, ponteiro: P, relp: P, tecla: P, toque: P, tipo: P, dedos: Vec<(i32, f32, f32)>, cheia: bool, top: P, vista: P, trava: P, i: Ifs,
    logico: (i32, i32), novo: (i32, i32), solta: (i32, i32), presa: bool, escala: i32, conf: bool, serie: u32, /* last key or click: only with it does the desktop allow copying */ gesto: u32, fonte: P, pos: (f64, f64), roda: (f64, i32), hz: f32, ctx: P, mapa: P, est: P, comp_est: P, rep: (i32, i32), segura: Option<(u32, Instant)>, ctrl: bool, mostra: bool, cursor: Option<(P, i32, i32)>, caixa: Option<[P; 3]>, saidas: Vec<(usize, String)>, copias: P, dados: P, /* offers of copied text: object and type */ ofertas: Vec<(P, &'static CStr)>, copiado: P, imes: P, ime: P, /* the box open now, in screen points, and whether it is a password */ ime_quer: Option<([i32; 4], bool)>, ime_dentro: bool, ime_novo: (u32, String, String), ev: Vec<Ev> }
struct Ifs { im: P, ti: P, base: P, xs: P, top: P, dm: P, d: P, rm: P, r: P, cm: P, t: P, vm: P, v: P, fm: P, f: P, gm: P, g: P }
static mut E: Option<Est> = None;
static ATIVO: AtomicBool = AtomicBool::new(false);
static TELA: OnceLock<(usize, usize)> = OnceLock::new();
/// (wl_display, wl_surface)
pub fn tela() -> Option<(P, usize)> { TELA.get().map(|t| (t.0 as P, t.1)) }
pub fn ativo() -> bool { ATIVO.load(SeqCst) }
unsafe fn core(n: &CStr) -> P { dlsym(dlopen(c"libwayland-client.so.0".as_ptr(), 2), n.as_ptr()) }
impl Est {
    unsafe fn novo(&self, p: P, op: u32, i: P, a: &[u64]) -> P { let mut a = a.to_vec(); /* libwayland writes the new object here */ (self.l.wl_proxy_marshal_array_flags)(p, op, i, (self.l.wl_proxy_get_version)(p), 0, a.as_mut_ptr()) }
    unsafe fn manda(&self, p: P, op: u32, a: &[u64]) { if !p.is_null() { let mut a = a.to_vec(); (self.l.wl_proxy_marshal_array_flags)(p, op, std::ptr::null_mut(), (self.l.wl_proxy_get_version)(p), 0, a.as_mut_ptr()); } }
    /// Request that also destroys the object.
    unsafe fn apaga(&self, p: P, op: u32) { if !p.is_null() { (self.l.wl_proxy_marshal_array_flags)(p, op, std::ptr::null_mut(), (self.l.wl_proxy_get_version)(p), 1, std::hint::black_box(&mut [0u64]).as_mut_ptr()); } }
    /// Release request; before version 3 of the seat all we can do is forget the object on this side.
    unsafe fn solta(&self, p: P, op: u32) { if (self.l.wl_proxy_get_version)(p) >= 3 { self.apaga(p, op) } else { (self.l.wl_proxy_destroy)(p) } }
    unsafe fn ouve(&self, p: P, q: Q) { (self.l.wl_proxy_add_dispatcher)(p, recebe, q as usize, std::ptr::null_mut()); }
    fn fisico(&self) -> (i32, i32) { let f = |v: i32| ((v as i64 * self.escala as i64 + 60) / 120).max(1) as i32; (f(self.logico.0), f(self.logico.1)) }
    fn ponto(&self) -> (i32, i32) { let e = self.escala as f64 / 120.0; ((self.pos.0 * e) as i32, (self.pos.1 * e) as i32) }
    unsafe fn tamanho(&mut self) { let (w, h) = self.fisico(); self.manda(self.vista, 2, &[self.logico.0 as u64, self.logico.1 as u64]);
        if (w, h) != crate::android::size() { WIN.w.store(w, SeqCst); WIN.h.store(h, SeqCst); crate::egl::redimensionar(w, h); if self.conf { self.ev.push(Ev::Size(w, h)) } } }
    unsafe fn seta(&self, mostra: bool) { if self.ponteiro.is_null() { return } let (s, x, y) = if mostra { self.cursor.unwrap_or((std::ptr::null_mut(), 0, 0)) } else { (std::ptr::null_mut(), 0, 0) }; self.manda(self.ponteiro, 0, &[self.serie as u64, s as u64, x as u64, y as u64]); }
    unsafe fn tecla_ev(&mut self, k: u32, down: bool, rep: bool) { if self.est.is_null() { return }
        let sym = (self.k.xkb_state_key_get_one_sym)(self.est, k + 8); let mut b = [0u8; 64]; let mut n = 0;
        if down { n = (self.k.xkb_state_key_get_utf8)(self.est, k + 8, b.as_mut_ptr(), 64); // accents: the dead key waits for the next one
            n = compor(&self.k, self.comp_est, sym, &mut b, n) }
        let mut l = std::ptr::null(); let g = (self.k.xkb_state_key_get_layout)(self.est, k + 8); let base = if (self.k.xkb_keymap_key_get_syms_by_level)(self.mapa, k + 8, g, 0, &mut l) > 0 { *l } else { sym };
        self.ev.push(Ev::Key { down, sym, base, scan: k as i32, state: if self.ctrl { 4 } else { 0 }, rep, text: limpo(&b, n) }) }
    /// Releases the offers that aren't the text copied now (old ones, or from dragging).
    unsafe fn esquecer(&mut self) { let c = self.copiado; for x in std::mem::take(&mut self.ofertas) { if x.0 == c { self.ofertas.push(x) } else { self.apaga(x.0, 2) } } }
    /// Tells the input method where the text box is, or that it closed. The desktop also uses this to show the on-screen keyboard.
    unsafe fn ime_pede(&self) { if self.ime.is_null() || !self.ime_dentro { return } match self.ime_quer { Some((r, senha)) => { self.manda(self.ime, 1, &[]); self.manda(self.ime, 5, &if senha { [0xc0, 8] } else { [0, 0] }); self.manda(self.ime, 6, &r.map(|v| v as u64)) } None => self.manda(self.ime, 2, &[]) } self.manda(self.ime, 7, &[]) }
    /// Locks the pointer when the game wants it and there is a mouse.
    unsafe fn trancar(&mut self) { if self.presa && self.trava.is_null() && !self.restr.is_null() && !self.ponteiro.is_null() { self.trava = self.novo(self.restr, 1, self.i.t, &[0, self.sup as u64, self.ponteiro as u64, 0, 2]); self.ouve(self.trava, Q::Trava); self.seta(false) } }
    /// Keeps the size the desktop asked for. 0x0 means "you choose": the last one outside full screen is used.
    fn pedido(&mut self, w: i32, h: i32, livre: bool) { if w > 0 && h > 0 { self.novo = (w, h); if livre { self.solta = (w, h) } } else if livre { self.novo = self.solta } }
}
unsafe fn compor(k: &K, c: P, sym: u32, b: &mut [u8; 64], n: c_int) -> c_int { if c.is_null() { return n } (k.xkb_compose_state_feed)(c, sym); match (k.xkb_compose_state_get_status)(c) { 1 | 3 => 0, 2 => { let n = (k.xkb_compose_state_get_utf8)(c, b.as_mut_ptr(), 64); (k.xkb_compose_state_reset)(c); n } _ => n } }
fn limpo(b: &[u8; 64], n: c_int) -> String { String::from_utf8_lossy(&b[..n.clamp(0, 63) as usize]).chars().filter(|c| !c.is_control()).collect() }
unsafe fn compositor(k: &K, ctx: P) -> P { let loc = ["LC_ALL", "LC_CTYPE", "LANG"].iter().find_map(|v| std::env::var(v).ok().filter(|v| !v.is_empty())).unwrap_or("C".into()); let tab = (k.xkb_compose_table_new_from_locale)(ctx, std::ffi::CString::new(loc).unwrap().as_ptr(), 0); if tab.is_null() { tab } else { (k.xkb_compose_state_new)(tab, 0) } }
/// Text of a key on X11, with accents and any alphabet. None when libxkbcommon isn't there. Main thread only.
pub unsafe fn escrever(sym: u32) -> Option<String> { static mut C: Option<Option<(K, P)>> = None;
    #[allow(static_mut_refs)] let (k, c) = C.get_or_insert_with(|| { let k = teclado()?; let ctx = (k.xkb_context_new)(0); if ctx.is_null() { return None } let c = compositor(&k, ctx); Some((k, c)) }).as_ref()?;
    let mut b = [0u8; 64]; /* counts the final zero */ let n = (k.xkb_keysym_to_utf8)(sym, b.as_mut_ptr(), 64) - 1; let n = compor(k, *c, sym, &mut b, n); Some(limpo(&b, n)) }
unsafe extern "C" fn recebe(q: *const c_void, p: P, op: u32, _: P, a: *const u64) -> c_int {
    #[allow(static_mut_refs)] let Some(e) = E.as_mut() else { return 0 }; let u = |i: usize| *(a.add(i) as *const u32); let i = |n: usize| u(n) as i32; let fx = |n: usize| i(n) as f64 / 256.0; let q = q as usize; let eh = |x: Q| x as usize == q;
    if eh(Q::Registro) { if op == 0 { let n = txt(*a.add(1) as S); let v = u(2); let nome = u(0);
        let liga = |i: P, max: u32| (e.l.wl_proxy_marshal_array_flags)(p, 0, i, v.min(max), 0, std::hint::black_box(&mut [nome as u64, (*(i as *const Iface)).nome as u64, v.min(max) as u64, 0]).as_mut_ptr());
        match n.as_str() { "wl_compositor" => e.comp = liga(core(c"wl_compositor_interface"), 4), "wl_subcompositor" => e.sub = liga(core(c"wl_subcompositor_interface"), 1), "wl_data_device_manager" => e.copias = liga(core(c"wl_data_device_manager_interface"), 3), "zwp_text_input_manager_v3" if crate::ajustes::ligado("CAMADA_IME", true) => e.imes = liga(e.i.im, 1), "wl_shm" => e.shm = liga(core(c"wl_shm_interface"), 1), "wl_seat" if e.assento.is_null() => { e.assento = liga(core(c"wl_seat_interface"), 8); e.ouve(e.assento, Q::Assento) }
            "wl_output" => { let o = liga(core(c"wl_output_interface"), 4); e.ouve(o, Q::Saida) } "xdg_wm_base" => { e.base = liga(e.i.base, 3); e.ouve(e.base, Q::Base) } "zxdg_decoration_manager_v1" => e.decor = liga(e.i.dm, 1), "zwp_relative_pointer_manager_v1" => e.rel = liga(e.i.rm, 1), "zwp_pointer_constraints_v1" => e.restr = liga(e.i.cm, 1),
            "wp_content_type_manager_v1" => e.tipo = liga(e.i.gm, 1), "wp_viewporter" => e.vp = liga(e.i.vm, 1), "wp_fractional_scale_manager_v1" => e.frac = liga(e.i.fm, 1), _ => {} } } }
    else if eh(Q::Base) { e.manda(p, 3, &[u(0) as u64]) }
    else if eh(Q::Janela) { match op { 0 => { let v = *a.add(2) as *const usize; if !v.is_null() { let (n, d) = (*v / 4, *(v.add(2)) as *const u32); let tem = |x: u32| (0..n).any(|k| *d.add(k) == x); e.cheia = tem(2); e.pedido(i(0), i(1), !e.cheia && !tem(1)) } else { e.pedido(i(0), i(1), true) } } 1 => e.ev.push(Ev::Close), _ => {} } }
    else if eh(Q::Sup) { e.manda(p, 4, &[u(0) as u64]); e.logico = e.novo; e.tamanho(); e.conf = true }
    else if eh(Q::Escala) { e.escala = i(0).clamp(60, 960); e.tamanho() }
    else if eh(Q::Saida) { if op == 1 && u(0) & 1 != 0 { e.hz = e.hz.max(i(3) as f32 / 1000.0) } if op == 4 { let n = txt(*a as S); e.saidas.push((p as usize, n)) } }
    else if eh(Q::Buffer) { e.apaga(p, 0) }
    else if eh(Q::Assento) { if op == 0 { let c = u(0);
        if c & 1 != 0 && e.ponteiro.is_null() { e.ponteiro = e.novo(p, 0, core(c"wl_pointer_interface"), &[0]); e.ouve(e.ponteiro, Q::Ponteiro); if !e.rel.is_null() { e.relp = e.novo(e.rel, 1, e.i.r, &[0, e.ponteiro as u64]); e.ouve(e.relp, Q::Relativo) } e.trancar() }
        // disconnected: releases the object, so that a new one is requested when it comes back
        let n = std::ptr::null_mut(); if c & 1 == 0 && !e.ponteiro.is_null() { e.apaga(e.trava, 0); e.apaga(e.relp, 0); e.solta(e.ponteiro, 1); (e.trava, e.relp, e.ponteiro) = (n, n, n); e.ev.push(Ev::Solta) }
        if c & 2 == 0 && !e.tecla.is_null() { e.solta(e.tecla, 0); e.tecla = n; e.segura = None; e.ev.push(Ev::Solta) }
        if c & 4 == 0 && !e.toque.is_null() { e.solta(e.toque, 0); e.toque = n; for d in std::mem::take(&mut e.dedos) { e.ev.push(Ev::Toque(d.0, d.1, d.2, 2)) } }
        if c & 4 != 0 && e.toque.is_null() { e.toque = e.novo(p, 2, core(c"wl_touch_interface"), &[0]); e.ouve(e.toque, Q::Toque) }
        if c & 2 != 0 && e.tecla.is_null() { e.tecla = e.novo(p, 1, core(c"wl_keyboard_interface"), &[0]); e.ouve(e.tecla, Q::Teclado) } } }
    // input method (Japanese, Chinese, on-screen keyboard...): the parts arrive separately and only count on done, in this order: delete, write, show what is being composed
    else if eh(Q::Ime) { match op { 0 => { e.ime_dentro = true; e.ime_pede() } 1 => { e.ime_dentro = false; e.ime_novo = Default::default(); e.manda(p, 2, &[]); e.manda(p, 7, &[]); e.ev.push(Ev::Compondo(String::new())) } 2 => e.ime_novo.2 = if *a == 0 { String::new() } else { txt(*a as S) }, 3 => e.ime_novo.1 = if *a == 0 { String::new() } else { txt(*a as S) }, 4 => e.ime_novo.0 = u(0),
        5 => { let (apaga, escreve, comp) = std::mem::take(&mut e.ime_novo); if apaga > 0 { e.ev.push(Ev::Apaga(apaga as usize)) } if !escreve.is_empty() { e.ev.push(Ev::Escreve(escreve)) } e.ev.push(Ev::Compondo(comp)) } _ => {} } }
    else if eh(Q::Dados) { let o = *a as P; match op { 0 => { e.ouve(o, Q::Oferta); e.ofertas.push((o, c"")) } 5 => { e.copiado = o; e.esquecer() } 2 | 4 => e.esquecer(), _ => {} } }
    // another program is pasting what we copied: it gives the end of a pipe, and may take a while to read
    else if eh(Q::Fonte) { match op { 1 => { use std::{io::Write, os::fd::FromRawFd}; let mut f = std::fs::File::from_raw_fd(i(1)); let t = crate::janela::copiado(); std::thread::spawn(move || { let _ = f.write_all(t.as_bytes()); }); } 2 => { e.apaga(p, 1); if e.fonte == p { e.fonte = std::ptr::null_mut() } } _ => {} } }
    else if eh(Q::Oferta) { if op == 0 { let t = txt(*a as S); let nota = |t: &str| match t { "text/plain;charset=utf-8" => 3, "UTF8_STRING" => 2, "text/plain" => 1, _ => 0 }; if let Some(x) = e.ofertas.iter_mut().find(|x| x.0 == p) { if nota(&t) > nota(x.1.to_str().unwrap()) { x.1 = match nota(&t) { 3 => c"text/plain;charset=utf-8", 2 => c"UTF8_STRING", _ => c"text/plain" } } } } }
    else if eh(Q::Toque) { let z = e.escala as f64 / 120.0; let px = |x: f64, y: f64| ((x * z) as f32, (y * z) as f32); match op {
        0 => if *a.add(2) as usize == e.sup { e.gesto = u(0); let (id, (x, y)) = (i(3), px(fx(4), fx(5))); e.dedos.retain(|d| d.0 != id); e.dedos.push((id, x, y)); e.ev.push(Ev::Toque(id, x, y, 0)) },
        1 => { let id = i(2); if let Some(k) = e.dedos.iter().position(|d| d.0 == id) { let d = e.dedos.remove(k); e.ev.push(Ev::Toque(id, d.1, d.2, 2)) } }
        2 => { let (id, (x, y)) = (i(1), px(fx(2), fx(3))); if let Some(d) = e.dedos.iter_mut().find(|d| d.0 == id) { (d.1, d.2) = (x, y); e.ev.push(Ev::Toque(id, x, y, 1)) } }
        4 => for d in std::mem::take(&mut e.dedos) { e.ev.push(Ev::Toque(d.0, d.1, d.2, 2)) }, _ => {} } }
    else if eh(Q::Relativo) { if !e.trava.is_null() { let (x, y) = if crate::janela::quer_bruto() { (fx(4) as f32, fx(5) as f32) } else { (fx(2) as f32, fx(3) as f32) }; if let Some(Ev::Rel(a, b)) = e.ev.last_mut() { *a += x; *b += y } else { e.ev.push(Ev::Rel(x, y)) } } }
    else if eh(Q::Ponteiro) { match op {
        0 => { e.serie = u(0); if *a.add(1) as usize == e.sup { e.pos = (fx(2), fx(3)); let (x, y) = e.ponto(); e.ev.push(Ev::Move(x, y)) } e.seta(e.mostra && e.trava.is_null()) }
        2 => { e.pos = (fx(1), fx(2)); let (x, y) = e.ponto(); if let Some(Ev::Move(a, b)) = e.ev.last_mut() { *a = x; *b = y } else { e.ev.push(Ev::Move(x, y)) } }
        3 => { e.gesto = u(0); let b = match u(2) { 0x110 => 1, 0x111 => 3, 0x112 => 2, _ => 0 }; let (x, y) = e.ponto(); if b > 0 { e.ev.push(Ev::Button { down: u(3) == 1, b, x, y }) } }
        4 => if u(1) == 0 { e.roda.0 += fx(2) * 12.0 }, 8 => if u(0) == 0 { e.roda.1 += i(1) * 120 }, 9 => if u(0) == 0 { e.roda.1 += i(1) },
        // with a physical wheel the exact count is used; on a touchpad, the accumulated distance
        5 => { static mut SOMA: f64 = 0.0; SOMA += if e.roda.1 != 0 { e.roda.1 as f64 } else { e.roda.0 }; e.roda = (0.0, 0); let (x, y) = e.ponto(); while SOMA.abs() >= 119.0 { let b = if SOMA < 0.0 { 4 } else { 5 }; SOMA -= 120.0 * SOMA.signum(); e.ev.push(Ev::Button { down: true, b, x, y }) } }
        _ => {} } }
    else if eh(Q::Teclado) { match op {
        0 => { let (fd, n) = (i(1), u(2) as usize); let m = mmap(std::ptr::null_mut(), n, 1, 2, fd, 0); close(fd); if m as isize == -1 { return 0 }
            let mapa = (e.k.xkb_keymap_new_from_string)(e.ctx, m as S, 1, 0); munmap(m, n); if mapa.is_null() { return 0 } if !e.est.is_null() { (e.k.xkb_state_unref)(e.est); (e.k.xkb_keymap_unref)(e.mapa) } e.mapa = mapa; e.est = (e.k.xkb_state_new)(mapa) }
        1 => e.ev.push(Ev::Focus(true)), 2 => { e.segura = None; e.ev.push(Ev::Focus(false)) }
        3 => { e.gesto = u(0); let (k, d) = (u(2), u(3) == 1); e.tecla_ev(k, d, false); if d { if !e.mapa.is_null() && (e.k.xkb_keymap_key_repeats)(e.mapa, k + 8) != 0 { e.segura = Some((k, Instant::now() + Duration::from_millis(e.rep.1.max(1) as u64))) } } else if e.segura.is_some_and(|s| s.0 == k) { e.segura = None } }
        4 => if !e.est.is_null() { (e.k.xkb_state_update_mask)(e.est, u(1), u(2), u(3), 0, 0, u(4)); e.ctrl = (e.k.xkb_state_mod_name_is_active)(e.est, c"Control".as_ptr(), 8) > 0 },
        5 => e.rep = (i(0), i(1)), _ => {} } }
    0
}
/// Only worth it where the desktop draws the frame and allows locking the pointer (KDE, wlroots...). Without that XWayland works better.
pub unsafe fn abrir(w: i32, h: i32, forcar: bool) -> Result<(), String> {
    let l = carrega().ok_or("libwayland-client not found")?; let k = teclado().ok_or("libxkbcommon not found")?; let d = (l.wl_display_connect)(std::ptr::null()); if d.is_null() { return Err("no Wayland server".into()) } let z = std::ptr::null_mut();
    let i = Ifs { im: iface(c"zwp_text_input_manager_v3", 1, &["destroy", "get_text_input no"], &[]), ti: iface(c"zwp_text_input_v3", 1, &["destroy", "enable", "disable", "set_surrounding_text sii", "set_text_change_cause u", "set_content_type uu", "set_cursor_rectangle iiii", "commit"], &["enter o", "leave o", "preedit_string ?sii", "commit_string ?s", "delete_surrounding_text uu", "done u"]), base: iface(c"xdg_wm_base", 3, &["destroy", "create_positioner n", "get_xdg_surface no", "pong u"], &["ping u"]), xs: iface(c"xdg_surface", 3, &["destroy", "get_toplevel n", "get_popup n?oo", "set_window_geometry iiii", "ack_configure u"], &["configure u"]),
        top: iface(c"xdg_toplevel", 3, &["destroy", "set_parent ?o", "set_title s", "set_app_id s", "show_window_menu ouii", "move ou", "resize ouu", "set_max_size ii", "set_min_size ii", "set_maximized", "unset_maximized", "set_fullscreen ?o", "unset_fullscreen", "set_minimized"], &["configure iia", "close", "configure_bounds ii", "wm_capabilities a"]),
        dm: iface(c"zxdg_decoration_manager_v1", 1, &["destroy", "get_toplevel_decoration no"], &[]), d: iface(c"zxdg_toplevel_decoration_v1", 1, &["destroy", "set_mode u", "unset_mode"], &["configure u"]),
        rm: iface(c"zwp_relative_pointer_manager_v1", 1, &["destroy", "get_relative_pointer no"], &[]), r: iface(c"zwp_relative_pointer_v1", 1, &["destroy"], &["relative_motion uuffff"]),
        cm: iface(c"zwp_pointer_constraints_v1", 1, &["destroy", "lock_pointer noo?ou", "confine_pointer noo?ou"], &[]), t: iface(c"zwp_locked_pointer_v1", 1, &["destroy", "set_cursor_position_hint ff", "set_region ?o"], &["locked", "unlocked"]),
        vm: iface(c"wp_viewporter", 1, &["destroy", "get_viewport no"], &[]), v: iface(c"wp_viewport", 1, &["destroy", "set_source ffff", "set_destination ii"], &[]),
        fm: iface(c"wp_fractional_scale_manager_v1", 1, &["destroy", "get_fractional_scale no"], &[]), f: iface(c"wp_fractional_scale_v1", 1, &["destroy"], &["preferred_scale u"]),
        gm: iface(c"wp_content_type_manager_v1", 1, &["destroy", "get_surface_content_type no"], &[]), g: iface(c"wp_content_type_v1", 1, &["destroy", "set_content_type u"], &[]) };
    let ctx = (k.xkb_context_new)(0); let ce = compositor(&k, ctx);
    E = Some(Est { l, k, dpy: d, sup: 0, shm: z, comp: z, sub: z, base: z, decor: z, assento: z, restr: z, rel: z, vp: z, frac: z, ponteiro: z, relp: z, tecla: z, toque: z, tipo: z, dedos: vec![], cheia: false, top: z, vista: z, trava: z, i, logico: (w, h), novo: (w, h), solta: (w, h), presa: false, escala: 120, conf: false, serie: 0, gesto: 0, fonte: z, pos: (0., 0.), roda: (0., 0), hz: 0., ctx, mapa: z, est: z, comp_est: ce, rep: (25, 600), segura: None, ctrl: false, mostra: true, cursor: None, caixa: None, saidas: vec![], copias: z, dados: z, ofertas: vec![], copiado: z, imes: z, ime: z, ime_quer: None, ime_dentro: false, ime_novo: Default::default(), ev: vec![] });
    #[allow(static_mut_refs)] let e = E.as_mut().unwrap(); let r = e.novo(d, 1, core(c"wl_registry_interface"), &[0]); e.ouve(r, Q::Registro); (e.l.wl_display_roundtrip)(d);
    let falta: Vec<&str> = [("wl_compositor", e.comp), ("wl_shm", e.shm), ("wl_seat", e.assento), ("xdg_wm_base", e.base)].iter().filter(|x| x.1.is_null()).map(|x| x.0).collect(); let extra: Vec<&str> = [("server-side window frame", e.decor), ("pointer lock", e.restr), ("relative motion", e.rel)].iter().filter(|x| x.1.is_null()).map(|x| x.0).collect();
    if !e.copias.is_null() && !e.assento.is_null() { e.dados = e.novo(e.copias, 1, core(c"wl_data_device_interface"), &[0, e.assento as u64]); e.ouve(e.dados, Q::Dados) }
    if !e.imes.is_null() && !e.assento.is_null() { e.ime = e.novo(e.imes, 1, e.i.ti, &[0, e.assento as u64]); e.ouve(e.ime, Q::Ime) }
    if !falta.is_empty() || (!extra.is_empty() && !forcar) { let m = format!("the desktop doesn't offer: {}", [falta, extra].concat().join(", ")); (e.l.wl_display_disconnect)(d); E = None; return Err(m) }
    let si = core(c"wl_surface_interface"); let s = e.novo(e.comp, 0, si, &[0]); e.sup = s as usize; if !e.vp.is_null() { e.vista = e.novo(e.vp, 1, e.i.v, &[0, s as u64]); if !e.frac.is_null() { let f = e.novo(e.frac, 1, e.i.f, &[0, s as u64]); e.ouve(f, Q::Escala) } }
    let xs = e.novo(e.base, 2, e.i.xs, &[0, s as u64]); e.ouve(xs, Q::Sup); e.top = e.novo(xs, 1, e.i.top, &[0]); e.ouve(e.top, Q::Janela); let ti = std::ffi::CString::new(crate::janela::titulo()).unwrap(); e.manda(e.top, 2, &[ti.as_ptr() as u64]); if !e.tipo.is_null() { let g = e.novo(e.tipo, 1, e.i.g, &[0, s as u64]); e.manda(g, 1, &[3]) } /* content: game */ let id = std::ffi::CString::new(crate::janela::classe()).unwrap(); e.manda(e.top, 3, &[id.as_ptr() as u64]); e.manda(e.top, 8, &[320, 240]);
    if !e.decor.is_null() { let dc = e.novo(e.decor, 1, e.i.d, &[0, e.top as u64]); e.ouve(dc, Q::Nada); e.manda(dc, 1, &[2]) }
    e.manda(s, 6, &[]); for _ in 0..50 { (e.l.wl_display_roundtrip)(d); if e.conf { break } } if !e.conf { (e.l.wl_display_disconnect)(d); E = None; return Err("the Wayland server didn't configure the window".into()) }
    WIN.xid.store(1, SeqCst); let (w, h) = e.fisico(); WIN.w.store(w, SeqCst); WIN.h.store(h, SeqCst); let _ = TELA.set((d as usize, e.sup)); ATIVO.store(true, SeqCst); cursor(e);
    println!("[window] native Wayland, {w}x{h}, scale {:.2}", e.escala as f32 / 120.0); Ok(())
}
unsafe fn cursor(e: &mut Est) { let c = dlopen(c"libwayland-cursor.so.0".as_ptr(), 2); if c.is_null() { return } macro_rules! g { ($n:literal, ($($t:ty),*) -> $r:ty) => {{ let p = dlsym(c, $n.as_ptr()); if p.is_null() { return } std::mem::transmute::<P, unsafe extern "C" fn($($t),*) -> $r>(p) }} }
    let nome = std::env::var("XCURSOR_THEME").ok().and_then(|n| std::ffi::CString::new(n).ok()); let tam = std::env::var("XCURSOR_SIZE").ok().and_then(|n| n.parse().ok()).unwrap_or(24); let t = g!(c"wl_cursor_theme_load", (S, c_int, P) -> P)(nome.as_ref().map_or(std::ptr::null(), |n| n.as_ptr()), tam, e.shm); if t.is_null() { return }
    let f = g!(c"wl_cursor_theme_get_cursor", (P, S) -> *const u8); let mut k = f(t, c"default".as_ptr()); if k.is_null() { k = f(t, c"left_ptr".as_ptr()) } if k.is_null() { return } let im = **(k.add(8) as *const *const P as *const *const P); let b = g!(c"wl_cursor_image_get_buffer", (P) -> P)(im); if b.is_null() { return }
    let v = *(im as *const [u32; 4]); let s = e.novo(e.comp, 0, core(c"wl_surface_interface"), &[0]); e.manda(s, 1, &[b as u64, 0, 0]); e.manda(s, 2, &[0, 0, v[0] as u64, v[1] as u64]); e.manda(s, 6, &[]); e.cursor = Some((s, v[2] as i32, v[3] as i32)); }
#[allow(static_mut_refs)] pub unsafe fn copiar() { let Some(e) = E.as_mut() else { return }; if e.dados.is_null() { return } let f = e.novo(e.copias, 0, core(c"wl_data_source_interface"), &[0]); e.ouve(f, Q::Fonte); for t in [c"text/plain;charset=utf-8", c"UTF8_STRING", c"text/plain"] { e.manda(f, 0, &[t.as_ptr() as u64]) } e.manda(e.dados, 1, &[f as u64, e.gesto as u64]); e.fonte = f; (e.l.wl_display_flush)(e.dpy); }
static COLADO: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
/// The other program writes into a pipe; reading happens off the game's thread, because it may take a while.
#[allow(static_mut_refs)] pub unsafe fn colar() { use std::{io::Read, os::fd::FromRawFd}; let Some(e) = E.as_mut() else { return }; let Some((o, tipo)) = e.ofertas.iter().copied().find(|o| o.0 == e.copiado && !o.1.is_empty()) else { return };
    extern "C" { fn pipe2(f: *mut c_int, m: c_int) -> c_int; } let mut f = [0; 2]; if pipe2(f.as_mut_ptr(), 0o2000000) != 0 { return } e.manda(o, 1, &[tipo.as_ptr() as u64, f[1] as u64]); (e.l.wl_display_flush)(e.dpy); close(f[1]); let mut r = std::fs::File::from_raw_fd(f[0]);
    std::thread::spawn(move || { let (mut b, mut p) = (vec![], [0u8; 4096]); loop { if poll(&mut [f[0], 1], 1, 2000) <= 0 || b.len() > 1 << 16 { break } match r.read(&mut p) { Ok(n) if n > 0 => b.extend(&p[..n]), _ => break } } *COLADO.lock().unwrap() = Some(crate::janela::de_colar(&String::from_utf8_lossy(&b))) }); }
#[allow(static_mut_refs)] pub fn escala() -> f32 { unsafe { E.as_ref().map_or(1.0, |e| e.escala as f32 / 120.0) } }
#[allow(static_mut_refs)] pub fn toque() -> bool { unsafe { E.as_ref().is_some_and(|e| !e.toque.is_null()) } }
#[allow(static_mut_refs)] pub unsafe fn tela_cheia() { if let Some(e) = E.as_mut() { if e.cheia { e.manda(e.top, 12, &[]) } else { { let q = std::env::var("CAMADA_MONITOR").unwrap_or_default(); let s = e.saidas.iter().find(|s| s.1 == q).map_or(0, |s| s.0); e.manda(e.top, 11, &[s as u64]) } } (e.l.wl_display_flush)(e.dpy); } }
#[allow(static_mut_refs)] pub unsafe fn fd() -> Option<c_int> { E.as_ref().map(|e| (e.l.wl_display_get_fd)(e.dpy)) }
#[allow(static_mut_refs)] pub unsafe fn taxa() -> Option<f32> { E.as_ref().map(|e| e.hz).filter(|h| *h >= 15.0) }
#[allow(static_mut_refs)] pub unsafe fn mostrar_cursor(on: bool) { if let Some(e) = E.as_mut() { e.mostra = on; e.seta(on && e.trava.is_null()); (e.l.wl_display_flush)(e.dpy); } }
#[allow(static_mut_refs)] pub unsafe fn prender(on: bool) { let Some(e) = E.as_mut() else { return };
    e.presa = on; if on { e.trancar() } else if !e.trava.is_null() { e.apaga(e.trava, 0); e.trava = std::ptr::null_mut(); e.seta(e.mostra) } (e.l.wl_display_flush)(e.dpy); }
/// `c`: the open box. Only talks to the input method when something changes.
#[allow(static_mut_refs)] pub unsafe fn ime(c: Option<&Caixa>) { let Some(e) = E.as_mut() else { return }; let lg = |v: i32| (v as i64 * 120 / e.escala as i64) as i32; let q = c.map(|c| ([lg(c.x), lg(c.y), lg(c.w).max(1), lg(c.h).max(1)], c.senha)); if q == e.ime_quer { return } e.ime_quer = q; e.ime_pede(); (e.l.wl_display_flush)(e.dpy); }
/// The text sits on a transparent subsurface over the field the engine drew.
#[allow(static_mut_refs)] pub unsafe fn editar(c: Option<&Caixa>, t: &CStr) { let Some(e) = E.as_mut() else { return };
    let Some(c) = c else { if let Some([s, b, v]) = e.caixa.take() { e.apaga(v, 0); e.apaga(b, 0); e.apaga(s, 0); (e.l.wl_display_flush)(e.dpy); } return }; if e.sub.is_null() || e.vp.is_null() { return }
    let lg = |v: i32| (v as i64 * 120 / e.escala as i64) as u64;
    if e.caixa.is_none() { let s = e.novo(e.comp, 0, core(c"wl_surface_interface"), &[0]); let b = e.novo(e.sub, 1, core(c"wl_subsurface_interface"), &[0, s as u64, e.sup as u64]); e.manda(b, 1, &[lg(c.x), lg(c.y)]); e.manda(b, 5, &[]); let v = e.novo(e.vp, 1, e.i.v, &[0, s as u64]); e.manda(v, 2, &[lg(c.w).max(1), lg(c.h).max(1)]);
        let r = e.novo(e.comp, 1, core(c"wl_region_interface"), &[0]); e.manda(s, 5, &[r as u64]); e.apaga(r, 0); e.caixa = Some([s, b, v]) }
    let s = e.caixa.unwrap()[0]; let (w, h) = (c.w as usize, c.h as usize); let n = w * h * 4; let fd = syscall(319, c"camada".as_ptr(), 1u32) as c_int; if fd < 0 { return } if ftruncate(fd, n as i64) != 0 { close(fd); return } let m = mmap(std::ptr::null_mut(), n, 3, 1, fd, 0); if m as isize == -1 { close(fd); return }
    crate::janela::desenhar_memoria(m, c, t); munmap(m, n); let po = e.novo(e.shm, 0, core(c"wl_shm_pool_interface"), &[0, fd as u32 as u64, n as u64]); let b = e.novo(po, 0, core(c"wl_buffer_interface"), &[0, 0, w as u64, h as u64, (w * 4) as u64, 0]); e.ouve(b, Q::Buffer); e.apaga(po, 1); close(fd);
    e.manda(s, 1, &[b as u64, 0, 0]); e.manda(s, 2, &[0, 0, w as u64, h as u64]); e.manda(s, 6, &[]); (e.l.wl_display_flush)(e.dpy); }
/// The window only gets the keyboard after the first frame, which in the game comes from the engine.
#[cfg(test)] #[allow(static_mut_refs)] pub unsafe fn quadro_de_teste() { let e = E.as_mut().unwrap(); let (w, h) = e.fisico(); let n = (w * h * 4) as usize; let fd = syscall(319, c"t".as_ptr(), 1u32) as c_int; ftruncate(fd, n as i64); let po = e.novo(e.shm, 0, core(c"wl_shm_pool_interface"), &[0, fd as u32 as u64, n as u64]); let b = e.novo(po, 0, core(c"wl_buffer_interface"), &[0, 0, w as u64, h as u64, (w * 4) as u64, 1]); close(fd); let s = e.sup as P; e.manda(s, 1, &[b as u64, 0, 0]); e.manda(s, 2, &[0, 0, w as u64, h as u64]); e.manda(s, 6, &[]); (e.l.wl_display_flush)(e.dpy); }
unsafe fn caiu(e: &mut Est) -> Vec<Ev> { eprintln!("[window] Wayland connection lost: error {}", (e.l.wl_display_get_error)(e.dpy)); let mut v = std::mem::take(&mut e.ev); v.push(Ev::Close); v }
#[allow(static_mut_refs)] pub unsafe fn eventos() -> Vec<Ev> { let Some(e) = E.as_mut() else { return vec![] }; let d = e.dpy;
    while (e.l.wl_display_prepare_read)(d) != 0 { if (e.l.wl_display_dispatch_pending)(d) < 0 { return caiu(e) } } (e.l.wl_display_flush)(d); let mut f = [(e.l.wl_display_get_fd)(d), 1]; if poll(&mut f, 1, 0) > 0 { (e.l.wl_display_read_events)(d); } else { (e.l.wl_display_cancel_read)(d) } (e.l.wl_display_dispatch_pending)(d);
    if (e.l.wl_display_get_error)(d) != 0 { return caiu(e) }
    if let Some((k, t)) = e.segura { if e.rep.0 > 0 && Instant::now() >= t { e.segura = Some((k, Instant::now() + Duration::from_millis(1000 / e.rep.0 as u64))); e.tecla_ev(k, true, true) } }
    if let Some(t) = COLADO.lock().unwrap().take() { e.ev.push(Ev::Cola(t)) } std::mem::take(&mut e.ev) }
