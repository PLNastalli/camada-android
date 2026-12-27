# camada-android

Camada de compatibilidade em Rust que roda no Linux x86-64 o app **Android** oficial do Roblox, sem emulador, sem Android e sem Wine.

*Unofficial Rust compatibility layer that runs the official Roblox Android app natively on x86-64 Linux.*

> **Projeto não oficial**, sem vínculo com a Roblox Corporation. Usar um cliente não oficial pode ter consequências para a sua conta: prefira testar com uma conta secundária.

## Instalar

    curl -fsSLO https://raw.githubusercontent.com/PLNastalli/camada-android/main/instalar.sh
    bash instalar.sh

Depois abra **Roblox (camada-android)** no menu de aplicativos. Na primeira vez ele baixa o Roblox (cerca de 240 MB) e abre a tela de login. Uma vez por dia, ao abrir, procura uma versão nova.

Para remover: `bash instalar.sh --remover`.

Pacotes necessários (a maioria já vem nas distribuições com ambiente gráfico):

| Distribuição | Comando |
|---|---|
| Ubuntu/Debian | `sudo apt install curl libwebkit2gtk-4.1-0 libpulse0 libxrandr2 libegl1 libgles2` |
| Fedora | `sudo dnf install curl webkit2gtk4.1 pulseaudio-libs libXrandr libglvnd-egl libglvnd-gles` |
| Arch | `sudo pacman -S curl webkit2gtk-4.1 libpulse libxrandr libglvnd` |

Só foi testado no Ubuntu 26.04 com uma NVIDIA. No Wayland, usa o XWayland.

## De onde vem o Roblox

Este repositório **não contém nenhum arquivo do Roblox**. A Roblox não oferece o APK para download direto, então ele vem do APKPure, um site de terceiros. Por isso o programa só instala o arquivo se a assinatura digital (APK v2) cobrir o APK inteiro e for do certificado da Roblox Corporation. Um APK modificado é recusado, e os arquivos são usados sem alteração.

O APKPure costuma demorar um pouco para ter a versão mais nova em x86-64. Se você já tem o APK, instale dele:

    camada-android --apk=Roblox.apkm
    camada-android --apk=base.apk --apk=split_config.x86_64.apk

## O que funciona

Login (com captcha), entrar em jogos, gráficos pela placa de vídeo, mouse, teclado e som.

## Limites

- **Não contorna anti-cheat, Play Integrity nem atestado de aparelho**, e contribuições nesse sentido não serão aceitas. O aparelho se identifica como "Linux PC".
- **60 FPS**, mesmo em monitores mais rápidos. A camada informa a taxa do monitor, desliga o vsync e pede 240 nas opções do Roblox; o limite que resta parece vir do próprio motor no Android.
- **Não é um sandbox**: o código do Roblox roda com as permissões do seu usuário.
- Uma versão nova do Roblox pode parar de funcionar até a camada ser atualizada.
- Sem Vulkan, microfone, câmera, vídeo, controle nem compras.
- Texto só com caracteres Latin-1, e o cursor fica sempre no fim.
- A memória cresce em sessões longas, porque os objetos Java nunca são liberados.
- Ainda não testados: a câmera com o mouse preso, o chat e o desempenho em sessões longas.

## Seus dados

Tudo fica em `~/.local/share/camada-android`: o Roblox em `roblox/` e a sua sessão em `dados/`. O arquivo `dados/cookies` dá acesso à sua conta: **não compartilhe a pasta `dados`**, nem ao relatar um problema.

## Opções

`camada-android --ajuda` lista todas. Variáveis úteis:

| Variável | Efeito |
|---|---|
| `CAMADA_VSYNC=1` | liga o vsync |
| `CAMADA_HZ=144` | informa outra taxa de monitor |
| `CAMADA_MUDO=1` | sem som |
| `CAMADA_LOG=1` | registro detalhado (pode conter dados pessoais) |
| `CAMADA_SEM_ATUALIZAR=1` | não procura versão nova |
| `CAMADA_DADOS=pasta` | outra pasta de dados |

## Compilar

Só precisa do Rust do [rustup](https://rustup.rs): não há dependências externas nem gcc.

    ./compilar.sh          # compila
    ./compilar.sh testar   # testes
    ./rodar.sh             # abre
    ./instalar.sh --compilar

| Arquivo em `android/src` | O que faz |
|---|---|
| `pacote.rs` | baixa o APK, confere a assinatura e extrai |
| `elf.rs` | mapeia a biblioteca, aplica relocações (inclusive APS2) e resolve símbolos |
| `bionic.rs` | diferenças entre a libc do Android e a glibc |
| `android.rs` | `ALooper`, `AAsset`, `AConfiguration`, `ANativeWindow` |
| `janela.rs` | janela X11, teclado, mouse e caixa de texto |
| `egl.rs` | liga o EGL/GLES do sistema à janela |
| `jni.rs`, `java.rs` | JavaVM/JNIEnv e as classes Java que o motor usa |
| `app.rs` | ordem de inicialização e laço principal |
| `sles.rs` | `org/fmod/AudioDevice` e OpenSL ES sobre PulseAudio/PipeWire |
| `web.rs` | sessão e janelas web (login e captcha), com WebKitGTK em outro processo |

## Licença

[MIT](LICENSE), só para o código deste repositório. Roblox é marca da Roblox Corporation.
