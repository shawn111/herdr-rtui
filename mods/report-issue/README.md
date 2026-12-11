# report-issue mod

In-app guide for filing a bug report: shows the running
version, live/demo status, terminal count, and the steps.

```sh
herdr-rtui --mod mods/report-issue/mod.js
```

1. Run `herdr-rtui --report-issue` — it prints markdown
   diagnostics (version, OS/arch, hc connected or demo
   reason, socket candidates tried, config summary, mod,
   terminal count) plus a prefilled issue URL.
2. Open that URL, or paste the markdown into a new issue:
   <https://github.com/shawn111/herdr-rtui/issues/new>
3. Add what you did, what you expected, and what happened.
   A `--snapshot` frame helps for layout bugs.

Privacy: diagnostics contain no terminal contents, no
environment variables, and no secrets. Nothing is sent
automatically — you review and paste the report yourself.
The host has no open-URL/copy API yet, so the mod shows the
link as text (mouse drag-select copies it in the TUI).
