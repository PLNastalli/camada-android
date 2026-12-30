# How it works

`libroblox.so` is an ordinary x86-64 ELF library built for Android. camada-android maps it into its own process and answers every call it makes to Android.

## Startup

1. `pacote.rs` downloads the APK, checks its v2 signature against Roblox's certificate and extracts the library and assets.
2. `sandbox.rs` restarts the program inside bubblewrap.
3. `protecao.rs` and `prova.rs` check that nothing foreign is loaded and that the engine is the one Roblox signed.
4. `elf.rs` maps the library, applies relocations and resolves each imported symbol to our code or to the system's library.
5. `app.rs` calls the native methods in the order the app's Java code does, then runs the main loop.

## Modules (`android/src`)

| File | Role |
|---|---|
| `main.rs` | options, symbol lookup, crash handler and reports |
| `pacote.rs` | download, signature check, extraction, updates and rollback |
| `prova.rs` | proof of the signature: checks the installed engine against Roblox's certificate at every start |
| `protecao.rs` | protection against executors: clean environment, no outside libraries, closed process, self-test |
| `sandbox.rs` | bubblewrap arguments and self-test |
| `elf.rs` | ELF loader (including APS2 packed relocations) |
| `bionic.rs` | differences between Android's libc and glibc |
| `android.rs` | `ALooper`, `AAsset`, `AConfiguration`, `ANativeWindow` |
| `jni.rs`, `java.rs` | JavaVM/JNIEnv with reference counting, and the Java classes the engine uses |
| `app.rs` | startup order, main loop, input forwarding |
| `janela.rs`, `wayland.rs` | X11 and Wayland windows, keyboard, mouse, text box |
| `controle.rs`, `vibra.rs` | gamepads through evdev, and their rumble motors driven by the engine's `HapticProtocol` messages |
| `gestos.rs` | tap, long press, pan, pinch and rotate, which on Android the app recognises and hands to the engine |
| `sensores.rs` | accelerometer and gyroscope of the computer (IIO) or of a PlayStation pad, only with the setting on |
| `egl.rs`, `vulkan.rs` | connect the engine's graphics to the real window |
| `sles.rs`, `som.rs` | sound output and microphone on PulseAudio/PipeWire, and the list of devices |
| `web.rs` | session, permissions, and web windows (WebKitGTK in a separate process) |
| `midia.rs` | `AMediaCodec` and `AMediaFormat` over the system's ffmpeg, in a separate process: H.264, H.265 and AAC decoding, H.264 and AAC encoding |
| `superficie.rs` | the encoder's input window: an off-screen Vulkan surface the engine draws its clips on, copied to `midia.rs` |
| `ajuda.rs` | small helper outside the sandbox: system notices, the official Robux page and the captures folder. It only accepts a fixed list of requests, with texts and addresses of its own |
| `partilha.rs` | copying, sharing and "save to album", which on Android the app does for the engine |
| `plugins.rs` | plugin permissions, sandbox and notices |
| `ajustes.rs` | `ajustes.conf`, written by the launcher and turned into environment variables; graphics profiles |
| `jogo.rs` | reads the engine's own log to know the current game: recent games, rejoining, ping, background frame rate |
| `painel.rs`, `quadro.rs`, `captura.rs` | overlay, drawing over the finished frame, screenshots and recording |
| `chaveiro.rs` | session encryption with a key from the system keyring |
| `atualiza.rs` | self-update: download, SHA-256, trial run, all-or-nothing swap of engine and launcher, `.anterior` copies. The checksums come from the same GitHub release, so they catch broken downloads, not a compromised account |
| `integra.rs` | imports, Steam shortcut, hidden shortcut that gives the game window its own taskbar icon |
| `icone.rs` | reads the official icon from the verified APK on the user's computer, for the game window (no Roblox image ships with this project) |
| `links.rs` | `roblox://` links, handing them to an open window, Discord presence |

## Design notes

- **No crates, no headers.** System libraries are opened with `dlopen`, so a missing optional one only disables a feature.
- **Java objects** use reference counting. A freed object waits two seconds in quarantine, because the engine sometimes reads one just after releasing it. `CAMADA_OBJETOS=1` prints the live objects by class on exit.
- **Vulkan** calls go straight to the system driver. Only what involves the Android window is translated. If the graphics card can't present to the window, OpenGL ES is used. Driver functions are looked up per device and never kept: when the engine rebuilds its renderer, Mesa's driver is unloaded and comes back at another address.
- **Resizing:** with Vulkan the engine rebuilds only its images, so it just gets the new size. The surface is taken away and handed over again, which makes the engine rebuild everything, only with OpenGL ES or if the engine doesn't follow within 1.5 s.
- **Shader cache:** the driver's cache is kept in `dados/cache-gpu`, so it survives the sandbox and updates.
- **Input:** the main loop wakes up as soon as the display server sends something.
- **Sound devices.** The driver list in Roblox's menu comes from the audio library inside the engine, which on Android always reports one input and one output with fixed names. Changing it would mean patching the engine's memory, so the choice lives in the launcher. The launcher tells an open game through its socket, and the streams are opened again on the new device. If the device goes away the sound follows the system's default, and it goes back when the device returns.
- **Video.** Only the formats Roblox has to ask the system for are offered. Frames are handed over in plain memory: a decoder asked to draw on a surface refuses, and so do `AImageReader` and `AHardwareBuffer`. Each codec is one ffmpeg process fed through pipes, so the engine sees the usual buffer queue, and timestamps are matched by display order.
- **Purchases.** The engine's request for a Google Play purchase is answered with "not finished", and Roblox's own Robux page opens in the browser.
- **Input methods** are only on while a text box is open, and never for passwords on X11: `zwp_text_input_v3` on Wayland, XIM on X11 when `XMODIFIERS` names one. Text being composed is drawn in the box, and the engine gets the finished text. `CAMADA_IME=0` turns it off.
- **Links** from the website carry a login ticket. It is discarded, and the session already open here is used.
- **Joining from a web window:** a game's Servers tab is a Roblox web page. Its Join button asks the app to start the game, with `robloxmobile://`, `/games/start` or a message through the page's bridge. `web.rs` catches the three before WebKit tries to open them as a page, and `links.rs` rebuilds the link with known fields only. It has to come from a Roblox page, a code with odd characters refuses the whole link instead of joining another server, and every other address that isn't a website is ignored. The window closes, the engine is told, and then it gets the link.
- **Web cache:** scripts and pictures of the web windows are kept in `dados/cache-web`, because the Servers page needs more than 100 files. It is erased when the account signs out or changes. Cookies go through standard input and stay in memory. The rest of what a page stores is erased when its window closes. `dados/web.log` has the time of each step, without parameters, cookies or codes.

## Protection against executors

The goal is that the official build runs the original Roblox and nothing else. It works in every mode, with or without the sandbox, and has no switch.

- **Proof of the signature.** An APK v2 signature covers the file in pieces of 1 MiB. Installing keeps, next to the engine, the signed block, the list of piece checksums and the APK's index (about 1 MB) instead of the 240 MB APK. At every start the certificate, the signature and every piece of the engine are checked again, first before the sandbox, where a bad copy is downloaded again, and then in the game's process right before loading. The other files are checked by size and CRC-32 from the signed index: that finds changed or damaged files, but a CRC is not a cryptographic checksum. If a future APK brings the engine compressed, it is checked the same way.
- **Environment.** Variables that make the loader, Vulkan, OpenGL, GTK or OpenSSL open code only keep what is in system folders. If something was already loaded, the program starts itself again without it. Before the engine is loaded, a library from anywhere else stops the start.
- **Process.** The game's process is marked as not dumpable, as Android does with store apps. That fully applies without the sandbox and to programs inside it. Linux gives the user who created a sandbox more rights over what runs in it, so from outside it is only partial. Crash reports are written by the program itself and don't depend on it.
- **Releases.** `check-protection.sh` runs the finished program the way an executor would, in the build and again right before publishing. If anything gets in, there is no release.

What it doesn't do: it can't stop a modified copy of this code, an administrator, or every debugging tool of the same user, it doesn't look at other programs, and it never touches Roblox's own anti-cheat.

## Tests

`./build.sh test` runs the unit tests. Extra ones:

- `CAMADA_TESTE_TELA=1` tests raw mouse input and rebuilding the Vulkan device. It needs an X11 display, such as Xvfb, and a Vulkan driver, such as Mesa's lavapipe.
- `CAMADA_TESTE_IME=text` opens a window with a text box and waits for an input method to produce that text. It was used with fcitx5 and Pinyin, under Sway (headless, with `wtype`) and under Xvfb (with `xdotool`).
- `CAMADA_TESTE_COPIA=1` puts a text on the clipboard and waits for Esc; read it with `xclip` or `wl-paste`. `CAMADA_TESTE_SOM=device` plays silence and moves to that device after 3 s; watch it with `pactl list sink-inputs`.
- `CAMADA_TESTE_APK=file` checks the signature code against a real Roblox APK.
