//! What wayland-backend's log_shim.c does, without needing a C compiler: formats libwayland's message and passes it on.
#![no_std]
use core::ffi::{c_char, c_int, c_void};
// on x86_64 a va_list arrives as a pointer, so it can be passed on without being read
extern "C" { fn vsnprintf(b: *mut c_char, n: usize, f: *const c_char, l: *mut c_void) -> c_int; #[cfg(cliente)] fn wl_log_rust_logger_client(m: *const c_char); #[cfg(not(cliente))] fn wl_log_rust_logger_server(m: *const c_char); }
#[cfg(cliente)] #[no_mangle] pub unsafe extern "C" fn wl_log_trampoline_to_rust_client(f: *const c_char, l: *mut c_void) { let mut b = [0 as c_char; 256]; let p = b.as_mut_ptr(); wl_log_rust_logger_client(if vsnprintf(p, 256, f, l) > 0 { p } else { f }) }
#[cfg(not(cliente))] #[no_mangle] pub unsafe extern "C" fn wl_log_trampoline_to_rust_server(f: *const c_char, l: *mut c_void) { let mut b = [0 as c_char; 256]; let p = b.as_mut_ptr(); wl_log_rust_logger_server(if vsnprintf(p, 256, f, l) > 0 { p } else { f }) }
