# Plugins

A plugin is a folder in `~/.local/share/camada-android/plugins/` with a `plugin.conf` and a program:

```ini
run=main.sh
permissions=fps,session
```

| Permission | Gives |
|---|---|
| `fps` | `{"event":"fps","fps":60}` every 5 seconds |
| `session` | `{"event":"session","state":"opened"}` on start, `"closed"` on exit |
| `network` | internet access |
| `write` | a folder of its own, at `/data` |

Plugins written for versions before 0.3.19 keep working: `executar`, `permissoes`, `sessao`, `rede`, `gravar` and `/dados` are still accepted, and each notice also carries the old fields (`evento`, `estado`). Look for the fields you need and ignore the rest.

Notices arrive on standard input, one per line. When the game closes, the input ends and the plugin should exit. Its output goes to `plugins/NAME.log`, up to 64 MB: past that, a plugin without the `write` permission is ended.

```sh
camada-android --plugins                  # list
camada-android --plugin-enable=NAME       # show what it asks for and approve
camada-android --plugin-disable=NAME
```

Nothing runs until you approve it. If a plugin later asks for more, it stops running until you approve it again. Changes to its code don't need new approval, so only install plugins you trust.

Plugins run under bubblewrap and see only `/usr`, their own folder (read-only) and what they were granted. Without bubblewrap, and inside the Flatpak, plugins don't run.
