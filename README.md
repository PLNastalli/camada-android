<div align="center">

<img src="empacotar/io.github.plnastalli.camada_android.svg" width="96" alt="">

# camada-android

**Runs the official Roblox Android app on x86-64 Linux. No emulator, no Android system, no Wine.**

[![build](https://github.com/PLNastalli/camada-android/actions/workflows/compilar.yml/badge.svg)](https://github.com/PLNastalli/camada-android/actions/workflows/compilar.yml)
[![release](https://img.shields.io/github/v/release/PLNastalli/camada-android)](https://github.com/PLNastalli/camada-android/releases/latest)
[![license](https://img.shields.io/badge/license-MIT-blue)](LICENSE)

English · [Português](README.pt-BR.md)

</div>

> [!WARNING]
> Unofficial project, not affiliated with or endorsed by Roblox Corporation. Using an unofficial client may have consequences for your account, so try it with a secondary account first.

Roblox ships an x86-64 build of its Android app. camada-android ("Android layer" in Portuguese) loads that library directly into a Linux process and provides the parts of Android it expects: the C library differences, the Java side, the window, graphics, sound and input. It is written in Rust with no third-party crates.

## Install

```sh
curl -fsSLO https://raw.githubusercontent.com/PLNastalli/camada-android/main/instalar.sh
bash instalar.sh
```

Then open **Roblox (camada-android)** from your application menu. The first launch downloads Roblox (about 240 MB).

An AppImage and a Flatpak bundle are on the [releases page](https://github.com/PLNastalli/camada-android/releases/latest). The AppImage still uses your system's libraries.

| Distribution | Packages |
|---|---|
| Ubuntu, Debian | `sudo apt install curl bubblewrap libwebkit2gtk-4.1-0 libpulse0 libxrandr2 libxi6 libegl1 libgles2 libvulkan1 libwayland-egl1 libwayland-cursor0` |
| Fedora | `sudo dnf install curl bubblewrap webkit2gtk4.1 pulseaudio-libs libXrandr libXi libglvnd-egl libglvnd-gles vulkan-loader libwayland-egl libwayland-cursor` |
| Arch | `sudo pacman -S curl bubblewrap webkit2gtk-4.1 libpulse libxrandr libxi libglvnd vulkan-icd-loader wayland` |

You also need your graphics driver's Vulkan package. `camada-android --conferir` tells you what is missing.

| Command | Effect |
|---|---|
| `bash instalar.sh --links` | open `roblox://` links and the website's Play button here |
| `bash instalar.sh --voltar` | go back to the previously installed camada-android |
| `bash instalar.sh --remover` | uninstall, keeping Roblox and your session |

## Status

| | State |
|---|---|
| Login (including captcha), joining games, sound, keyboard, mouse | Works in real use |
| Vulkan, native Wayland, sandbox, web windows on Wayland | Works on the login screens; not yet tried in long game sessions |
| Gamepads | Recognised, and events reach the engine (virtual Xbox pad); no physical pad tried |
| Raw mouse input | Tested on X11 in a virtual display; not yet tried in a game |
| `roblox://` links | Accepted by the engine; joining a game from a link not yet tried |
| Interface scaling (HiDPI), full screen, present modes | Scaling and full screen tested on the login screens |
| Several accounts at once, plugins, GameMode | Tested with two instances side by side |
| Touchscreen (native Wayland only) | Implemented, never tried on a real screen |
| G-Sync/FreeSync | Left to the desktop: full screen and "game" hint are there, but no VRR monitor was tested |
| Microphone | Works against a test sound server; voice chat in a real game not confirmed yet |
| Discord Rich Presence | Tested only against a simulated Discord |
| Hardware | One PC: Ubuntu-based, KDE, NVIDIA RTX 5070 Ti. AMD and Intel are untested |

CI also checks that the program finds its libraries on Ubuntu, Debian, Fedora and Arch. It doesn't run Roblox there.

**Known limits**

- The frame rate stays at 60 FPS. With 240 Hz reported and 240 FPS requested, the engine still stops at 60 in both Vulkan and OpenGL. Going further would mean changing the engine's memory or internal flags, which this project doesn't do.
- No ARM64: the loader is x86-64 only, and there is no ARM hardware to test on. No HDR: the Android engine draws in SDR.
- No camera, video or purchases. The refresh rate is read once, at startup, from one monitor.
- The text cursor always stays at the end of the field.
- A new Roblox version can break things until camada-android is updated.

**Out of scope:** bypassing anti-cheat, Play Integrity or device attestation. The device identifies itself as "Linux PC", and contributions of that kind will not be accepted.

## Where Roblox comes from

This repository contains no Roblox files. Roblox doesn't offer the APK as a direct download, so it comes from APKPure, a third-party site. It is installed only if its APK v2 signature covers the whole file and was made with Roblox Corporation's certificate. A modified APK is rejected, and the files are used unchanged. To use an APK you already have:

```sh
camada-android --apk=base.apk --apk=split_config.x86_64.apk
```

New versions are checked once a day. The previous one is kept: if a new version fails to run for 10 seconds in two launches, the old one comes back. You can also go back with `--voltar-versao`.

## Your data and the sandbox

Everything is in `~/.local/share/camada-android`: Roblox in `roblox/`, your session in `dados/`. **Never share `dados/`**, because `dados/cookies` gives access to your account.

Roblox runs under [bubblewrap](https://github.com/containers/bubblewrap): it can't see your home folder, other processes or D-Bus, and can only write to `dados/`. It can still use the network, the graphics card, sound, the microphone and input devices. On X11, any program can also watch the others' windows and keys; native Wayland avoids that. Check it with `--testar-sandbox`. Without bubblewrap it runs unprotected and says so.

Crash reports stay on your computer, in `dados/falhas`, and nothing is sent. `--relatorio` prints the latest one, to paste into an issue.

## Several accounts

```sh
camada-android --perfil=second
```

Each profile has its own login and data, and different profiles can be open at the same time. `--perfis` lists them.

## Plugins

A plugin is a separate program that receives notices, one JSON line at a time. It can't touch the game, read your session or send commands. Each one runs in its own sandbox with only the permissions you approve. See [docs/PLUGINS.md](docs/PLUGINS.md).

## Options

`camada-android --ajuda` lists every option (in Portuguese). F11 toggles full screen. Environment variables:

| Variable | Effect |
|---|---|
| `CAMADA_GRAFICOS=opengl` | use OpenGL ES instead of Vulkan |
| `CAMADA_JANELA=x11` | use X11/XWayland instead of native Wayland |
| `CAMADA_APRESENTACAO=…` | Vulkan present mode: `mailbox`, `immediate`, `fifo` or `fifo-relaxed` |
| `CAMADA_VSYNC=1` | turn vsync on (`fifo`) |
| `CAMADA_ESCALA=1.5` | interface scale, instead of the desktop's |
| `CAMADA_GAMEMODE=0` | don't ask for Feral GameMode |
| `CAMADA_HZ=144` | report another refresh rate |
| `CAMADA_MOUSE_BRUTO=0` | keep the system's mouse acceleration in the camera |
| `CAMADA_MICROFONE=0` | the game only gets silence |
| `CAMADA_AUDIO=audiotrack` | old sound output, playback only (no microphone) |
| `CAMADA_MUDO=1` | no sound |
| `CAMADA_DISCORD_ID=…` | show "playing" on Discord, using your own Discord application ID |
| `CAMADA_SEM_ATUALIZAR=1` | don't check for new Roblox versions |
| `CAMADA_DADOS=folder` | another data folder |
| `CAMADA_LOG=1` | detailed log (may contain personal data) |

## Build

You only need Rust from [rustup](https://rustup.rs); no gcc.

```sh
./compilar.sh            # build
./compilar.sh testar     # tests
./rodar.sh               # run
./instalar.sh --compilar # build and install
```

[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) explains how it works and [CONTRIBUTING.md](CONTRIBUTING.md) how to help. The code and its comments are in Portuguese.

## Similar projects

| Project | Approach |
|---|---|
| [Sober](https://sober.vinegarhq.org) | Android app on Linux; closed-source runtime, the most used option |
| [Cordial](https://github.com/luohoa97/cordial) | Android app on Linux, open source (GPL-3.0), and much more mature than this one |
| [Mocktail](https://github.com/komaruworld/mocktail) | Android app on Linux, open source (Apache-2.0) |
| [Vinegar](https://github.com/vinegarhq/vinegar) | Roblox Studio through Wine |
| [Waydroid](https://waydro.id) | a whole Android system in a container |

If you just want to play, try Sober or Cordial first. There are no published benchmarks against them yet. `./medir.sh` measures the CPU, memory and video memory of whichever clients you have open.

## License

[MIT](LICENSE), for the code in this repository only. Roblox is a trademark of Roblox Corporation.
