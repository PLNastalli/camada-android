# Plugins

A plugin is a folder in `~/.local/share/camada-android/plugins/` with a `plugin.conf` and a program:

```ini
executar=main.sh
permissoes=fps,sessao
```

| Permission | Gives |
|---|---|
| `fps` | `{"evento":"fps","fps":60}` every 5 seconds |
| `sessao` | `{"evento":"sessao","estado":"abriu"}` on start, `"fechou"` on exit |
| `rede` | internet access |
| `gravar` | a folder of its own, at `/dados` |

Notices arrive on standard input, one per line. When the game closes, the input ends and the plugin should exit. Its output goes to `plugins/NAME.log`.

```sh
camada-android --plugins                  # list
camada-android --plugin-ativar=NAME       # show what it asks for and approve
camada-android --plugin-desativar=NAME
```

Nothing runs until you approve it. If a plugin later asks for more, it stops running until you approve it again. Changes to its code don't need new approval, so only install plugins you trust.

Plugins run under bubblewrap and see only `/usr`, their own folder (read-only) and what they were granted. Without bubblewrap, and inside the Flatpak, plugins don't run.
