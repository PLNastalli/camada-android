#![no_std]
#![crate_type = "lib"]
// Minimal entry point, to link programs without gcc's crt1.o.
// `main` is weak because this object also ends up inside the macro libraries, which have no main.
core::arch::global_asm!(".globl _start", ".weak main", "_start:", "xor ebp, ebp", "mov r9, rdx", "mov rsi, [rsp]", "lea rdx, [rsp+8]", "and rsp, -16", "push rax", "push rsp",
    "mov rdi, [rip+main@GOTPCREL]", "xor ecx, ecx", "xor r8d, r8d", "call [rip+__libc_start_main@GOTPCREL]", "hlt");
