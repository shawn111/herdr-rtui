# Example mods

Small, runnable mods showing one idea each. Run any of them with:

```sh
cargo run -p herdr-rtui -- --mod mods/<name>/mod.js
# add --demo to force demo data, --check to validate without a TTY
```

Edit a mod file while herdr-rtui runs and it hot-reloads.

| Mod | Shows | Run |
| --- | --- | --- |
| [example](example/mod.js) | The tour: imports, `terminals()`, table, `pty_pane`, clickable buttons | `--mod mods/example/mod.js` |
| [example-clock](example-clock/mod.js) | Async clock: render function, `setInterval`, uptime, tick bar | `--mod mods/example-clock/mod.js` |
| [example-agents](example-agents/mod.js) | Agents dashboard: `agents()`, status counts + theme colors, table | `--mod mods/example-agents/mod.js` |
| [example-monitor](example-monitor/mod.js) | Selected-terminal monitor: `pty_pane`, `selected()`/`focused()`, mod hotkeys | `--mod mods/example-monitor/mod.js` |
| [example-help](example-help/mod.js) | Keybinding help panel: built-in keys + legacy prefix keys | `--mod mods/example-help/mod.js` |
| [example-theme](example-theme/mod.js) | `theme()` token palette in herdr-app compat fluent style | `--mod mods/example-theme/mod.js` |
| [example-layout](example-layout/mod.js) | Layout: flex weights, columns, titled panels, table + lists | `--mod mods/example-layout/mod.js` |
| [example-counter](example-counter/mod.js) | `View` class click counter: `.on_click`, `cx.notify()` | `--mod mods/example-counter/mod.js` |
| [example-async](example-async/mod.js) | Async basics: clock + counter, timers survive refresh | `--mod mods/example-async/mod.js` |
| [example-imports](example-imports/mod.js) | ES imports + relative `./helper.js`, hot reload of helpers | `--mod mods/example-imports/mod.js` |
| [example-compat](example-compat/mod.js) | herdr-app-style mod (View, fluent chains) running in cells | `--mod mods/example-compat/mod.js` |
| [example-json](example-json/mod.js) | JSON-tree mod, works without QuickJS (`--no-default-features`) | `--mod mods/example-json/mod.js` |
| [example-convert](example-convert/input.js) | Converter fixture: `convert-mod` report input | `cargo run -p convert-mod -- mods/example-convert/input.js` |
| [legacy-hotkeys](legacy-hotkeys/mod.js) | Legacy prefix (`ctrl+b`) hotkeys as a mod | `--mod mods/legacy-hotkeys/mod.js` |

Each `example-*` directory also has a `mod.json` manifest
(`place` / `size` / `focusable` / `title`, herdr-app format) so the
mod can be dropped into a config mods directory as-is.

Writing your own: start from `example-clock` (async) or
`example-agents` (data), import builders from `"ratatui-shell"`
(or `"gpui-kit"` / `"gpui-base"` for herdr-app style) and data
from `"herdr"`. Unsupported herdr-app APIs throw a clear error;
`convert-mod` lists supported / converted / approximated /
not-supported with line numbers.
