//! JavaVM/JNIEnv: object model and function table. The classes' behaviour is in java.rs.
use crate::c::*;
use std::{collections::{HashMap, VecDeque}, sync::{atomic::{AtomicBool, AtomicI64, Ordering::SeqCst}, Mutex}};
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum V { I(i64), F(f32), D(f64), L(usize) }
impl V {
    pub fn l(self) -> usize { if let V::L(x) = self { x } else { 0 } }
    pub fn i(self) -> i64 { match self { V::I(x) => x, V::L(x) => x as i64, V::F(f) => f as i64, V::D(f) => f as i64 } }
    fn bits(self) -> usize { match self { V::I(x) => x as usize, V::F(f) => f.to_bits() as usize, V::D(f) => f.to_bits() as usize, V::L(x) => x } }
}
pub enum K { Class, Str(std::ffi::CString), Obj, Prim(Vec<u8>, usize), Arr(Vec<usize>), Map(Vec<(usize, usize)>), Buf(usize, i64) }
/// Lives while there are references (`rc`): the thread's locals, the native code's globals and the ones inside lists and fields.
pub struct O { pub class: String, pub k: Mutex<K>, pub f: Mutex<HashMap<String, V>>, rc: AtomicI64, lixo: AtomicBool }
pub struct M { pub class: String, pub name: String, pub sig: String, pub st: bool, pub args: Vec<u8>, pub ret: u8 }
type E = P;
type R = usize;
/// Creates an object with a local reference on the current thread, as Java does.
pub fn new(class: &str, k: K) -> R {
    for x in filhos(&k) { segura(x) } VIVOS.fetch_add(1, SeqCst); CRIADOS.fetch_add(1, SeqCst); conta(class, &k, 1);
    let o = Box::into_raw(Box::new(O { class: class.into(), k: Mutex::new(k), f: Default::default(), rc: AtomicI64::new(1), lixo: AtomicBool::new(false) })) as R;
    let _ = LOCAIS.try_with(|l| l.borrow_mut().v.push(o)); o
}
// ---- lifetime
const FIXO: i64 = 1 << 40;
/// CAMADA_OBJETOS=1: live objects by class, shown on exit (to look for leaks). Texts are listed with the start of their content.
static CLASSES: Mutex<Option<HashMap<String, i64>>> = Mutex::new(None);
fn conta(c: &str, k: &K, n: i64) { static L: std::sync::OnceLock<bool> = std::sync::OnceLock::new(); if *L.get_or_init(|| std::env::var_os("CAMADA_OBJETOS").is_some()) { let c = if let K::Str(t) = k { format!("{c} {:?}", t.to_string_lossy().chars().take(24).collect::<String>()) } else { c.to_string() }; *CLASSES.lock().unwrap().get_or_insert_default().entry(c).or_default() += n; } }
pub fn mostra_classes() { if let Some(m) = &*CLASSES.lock().unwrap() { let mut v: Vec<_> = m.iter().filter(|x| *x.1 > 1).collect(); v.sort_by_key(|x| -x.1); for (c, n) in v.iter().take(25) { println!("     {n:6} {c}") } } }
pub static VIVOS: AtomicI64 = AtomicI64::new(0);
pub static CRIADOS: AtomicI64 = AtomicI64::new(0);
/// The thread's local references. `marca` is where the current frame starts; `pilha` keeps the marks of PushLocalFrame.
#[derive(Default)] struct Locais { v: Vec<R>, marca: usize, pilha: Vec<usize> }
impl Locais { fn corta(&mut self, n: usize) -> Vec<R> { if n < self.v.len() { self.v.split_off(n) } else { vec![] } } }
impl Drop for Locais { fn drop(&mut self) { for o in self.v.drain(..) { solta(o) } } }
thread_local! { static LOCAIS: std::cell::RefCell<Locais> = Default::default(); }
fn filhos(k: &K) -> Vec<R> { match k { K::Arr(v) => v.clone(), K::Map(v) => v.iter().flat_map(|e| [e.0, e.1]).collect(), _ => vec![] } }
pub fn segura(o: R) { if let Some(x) = obj(o) { x.rc.fetch_add(1, SeqCst); } }
pub fn solta(o: R) { if let Some(x) = obj(o) { let n = x.rc.fetch_sub(1, SeqCst); if n <= 0 { x.rc.fetch_add(1, SeqCst); } else if n == 1 { descarta(o, x) } } }
/// Objects kept in Rust global variables never leave memory.
pub fn fixo(o: R) -> R { if let Some(x) = obj(o) { x.rc.fetch_add(FIXO, SeqCst); } o }
/// Only frees 2 s after the last reference: another thread may have just read the object from a field or a list.
fn descarta(o: R, x: &O) {
    static Q: Mutex<VecDeque<(std::time::Instant, R)>> = Mutex::new(VecDeque::new());
    if x.lixo.swap(true, SeqCst) { return }
    // releasing a child lands here again: without this mark, each level cleaned 64 more and a long queue overflowed the stack
    thread_local! { static LIMPANDO: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; } let dentro = LIMPANDO.replace(true);
    let mut velhos = vec![]; { let mut q = Q.lock().unwrap(); q.push_back((std::time::Instant::now(), o)); while !dentro && velhos.len() < 64 && q.front().is_some_and(|e| e.0.elapsed().as_millis() >= CARENCIA) { velhos.push(q.pop_front().unwrap().1) } }
    for o in velhos { let x = obj(o).unwrap();
        if x.rc.load(SeqCst) > 0 { x.lixo.store(false, SeqCst); if x.rc.load(SeqCst) == 0 { descarta(o, x) } continue }
        let x = unsafe { Box::from_raw(o as *mut O) }; VIVOS.fetch_sub(1, SeqCst); conta(&x.class, &x.k.lock().unwrap(), -1); for c in filhos(&x.k.lock().unwrap()) { solta(c) } for v in x.f.lock().unwrap().values() { if let V::L(c) = v { solta(*c) } } }
    LIMPANDO.set(dentro);
}
const CARENCIA: u128 = if cfg!(test) { 20 } else { 2000 };
fn local(o: R) -> R { if obj(o).is_some_and(|x| x.rc.load(SeqCst) < FIXO) { segura(o);
    let v = LOCAIS.try_with(|l| { let mut l = l.borrow_mut(); l.v.push(o); if l.marca == 0 && l.pilha.is_empty() && l.v.len() > TETO { l.v.drain(..TETO / 2).collect() } else { vec![] } }).unwrap_or_default(); for x in v { solta(x) } } o }
/// An engine thread that never returns to Java has no frame to release what it forgets (e.g. NativeTextBoxInfo). Past this number the oldest ones go; old Android versions crashed the app at 512.
const TETO: usize = 16384;
/// Everything created while it exists loses its local reference at the end, as when a native method returns.
pub struct Quadro { marca: usize, ini: usize }
impl Quadro { pub fn novo() -> Quadro { LOCAIS.try_with(|l| { let mut l = l.borrow_mut(); let q = Quadro { marca: l.marca, ini: l.v.len() }; l.marca = q.ini; q }).unwrap_or_else(|_| Quadro { marca: 0, ini: usize::MAX }) } }
impl Drop for Quadro { fn drop(&mut self) { let v = LOCAIS.try_with(|l| { let mut l = l.borrow_mut(); l.marca = self.marca; l.corta(self.ini) }).unwrap_or_default(); for o in v { solta(o) } } }
/// Runs `f` in a frame of its own; only the result goes to the outer frame.
fn em_quadro(f: impl FnOnce() -> V) -> V { let q = Quadro::novo(); let r = f(); if let V::L(o) = r { segura(o); drop(q); local(o); solta(o) } r }
unsafe extern "C" fn push_frame(_: E, _: c_int) -> c_int { let _ = LOCAIS.try_with(|l| { let mut l = l.borrow_mut(); let (m, n) = (l.marca, l.v.len()); l.pilha.push(m); l.marca = n; }); 0 }
unsafe extern "C" fn pop_frame(_: E, r: R) -> R { segura(r); let v = LOCAIS.try_with(|l| { let mut l = l.borrow_mut(); let Some(m) = l.pilha.pop() else { return vec![] }; let n = l.marca; l.marca = m; l.corta(n) }).unwrap_or_default(); for o in v { solta(o) } local(r); solta(r); r }
unsafe extern "C" fn mais(_: E, o: R) -> R { segura(o); o }
unsafe extern "C" fn menos(_: E, o: R) { solta(o) }
unsafe extern "C" fn novo_local(_: E, o: R) -> R { local(o) }
unsafe extern "C" fn del_local(_: E, o: R) { if o == 0 { return }
    let tinha = LOCAIS.try_with(|l| { let mut l = l.borrow_mut(); let Some(i) = l.v.iter().rposition(|x| *x == o) else { return false }; l.v[i] = 0; while l.v.len() > l.marca && l.v.last() == Some(&0) { l.v.pop(); } true }).unwrap_or(false); if tinha { solta(o) } }
/// Changes a field's value, taking care of the references.
pub fn poe(o: &O, k: &str, v: V) { if let V::L(x) = v { segura(x) } let a = o.f.lock().unwrap().insert(k.into(), v); if let Some(V::L(x)) = a { solta(x) } }
pub fn obj(o: R) -> Option<&'static O> { if o == 0 { None } else { Some(unsafe { &*(o as *const O) }) } }
pub fn s(t: &str) -> R { new("java/lang/String", K::Str(std::ffi::CString::new(t.replace('\0', "")).unwrap())) }
pub fn class(n: &str) -> R {
    static C: Mutex<Option<HashMap<String, R>>> = Mutex::new(None);
    let n = n.replace('.', "/"); *C.lock().unwrap().get_or_insert_default().entry(n.clone()).or_insert_with(|| fixo(new(&n, K::Class)))
}
pub fn text(o: R) -> Option<String> { if let K::Str(t) = &*obj(o)?.k.lock().unwrap() { Some(t.to_string_lossy().into_owned()) } else { None } }
/// Creates an object with fields.
pub fn with(c: &str, f: &[(&str, V)]) -> R { let o = new(c, K::Obj); for (k, v) in f { poe(obj(o).unwrap(), k, *v) } o }
pub fn cname(o: R) -> String { classe(o).into() }
/// The same without a copy, for what runs on every call. Good while the caller holds the object.
pub fn classe<'a>(o: R) -> &'a str { obj(o).map_or("null", |o| &o.class) }
pub fn show(v: V) -> String { match v { V::L(0) => "null".into(), V::L(o) => match &*obj(o).unwrap().k.lock().unwrap() { K::Str(t) => { let t = t.to_string_lossy(); if t.contains("ROBLOSECURITY") { "\"(session omitted)\"".into() } else { format!("{:?}", t.chars().take(160).collect::<String>()) } }, K::Class => format!("class {}", obj(o).unwrap().class),
    K::Prim(v, z) => format!("prim[{}]", v.len() / z), K::Arr(v) => format!("list[{}]", v.len()), _ => format!("<{}>", obj(o).unwrap().class) }, V::I(i) => i.to_string(), V::F(f) => f.to_string(), V::D(f) => f.to_string() } }

unsafe extern "C" fn version(_: E) -> c_int { 0x10006 }
unsafe extern "C" fn find(_: E, n: S) -> R { class(&txt(n)) }
unsafe extern "C" fn zero() -> R { 0 }
unsafe extern "C" fn tipo_ref(_: E, o: R) -> c_int { if o == 0 { 0 } else { 2 } }
unsafe extern "C" fn iseq(_: E, a: R, b: R) -> u8 { (a == b) as u8 }
unsafe extern "C" fn superc(_: E, _c: R) -> R { class("java/lang/Object") }
unsafe extern "C" fn assignable(_: E, a: R, b: R) -> u8 { is_a(&cname(a), &cname(b)) as u8 }
fn is_a(a: &str, b: &str) -> bool { a == b || b == "java/lang/Object" || matches!((a, b), ("java/util/ArrayList", "java/util/List" | "java/util/Collection") | ("java/util/HashMap", "java/util/Map") | ("java/lang/Integer" | "java/lang/Long" | "java/lang/Double" | "java/lang/Float", "java/lang/Number"))
    || matches!((a, b), ("com/roblox/client/startup/MainGameActivity", "com/google/androidgamesdk/GameActivity" | "android/app/Activity" | "android/content/Context")) }
unsafe extern "C" fn inst(_: E, o: R, c: R) -> u8 { (o == 0 || is_a(&cname(o), &cname(c))) as u8 }
unsafe extern "C" fn oclass(_: E, o: R) -> R { if o == 0 { return 0 } class(&if matches!(&*obj(o).unwrap().k.lock().unwrap(), K::Class) { "java/lang/Class".into() } else { cname(o) }) }
unsafe extern "C" fn alloc(_: E, c: R) -> R { crate::java::alloc(&cname(c)) }
fn parse(sig: &str) -> (Vec<u8>, u8) {
    let b = sig.as_bytes(); if b.first() != Some(&b'(') { return (vec![], *b.first().unwrap_or(&b'V')) }
    let (mut i, mut a) = (1, vec![]);
    while i < b.len() && b[i] != b')' { let mut t = b[i]; while b[i] == b'[' { t = b'L'; i += 1 } if b[i] == b'L' { while b[i] != b';' { i += 1 } t = b'L' } i += 1; a.push(t) }
    (a, match b.get(i + 1) { Some(b'[') => b'L', Some(c) => *c, None => b'V' })
}
fn mkid(c: R, n: S, sg: S, st: bool) -> R {
    static IDS: Mutex<Option<HashMap<(R, String, String, bool), R>>> = Mutex::new(None);
    let (name, sig) = unsafe { (txt(n), txt(sg)) };
    *IDS.lock().unwrap().get_or_insert_default().entry((c, name.clone(), sig.clone(), st)).or_insert_with(|| { let (args, ret) = parse(&sig);
        Box::leak(Box::new(M { class: cname(c), name, sig, st, args, ret })) as *mut M as R })
}
unsafe extern "C" fn mid(_: E, c: R, n: S, s: S) -> R { mkid(c, n, s, false) }
unsafe extern "C" fn smid(_: E, c: R, n: S, s: S) -> R { mkid(c, n, s, true) }
// x86-64 va_list: {u32 gp, u32 fp, *overflow, *regs}
unsafe fn va(m: &M, ap: *mut [u64; 3]) -> Vec<V> {
    let gp = ap as *mut u32; let fp = gp.add(1); let ov = (ap as *mut u64).add(1); let regs = (*ap)[2];
    let gi = || { if *gp < 48 { let v = *((regs + *gp as u64) as *const u64); *gp += 8; v } else { let v = *(*ov as *const u64); *ov += 8; v } };
    let fi = || { if *fp < 176 { let v = *((regs + *fp as u64) as *const f64); *fp += 16; v } else { let v = *(*ov as *const f64); *ov += 8; v } };
    m.args.iter().map(|t| match t { b'F' => V::F(fi() as f32), b'D' => V::D(fi()), t => cast(*t, gi()) }).collect()
}
fn cast(t: u8, x: u64) -> V { match t { b'L' => V::L(x as usize), b'J' => V::I(x as i64), b'Z' => V::I((x as u8 != 0) as i64), b'B' => V::I(x as i8 as i64), b'S' => V::I(x as i16 as i64), b'C' => V::I(x as u16 as i64), b'F' => V::F(f32::from_bits(x as u32)), b'D' => V::D(f64::from_bits(x)), _ => V::I(x as i32 as i64) } }
fn run(o: R, m: *const M, a: Vec<V>) -> usize {
    if m.is_null() { return 0 } let m = unsafe { &*m };
    let r = em_quadro(|| crate::java::call(o, m, &a).unwrap_or(V::I(0))); if m.ret != b'L' { if let V::L(_) = r { return r.i() as usize } }
    match (m.ret, r) { (b'F', V::I(i)) => (i as f32).to_bits() as usize, (b'D', V::I(i)) => (i as f64).to_bits() as usize, _ => r.bits() }
}
#[no_mangle] unsafe extern "C" fn jni_call_v(_: E, o: R, m: *const M, ap: *mut [u64; 3]) -> usize { let a = if m.is_null() { vec![] } else { va(&*m, ap) }; run(o, m, a) }
unsafe fn jv(m: *const M, j: *const u64) -> Vec<V> { if m.is_null() { return vec![] } (*m).args.iter().enumerate().map(|(i, t)| cast(*t, *j.add(i))).collect() }
#[no_mangle] unsafe extern "C" fn jni_call_a(_: E, o: R, m: *const M, j: *const u64) -> usize { run(o, m, jv(m, j)) }
fn build(c: R, m: *const M, a: Vec<V>) -> R { crate::java::construct(&cname(c), unsafe { &*m }, &a) }
#[no_mangle] unsafe extern "C" fn jni_new_v(_: E, c: R, m: *const M, ap: *mut [u64; 3]) -> R { build(c, m, va(&*m, ap)) }
unsafe extern "C" fn new_a(_: E, c: R, m: *const M, j: *const u64) -> R { build(c, m, jv(m, j)) }
#[no_mangle] unsafe extern "C" fn jni_getf(_: E, o: R, m: *const M) -> usize {
    if m.is_null() || o == 0 { return 0 } let m = &*m;
    em_quadro(|| { let v = obj(o).unwrap().f.lock().unwrap().get(&m.name).copied(); v.or_else(|| crate::java::field(o, m)).unwrap_or(V::I(0)) }).bits()
}
unsafe extern "C" fn setf<const T: u8>(_: E, o: R, m: *const M, x: u64) { if let Some(o) = obj(o) { poe(o, &(*m).name, cast(T, x)) } }
unsafe extern "C" fn setff(_: E, o: R, m: *const M, x: f32) { if let Some(o) = obj(o) { o.f.lock().unwrap().insert((*m).name.clone(), V::F(x)); } }
unsafe extern "C" fn setfd(_: E, o: R, m: *const M, x: f64) { if let Some(o) = obj(o) { o.f.lock().unwrap().insert((*m).name.clone(), V::D(x)); } }
crate::va3!("va3_call" => "jni_call_v", "va3_new" => "jni_new_v");
// The V/A versions and Get<Type>Field also have to return float/double in xmm0.
std::arch::global_asm!("ret_v:", "sub rsp, 8", "call jni_call_v", "movq xmm0, rax", "add rsp, 8", "ret",
    "ret_a:", "sub rsp, 8", "call jni_call_a", "movq xmm0, rax", "add rsp, 8", "ret", "ret_f:", "sub rsp, 8", "call jni_getf", "movq xmm0, rax", "add rsp, 8", "ret");
extern "C" { fn va3_call(); fn va3_new(); fn ret_v(); fn ret_a(); fn ret_f(); }

unsafe extern "C" fn throw(_: E, c: R, m: S) -> c_int { eprintln!("[jni] ThrowNew {}: {}", cname(c), txt(m)); 0 }
unsafe extern "C" fn fatal(_: E, m: S) { eprintln!("[jni] FatalError: {}", txt(m)); std::process::abort() }
unsafe extern "C" fn sutf(_: E, t: S) -> R { if t.is_null() { 0 } else { new("java/lang/String", K::Str(std::ffi::CStr::from_ptr(t).to_owned())) } }
unsafe extern "C" fn sutf16(_: E, p: *const u16, n: c_int) -> R { s(&String::from_utf16_lossy(std::slice::from_raw_parts(p, n as usize))) }
unsafe extern "C" fn slen(_: E, o: R) -> c_int { text(o).unwrap_or_default().encode_utf16().count() as c_int }
unsafe extern "C" fn sbytes(_: E, o: R) -> c_int { text(o).unwrap_or_default().len() as c_int }
unsafe extern "C" fn sget(_: E, o: R, c: *mut u8) -> S { if !c.is_null() { *c = 0 } if let Some(x) = obj(o) { if let K::Str(t) = &*x.k.lock().unwrap() { segura(o); return t.as_ptr() } } std::ptr::null() }
unsafe extern "C" fn solta_dados(_: E, o: R, p: P) { if !p.is_null() { solta(o) } }
/// Mode 1 (JNI_COMMIT) returns the data but keeps using the pointer.
unsafe extern "C" fn solta_prim(_: E, o: R, p: P, modo: c_int) { if modo != 1 && !p.is_null() { solta(o) } }
unsafe extern "C" fn s16(_: E, o: R, c: *mut u8) -> *const u16 { if !c.is_null() { *c = 1 } let mut v: Vec<u16> = text(o).unwrap_or_default().encode_utf16().collect(); v.push(0); Box::leak(v.into_boxed_slice()).as_ptr() }
unsafe extern "C" fn s16free(_: E, _: R, p: *mut u16) { if p.is_null() { return } let mut n = 0; while *p.add(n) != 0 { n += 1 } drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(p, n + 1))) }
unsafe extern "C" fn sregion(_: E, o: R, a: c_int, n: c_int, b: *mut u16) { for (i, c) in text(o).unwrap_or_default().encode_utf16().skip(a as usize).take(n as usize).enumerate() { *b.add(i) = c } }
unsafe extern "C" fn suregion(_: E, o: R, a: c_int, n: c_int, b: *mut u8) { let t: String = String::from_utf16_lossy(&text(o).unwrap_or_default().encode_utf16().skip(a as usize).take(n as usize).collect::<Vec<_>>()); std::ptr::copy_nonoverlapping(t.as_ptr(), b, t.len()); *b.add(t.len()) = 0 }
unsafe extern "C" fn alen(_: E, o: R) -> c_int { match obj(o).map(|o| o.k.lock().unwrap()).as_deref() { Some(K::Prim(v, z)) => (v.len() / z) as _, Some(K::Arr(v)) => v.len() as _, _ => 0 } }
unsafe extern "C" fn oarr(_: E, n: c_int, c: R, i: R) -> R { new(&format!("[L{};", cname(c)), K::Arr(vec![i; n.max(0) as usize])) }
unsafe extern "C" fn oaget(_: E, a: R, i: c_int) -> R { if let Some(K::Arr(v)) = obj(a).map(|o| o.k.lock().unwrap()).as_deref() { return local(v.get(i as usize).copied().unwrap_or(0)) } 0 }
unsafe extern "C" fn oaset(_: E, a: R, i: c_int, x: R) { if let Some(K::Arr(v)) = obj(a).map(|o| o.k.lock().unwrap()).as_deref_mut() { if let Some(e) = v.get_mut(i as usize) { segura(x); solta(std::mem::replace(e, x)) } } }
const PN: [&str; 8] = ["[Z", "[B", "[C", "[S", "[I", "[J", "[F", "[D"];
unsafe extern "C" fn parr<const T: usize, const Z: usize>(_: E, n: c_int) -> R { new(PN[T], K::Prim(vec![0; n.max(0) as usize * Z], Z)) }
pub fn bytes(b: &[u8]) -> R { new("[B", K::Prim(b.to_vec(), 1)) }
unsafe extern "C" fn pget(_: E, a: R, c: *mut u8) -> *mut u8 { if !c.is_null() { *c = 0 } if let Some(K::Prim(v, _)) = obj(a).map(|o| o.k.lock().unwrap()).as_deref_mut() { segura(a); v.as_mut_ptr() } else { std::ptr::null_mut() } }
unsafe extern "C" fn rget(_: E, a: R, s: c_int, n: c_int, b: *mut u8) { if let Some(K::Prim(v, z)) = obj(a).map(|o| o.k.lock().unwrap()).as_deref() { if let Some(x) = v.get(s as usize * z..(s + n) as usize * z) { std::ptr::copy_nonoverlapping(x.as_ptr(), b, x.len()) } } }
unsafe extern "C" fn rset(_: E, a: R, s: c_int, n: c_int, b: *const u8) { if let Some(K::Prim(v, z)) = obj(a).map(|o| o.k.lock().unwrap()).as_deref_mut() { let z = *z; if let Some(x) = v.get_mut(s as usize * z..(s + n) as usize * z) { std::ptr::copy_nonoverlapping(b, x.as_mut_ptr(), x.len()) } } }
unsafe extern "C" fn nbuf(_: E, a: usize, n: i64) -> R { new("java/nio/DirectByteBuffer", K::Buf(a, n)) }
unsafe extern "C" fn bufa(_: E, o: R) -> usize { if let Some(K::Buf(a, _)) = obj(o).map(|o| o.k.lock().unwrap()).as_deref() { *a } else { 0 } }
unsafe extern "C" fn bufc(_: E, o: R) -> i64 { if let Some(K::Buf(_, n)) = obj(o).map(|o| o.k.lock().unwrap()).as_deref() { *n } else { -1 } }
pub static NATIVES: Mutex<Option<HashMap<String, usize>>> = Mutex::new(None);
unsafe extern "C" fn regnat(_: E, c: R, m: *const [usize; 3], n: c_int) -> c_int {
    for i in 0..n as usize { let e = *m.add(i); NATIVES.lock().unwrap().get_or_insert_default().insert(format!("{}.{}", cname(c), txt(e[0] as S)), e[2]); } 0 }
unsafe extern "C" fn getvm(_: E, o: *mut usize) -> c_int { *o = &raw const VM as usize; 0 }
unsafe extern "C" fn attach(_: P, o: *mut usize, _: P) -> c_int { ATT.with(|a| a.set(true)); *o = env() as usize; 0 }
unsafe extern "C" fn detach(_: P) -> c_int { ATT.with(|a| a.set(false)); let v = LOCAIS.try_with(|l| { let mut l = l.borrow_mut(); let n = l.marca; l.corta(n) }).unwrap_or_default(); for o in v { solta(o) } 0 }
unsafe extern "C" fn getenv(_: P, o: *mut usize, _: c_int) -> c_int { if ATT.with(|a| a.get()) { *o = env() as usize; 0 } else { *o = 0; -2 } }
thread_local! { static ATT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
unsafe extern "C" fn missing(i: usize) -> ! { eprintln!("[jni] JNI function no. {i} not implemented yet"); _exit(71) }
static mut TAB: [usize; 233] = [0; 233];
static mut VTAB: [usize; 8] = [0; 8];
static mut VM: usize = 0;
pub fn vm() -> P { &raw mut VM as P }
/// Each thread has its own JNIEnv: the engine replaces its function table with one of its own.
pub fn env() -> P { thread_local! { static E: *mut usize = Box::leak(Box::new(&raw const TAB as usize)); } E.with(|e| *e as P) }
/// Only once: filling the table again while another thread uses it would crash that thread.
pub unsafe fn init() { static U: std::sync::Once = std::sync::Once::new(); U.call_once(|| unsafe { monta() }) }
unsafe fn monta() {
    ATT.with(|a| a.set(true));
    for i in 0..233usize { let mut c = vec![0x48, 0xbf]; c.extend(i.to_le_bytes()); c.extend([0x48, 0xb8]); c.extend((missing as *const () as usize).to_le_bytes()); c.extend([0xff, 0xe0]); TAB[i] = crate::bionic::code(&c); }
    macro_rules! s { ($($r:expr => $f:expr),* $(,)?) => { $(for i in $r { TAB[i] = $f as *const () as usize; })* } }
    s! { [4] => version, [6] => find, [10] => superc, [11] => assignable, [13, 15, 16, 17, 26, 216, 217, 218, 228] => zero, [19] => push_frame, [20] => pop_frame, [21, 226] => mais, [22, 227] => menos, [23] => del_local, [25] => novo_local, [170] => solta_dados, [223] => solta_prim, [232] => tipo_ref, [14] => throw, [18] => fatal,
        [24] => iseq, [27] => alloc, [28] => va3_new, [29] => jni_new_v, [30] => new_a, [31] => oclass, [32] => inst, [33, 94] => mid, [113, 144] => smid,
        [163] => sutf16, [164] => slen, [165, 224] => s16, [166, 225] => s16free, [167] => sutf, [168] => sbytes, [169] => sget, [171] => alen, [172] => oarr, [173] => oaget, [174] => oaset,
        [175] => parr::<0, 1>, [176] => parr::<1, 1>, [177] => parr::<2, 2>, [178] => parr::<3, 2>, [179] => parr::<4, 4>, [180] => parr::<5, 8>, [181] => parr::<6, 4>, [182] => parr::<7, 8>,
        183..191 => pget, [222] => pget, 191..199 => solta_prim, 199..207 => rget, 207..215 => rset, [215] => regnat, [219] => getvm, [220] => sregion, [221] => suregion, [229] => nbuf, [230] => bufa, [231] => bufc }
    for b in [34, 114] { for i in 0..30 { TAB[b + i] = [va3_call as *const () as usize, ret_v as *const () as usize, ret_a as *const () as usize][i % 3]; } }
    for b in [95, 145] { for i in 0..9 { TAB[b + i] = ret_f as *const () as usize; } }
    for b in [104, 154] { TAB[b] = setf::<b'L'> as *const () as usize; TAB[b + 1] = setf::<b'Z'> as *const () as usize; TAB[b + 2] = setf::<b'B'> as *const () as usize; TAB[b + 3] = setf::<b'C'> as *const () as usize;
        TAB[b + 4] = setf::<b'S'> as *const () as usize; TAB[b + 5] = setf::<b'I'> as *const () as usize; TAB[b + 6] = setf::<b'J'> as *const () as usize; TAB[b + 7] = setff as *const () as usize; TAB[b + 8] = setfd as *const () as usize; }
    VTAB[3] = zero as *const () as usize; VTAB[4] = attach as *const () as usize; VTAB[5] = detach as *const () as usize; VTAB[6] = getenv as *const () as usize; VTAB[7] = VTAB[4];
    VM = &raw const VTAB as usize;
}
#[cfg(test)]
mod t { use super::*; #[test] fn signature() { assert_eq!(parse("(ILjava/lang/String;[[FZ)[B"), (b"ILLZ".to_vec(), b'L')); assert_eq!(parse("()V"), (vec![], b'V')); }
    #[test] fn variadic() { unsafe { init();
        let m = mkid(class("t/T"), c"eco".as_ptr(), c"(IFDJIIIIIF)F".as_ptr(), true);
        type F = unsafe extern "C" fn(P, R, R, ...) -> f32; let f: F = std::mem::transmute(TAB[114 + 18]);
        // the echo adds everything up; covers registers and stack
        assert_eq!(f(env(), class("t/T"), m, 1i32, 2.5f64, 4.0f64, 8i64, 1i32, 1i32, 1i32, 1i32, 1i32, 0.25f64), 20.75); } }
    /// Creating, keeping, returning and deleting the way the engine does can't leave anything behind, and what still has an owner can't disappear.
    #[test] fn lifetime() { unsafe { init(); let e = env(); std::thread::spawn(move || { let e = env(); let _ = e;
        macro_rules! j { ($i:expr, ($($t:ty),*) -> $r:ty) => { std::mem::transmute::<usize, unsafe extern "C" fn(P $(, $t)*) -> $r>(TAB[$i]) } }
        let lista = j!(172, (c_int, R, R) -> R)(e, 4, class("java/lang/String"), 0); let rc = |o: R| obj(o).unwrap().rc.load(SeqCst);
        let t = j!(167, (S) -> R)(e, c"oi".as_ptr()); assert_eq!(rc(t), 1); j!(174, (R, c_int, R) -> ())(e, lista, 2, t); j!(23, (R) -> ())(e, t); assert_eq!(rc(t), 1); // only the list holds it
        let u = j!(173, (R, c_int) -> R)(e, lista, 2); assert_eq!((u, rc(t)), (t, 2)); let g = j!(21, (R) -> R)(e, u); j!(23, (R) -> ())(e, u); j!(23, (R) -> ())(e, u); assert_eq!(rc(t), 2); // deleting again doesn't count
        j!(174, (R, c_int, R) -> ())(e, lista, 2, 0); assert_eq!(rc(t), 1); let p = j!(169, (R, *mut u8) -> S)(e, g, std::ptr::null_mut()); j!(22, (R) -> ())(e, g); assert_eq!(rc(t), 1); assert_eq!(txt(p), "oi"); j!(170, (R, S) -> ())(e, t, p); assert_eq!(rc(t), 0);
        j!(19, (c_int) -> c_int)(e, 8); let a = s("a"); let b = s("b"); let b2 = j!(20, (R) -> R)(e, b); assert_eq!((rc(a), rc(b), b2), (0, 1, b));
        let q = Quadro::novo(); let c = with("X", &[("f", V::L(b))]); assert_eq!(rc(b), 2); drop(q); assert_eq!(rc(c), 0);
        assert_eq!(rc(class("X")) / FIXO, 1);
        // load: 200 thousand objects with children over several rounds; memory has to settle
        std::thread::spawn(|| { for _ in 0..50_000 { local(s("esquecido")); } LOCAIS.with(|l| assert!(l.borrow().v.len() <= TETO)); let _q = Quadro::novo(); for _ in 0..10 { local(s("x")); } LOCAIS.with(|l| assert!(l.borrow().marca > 0)) }).join().unwrap();
        let ini = VIVOS.load(SeqCst); for r in 0..20 { for _ in 0..10_000 { let _q = Quadro::novo(); let x = s("filho"); let _ = with("Pai", &[("f", V::L(x))]); } std::thread::sleep(std::time::Duration::from_millis(5)); let _ = r; }
        for _ in 0..4000 { let _q = Quadro::novo(); s("x"); std::thread::sleep(std::time::Duration::from_micros(20)); } let v = VIVOS.load(SeqCst) - ini; assert!(v < 60_000, "{v} left over");
    }).join().unwrap(); let _ = e; } } }
