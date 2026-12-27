#!/bin/bash
# Signs a published version, on the publisher's computer. The key never goes to GitHub.
#   empacotar/assinar.sh key        only once: creates the key (asks for a password) and writes the public part to empacotar/assinatura.der and install.sh
#   empacotar/assinar.sh v0.4.0     downloads that version, checks the checksums, signs and uploads SHA256SUMS.sig
# Keep a copy of the key away from this computer. Without it, the key can only be changed with a new version installed by hand.
set -euo pipefail; P="$(dirname "$(readlink -f "$0")")"; REPO=PLNastalli/camada-android; C="${CAMADA_CHAVE:-$HOME/.config/camada-assinatura/chave.pem}"; D="$P/assinatura.der"
command -v openssl >/dev/null || { echo "Install openssl first."; exit 1; }
if [[ "${1:-}" = key || "${1:-}" = chave ]]; then
  # an empty file is left over from an attempt in which the password was refused
  [ ! -s "$C" ] || { echo "There is already a key in $C; nothing was changed."; exit 1; }
  umask 077; mkdir -p "$(dirname "$C")"; trap 'rm -f "$C.novo" "$D.novo"' EXIT
  openssl req -x509 -newkey rsa:4096 -sha256 -days 36500 -subj "/CN=camada-android" -keyout "$C.novo" -outform DER -out "$D.novo" && [ -s "$C.novo" ] && [ -s "$D.novo" ] || { echo "The key was not created and nothing was changed. Run it again and use the same password both times, with 4 letters or more."; exit 1; }
  chmod 644 "$D.novo"; mv "$C.novo" "$C"; mv "$D.novo" "$D"
  I="$P/../install.sh"; sed -i "s|^DONO=\"[^\"]*\"|DONO=\"$(base64 -w0 "$D")\"|" "$I"; chmod 755 "$I"
  echo "Key created in $C. Make a copy of it somewhere else, and send only empacotar/assinatura.der and install.sh to the repository."; exit
fi
[[ "${1:-}" =~ ^v[0-9]+(\.[0-9]+)+$ ]] || { echo "usage: $0 key | vX.Y.Z"; exit 2; }
[ -s "$D" ] && [ -s "$C" ] || { echo "Create the key first: $0 key"; exit 1; }
T="$(mktemp -d)"; trap 'rm -rf --one-file-system "$T"' EXIT; U="https://github.com/$REPO/releases/download/$1"
curl -fsSL --proto '=https' "$U/SHA256SUMS" -o "$T/SHA256SUMS"
grep -qxF "# versao $1" "$T/SHA256SUMS" || { echo "The list of $1 does not say its version (it is older than the signing); nothing was signed."; exit 1; }
while read -r s n; do [ "$s" != "#" ] || continue; n="${n#\*}"; [[ "$n" =~ ^camada-[a-zA-Z0-9_.-]+$ ]] || { echo "unexpected name in the list: $n"; exit 1; }; curl -fsSL --proto '=https' "$U/$n" -o "$T/$n"; done < "$T/SHA256SUMS"
(cd "$T" && sha256sum -c SHA256SUMS)
openssl dgst -sha256 -sign "$C" -out "$T/SHA256SUMS.sig" "$T/SHA256SUMS"
openssl x509 -inform DER -in "$D" -pubkey -noout > "$T/publica.pem"; openssl dgst -sha256 -verify "$T/publica.pem" -signature "$T/SHA256SUMS.sig" "$T/SHA256SUMS" >/dev/null || { echo "The key in $C does not match empacotar/assinatura.der."; exit 1; }
if command -v gh >/dev/null && gh release upload "$1" "$T/SHA256SUMS.sig" --repo "$REPO" --clobber; then echo "$1 is signed."; else cp "$T/SHA256SUMS.sig" .; echo "Upload the SHA256SUMS.sig file in this folder to the page of $1 on GitHub."; fi
