#!/bin/bash
# Compila só com o Rust (rustup ou pacote da distribuição): não precisa de gcc. RUST_DIR=... usa outra instalação.
cd "$(dirname "$(readlink -f "$0")")/android" || exit 1
[ -n "$RUST_DIR" ] && export PATH="$RUST_DIR/bin:$PATH"
command -v cargo >/dev/null || { echo "Instale o Rust primeiro: https://rustup.rs"; exit 1; }
export PATH="$(rustc --print sysroot)/lib/rustlib/x86_64-unknown-linux-gnu/bin:$PATH"
command -v rust-lld >/dev/null || { echo "rust-lld não encontrado: use o Rust do rustup (https://rustup.rs)"; exit 1; }
mkdir -p syslib
for l in c:6 m:6 dl:2 rt:1 pthread:0 util:1 gcc_s:1; do
  n="lib${l%:*}.so.${l#*:}"; a=
  for d in /usr/lib/x86_64-linux-gnu /lib/x86_64-linux-gnu /usr/lib64 /lib64 /usr/lib; do [ -e "$d/$n" ] && a="$d/$n" && break; done
  [ -n "$a" ] || { echo "biblioteca do sistema ausente: $n"; exit 1; }
  ln -sf "$a" "syslib/lib${l%:*}.so"
done
# sem caminhos da sua máquina dentro do programa
export RUSTFLAGS="-C linker-flavor=ld.lld -C force-frame-pointers=yes -L syslib -C link-arg=--dynamic-linker=/lib64/ld-linux-x86-64.so.2 --remap-path-prefix=$HOME=~ --remap-path-prefix=$PWD=."
[ "$1" = testar ] && { shift; exec cargo test --offline "$@"; }
exec cargo build --release --offline "$@"
