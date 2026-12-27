# Security policy

English · [Português](SECURITY.pt-BR.md)

camada-android has one purpose: running the original Roblox app on Linux. It is not affiliated with or endorsed by Roblox Corporation.

## Cheats and malware

This project does not support, accept or help with:

- script executors, injectors, cheats or exploits, for Roblox or any other game;
- bypassing anti-cheat, integrity checks or bans;
- programs that take accounts, sessions or personal data, or that install anything without the person knowing.

Issues, pull requests and questions about these are closed. The official build refuses modified copies of Roblox and code from outside the system, with no option to turn that off. [How it works](docs/ARCHITECTURE.md#protection-against-executors), and what it can't do, is documented.

The code is under the MIT license, so others can publish modified copies. Those copies are not this project, and nobody here has checked them. Get camada-android only from [this repository](https://github.com/PLNastalli/camada-android) and its [releases page](https://github.com/PLNastalli/camada-android/releases). If a copy that says it is camada-android asks for your password outside Roblox's own sign-in page, or offers cheats, don't run it.

## Reporting a vulnerability

Please don't open a public issue. Use **Report a vulnerability** in this repository's [Security tab](https://github.com/PLNastalli/camada-android/security), which only the maintainer can read. If the button isn't there, open an issue that only asks for a private contact, without details. Ways around the protection above count as vulnerabilities.

Say which version you used (`camada-android --version`), what happens and how to repeat it. Never attach the `dados` folder: `dados/cookies` gives access to your account.

Only the latest published version gets fixes. Problems in Roblox itself should be reported to Roblox.
