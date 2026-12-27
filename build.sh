#!/bin/bash
# Builds with Rust alone (rustup or the distribution's package): gcc isn't needed. RUST_DIR=... uses another installation. "test" runs the tests.
cd "$(dirname "$(readlink -f "$0")")/android" || exit 1
[ -n "$RUST_DIR" ] && export PATH="$RUST_DIR/bin:$PATH"
command -v cargo >/dev/null || { echo "Install Rust first: https://rustup.rs"; exit 1; }
export PATH="$(rustc --print sysroot)/lib/rustlib/x86_64-unknown-linux-gnu/bin:$PATH"
command -v rust-lld >/dev/null || { echo "rust-lld not found: use the Rust from rustup (https://rustup.rs)"; exit 1; }
mkdir -p syslib
for l in c:6 m:6 dl:2 rt:1 pthread:0 util:1 gcc_s:1; do
  n="lib${l%:*}.so.${l#*:}"; a=
  for d in /usr/lib/x86_64-linux-gnu /lib/x86_64-linux-gnu /usr/lib64 /lib64 /usr/lib; do [ -e "$d/$n" ] && a="$d/$n" && break; done
  [ -n "$a" ] || { echo "missing system library: $n"; exit 1; }
  ln -sf "$a" "syslib/lib${l%:*}.so"
done
# no paths from your machine inside the program
export RUSTFLAGS="-C linker-flavor=ld.lld -C force-frame-pointers=yes -L syslib -C link-arg=--dynamic-linker=/lib64/ld-linux-x86-64.so.2 --remap-path-prefix=$HOME=~ --remap-path-prefix=$PWD=."
[[ "$1" = test || "$1" = testar ]] && { shift; exec cargo test --offline "$@"; }
exec cargo build --release --offline "$@"
