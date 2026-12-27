#!/bin/bash
# Compila o launcher (Rust + GPUI). Como o compilar.sh, não precisa de gcc. Usa no máximo 6 tarefas, por causa da memória.
cd "$(dirname "$(readlink -f "$0")")/launcher" || exit 1
[ -n "$RUST_DIR" ] && export PATH="$RUST_DIR/bin:$PATH"
command -v cargo >/dev/null || { echo "Instale o Rust primeiro: https://rustup.rs"; exit 1; }
export PATH="$(rustc --print sysroot)/lib/rustlib/x86_64-unknown-linux-gnu/bin:$PATH"
command -v rust-lld >/dev/null || { echo "rust-lld não encontrado: use o Rust do rustup (https://rustup.rs)"; exit 1; }
L="$PWD/target/lig"; mkdir -p "$L"
for l in c:6 m:6 dl:2 rt:1 pthread:0 util:1 gcc_s:1 xcb:1 xkbcommon:0 xkbcommon-x11:0 freetype:6; do
  n="lib${l%:*}.so.${l#*:}"; a=
  for d in /usr/lib/x86_64-linux-gnu /lib/x86_64-linux-gnu /usr/lib64 /lib64 /usr/lib; do [ -e "$d/$n" ] && a="$d/$n" && break; done
  [ -n "$a" ] || { echo "biblioteca do sistema ausente: $n"; exit 1; }
  ln -sf "$a" "$L/lib${l%:*}.so"
done
# o ponto de entrada fica num .o dentro de --start-lib: só entra em programas, não em bibliotecas
[ -f "$L/inicio.o" ] || rustc -C panic=abort -C opt-level=2 --emit=obj -o "$L/inicio.o" lig/inicio.rs || exit 1
export RUSTFLAGS="-C linker=rust-lld -C linker-flavor=ld.lld -L $L -C link-arg=--dynamic-linker=/lib64/ld-linux-x86-64.so.2 -C link-arg=--start-lib -C link-arg=$L/inicio.o -C link-arg=--end-lib --remap-path-prefix=$HOME=~"
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-6}"
export CC="$PWD/lig/cc" AR="$PWD/lig/ar" PKG_CONFIG="$PWD/lig/pkg-config" RUST_FONTCONFIG_DLOPEN=1
[ "$1" = testar ] && { shift; exec cargo test --locked "$@"; }
exec cargo build --release --locked "$@"
