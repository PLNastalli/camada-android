#!/bin/bash
# Assina uma versão publicada, no computador de quem publica. A chave nunca vai para o GitHub.
#   empacotar/assinar.sh chave      uma vez só: cria a chave (pede uma senha) e grava a parte pública em empacotar/assinatura.der e no instalar.sh
#   empacotar/assinar.sh v0.4.0     baixa essa versão, confere as somas, assina e envia o SHA256SUMS.sig
# Guarde uma cópia da chave fora deste computador. Sem ela, só dá para trocar de chave com uma versão nova instalada à mão.
set -euo pipefail; P="$(dirname "$(readlink -f "$0")")"; REPO=PLNastalli/camada-android; C="${CAMADA_CHAVE:-$HOME/.config/camada-assinatura/chave.pem}"; D="$P/assinatura.der"
command -v openssl >/dev/null || { echo "Instale o openssl primeiro."; exit 1; }
if [ "${1:-}" = chave ]; then
  # um arquivo vazio é sobra de uma tentativa em que a senha foi recusada
  [ ! -s "$C" ] || { echo "Já existe uma chave em $C; nada foi mudado."; exit 1; }
  umask 077; mkdir -p "$(dirname "$C")"; trap 'rm -f "$C.novo" "$D.novo"' EXIT
  openssl req -x509 -newkey rsa:4096 -sha256 -days 36500 -subj "/CN=camada-android" -keyout "$C.novo" -outform DER -out "$D.novo" && [ -s "$C.novo" ] && [ -s "$D.novo" ] || { echo "A chave não foi criada e nada foi mudado. Rode de novo e use a mesma senha nas duas vezes, com 4 letras ou mais."; exit 1; }
  chmod 644 "$D.novo"; mv "$C.novo" "$C"; mv "$D.novo" "$D"
  I="$P/../instalar.sh"; sed -i "s|^DONO=\"[^\"]*\"|DONO=\"$(base64 -w0 "$D")\"|" "$I"; chmod 755 "$I"
  echo "Chave criada em $C. Faça uma cópia dela em outro lugar e envie só o empacotar/assinatura.der e o instalar.sh para o repositório."; exit
fi
[[ "${1:-}" =~ ^v[0-9]+(\.[0-9]+)+$ ]] || { echo "uso: $0 chave | vX.Y.Z"; exit 2; }
[ -s "$D" ] && [ -s "$C" ] || { echo "Crie a chave primeiro: $0 chave"; exit 1; }
T="$(mktemp -d)"; trap 'rm -rf --one-file-system "$T"' EXIT; U="https://github.com/$REPO/releases/download/$1"
curl -fsSL --proto '=https' "$U/SHA256SUMS" -o "$T/SHA256SUMS"
grep -qxF "# versao $1" "$T/SHA256SUMS" || { echo "A lista da $1 não diz a versão (ela é anterior à assinatura); nada foi assinado."; exit 1; }
while read -r s n; do [ "$s" != "#" ] || continue; n="${n#\*}"; [[ "$n" =~ ^camada-[a-zA-Z0-9_.-]+$ ]] || { echo "nome inesperado na lista: $n"; exit 1; }; curl -fsSL --proto '=https' "$U/$n" -o "$T/$n"; done < "$T/SHA256SUMS"
(cd "$T" && sha256sum -c SHA256SUMS)
openssl dgst -sha256 -sign "$C" -out "$T/SHA256SUMS.sig" "$T/SHA256SUMS"
openssl x509 -inform DER -in "$D" -pubkey -noout > "$T/publica.pem"; openssl dgst -sha256 -verify "$T/publica.pem" -signature "$T/SHA256SUMS.sig" "$T/SHA256SUMS" >/dev/null || { echo "A chave de $C não combina com o empacotar/assinatura.der."; exit 1; }
if command -v gh >/dev/null && gh release upload "$1" "$T/SHA256SUMS.sig" --repo "$REPO" --clobber; then echo "A $1 está assinada."; else cp "$T/SHA256SUMS.sig" .; echo "Envie o arquivo SHA256SUMS.sig desta pasta para a página da $1 no GitHub."; fi
