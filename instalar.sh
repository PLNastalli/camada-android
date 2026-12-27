#!/bin/bash
# Instala o camada-android para o seu usuário (sem root) e cria o atalho no menu.
#   ./instalar.sh             baixa o programa pronto da última versão publicada
#   ./instalar.sh --compilar  usa o código desta pasta
#   ./instalar.sh --links     faz os links do Roblox (botão Jogar do site) abrirem aqui
#   ./instalar.sh --voltar    volta para o programa instalado antes deste
#   ./instalar.sh --remover   tira o programa e o atalho (mantém o Roblox baixado e a sua sessão)
set -euo pipefail
REPO=PLNastalli/camada-android
DONO="MIIFFTCCAv2gAwIBAgIUPd1ssc6fjlIrY4r1xN6beu1J+jgwDQYJKoZIhvcNAQELBQAwGTEXMBUGA1UEAwwOY2FtYWRhLWFuZHJvaWQwIBcNMjYxMjI3MjE1NjU0WhgPMjEyNjEyMDMyMTU2NTRaMBkxFzAVBgNVBAMMDmNhbWFkYS1hbmRyb2lkMIICIjANBgkqhkiG9w0BAQEFAAOCAg8AMIICCgKCAgEAwRE2ghyUYE9NSZq//YknpTL9LQZtDlHN8gDWhiPEx21j7G7rcTwxLo7dpP2bb2KmkDtNef0n9kEBurT1UjwAChbnlSAzn1/QrCNevd88h7dpxkFEQ/Tl5jMr10hA3r7WKxxvXUXbPeYVZo2ZCUZAFAx/X+gy+Ft9I4O9XB9YRjIE8+hlsOe/TIPx2dfVPGiGgo9Ip+kHLtROmymzHtDFeCFe3OM9q6o352tlWyxjoN5aF0PMPDCAdrou2QaCTmcn4AARFcvF6GRGxjBvTruXVDUeFV8XvO/mk/mGIuBkfPMeZygumPquMfqDQhFBaxrXsdEVxkz02OHKMKjh92yD997HWCWdps5IKB8uKzwpcogRWqPLR0jteNPdV69cgHAgAaZr0BmeRBoMeo7ITtva1TOA5TG7Y6XtGZ3anWvN++XZs7mc30JVbJFVlW0OgbOLJ1dpMvl0DhX2MSfIqmcHgSkfd9gurIp8Btn+06jcx7ebygU9gfMki1o1SWM944/PrB3ur8NoASTFF2W2nnwmuaripCTSTj1MPrXWMQSAc5Zp6VrixrVvbeD6YCWADvh5chklAaRl1WRFiqVb+eEkwUloo/sXAu3Pi5Bot0I9xEC01HcTjvP1MiJob6BwGIvMLisA/hGx6s/JrMiE2QX2b8X+PGfyfAkblls2oS2EtrcCAwEAAaNTMFEwHQYDVR0OBBYEFDV8SPl4H+ASvC0kf7YO0xaSpY23MB8GA1UdIwQYMBaAFDV8SPl4H+ASvC0kf7YO0xaSpY23MA8GA1UdEwEB/wQFMAMBAf8wDQYJKoZIhvcNAQELBQADggIBAGWIKgKpGUr8Cej7nj5U5eujSXnvevPSIpc7SPRF9XeF9L0aqSzLDbyH2CfSrkO7lZYLkcKpaNY0f1P4JzXjan+ryYB19dCz6RLBWikAoInJoDmwRETbOPZxKCJoX6f+yktpVqKMxopNV/sDngLrINM46k/qYoXjhrbzwZWvr1efqkNtOUdQTnHK1rW7U/xJ21cjNCZjm0iLW+MBmUkMUZsWc3ImYQID9iB9s9PgoZtAvtBPmuEP9ul28Cq5+NTCdbEDSdYZMcnrh1Uc5NRHqrFd2PyGbqg2PNTrs5a8LJQRiwD99+YgXttKyJn3C9J+PSBBxEpxiaU6ogJ/mLuJT60xLjOT+mAb5xeZ8lcWM5FCqvhA50Q0CBvLpjhxKVBWyAwFzqSwsZ8jxibJQzzwtYOsLe05FNSz36yD8pGKVPqGPuK7xxC5y6fTDRPY/pqzyGF97rauk303NmbR8HhJsYPazJ75iUvJa4ExVTpRtnkKgdWQlfzY11hwZzCzxQDpO6GvFhTPhFU30RkarmutXfw16ohtgppi2QzlRsu5lUtELrs4onUlHW1l14/3R5r+mN2jOTgTG67i/bWl6TNRel1bUhsYgcsP+hZfg0EIPD6dVzbugpt0YpShQ8/tBwKzvLfpT+d5AXnJuRnShISeXTDlc6mcHihqZsueh72lDlUi" # certificado de quem publica (base64), gravado pelo empacotar/assinar.sh; vazio: ainda não há chave e nada é conferido
EXIGE=1 # the first signed release is 0.3.14
BIN="$HOME/.local/bin/camada-android"; LAN="$HOME/.local/bin/camada-launcher"; D="${XDG_DATA_HOME:-$HOME/.local/share}"; AT="$D/applications/camada-android.desktop"; IC="$D/icons/hicolor/scalable/apps/camada-android.svg"
AJ="${AT%.desktop}-jogo.desktop"; IJ="${IC%.svg}-jogo.svg" # o próprio programa cria estes dois: dão nome e ícone à janela do jogo na barra de tarefas
if [ "${1:-}" = --links ]; then xdg-mime default camada-android.desktop x-scheme-handler/roblox x-scheme-handler/roblox-player; echo "Pronto: os links do Roblox abrem no camada-android."; exit; fi
if [ "${1:-}" = --voltar ]; then [ -x "$BIN.anterior" ] || { echo "Não há programa anterior guardado."; exit 1; }; mv "$BIN" "$BIN.trocando"; mv "$BIN.anterior" "$BIN"; mv "$BIN.trocando" "$BIN.anterior"; [ -x "$LAN.anterior" ] && { mv "$LAN" "$LAN.trocando"; mv "$LAN.anterior" "$LAN"; mv "$LAN.trocando" "$LAN.anterior"; }; echo "Pronto: voltou para o programa anterior."; exit; fi
if [ "${1:-}" = --remover ]; then rm -f "$BIN" "$BIN".{anterior,novo,guarda} "$LAN" "$LAN".{anterior,novo,guarda} "$AT" "$IC" "$AJ" "$IJ" "$D/camada-android/icone-roblox.png"; echo "Removido. O Roblox baixado e a sua sessão continuam em $D/camada-android (apague essa pasta se quiser)."; exit; fi
[ "$(uname -sm)" = "Linux x86_64" ] || { echo "Só funciona em Linux x86-64."; exit 1; }
command -v curl >/dev/null || { echo "Instale o curl primeiro."; exit 1; }
falta=(); L="$(PATH="$PATH:/sbin:/usr/sbin" ldconfig -p 2>/dev/null || true)"
for l in libEGL.so.1 libGLESv2.so.2 libX11.so.6 libXrandr.so.2 libcairo.so.2 libcrypto.so libwebkit2gtk-4.1.so.0 libpulse-simple.so.0; do grep -q "$l" <<<"$L" || falta+=("$l"); done
command -v bwrap >/dev/null || falta+=("bubblewrap (isolamento)")
[ ${#falta[@]} = 0 ] || echo "Aviso: não encontrei ${falta[*]}. Veja os pacotes necessários no README."
T="$(mktemp -d)"; trap 'rm -rf "$T"' EXIT
assinatura() { # checks who signed the list of sums in $T. $V: the version it must be for, when known
  [ -n "$DONO" ] || return 0
  if ! curl -fsSL --proto '=https' "$U/SHA256SUMS.sig" -o "$T/ass" 2>/dev/null; then [ "$EXIGE" = 0 ] || { echo "Couldn't get the signature of this version, or it isn't signed yet. Nothing was changed; try again in a while."; return 1; }; return 0; fi
  base64 -d <<<"$DONO" | openssl x509 -inform DER -pubkey -noout > "$T/dono" && openssl dgst -sha256 -verify "$T/dono" -signature "$T/ass" "$T/SHA256SUMS" >/dev/null 2>&1 || { echo "The signature of this version doesn't match. Nothing was changed."; return 1; }
  [ -z "$V" ] || grep -qxF "# versao $V" "$T/SHA256SUMS" || { echo "The signature is for another version. Nothing was changed."; return 1; }
}
if [ "${1:-}" = --compilar ]; then
  P="$(dirname "$(readlink -f "$0")")"; "$P/compilar.sh"; "$P/compilar-launcher.sh"; cp "$P/android/target/x86_64-unknown-linux-gnu/release/camada-android" "$P/launcher/target/release/camada-launcher" "$T/"
else
  [ "$EXIGE" = 0 ] || command -v openssl >/dev/null || { echo "Install openssl first: it checks the signature of the download."; exit 1; }
  # the newest version with a signature: a new one gets its signature minutes after the files
  U="https://github.com/$REPO/releases/latest/download"; V=""
  if [ "$EXIGE" = 1 ]; then
    J="$(curl -fsSL --proto '=https' "https://api.github.com/repos/$REPO/releases?per_page=30" 2>/dev/null || true)"
    V="$(grep -oE '/releases/download/v[0-9.]+/SHA256SUMS\.sig"' <<<"$J" | cut -d/ -f4 | sort -V | tail -n1 || true)"
    N="$(grep -oE '"tag_name": *"v[0-9.]+"' <<<"$J" | cut -d'"' -f4 | sort -V | tail -n1 || true)"
    if [ -n "$V" ]; then U="https://github.com/$REPO/releases/download/$V"; [ "$N" = "$V" ] || echo "$N is out but isn't signed yet, so this installs $V. The launcher updates by itself later."; fi
  fi
  for f in camada-android camada-launcher SHA256SUMS; do curl -fsSL --proto '=https' "$U/$f" -o "$T/$f"; done
  assinatura || exit 1
  # a lista também traz o AppImage e o Flatpak: confere só o que foi baixado, e exige que os dois estejam nela
  (cd "$T" && grep -E '^[0-9a-f]{64} [ *]camada-(android|launcher)$' SHA256SUMS > soma && [ "$(wc -l < soma)" = 2 ] && sha256sum -c --quiet soma) || { echo "O arquivo baixado não confere com a soma publicada; nada foi trocado."; exit 1; }
fi
chmod +x "$T/camada-android" "$T/camada-launcher"
"$T/camada-android" --ajuda >/dev/null || { echo "O programa novo não abre neste sistema; nada foi trocado."; exit 1; }
[ -x "$BIN" ] && ! cmp -s "$BIN" "$T/camada-android" && cp -p "$BIN" "$BIN.anterior"
install -Dm755 "$T/camada-android" "$BIN"
ABRE="$LAN"; "$T/camada-launcher" --versao >/dev/null 2>&1 || { ABRE="$BIN"; echo "Aviso: o launcher não abre neste sistema (faltam libxkbcommon-x11 ou freetype?); o atalho vai abrir o jogo direto."; }
[ -x "$LAN" ] && ! cmp -s "$LAN" "$T/camada-launcher" && cp -p "$LAN" "$LAN.anterior"
install -Dm755 "$T/camada-launcher" "$LAN"
mkdir -p "$(dirname "$AT")" "$(dirname "$IC")"
cat > "$IC" <<'S'
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect width="64" height="64" rx="14" fill="#26215c"/><path d="M32 12 54 23 32 34 10 23Z" fill="#afa9ec"/><path d="M10 32 32 43 54 32M10 41 32 52 54 41" fill="none" stroke="#7f77dd" stroke-width="5" stroke-linejoin="round" stroke-linecap="round"/></svg>
S
cat > "$AT" <<S
[Desktop Entry]
Type=Application
Name=Roblox (camada-android)
Comment=Cliente não oficial: roda o app Android do Roblox no Linux
Exec="$ABRE" %u
MimeType=x-scheme-handler/roblox;x-scheme-handler/roblox-player;
Icon=camada-android
Categories=Game;
Terminal=false
Actions=jogar;

[Desktop Action jogar]
Name=Jogar direto
Exec="$BIN" --jogar
S
# as versões até a 0.3.6 não têm esta opção
[[ "$("$BIN" --ajuda)" != *--atalho-do-jogo* ]] || "$BIN" --atalho-do-jogo >/dev/null || echo "Aviso: a janela do jogo pode aparecer sem ícone na barra de tarefas."
echo "Pronto. Abra \"Roblox (camada-android)\" no menu de aplicativos, ou execute: $ABRE"
echo "Na primeira vez que você clicar em Jogar, ele baixa o Roblox (cerca de 240 MB)."
