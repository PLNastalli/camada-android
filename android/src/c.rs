//! Declarações mínimas da glibc.
#![allow(non_camel_case_types)]
pub use std::ffi::{c_char, c_int, c_long, c_void};
pub type P = *mut c_void;
pub type S = *const c_char;
#[repr(C)]
pub struct AddrInfo { pub flags: c_int, pub family: c_int, pub socktype: c_int, pub protocol: c_int, pub len: u32, pub a: P, pub b: P, pub next: *mut AddrInfo }
#[repr(C)]
pub struct DlInfo { pub fname: S, pub fbase: P, pub sname: S, pub saddr: P }
#[repr(C)]
pub struct PhdrInfo { pub addr: usize, pub name: S, pub phdr: *const u8, pub phnum: u16, pub adds: u64, pub subs: u64, pub tls_modid: usize, pub tls_data: P }
extern "C" {
    pub fn mmap(a: P, n: usize, p: c_int, f: c_int, fd: c_int, o: i64) -> P;
    pub fn mprotect(a: P, n: usize, p: c_int) -> c_int;
    pub fn dlopen(n: S, f: c_int) -> P;
    pub fn dlsym(h: P, n: S) -> P;
    pub fn dladdr(a: P, i: *mut DlInfo) -> c_int;
    pub fn dl_iterate_phdr(cb: PhdrCb, d: P) -> c_int;
    pub fn __errno_location() -> *mut c_int;
    pub fn sigaction(s: c_int, n: *const u8, o: *mut u8) -> c_int;
    pub fn sigaltstack(n: *const u64, o: *mut u64) -> c_int;
    pub fn pthread_sigmask(h: c_int, n: *const u64, o: *mut u64) -> c_int;
    pub fn pthread_mutex_lock(m: P) -> c_int;
    pub fn pthread_mutex_trylock(m: P) -> c_int;
    pub fn pthread_mutex_unlock(m: P) -> c_int;
    pub fn pthread_cond_wait(c: P, m: P) -> c_int;
    pub fn pthread_cond_timedwait(c: P, m: P, t: P) -> c_int;
    pub fn syscall(n: c_long, ...) -> c_long;
    pub fn sysconf(n: c_int) -> c_long;
    pub fn getaddrinfo(n: S, s: S, h: *const AddrInfo, r: *mut *mut AddrInfo) -> c_int;
    pub fn freeaddrinfo(a: *mut AddrInfo);
    pub fn getnameinfo(a: P, l: u32, h: P, hl: u32, s: P, sl: u32, f: c_int) -> c_int;
    pub fn vsnprintf(b: *mut c_char, n: usize, f: S, ap: P) -> c_int;
    pub fn strlen(s: S) -> usize;
    pub fn strchr(s: S, c: c_int) -> *mut c_char;
    pub fn strncpy(d: *mut c_char, s: S, n: usize) -> *mut c_char;
    pub fn fwrite(p: P, s: usize, n: usize, f: P) -> usize;
    pub fn fread(p: P, s: usize, n: usize, f: P) -> usize;
    pub fn fputs(s: S, f: P) -> c_int;
    pub fn fputc(c: c_int, f: P) -> c_int;
    pub fn sendto(fd: c_int, b: P, n: usize, f: c_int, a: P, l: u32) -> isize;
    pub fn write(fd: c_int, b: *const c_void, n: usize) -> isize;
    pub fn munmap(p: P, n: usize) -> c_int;
    pub fn syncfs(fd: c_int) -> c_int;
    pub fn flock(fd: c_int, o: c_int) -> c_int;
    pub fn fcntl(fd: c_int, c: c_int, ...) -> c_int;
    pub fn _exit(c: c_int) -> !;
}
pub type PhdrCb = unsafe extern "C" fn(*mut PhdrInfo, usize, P) -> c_int;
pub unsafe fn txt(s: S) -> String { if s.is_null() { "(null)".into() } else { std::ffi::CStr::from_ptr(s).to_string_lossy().into_owned() } }
