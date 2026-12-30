# camada-android

[English](README.md) · Português

Roda no Linux x86-64 o app **Android** oficial do Roblox, sem emulador, sem Android e sem Wine.

> **Projeto não oficial**, sem vínculo com a Roblox Corporation nem aprovação dela. O único objetivo é a compatibilidade: jogar o Roblox original no Linux. Usar um cliente não oficial pode ter consequências para a sua conta: prefira testar com uma conta secundária.

## Instalar

```sh
curl -fsSL https://raw.githubusercontent.com/PLNastalli/camada-android/main/install.sh -o camada-install.sh
bash camada-install.sh
```

Depois abra **Roblox (camada-android)** no menu de aplicativos. O programa está em inglês. Na primeira vez que você clicar em **Play** (Jogar), ele baixa o Roblox (cerca de 240 MB). Também há AppImage e Flatpak na [página de versões](https://github.com/PLNastalli/camada-android/releases/latest).

Os pacotes de cada distribuição estão no [README em inglês](README.md#install). `camada-android --check` mostra o que falta.

| Comando | Efeito |
|---|---|
| `bash camada-install.sh --links` | os links `roblox://` e o botão de jogar do site abrem aqui |
| `bash camada-install.sh --rollback` | volta para o camada-android instalado antes |
| `bash camada-install.sh --remove` | desinstala, mantendo o Roblox e a sua sessão |

O instalador se chamava `instalar.sh`. Esse endereço e as opções dele (`--compilar`, `--voltar`, `--remover`) continuam funcionando, assim como os nomes em português das opções do programa (`--jogar`, `--instalar`...).

## Situação

- **Funciona em uso real:** login com captcha, entrar em jogos, som, teclado e mouse.
- **Funciona nas telas de login, falta testar em partidas longas:** Vulkan, Wayland nativo e isolamento.
- **Contas:** `camada-android --profile=NOME` abre outra conta com dados separados, inclusive ao mesmo tempo.
- **Launcher:** contas, busca de jogos, jogos recentes, perfis gráficos, placa de vídeo, monitor, anti-AFK (uma tecla inofensiva a cada 2 minutos, ligado por padrão), plugins, atualização, importação do Sober e do Cordial e atalho na Steam, tudo sem terminal.
- **Atualização:** ao abrir, o launcher baixa a versão publicada mais nova, confere e troca sozinho, nunca com o Roblox aberto. Nos ajustes dá para só ser avisado ou não procurar. Depois de `bash camada-install.sh --rollback`, a versão que você largou não volta sozinha. Para atualizar o Flatpak, baixe o `camada-android.flatpak` novo e abra: ele instala por cima. O Flatpak e as cópias que não vieram do instalador só avisam, e abrir o jogo sem o launcher não atualiza.
- **Teclas no jogo:** F8 mostra FPS, CPU, GPU, memória e ping; F12 captura a tela; Shift+F12 grava (precisa do `ffmpeg`); Ctrl+V cola numa caixa de texto; F11 ou Alt+Enter alternam a tela cheia.
- **Novo, falta testar no uso real:** voltar ao jogo quando a internet cai, menos FPS em segundo plano, sessão cifrada no chaveiro (desligada por padrão), importação e Steam.
- **Som e voz:** a saída do som e o microfone são escolhidos nos ajustes do launcher, até com o jogo aberto, e lá também se testa o microfone. A lista do menu do Roblox é fixa no motor dele e só mostra o padrão.
- **Capturas:** aparecem no launcher, em Captures. Arraste uma para fora para compartilhar (no Wayland).
- **Avisos do sistema:** captura salva, gravação pronta, internet que caiu ou voltou e link copiado. Dá para desligar nos ajustes.
- **Digitar em outros idiomas:** japonês, chinês e outros pelo método de entrada do sistema (fcitx, ibus). No Wayland, o teclado na tela do seu ambiente também é chamado.
- **Testado só de forma simulada:** microfone, controle e vibração, método de entrada, mouse bruto, links `roblox://` e presença no Discord.
- **Experimental, desligado por padrão:** inclinar o notebook ou o controle de PlayStation para jogar.
- **Nunca testado de verdade:** tela de toque e gestos, G-Sync/FreeSync, placas AMD e Intel.
- **Vídeos nos jogos e clipes do próprio Roblox:** usam o `ffmpeg` do sistema. Os clipes precisam de Vulkan com `VK_EXT_headless_surface`. Gravar um clipe funciona dentro do Roblox; falta ver os vídeos nos jogos.
- **Compra de Robux:** o botão abre a página oficial do Roblox no seu navegador. A loja do Google não existe aqui e não é imitada.
- **Não tem:** ARM64, HDR, câmera, rastreamento do rosto e VR (o Roblox só tem VR no aplicativo do Quest).
- **Taxa de quadros máxima (FPS)** em Performance, nos ajustes do launcher. A meta experimental é 240 por padrão. Selecione Game ou use `CAMADA_FPS=0` para desativar. Reinicie o jogo e confira com F8. O cliente ainda pode ficar em 60 FPS. Após o primeiro quadro e nas atualizações de configurações, a camada baixa o documento GoogleAndroidApp do Roblox via curl, descompacta com libzstd.so.1 e solicita a meta via `DFIntTaskSchedulerTargetFps`, seguindo a abordagem do [Cordial](https://github.com/luohoa97/cordial).

Não contorna anti-cheat, Play Integrity nem atestado de aparelho, e contribuições nesse sentido não serão aceitas.

## Sem executores e sem trapaça

O projeto não apoia executores de script, injetores nem trapaças de nenhum tipo, e o programa oficial é feito para recusar isso:

- **Só o motor original:** a cada abertura, o motor que está no disco é conferido de novo contra a assinatura da Roblox Corporation. Uma cópia alterada não abre, e o Roblox é baixado outra vez. Os outros arquivos do jogo também são comparados com o pacote assinado.
- **Nada de código de fora:** bibliotecas que não foram instaladas pelo sistema ficam fora do programa. O MangoHud, o GameMode e o OBS instalados pela sua distribuição continuam funcionando. A sobreposição da Steam, que fica na sua pasta pessoal, não carrega.
- **Processo fechado:** o processo do jogo é marcado como fechado para outros programas, como o Android faz com os aplicativos de loja, e não deixa despejos de memória.

Não há opção para desligar, e toda versão precisa passar por um teste disso (`check-protection.sh`) antes de ser publicada. A proteção não mexe no Roblox nem no anti-cheat dele, não olha os seus outros programas e não envia nada.

Isso tem limites. O código é aberto, então uma cópia modificada pode tirar essas travas, e quem controla o computador, como administrador ou com ferramentas de depuração, consegue contorná-las. Essas cópias não são este projeto. A política completa está no [SECURITY.pt-BR.md](SECURITY.pt-BR.md).

Quem instalou o Roblox antes do camada-android 0.3.13 vai baixá-lo mais uma vez (cerca de 240 MB) na primeira abertura, porque aquela cópia não tem a prova da assinatura.

## Seus dados

Tudo fica em `~/.local/share/camada-android`. **Não compartilhe a pasta `dados`**: o arquivo `cookies` dá acesso à sua conta.

O Roblox roda isolado pelo bubblewrap e não enxerga a sua pasta pessoal, os outros programas nem o D-Bus. Os relatórios de falha ficam só no seu computador; `camada-android --report` mostra o último.

### Isolamento no Ubuntu 24.04

O Ubuntu bloqueia desde a 24.04 o recurso de que o bubblewrap precisa, e o jogo pode abrir sem isolamento. Se o launcher avisar, instale o perfil que o próprio Ubuntu oferece para o bubblewrap:

```sh
sudo apt install apparmor-profiles
sudo cp /usr/share/apparmor/extra-profiles/bwrap-userns-restrict /etc/apparmor.d/
sudo apparmor_parser -r /etc/apparmor.d/bwrap-userns-restrict
```

Depois rode `camada-android --sandbox-status`: ele mostra `ok` quando o isolamento funciona.

As opções, os detalhes e os projetos parecidos estão no [README em inglês](README.md).
