#![no_std]
#![crate_type = "lib"]
// Ponto de entrada mínimo, para ligar programas sem o crt1.o do gcc.
// `main` é fraco porque este objeto também acaba dentro das bibliotecas de macros, que não têm main.
core::arch::global_asm!(".globl _start", ".weak main", "_start:", "xor ebp, ebp", "mov r9, rdx", "mov rsi, [rsp]", "lea rdx, [rsp+8]", "and rsp, -16", "push rax", "push rsp",
    "mov rdi, [rip+main@GOTPCREL]", "xor ecx, ecx", "xor r8d, r8d", "call [rip+__libc_start_main@GOTPCREL]", "hlt");
