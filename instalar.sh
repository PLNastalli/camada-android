#!/bin/bash
# Instala o camada-android para o seu usuário (sem root) e cria o atalho no menu.
#   ./instalar.sh             baixa o programa pronto da última versão publicada
#   ./instalar.sh --compilar  usa o código desta pasta
#   ./instalar.sh --links     faz os links do Roblox (botão Jogar do site) abrirem aqui
#   ./instalar.sh --voltar    volta para o programa instalado antes deste
#   ./instalar.sh --remover   tira o programa e o atalho (mantém o Roblox baixado e a sua sessão)
set -euo pipefail
REPO=PLNastalli/camada-android
BIN="$HOME/.local/bin/camada-android"; D="${XDG_DATA_HOME:-$HOME/.local/share}"; AT="$D/applications/camada-android.desktop"; IC="$D/icons/hicolor/scalable/apps/camada-android.svg"
if [ "${1:-}" = --links ]; then xdg-mime default camada-android.desktop x-scheme-handler/roblox x-scheme-handler/roblox-player; echo "Pronto: os links do Roblox abrem no camada-android."; exit; fi
if [ "${1:-}" = --voltar ]; then [ -x "$BIN.anterior" ] || { echo "Não há programa anterior guardado."; exit 1; }; mv "$BIN" "$BIN.trocando"; mv "$BIN.anterior" "$BIN"; mv "$BIN.trocando" "$BIN.anterior"; echo "Pronto: voltou para o programa anterior."; exit; fi
if [ "${1:-}" = --remover ]; then rm -f "$BIN" "$BIN.anterior" "$AT" "$IC"; echo "Removido. O Roblox baixado e a sua sessão continuam em $D/camada-android (apague essa pasta se quiser)."; exit; fi
[ "$(uname -sm)" = "Linux x86_64" ] || { echo "Só funciona em Linux x86-64."; exit 1; }
command -v curl >/dev/null || { echo "Instale o curl primeiro."; exit 1; }
falta=(); L="$(PATH="$PATH:/sbin:/usr/sbin" ldconfig -p 2>/dev/null || true)"
for l in libEGL.so.1 libGLESv2.so.2 libX11.so.6 libXrandr.so.2 libcairo.so.2 libcrypto.so libwebkit2gtk-4.1.so.0 libpulse-simple.so.0; do grep -q "$l" <<<"$L" || falta+=("$l"); done
command -v bwrap >/dev/null || falta+=("bubblewrap (isolamento)")
[ ${#falta[@]} = 0 ] || echo "Aviso: não encontrei ${falta[*]}. Veja os pacotes necessários no README."
T="$(mktemp -d)"; trap 'rm -rf "$T"' EXIT
if [ "${1:-}" = --compilar ]; then
  P="$(dirname "$(readlink -f "$0")")"; "$P/compilar.sh"; cp "$P/android/target/x86_64-unknown-linux-gnu/release/camada-android" "$T/"
else
  U="https://github.com/$REPO/releases/latest/download"
  for f in camada-android SHA256SUMS; do curl -fsSL --proto '=https' "$U/$f" -o "$T/$f"; done
  # a lista também traz o AppImage e o Flatpak: confere só o que foi baixado, e exige que ele esteja nela
  (cd "$T" && grep -E '^[0-9a-f]{64} [ *]camada-android$' SHA256SUMS > soma && sha256sum -c --quiet soma) || { echo "O arquivo baixado não confere com a soma publicada; nada foi trocado."; exit 1; }
fi
chmod +x "$T/camada-android"
"$T/camada-android" --ajuda >/dev/null || { echo "O programa novo não abre neste sistema; nada foi trocado."; exit 1; }
[ -x "$BIN" ] && ! cmp -s "$BIN" "$T/camada-android" && cp -p "$BIN" "$BIN.anterior"
install -Dm755 "$T/camada-android" "$BIN"
mkdir -p "$(dirname "$AT")" "$(dirname "$IC")"
cat > "$IC" <<'S'
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect width="64" height="64" rx="14" fill="#26215c"/><path d="M32 12 54 23 32 34 10 23Z" fill="#afa9ec"/><path d="M10 32 32 43 54 32M10 41 32 52 54 41" fill="none" stroke="#7f77dd" stroke-width="5" stroke-linejoin="round" stroke-linecap="round"/></svg>
S
cat > "$AT" <<S
[Desktop Entry]
Type=Application
Name=Roblox (camada-android)
Comment=Cliente não oficial: roda o app Android do Roblox no Linux
Exec="$BIN" %u
MimeType=x-scheme-handler/roblox;x-scheme-handler/roblox-player;
Icon=camada-android
Categories=Game;
Terminal=false
S
echo "Pronto. Abra \"Roblox (camada-android)\" no menu de aplicativos, ou execute: $BIN"
echo "Na primeira vez ele baixa o Roblox (cerca de 240 MB)."
