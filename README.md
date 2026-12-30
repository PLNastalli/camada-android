<div align="center">

<img src="empacotar/io.github.plnastalli.camada_android.svg" width="96" alt="">

# camada-android

**Runs the official Roblox Android app on x86-64 Linux. No emulator, no Android system, no Wine.**

[![build](https://github.com/PLNastalli/camada-android/actions/workflows/build.yml/badge.svg)](https://github.com/PLNastalli/camada-android/actions/workflows/build.yml)
[![release](https://img.shields.io/github/v/release/PLNastalli/camada-android)](https://github.com/PLNastalli/camada-android/releases/latest)
[![license](https://img.shields.io/badge/license-MIT-blue)](LICENSE)

English · [Português](README.pt-BR.md)

</div>

> [!WARNING]
> Unofficial project, not affiliated with or endorsed by Roblox Corporation. Its only purpose is compatibility: playing the original Roblox on Linux. Using an unofficial client may have consequences for your account, so try it with a secondary account first.

Roblox ships an x86-64 build of its Android app. camada-android ("Android layer" in Portuguese) loads that library directly into a Linux process and provides the parts of Android it expects: the C library differences, the Java side, the window, graphics, sound and input. It is written in Rust with no third-party crates. The launcher is a separate Rust program built with [GPUI](https://crates.io/crates/gpui).

<div align="center"><img src="docs/img/launcher.png" width="720" alt="The launcher: Play and Join buttons, account menu and logo"></div>

## Install

```sh
curl -fsSL https://raw.githubusercontent.com/PLNastalli/camada-android/main/install.sh -o camada-install.sh
bash camada-install.sh
```

Then open **Roblox (camada-android)** from your application menu. It opens the launcher; the first time you press **Play**, it downloads Roblox (about 240 MB).

An AppImage and a Flatpak bundle are on the [releases page](https://github.com/PLNastalli/camada-android/releases/latest). The AppImage still uses your system's libraries.

| Distribution | Packages |
|---|---|
| Ubuntu, Debian | `sudo apt install curl openssl bubblewrap libwebkit2gtk-4.1-0 libpulse0 libxrandr2 libxi6 libegl1 libgles2 libvulkan1 libwayland-egl1 libwayland-cursor0 libxkbcommon-x11-0 libfontconfig1 libfreetype6` |
| Fedora | `sudo dnf install curl openssl bubblewrap webkit2gtk4.1 pulseaudio-libs libXrandr libXi libglvnd-egl libglvnd-gles vulkan-loader libwayland-egl libwayland-cursor libxkbcommon-x11 fontconfig freetype` |
| Arch | `sudo pacman -S curl openssl bubblewrap webkit2gtk-4.1 libpulse libxrandr libxi libglvnd vulkan-icd-loader wayland libxkbcommon-x11 fontconfig freetype2` |

You also need your graphics driver's Vulkan package. `camada-android --check` tells you what is missing.

| Command | Effect |
|---|---|
| `bash camada-install.sh --links` | open `roblox://` links and the website's Play button here |
| `bash camada-install.sh --rollback` | go back to the previously installed camada-android |
| `bash camada-install.sh --remove` | uninstall, keeping Roblox and your session |

The installer used to be called `instalar.sh`. That address and its options (`--compilar`, `--voltar`, `--remover`) still work.

## Status

| | State |
|---|---|
| Login (including captcha), joining games, sound, keyboard, mouse | Works in real use |
| Vulkan, native Wayland, sandbox, web windows on Wayland | Works on the login screens; not yet tried in long game sessions |
| Gamepads | Recognised, plugged in and out while playing, and events reach the engine (virtual Xbox pad); no physical pad tried |
| Controller vibration | New: follows Roblox's own haptics messages, on the last pad used. Not yet tried on a physical pad |
| Input methods (Japanese, Chinese...) and on-screen keyboard | Chinese typed through fcitx5 on Wayland and X11, in a test window. Not yet tried inside Roblox. The desktop's on-screen keyboard is only asked for on Wayland |
| Tilt to play (off by default, experimental) | Reads the motion sensor of a convertible laptop or a PlayStation pad only when turned on. The order of the gyroscope values is still to be confirmed in a real game |
| Raw mouse input | Tested on X11 in a virtual display; not yet tried in a game |
| `roblox://` links | Accepted by the engine; joining a game from a link not yet tried |
| Joining from a page inside the game (Servers tab, private servers) | Tested with a stand-in of the website; not yet tried with a real account |
| Interface scaling (HiDPI), full screen, present modes | Scaling and full screen tested on the login screens |
| Launcher: accounts, settings, game search, recent games | Tested in a virtual display |
| Overlay (F8), screenshots, recording | Tested on the login screens, on NVIDIA and on software rendering |
| Fewer frames in the background, choice of GPU and monitor, graphics profiles | New; not yet tried in long sessions |
| Rejoining after your internet drops | New; not yet tried in a real drop |
| Encrypted session (off by default) | Tested against a simulated keyring only |
| Importing from Sober/Cordial, Steam shortcut | Tested with sample files only |
| Gallery of screenshots and recordings, system notices, copying and sharing links | Tested in a virtual display and against a test notification service. Drag a capture out of the launcher to share it (Wayland) |
| Videos inside games and Roblox's own clip recording | H.264, H.265 and AAC go through the system's `ffmpeg`, tested there and back. Clips are drawn on an off-screen Vulkan surface (`VK_EXT_headless_surface`), tested on NVIDIA with NVK and on software rendering. Recording a clip works inside Roblox; videos inside games not yet seen |
| Buying Robux | There is no Google store here and none is imitated: the button opens Roblox's own page in your browser, and the game is told that nothing was bought |
| Several accounts at once, plugins, GameMode | Tested with two instances side by side |
| Touchscreen: several fingers, tap, long press, pan, pinch and rotate | Implemented on Wayland and X11, never tried on a real screen |
| G-Sync/FreeSync | Left to the desktop: full screen and "game" hint are there, but no VRR monitor was tested |
| Microphone, choice of microphone and sound output | Works against a test sound server. Pick them in the launcher, also while the game is open: the list in Roblox's own menu is fixed in its engine and only shows the default. Voice chat in a real game not confirmed yet |
| Discord Rich Presence | Tested only against a simulated Discord |
| Hardware | One PC: Ubuntu-based, KDE, NVIDIA RTX 5070 Ti. AMD and Intel are untested |

CI also checks that the program finds its libraries on Ubuntu, Debian, Fedora and Arch. It doesn't run Roblox there.

**Known limits**

- Experimental frame target in the launcher's performance settings. Choose Game or set `CAMADA_FPS=0` to disable. The default is 240. After the first frame and on settings refresh, the runtime requests GoogleAndroidApp settings from Roblox via curl, decompresses with libzstd.so.1 and sets only `DFIntTaskSchedulerTargetFps` through nativeInitClientSettings. Inspired by [Cordial](https://github.com/luohoa97/cordial). The Android client may still cap at 60. Restart and check actual FPS with F8.
- No ARM64: the loader is x86-64 only, and there is no ARM hardware to test on. No HDR: the Android engine draws in SDR.
- No VR: Roblox only ships it in its Quest app, and the phone app this project runs never creates a VR device. No camera or face tracking. The refresh rate is read once, at startup, from one monitor.
- The text cursor always stays at the end of the field.
- A new Roblox version can break things until camada-android is updated.

**Out of scope:** bypassing anti-cheat, Play Integrity or device attestation. The device identifies itself as "Linux PC", and contributions of that kind will not be accepted.

## No executors, no cheats

This project doesn't support script executors, injectors or cheats of any kind, and the official build is made to refuse them:

- **Only the original engine:** every time the game opens, the engine on disk is checked again against Roblox Corporation's signature. A changed copy doesn't open, and Roblox is downloaded again. The other game files are compared with the signed package too.
- **No outside code:** libraries that weren't installed by the system are kept out of the program. MangoHud, GameMode and OBS installed by your distribution keep working. Steam's overlay, which lives in your home folder, doesn't load.
- **A closed process:** the game's process is marked as closed to other programs, as Android does with store apps, and leaves no memory dumps.

There is no option to turn this off, and every release has to pass a test of it (`check-protection.sh`) before it is published. It doesn't touch Roblox or its anti-cheat, doesn't look at your other programs and sends nothing.

This has limits. The code is open, so a modified copy can remove these checks, and someone who controls the computer, as its administrator or with debugging tools, can get around them. Such copies are not this project. See [SECURITY.md](SECURITY.md) for the full policy.

## Where Roblox comes from

This repository contains no Roblox files. Roblox doesn't offer the APK as a direct download, so it comes from APKPure, a third-party site. It is installed only if its APK v2 signature covers the whole file and was made with Roblox Corporation's certificate. A modified APK is rejected, and the files are used unchanged. To use an APK you already have:

```sh
camada-android --apk=base.apk --apk=split_config.x86_64.apk
```

Copies of Roblox installed before camada-android 0.3.13 don't have the proof of the signature, so Roblox is downloaded once more (about 240 MB) the first time you open the game.

New versions are checked once a day, or once an hour while Roblox is older than 2.750 or after a check that failed, because on a 16 GB card those versions left only 64 MB for textures. The previous one is kept: if a new version fails to run for 10 seconds in two launches, the old one comes back and the launcher says so. Closing the window yourself early doesn't count. You can also go back with `--rollback`.

## Your data and the sandbox

Everything is in `~/.local/share/camada-android`: Roblox in `roblox/`, your session in `dados/`. **Never share `dados/`**, because `dados/cookies` gives access to your account.

Roblox runs under [bubblewrap](https://github.com/containers/bubblewrap): it can't see your home folder, other processes or D-Bus, and can only write to `dados/` and its own screenshots folder. It can still use the network, the graphics card, sound, the microphone and input devices. On X11, any program can also watch the others' windows and keys; native Wayland avoids that. Check it with `--test-sandbox`. Of your terminal's environment variables, it only sees the ones for graphics, sound, language and this program. Without a working bubblewrap it runs unprotected, and the launcher says so on its first screen.

On native Wayland the X server is out of reach too. Part of that needs Linux 6.12 or newer: on older kernels, a program inside the sandbox can still try to connect to the X server, which may or may not ask it for a key.

Crash reports stay on your computer, in `dados/falhas`, and nothing is sent. `--report` prints the latest one, to paste into an issue.

### Ubuntu 24.04 and the sandbox

Since 24.04, Ubuntu blocks the feature bubblewrap needs, so the game may open without the sandbox. If the launcher warns about it, install the profile Ubuntu itself offers for bubblewrap:

```sh
sudo apt install apparmor-profiles
sudo cp /usr/share/apparmor/extra-profiles/bwrap-userns-restrict /etc/apparmor.d/
sudo apparmor_parser -r /etc/apparmor.d/bwrap-userns-restrict
```

Then run `camada-android --sandbox-status`: it prints `ok` when the sandbox works.

## Launcher

Everything below can be set in the launcher, without a terminal:

- **Accounts:** switch from the menu at the top left. Each has its own login and data.
- **Join:** search for a game, or paste a link (private servers included).
- **Graphics:** performance, balanced or quality profile, Vulkan or OpenGL, present mode, GPU, monitor and interface scale. Profiles use Roblox's own quality settings.
- **Game:** rejoin after your internet drops, anti-AFK (a harmless key press every 2 minutes, on by default), frame rate in the background (30 FPS by default), GameMode, microphone.
- **Security:** sandbox, and a session encrypted with a key kept in KWallet or GNOME Keyring.
- **Tools:** update camada-android, update Roblox or go back a version, import preferences from Sober or Cordial (never accounts or fflags), add to Steam.

To show game names, pictures and search results, the launcher asks Roblox's public web services, without sending your session. It also asks GitHub whether there is a new version.

**Updates:** when the launcher opens, it downloads a newer published version in the background, checks its signature, its SHA-256 and that it runs, and swaps it in. A version that isn't signed yet waits. It never swaps while Roblox is open, and a failed download changes nothing. In the settings you can choose to only be told, or not to check at all. After `bash camada-install.sh --rollback`, the version you left doesn't come back by itself. To update the Flatpak, download the new `camada-android.flatpak` and open it: it installs over the old one. The Flatpak and copies not installed by the installer only show a notice, and starting the game without the launcher doesn't update.

| Key | In the game |
|---|---|
| F8 | overlay: FPS, slowest frame, CPU, GPU, memory, ping to Roblox's site |
| F12 | screenshot |
| Shift+F12 | start or stop recording, with the game's sound (needs `ffmpeg`) |
| Ctrl+V | paste into a text box |
| F11, Alt+Enter | full screen |

Screenshots and recordings go to `camada-android` in your Pictures folder. If the window changes size, the recording goes on in a second file. Recording uses the graphics card when `ffmpeg` can (NVENC or VAAPI).

## Several accounts

```sh
camada-android --profile=second
```

Each profile has its own login and data, and different profiles can be open at the same time. `--profiles` lists them.

## Plugins

A plugin is a separate program that receives notices, one JSON line at a time. It can't touch the game, read your session or send commands. Each one runs in its own sandbox with only the permissions you approve. See [docs/PLUGINS.md](docs/PLUGINS.md).

## Options

`camada-android` opens the launcher, and `camada-android --play` starts Roblox directly. `camada-android --help` lists every option. The Portuguese names that options and variables had before 0.3.19 (`--jogar`, `CAMADA_GRAFICOS`...) still work. Environment variables, which take priority over the launcher's settings:

| Variable | Effect |
|---|---|
| `CAMADA_GRAPHICS=opengl` | use OpenGL ES instead of Vulkan |
| `CAMADA_WINDOW=x11` | use X11/XWayland instead of native Wayland |
| `CAMADA_PRESENT_MODE=…` | Vulkan present mode: `mailbox`, `immediate`, `fifo` or `fifo-relaxed` |
| `CAMADA_VSYNC=1` | turn vsync on (`fifo`) |
| `CAMADA_SCALE=1.5` | interface scale, instead of the desktop's |
| `CAMADA_GAMEMODE=0` | don't ask for Feral GameMode |
| `CAMADA_GPU=name`, `CAMADA_MONITOR=name` | as listed by `--gpus` and `--monitors` |
| `CAMADA_GRAPHICS_PROFILE=…` | `performance`, `balanced` or `quality` |
| `CAMADA_BACKGROUND_FPS=15` | frame rate after 3 s in the background (default 30); `0` doesn't limit it |
| `CAMADA_RECONNECT=0` | don't rejoin after an internet drop |
| `CAMADA_ANTIAFK=0` | don't press a harmless key every 2 minutes to avoid being kicked for being idle |
| `CAMADA_KEYRING=1` | encrypt the session with the system keyring |
| `CAMADA_OVERLAY=1` | start with the overlay on |
| `CAMADA_CAPTURES=folder` | where screenshots and recordings go |
| `CAMADA_ENCODER=libx264` | record with this ffmpeg encoder instead of the automatic choice |
| `CAMADA_HZ=144` | report another refresh rate |
| `CAMADA_RAW_MOUSE=0` | keep the system's mouse acceleration in the camera |
| `CAMADA_MICROPHONE=0` | the game only gets silence |
| `CAMADA_SOUND_OUTPUT=name`, `CAMADA_SOUND_INPUT=name` | sound output and microphone, as listed by `--sounds` |
| `CAMADA_VIBRATION=0` | no controller vibration |
| `CAMADA_MOTION=1` | give the game the motion sensor (experimental) |
| `CAMADA_IME=0` | no input method in text boxes |
| `CAMADA_NOTICES=0` | no system notices |
| `CAMADA_VIDEO=0` | don't offer video decoding and encoding to Roblox |
| `CAMADA_AUDIO=audiotrack` | old sound output, playback only (no microphone) |
| `CAMADA_MUTE=1` | no sound |
| `CAMADA_DISCORD_ID=…` | show "playing" on Discord, using your own Discord application ID |
| `CAMADA_NO_UPDATE=1` | don't check for new Roblox versions |
| `CAMADA_DATA=folder` | another data folder |
| `CAMADA_LOG=1` | detailed log (may contain personal data) |

## Build

You only need Rust from [rustup](https://rustup.rs); no gcc.

```sh
./build.sh               # build the engine
./build-launcher.sh      # build the launcher (GPUI, about 400 crates)
./build.sh test          # tests
./run.sh                 # run
./install.sh --build     # build and install
```

[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) explains how it works and [CONTRIBUTING.md](CONTRIBUTING.md) how to help. The engine only opens the Roblox installed by `--install` or `--apk=`, in builds of your own too. Comments and messages are in English; the names of modules, functions and saved settings are still in Portuguese.

## Similar projects

| Project | Approach |
|---|---|
| [Sober](https://sober.vinegarhq.org) | Android app on Linux; closed-source runtime, the most used option |
| [Cordial](https://github.com/luohoa97/cordial) | Android app on Linux, open source (GPL-3.0), and much more mature than this one |
| [Mocktail](https://github.com/komaruworld/mocktail) | Android app on Linux, open source (Apache-2.0) |
| [Vinegar](https://github.com/vinegarhq/vinegar) | Roblox Studio through Wine |
| [Waydroid](https://waydro.id) | a whole Android system in a container |

If you just want to play, try Sober or Cordial first. There are no published benchmarks against them yet. `./measure.sh` measures the CPU, memory and video memory of whichever clients you have open.

## License

[MIT](LICENSE), for the code in this repository only. The launcher's dependencies have their own licenses, listed in [launcher/THIRD-PARTY.txt](launcher/THIRD-PARTY.txt). Roblox is a trademark of Roblox Corporation.
