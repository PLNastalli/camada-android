# Security policy

[Português](#política-de-segurança)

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

Say which version you used (`camada-android --versao`), what happens and how to repeat it. Never attach the `dados` folder: `dados/cookies` gives access to your account.

Only the latest published version gets fixes. Problems in Roblox itself should be reported to Roblox.

---

# Política de segurança

O camada-android tem um único objetivo: rodar o aplicativo original do Roblox no Linux. Ele não tem vínculo com a Roblox Corporation nem aprovação dela.

## Trapaça e malware

Este projeto não apoia, não aceita e não ajuda com:

- executores de script, injetores, trapaças ou exploits, para o Roblox ou qualquer outro jogo;
- burlar anti-cheat, verificação de integridade ou banimento;
- programas que peguem contas, sessões ou dados pessoais, ou que instalem algo sem a pessoa saber.

Issues, pull requests e perguntas sobre isso são fechados. O programa oficial recusa cópias modificadas do Roblox e código de fora do sistema, sem opção para desligar. [Como funciona](docs/ARCHITECTURE.md#protection-against-executors), e o que não consegue impedir, está documentado em inglês.

O código está sob a licença MIT, então outras pessoas podem publicar cópias modificadas. Essas cópias não são este projeto, e ninguém daqui conferiu nenhuma delas. Baixe o camada-android só [deste repositório](https://github.com/PLNastalli/camada-android) e da [página de versões](https://github.com/PLNastalli/camada-android/releases) dele. Se uma cópia que diz ser o camada-android pedir a sua senha fora da tela de entrada do próprio Roblox, ou oferecer trapaça, não execute.

## Avisar de uma falha

Não abra uma issue pública. Use **Report a vulnerability** na [aba Security](https://github.com/PLNastalli/camada-android/security) deste repositório, que só quem mantém o projeto consegue ler. Se o botão não aparecer, abra uma issue pedindo só um contato privado, sem detalhes. Jeitos de passar pela proteção acima também contam como falha.

Diga a versão (`camada-android --versao`), o que acontece e como repetir. Nunca anexe a pasta `dados`: o arquivo `dados/cookies` dá acesso à sua conta.

Só a última versão publicada recebe correções. Problemas do próprio Roblox devem ser avisados à Roblox.
