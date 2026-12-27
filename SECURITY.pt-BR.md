# Política de segurança

[English](SECURITY.md) · Português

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

Diga a versão (`camada-android --version`), o que acontece e como repetir. Nunca anexe a pasta `dados`: o arquivo `dados/cookies` dá acesso à sua conta.

Só a última versão publicada recebe correções. Problemas do próprio Roblox devem ser avisados à Roblox.
