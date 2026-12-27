//! O que o log_shim.c do wayland-backend faz, sem precisar de um compilador C: formata a mensagem da libwayland e repassa.
#![no_std]
use core::ffi::{c_char, c_int, c_void};
// em x86_64 um va_list chega como ponteiro, então pode ser repassado sem ser lido
extern "C" { fn vsnprintf(b: *mut c_char, n: usize, f: *const c_char, l: *mut c_void) -> c_int; #[cfg(cliente)] fn wl_log_rust_logger_client(m: *const c_char); #[cfg(not(cliente))] fn wl_log_rust_logger_server(m: *const c_char); }
#[cfg(cliente)] #[no_mangle] pub unsafe extern "C" fn wl_log_trampoline_to_rust_client(f: *const c_char, l: *mut c_void) { let mut b = [0 as c_char; 256]; let p = b.as_mut_ptr(); wl_log_rust_logger_client(if vsnprintf(p, 256, f, l) > 0 { p } else { f }) }
#[cfg(not(cliente))] #[no_mangle] pub unsafe extern "C" fn wl_log_trampoline_to_rust_server(f: *const c_char, l: *mut c_void) { let mut b = [0 as c_char; 256]; let p = b.as_mut_ptr(); wl_log_rust_logger_server(if vsnprintf(p, 256, f, l) > 0 { p } else { f }) }
