//! JavaVM/JNIEnv: modelo de objetos e tabela de funções. O comportamento das classes fica em java.rs.
use crate::c::*;
use std::{collections::HashMap, sync::Mutex};
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum V { I(i64), F(f32), D(f64), L(usize) }
impl V {
    pub fn l(self) -> usize { if let V::L(x) = self { x } else { 0 } }
    pub fn i(self) -> i64 { match self { V::I(x) => x, V::L(x) => x as i64, V::F(f) => f as i64, V::D(f) => f as i64 } }
    fn bits(self) -> usize { match self { V::I(x) => x as usize, V::F(f) => f.to_bits() as usize, V::D(f) => f.to_bits() as usize, V::L(x) => x } }
}
pub enum K { Class, Str(std::ffi::CString), Obj, Prim(Vec<u8>, usize), Arr(Vec<usize>), Map(Vec<(usize, usize)>), Buf(usize, i64) }
/// Objetos nunca são liberados: o código nativo guarda referências sem que dê para saber até quando.
pub struct O { pub class: String, pub k: Mutex<K>, pub f: Mutex<HashMap<String, V>> }
pub struct M { pub class: String, pub name: String, pub sig: String, pub st: bool, args: Vec<u8>, pub ret: u8 }
type E = P;
type R = usize;
pub fn new(class: &str, k: K) -> R { Box::leak(Box::new(O { class: class.into(), k: Mutex::new(k), f: Default::default() })) as *mut O as R }
pub fn obj(o: R) -> Option<&'static O> { if o == 0 { None } else { Some(unsafe { &*(o as *const O) }) } }
pub fn s(t: &str) -> R { new("java/lang/String", K::Str(std::ffi::CString::new(t.replace('\0', "")).unwrap())) }
pub fn class(n: &str) -> R {
    static C: Mutex<Option<HashMap<String, R>>> = Mutex::new(None);
    let n = n.replace('.', "/"); *C.lock().unwrap().get_or_insert_default().entry(n.clone()).or_insert_with(|| new(&n, K::Class))
}
pub fn text(o: R) -> Option<String> { if let K::Str(t) = &*obj(o)?.k.lock().unwrap() { Some(t.to_string_lossy().into_owned()) } else { None } }
/// Cria um objeto com campos.
pub fn with(c: &str, f: &[(&str, V)]) -> R { let o = new(c, K::Obj); let mut g = obj(o).unwrap().f.lock().unwrap(); for (k, v) in f { g.insert(k.to_string(), *v); } drop(g); o }
pub fn cname(o: R) -> String { obj(o).map(|o| o.class.clone()).unwrap_or("null".into()) }
pub fn show(v: V) -> String { match v { V::L(0) => "null".into(), V::L(o) => match &*obj(o).unwrap().k.lock().unwrap() { K::Str(t) => { let t = t.to_string_lossy(); if t.contains("ROBLOSECURITY") { "\"(sessão omitida)\"".into() } else { format!("{:?}", t.chars().take(160).collect::<String>()) } }, K::Class => format!("class {}", obj(o).unwrap().class),
    K::Prim(v, z) => format!("prim[{}]", v.len() / z), K::Arr(v) => format!("lista[{}]", v.len()), _ => format!("<{}>", obj(o).unwrap().class) }, V::I(i) => i.to_string(), V::F(f) => f.to_string(), V::D(f) => f.to_string() } }

unsafe extern "C" fn version(_: E) -> c_int { 0x10006 }
unsafe extern "C" fn find(_: E, n: S) -> R { class(&txt(n)) }
unsafe extern "C" fn zero() -> R { 0 }
unsafe extern "C" fn same(_: E, o: R) -> R { o }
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
// va_list do x86-64: {u32 gp, u32 fp, *overflow, *regs}
unsafe fn va(m: &M, ap: *mut [u64; 3]) -> Vec<V> {
    let gp = ap as *mut u32; let fp = gp.add(1); let ov = (ap as *mut u64).add(1); let regs = (*ap)[2];
    let gi = || { if *gp < 48 { let v = *((regs + *gp as u64) as *const u64); *gp += 8; v } else { let v = *(*ov as *const u64); *ov += 8; v } };
    let fi = || { if *fp < 176 { let v = *((regs + *fp as u64) as *const f64); *fp += 16; v } else { let v = *(*ov as *const f64); *ov += 8; v } };
    m.args.iter().map(|t| match t { b'F' => V::F(fi() as f32), b'D' => V::D(fi()), t => cast(*t, gi()) }).collect()
}
fn cast(t: u8, x: u64) -> V { match t { b'L' => V::L(x as usize), b'J' => V::I(x as i64), b'Z' => V::I((x as u8 != 0) as i64), b'B' => V::I(x as i8 as i64), b'S' => V::I(x as i16 as i64), b'C' => V::I(x as u16 as i64), b'F' => V::F(f32::from_bits(x as u32)), b'D' => V::D(f64::from_bits(x)), _ => V::I(x as i32 as i64) } }
fn run(o: R, m: *const M, a: Vec<V>) -> usize {
    if m.is_null() { return 0 } let m = unsafe { &*m };
    let r = crate::java::call(o, m, &a).unwrap_or(V::I(0));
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
    let v = obj(o).unwrap().f.lock().unwrap().get(&m.name).copied();
    v.or_else(|| crate::java::field(o, m)).unwrap_or(V::I(0)).bits()
}
unsafe extern "C" fn setf<const T: u8>(_: E, o: R, m: *const M, x: u64) { if let Some(o) = obj(o) { o.f.lock().unwrap().insert((*m).name.clone(), cast(T, x)); } }
unsafe extern "C" fn setff(_: E, o: R, m: *const M, x: f32) { if let Some(o) = obj(o) { o.f.lock().unwrap().insert((*m).name.clone(), V::F(x)); } }
unsafe extern "C" fn setfd(_: E, o: R, m: *const M, x: f64) { if let Some(o) = obj(o) { o.f.lock().unwrap().insert((*m).name.clone(), V::D(x)); } }
crate::va3!("va3_call" => "jni_call_v", "va3_new" => "jni_new_v");
// As versões V/A e os Get<Tipo>Field também precisam devolver float/double em xmm0.
std::arch::global_asm!("ret_v:", "sub rsp, 8", "call jni_call_v", "movq xmm0, rax", "add rsp, 8", "ret",
    "ret_a:", "sub rsp, 8", "call jni_call_a", "movq xmm0, rax", "add rsp, 8", "ret", "ret_f:", "sub rsp, 8", "call jni_getf", "movq xmm0, rax", "add rsp, 8", "ret");
extern "C" { fn va3_call(); fn va3_new(); fn ret_v(); fn ret_a(); fn ret_f(); }

unsafe extern "C" fn throw(_: E, c: R, m: S) -> c_int { eprintln!("[jni] ThrowNew {}: {}", cname(c), txt(m)); 0 }
unsafe extern "C" fn fatal(_: E, m: S) { eprintln!("[jni] FatalError: {}", txt(m)); std::process::abort() }
unsafe extern "C" fn sutf(_: E, t: S) -> R { if t.is_null() { 0 } else { new("java/lang/String", K::Str(std::ffi::CStr::from_ptr(t).to_owned())) } }
unsafe extern "C" fn sutf16(_: E, p: *const u16, n: c_int) -> R { s(&String::from_utf16_lossy(std::slice::from_raw_parts(p, n as usize))) }
unsafe extern "C" fn slen(_: E, o: R) -> c_int { text(o).unwrap_or_default().encode_utf16().count() as c_int }
unsafe extern "C" fn sbytes(_: E, o: R) -> c_int { text(o).unwrap_or_default().len() as c_int }
unsafe extern "C" fn sget(_: E, o: R, c: *mut u8) -> S { if !c.is_null() { *c = 0 } if let Some(o) = obj(o) { if let K::Str(t) = &*o.k.lock().unwrap() { return t.as_ptr() } } std::ptr::null() }
unsafe extern "C" fn s16(_: E, o: R, c: *mut u8) -> *const u16 { if !c.is_null() { *c = 1 } let mut v: Vec<u16> = text(o).unwrap_or_default().encode_utf16().collect(); v.push(0); Box::leak(v.into_boxed_slice()).as_ptr() }
unsafe extern "C" fn s16free(_: E, _: R, p: *mut u16) { if p.is_null() { return } let mut n = 0; while *p.add(n) != 0 { n += 1 } drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(p, n + 1))) }
unsafe extern "C" fn sregion(_: E, o: R, a: c_int, n: c_int, b: *mut u16) { for (i, c) in text(o).unwrap_or_default().encode_utf16().skip(a as usize).take(n as usize).enumerate() { *b.add(i) = c } }
unsafe extern "C" fn suregion(_: E, o: R, a: c_int, n: c_int, b: *mut u8) { let t: String = String::from_utf16_lossy(&text(o).unwrap_or_default().encode_utf16().skip(a as usize).take(n as usize).collect::<Vec<_>>()); std::ptr::copy_nonoverlapping(t.as_ptr(), b, t.len()); *b.add(t.len()) = 0 }
unsafe extern "C" fn alen(_: E, o: R) -> c_int { match obj(o).map(|o| o.k.lock().unwrap()).as_deref() { Some(K::Prim(v, z)) => (v.len() / z) as _, Some(K::Arr(v)) => v.len() as _, _ => 0 } }
unsafe extern "C" fn oarr(_: E, n: c_int, c: R, i: R) -> R { new(&format!("[L{};", cname(c)), K::Arr(vec![i; n.max(0) as usize])) }
unsafe extern "C" fn oaget(_: E, a: R, i: c_int) -> R { if let Some(K::Arr(v)) = obj(a).map(|o| o.k.lock().unwrap()).as_deref() { v.get(i as usize).copied().unwrap_or(0) } else { 0 } }
unsafe extern "C" fn oaset(_: E, a: R, i: c_int, x: R) { if let Some(K::Arr(v)) = obj(a).map(|o| o.k.lock().unwrap()).as_deref_mut() { if let Some(e) = v.get_mut(i as usize) { *e = x } } }
const PN: [&str; 8] = ["[Z", "[B", "[C", "[S", "[I", "[J", "[F", "[D"];
unsafe extern "C" fn parr<const T: usize, const Z: usize>(_: E, n: c_int) -> R { new(PN[T], K::Prim(vec![0; n.max(0) as usize * Z], Z)) }
pub fn bytes(b: &[u8]) -> R { new("[B", K::Prim(b.to_vec(), 1)) }
unsafe extern "C" fn pget(_: E, a: R, c: *mut u8) -> *mut u8 { if !c.is_null() { *c = 0 } if let Some(K::Prim(v, _)) = obj(a).map(|o| o.k.lock().unwrap()).as_deref_mut() { v.as_mut_ptr() } else { std::ptr::null_mut() } }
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
unsafe extern "C" fn detach(_: P) -> c_int { ATT.with(|a| a.set(false)); 0 }
unsafe extern "C" fn getenv(_: P, o: *mut usize, _: c_int) -> c_int { if ATT.with(|a| a.get()) { *o = env() as usize; 0 } else { *o = 0; -2 } }
thread_local! { static ATT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
unsafe extern "C" fn missing(i: usize) -> ! { eprintln!("[jni] função JNI nº {i} ainda não implementada"); _exit(71) }
static mut TAB: [usize; 233] = [0; 233];
static mut VTAB: [usize; 8] = [0; 8];
static mut VM: usize = 0;
pub fn vm() -> P { &raw mut VM as P }
/// Cada thread tem o seu JNIEnv: o motor troca a tabela de funções dele por uma própria.
pub fn env() -> P { thread_local! { static E: *mut usize = Box::leak(Box::new(&raw const TAB as usize)); } E.with(|e| *e as P) }
pub unsafe fn init() {
    ATT.with(|a| a.set(true));
    for i in 0..233usize { let mut c = vec![0x48, 0xbf]; c.extend(i.to_le_bytes()); c.extend([0x48, 0xb8]); c.extend((missing as *const () as usize).to_le_bytes()); c.extend([0xff, 0xe0]); TAB[i] = crate::bionic::code(&c); }
    macro_rules! s { ($($r:expr => $f:expr),* $(,)?) => { $(for i in $r { TAB[i] = $f as *const () as usize; })* } }
    s! { [4] => version, [6] => find, [10] => superc, [11] => assignable, [13, 15, 16, 17, 19, 22, 23, 26, 170, 216, 217, 218, 223, 225, 227, 228] => zero, [14] => throw, [18] => fatal,
        [20, 21, 25, 226] => same, [24] => iseq, [27] => alloc, [28] => va3_new, [29] => jni_new_v, [30] => new_a, [31] => oclass, [32] => inst, [33, 94] => mid, [113, 144] => smid,
        [163] => sutf16, [164] => slen, [165, 224] => s16, [166] => s16free, [167] => sutf, [168] => sbytes, [169] => sget, [171] => alen, [172] => oarr, [173] => oaget, [174] => oaset,
        [175] => parr::<0, 1>, [176] => parr::<1, 1>, [177] => parr::<2, 2>, [178] => parr::<3, 2>, [179] => parr::<4, 4>, [180] => parr::<5, 8>, [181] => parr::<6, 4>, [182] => parr::<7, 8>,
        183..191 => pget, [222] => pget, 191..199 => zero, 199..207 => rget, 207..215 => rset, [215] => regnat, [219] => getvm, [220] => sregion, [221] => suregion, [229] => nbuf, [230] => bufa, [231] => bufc }
    for b in [34, 114] { for i in 0..30 { TAB[b + i] = [va3_call as *const () as usize, ret_v as *const () as usize, ret_a as *const () as usize][i % 3]; } }
    for b in [95, 145] { for i in 0..9 { TAB[b + i] = ret_f as *const () as usize; } }
    for b in [104, 154] { TAB[b] = setf::<b'L'> as *const () as usize; TAB[b + 1] = setf::<b'Z'> as *const () as usize; TAB[b + 2] = setf::<b'B'> as *const () as usize; TAB[b + 3] = setf::<b'C'> as *const () as usize;
        TAB[b + 4] = setf::<b'S'> as *const () as usize; TAB[b + 5] = setf::<b'I'> as *const () as usize; TAB[b + 6] = setf::<b'J'> as *const () as usize; TAB[b + 7] = setff as *const () as usize; TAB[b + 8] = setfd as *const () as usize; }
    VTAB[3] = zero as *const () as usize; VTAB[4] = attach as *const () as usize; VTAB[5] = detach as *const () as usize; VTAB[6] = getenv as *const () as usize; VTAB[7] = VTAB[4];
    VM = &raw const VTAB as usize;
}
#[cfg(test)]
mod t { use super::*; #[test] fn assinatura() { assert_eq!(parse("(ILjava/lang/String;[[FZ)[B"), (b"ILLZ".to_vec(), b'L')); assert_eq!(parse("()V"), (vec![], b'V')); }
    #[test] fn variadicas() { unsafe { init();
        let m = mkid(class("t/T"), c"eco".as_ptr(), c"(IFDJIIIIIF)F".as_ptr(), true);
        type F = unsafe extern "C" fn(P, R, R, ...) -> f32; let f: F = std::mem::transmute(TAB[114 + 18]);
        // o eco soma tudo; cobre registradores e pilha
        assert_eq!(f(env(), class("t/T"), m, 1i32, 2.5f64, 4.0f64, 8i64, 1i32, 1i32, 1i32, 1i32, 1i32, 0.25f64), 20.75); } } }
