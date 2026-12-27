# Contributing

Issues and pull requests are welcome in English or Portuguese. Comments, messages and test names in the code are in English.

**Reporting a problem.** Include your distribution, graphics card, X11 or Wayland, and the output of `camada-android --check` and `camada-android --report`. Never attach the `dados` folder, and read a `CAMADA_LOG=1` log before posting it: it can contain personal data.

**Most useful right now:** testing on AMD and Intel graphics, physical gamepads, voice chat, and long game sessions.

**Pull requests.** Run `./build.sh test` first and say what you tested by hand. Don't add Roblox files or new dependencies.

**Not accepted:** the only purpose of this project is compatibility with Linux. Issues, pull requests and questions about any of these are closed:

- script executors, injectors, cheats, exploits, or automation that gives an unfair advantage;
- bypassing anti-cheat, Play Integrity, attestation or bans;
- loading outside code into the game, reading or changing the engine's memory, or modifying the APK;
- removing or weakening the protection in `protecao.rs` and `prova.rs`, or adding a way to turn it off. Fixing it when it gets in the way of a legitimate tool is welcome;
- anything that takes accounts, sessions or personal data.

Found a way around the protection, or another security problem? Report it in private, as [SECURITY.md](SECURITY.md) explains, not in a public issue.
