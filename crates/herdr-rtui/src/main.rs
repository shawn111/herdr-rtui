//! herdr-rtui: a Ratatui client for herdr-core, for machines where
//! herdr-app (GPUI/wgpu) is too slow on headless / no-GPU machines.
//!
//! Keys: Up/Down or j/k select a terminal, Enter focuses its PTY
//! pane, Esc unfocuses (Esc/q quit when unfocused), r refresh.
//! While focused, typing edits a line buffer and Enter submits it
//! with `terminal.send` (paste + Enter — hc has no raw-keystroke
//! plain-mode RPC; see hc.rs). Mouse: click mod buttons
//! ("refresh" / "quit" actions). Mod file hot-reloads; mods read
//! the current snapshot via the `herdr` global / "herdr" module.
//! Async mods (render-function export + setTimeout/setInterval)
//! are ticked every loop iteration; the event-poll timeout
//! shrinks to the next timer deadline so they fire on time
//! without blocking input. Live updates: when hc answers, a
//! background thread holds `events.subscribe` on a dedicated
//! plain-mode connection (see hc.rs) and relevant fact changes
//! refresh the snapshot + mods automatically, with reconnect
//! backoff; demo mode has no subscription and says so.

mod config;
mod hc;

use crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyModifiers, MouseButton,
    MouseEventKind,
};
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use crossterm::ExecutableCommand;
use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, Paragraph};
use ratatui::{Frame, Terminal};
use ratatui_shell::{HerdrData, HerdrEntry, Hitbox, ModWatcher};
use std::io::{Stdout, Write as _};
use std::path::PathBuf;
use std::time::Duration;

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Agent skill text, embedded so `--skill` works from a release
/// tarball with no repo checkout. Source of truth is the file.
const SKILL: &str = include_str!("../../../skills/herdr-rtui/SKILL.md");

fn usage() -> &'static str {
    r#"herdr-rtui — Ratatui client for herdr-core (hc)
Character cells only: no GPU, works over SSH. Connects to an
existing hc socket, else clearly-labelled demo data. It never
starts an hc server. User guide: docs/user-guide.md

USAGE:
  herdr-rtui [OPTIONS]              run the TUI
  herdr-rtui --check [OPTIONS]      diagnose, no TTY, exit
  herdr-rtui --snapshot [OPTIONS]   one 100x30 frame as text, exit

RUN:
  --mod <path>      mod.js to render (default: config mod,
                    else first discovered mod, else mods/example/mod.js)
  --demo            force demo data (ignore any hc socket)
  --session <name>  hc session name (else $HC_SESSION, else default)
  --socket <path>   hc socket path (else $HC_SOCKET, else search)

CONFIG:
  --config <path>   settings.json override file (above both homes)
  --app-home <path> herdr-app home (default $HERDR_APP_HOME or
                    ~/.config/herdr-app; rtui home
                    ~/.config/herdr-rtui wins per key)
  --theme <name>    theme preset (graphite/ink/moss/paper) or
                    themes/<name>.json in either home
  --no-config       ignore config files

DIAGNOSTICS:
  --check           no TTY: config report (applied/recognized/
                    unknown keys, bindings, mods), hc connected
                    vs demo + reason, terminals/machines, mod
                    tree; exit 0 ok, 1 error
  --snapshot        no TTY: render one 100x30 frame as plain text
  --skill           print the agent skill text and exit
  -h, --help        this help
  -V, --version     version

KEYS: j/k or Up/Down select, Enter focus PTY pane, typing +
Enter submits a line, Esc unfocus, r refresh, q/Esc quit when
unfocused. Mouse click mod buttons. Mod hot-reloads on save.

EXAMPLES:
  herdr-rtui --demo
  herdr-rtui --check
  herdr-rtui --snapshot --demo
  herdr-rtui --mod mods/example-clock/mod.js
  herdr-rtui --mod mods/legacy-hotkeys/mod.js   # ctrl+b prefix keys
  herdr-rtui --theme ink --session work
  convert-mod herdr-app-mod.js -o converted.js  # audit + convert

hc socket search: --socket, $HC_SOCKET,
$XDG_RUNTIME_DIR/herdr-core/<session>.sock,
/run/user/<uid>/herdr-core/<session>.sock,
~/.local/state/herdr-core/<session>/<session>.sock"#
}

/// Print and exit-path output: ignore BrokenPipe (`--help | head`)
/// instead of panicking like println! does.
fn print_text(text: &str) {
    let mut out = std::io::stdout().lock();
    let _ = out.write_all(text.as_bytes());
    if !text.ends_with('\n') {
        let _ = out.write_all(b"\n");
    }
}

struct Args {
    mod_path: Option<PathBuf>,
    demo: bool,
    check: bool,
    snapshot: bool,
    overrides: config::Overrides,
    /// Resolved after config load.
    cfg: config::Config,
}

impl Args {
    fn mod_path(&self) -> PathBuf {
        self.mod_path
            .clone()
            .or_else(|| self.cfg.default_mod.clone())
            .unwrap_or_else(|| PathBuf::from("mods/example/mod.js"))
    }
    fn snapshot(&self) -> hc::Snapshot {
        hc::snapshot_with(
            self.demo,
            self.cfg.socket.as_deref(),
            self.cfg.session.as_deref(),
        )
    }
}

fn parse_args() -> Result<Option<Args>, String> {
    let mut a = Args {
        mod_path: None,
        demo: false,
        check: false,
        snapshot: false,
        overrides: config::Overrides::default(),
        cfg: config::Config::default(),
    };
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                print_text(usage());
                return Ok(None);
            }
            "-V" | "--version" => {
                print_text(&format!("herdr-rtui {VERSION}"));
                return Ok(None);
            }
            "--skill" => {
                print_text(SKILL);
                return Ok(None);
            }
            "--check" => a.check = true,
            "--snapshot" => a.snapshot = true,
            "--demo" => a.demo = true,
            "--mod" => {
                a.mod_path = Some(PathBuf::from(it.next().ok_or("--mod needs a path")?));
            }
            "--config" => {
                a.overrides.config_file =
                    Some(PathBuf::from(it.next().ok_or("--config needs a path")?));
            }
            "--app-home" => {
                a.overrides.app_home =
                    Some(PathBuf::from(it.next().ok_or("--app-home needs a path")?));
            }
            "--theme" => {
                a.overrides.theme = Some(it.next().ok_or("--theme needs a name")?);
            }
            "--session" => {
                a.overrides.session = Some(it.next().ok_or("--session needs a name")?);
            }
            "--socket" => {
                a.overrides.socket =
                    Some(PathBuf::from(it.next().ok_or("--socket needs a path")?));
            }
            "--no-config" => a.overrides.no_config = true,
            other => return Err(format!("unknown argument: {other}\n\n{}", usage())),
        }
    }
    a.cfg = config::Config::load(&a.overrides);
    Ok(Some(a))
}

fn herdr_data(snap: &hc::Snapshot, app: &App) -> HerdrData {
    let entries = |rows: &[hc::Entry]| {
        rows.iter()
            .map(|e| {
                let mut entry = HerdrEntry::new(e.label.clone(), e.detail.clone());
                entry.address = e.address.clone();
                entry.output = e.output.clone();
                entry
            })
            .collect()
    };
    HerdrData {
        source: snap.source.clone(),
        live: snap.live,
        terminals: entries(&snap.terminals),
        machines: entries(&snap.machines),
        selected: app.selected_address(snap),
        focused: app.focused,
    }
}

/// Sidebar selection + PTY-pane focus/input state. Pure transitions
/// (no TTY, no socket) so they are unit-testable; the TUI loop
/// performs the actual hc calls the transitions ask for.
#[derive(Debug, Default)]
struct App {
    selected: usize,
    focused: bool,
    /// Line being typed while the pane is focused.
    input: String,
}

impl App {
    fn clamp(&mut self, count: usize) {
        if count == 0 {
            self.selected = 0;
            self.focused = false;
        } else if self.selected >= count {
            self.selected = count - 1;
        }
    }
    fn select_next(&mut self, count: usize) {
        if count > 0 {
            self.selected = (self.selected + 1).min(count - 1);
        }
    }
    fn select_prev(&mut self) {
        self.selected = self.selected.saturating_sub(1);
    }
    fn selected_address(&self, snap: &hc::Snapshot) -> Option<String> {
        snap.terminals
            .get(self.selected)
            .map(|t| t.address.clone())
            .filter(|a| !a.is_empty())
    }
    /// Enter on the sidebar. Returns true if focus changed.
    fn focus(&mut self, count: usize) -> bool {
        if count == 0 || self.focused {
            return false;
        }
        self.focused = true;
        true
    }
    fn unfocus(&mut self) -> bool {
        let was = self.focused;
        self.focused = false;
        was
    }
    fn type_char(&mut self, c: char) {
        if self.focused {
            self.input.push(c);
        }
    }
    fn backspace(&mut self) {
        if self.focused {
            self.input.pop();
        }
    }
    /// Enter while focused: take the buffered line (possibly
    /// empty). The caller sends it live, or echoes it in demo.
    fn submit(&mut self) -> Option<String> {
        if !self.focused {
            return None;
        }
        Some(std::mem::take(&mut self.input))
    }
}

/// Demo-mode submit: echo the line into the terminal's simulated
/// output so interaction is visible without a live hc.
fn demo_echo(snap: &mut hc::Snapshot, selected: usize, line: &str) {
    if let Some(term) = snap.terminals.get_mut(selected) {
        term.output.push(format!("> {line}"));
        term.output
            .push("(demo: line not sent — no live hc)".into());
    }
}

/// Fetch the selected terminal's output into the snapshot.
/// Live: `terminal.read` polling (see hc.rs for why not attach).
/// Errors land in the pane as a line, never a crash.
/// Returns true if the output changed.
fn refresh_output(snap: &mut hc::Snapshot, selected: usize) -> bool {
    if !snap.live {
        return false;
    }
    let Some(term) = snap.terminals.get(selected) else {
        return false;
    };
    if term.address.is_empty() {
        return false;
    }
    let address = term.address.clone();
    let lines = match hc::read_terminal(snap, &address) {
        Ok(lines) if lines.is_empty() => vec!["(terminal.read: empty screen)".into()],
        Ok(lines) => lines,
        Err(e) => vec![format!("(terminal.read failed: {e})")],
    };
    let term = &mut snap.terminals[selected];
    if term.output == lines {
        false
    } else {
        term.output = lines;
        true
    }
}

/// Status-bar label for the live-updates feed.
fn events_label<'a>(snap: &hc::Snapshot, feed_state: Option<&'a str>) -> &'a str {
    if !snap.live {
        "events: demo"
    } else {
        feed_state.unwrap_or("events: connecting…")
    }
}

fn check(args: &Args) -> Result<(), String> {
    let mut snap = args.snapshot();
    let app = App::default();
    refresh_output(&mut snap, app.selected);
    let mod_path = args.mod_path();
    let watcher = ModWatcher::new_with(mod_path.clone(), herdr_data(&snap, &app))?;
    println!("herdr-rtui {VERSION} --check");
    args.cfg.print_report();
    let (hotkeys, notes) = args.cfg.resolve_mod_hotkeys(&watcher.hotkeys);
    for (chord, action) in &hotkeys {
        println!("mod hotkey: {} -> {}", chord.describe(), action.name());
    }
    for n in &notes {
        println!("mod hotkey ignored: {n}");
    }
    println!("hc: {}", snap.source);
    println!(
        "events: {}",
        if snap.live {
            "events.subscribe held by the TUI (not in --check)"
        } else {
            "demo (no subscription; TUI subscribes when live)"
        }
    );
    println!("terminals ({}):", snap.terminals.len());
    for t in &snap.terminals {
        println!("  {} — {} ({} output lines)", t.label, t.detail, t.output.len());
    }
    println!("machines ({}):", snap.machines.len());
    for m in &snap.machines {
        println!("  {} — {}", m.label, m.detail);
    }
    println!(
        "mod: {} ({} nodes, root={}, kind={:?}, timers={})",
        mod_path.display(),
        watcher.node.count(),
        watcher.node.kind,
        watcher.kind(),
        watcher.timer_count()
    );
    if watcher.timer_count() > 0 {
        println!("mod timers: not waited on in --check (first render only)");
    }
    println!(
        "{}",
        serde_json::to_string_pretty(&watcher.node).map_err(|e| e.to_string())?
    );
    println!("check: ok");
    Ok(())
}

fn color(hex: &str) -> Color {
    let h = hex.trim_start_matches('#');
    if h.len() >= 6 {
        if let Ok(v) = u32::from_str_radix(&h[..6], 16) {
            return Color::Rgb((v >> 16) as u8, (v >> 8) as u8, v as u8);
        }
    }
    Color::Reset
}

fn draw(
    f: &mut Frame,
    snap: &hc::Snapshot,
    watcher: &ModWatcher,
    hitboxes: &mut Vec<Hitbox>,
    last_action: Option<&str>,
    app: &App,
    events_label: &str,
    cfg: &config::Config,
) {
    hitboxes.clear();
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(1), Constraint::Length(1)])
        .split(f.area());
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints(if cfg.sidebar_visible {
            [Constraint::Length(cfg.sidebar_width), Constraint::Min(1)]
        } else {
            [Constraint::Length(0), Constraint::Min(1)]
        })
        .split(rows[0]);

    let mut items: Vec<Line> = snap
        .terminals
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let marker = if i == app.selected { "> " } else { "  " };
            let style = if i == app.selected {
                Style::default()
                    .fg(color(&cfg.palette.accent))
                    .bg(color(&cfg.palette.selection))
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(color(&cfg.palette.foreground))
            };
            Line::from(Span::styled(format!("{marker}{}  {}", t.label, t.detail), style))
        })
        .collect();
    if !snap.machines.is_empty() {
        items.push(Line::from("— machines —"));
        items.extend(
            snap.machines
                .iter()
                .map(|m| Line::from(format!("  {}  {}", m.label, m.detail))),
        );
    }
    let sidebar = List::new(items)
        .style(Style::default().fg(color(&cfg.palette.foreground)).bg(color(&cfg.palette.chrome)))
        .block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(color(&cfg.palette.border)))
            .title(match (snap.live, app.focused) {
                (true, true) => " terminals (hc) [pane focused] ",
                (true, false) => " terminals (hc) ",
                (false, true) => " terminals (DEMO) [pane focused] ",
                (false, false) => " terminals (DEMO) ",
            }),
    );
    f.render_widget(sidebar, cols[0]);

    let main_block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(color(&cfg.palette.border)))
        .style(Style::default().fg(color(&cfg.palette.foreground)).bg(color(&cfg.palette.background)))
        .title(format!(" mod: {} ", watcher.path.display()));
    let inner = main_block.inner(cols[1]);
    f.render_widget(main_block, cols[1]);
    ratatui_shell::render_with_hitboxes(f, inner, &watcher.node, hitboxes);

    let keys = if app.focused {
        format!("input> {}_ | Enter send, Esc unfocus", app.input)
    } else {
        "j/k select, Enter focus pane, q quit, r refresh, click buttons".to_string()
    };
    let timers = if watcher.timer_count() > 0 {
        format!(" | timers: {}", watcher.timer_count())
    } else {
        String::new()
    };
    let status = format!(
        " {} | {} | mod reloads: {}{}{}{} | {} ",
        snap.source,
        events_label,
        watcher.reloads,
        timers,
        last_action.map(|a| format!(" | action: {a}")).unwrap_or_default(),
        watcher
            .last_error
            .as_ref()
            .map(|e| format!(" | mod error: {e}"))
            .unwrap_or_default(),
        keys
    );
    f.render_widget(
        Paragraph::new(status).style(
            Style::default()
                .fg(color(&cfg.palette.background))
                .bg(color(&cfg.palette.accent)),
        ),
        rows[1],
    );
}

/// Render one frame to a plain-text snapshot (no TTY needed).
/// Used by CI (GitHub Actions + asciinema) to prove the TUI draws,
/// and to attach a readable snapshot artifact to the workflow run.
fn snapshot(args: &Args) -> Result<(), String> {
    let mut snap = args.snapshot();
    let app = App::default();
    refresh_output(&mut snap, app.selected);
    let watcher = ModWatcher::new_with(args.mod_path(), herdr_data(&snap, &app))?;
    let backend = ratatui::backend::TestBackend::new(100, 30);
    let mut terminal = Terminal::new(backend).map_err(|e| e.to_string())?;
    let mut hitboxes = Vec::new();
    terminal
        .draw(|f| draw(f, &snap, &watcher, &mut hitboxes, None, &app, events_label(&snap, None), &args.cfg))
        .map_err(|e| e.to_string())?;
    let buffer = terminal.backend().buffer().clone();
    for y in 0..buffer.area.height {
        let mut line = String::new();
        for x in 0..buffer.area.width {
            line.push_str(buffer[(x, y)].symbol());
        }
        println!("{}", line.trim_end());
    }
    Ok(())
}

fn chord_for_key(key: &crossterm::event::KeyEvent) -> Option<config::Chord> {
    let name = match key.code {
        KeyCode::Char(c) => c.to_ascii_lowercase().to_string(),
        KeyCode::Esc => "esc".into(),
        KeyCode::Enter => "enter".into(),
        KeyCode::Tab => "tab".into(),
        KeyCode::BackTab => "tab".into(),
        KeyCode::Backspace => "backspace".into(),
        KeyCode::Delete => "delete".into(),
        KeyCode::Up => "up".into(),
        KeyCode::Down => "down".into(),
        KeyCode::Left => "left".into(),
        KeyCode::Right => "right".into(),
        KeyCode::Home => "home".into(),
        KeyCode::End => "end".into(),
        KeyCode::PageUp => "pageup".into(),
        KeyCode::PageDown => "pagedown".into(),
        KeyCode::F(n) => format!("f{n}"),
        _ => return None,
    };
    Some(config::Chord {
        prefix: false,
        ctrl: key.modifiers.contains(KeyModifiers::CONTROL),
        alt: key.modifiers.contains(KeyModifiers::ALT),
        shift: key.modifiers.contains(KeyModifiers::SHIFT)
            || matches!(key.code, KeyCode::BackTab),
        cmd: key.modifiers.contains(KeyModifiers::SUPER)
            || key.modifiers.contains(KeyModifiers::META),
        key: name,
    })
}

fn run_tui(mut args: Args) -> Result<(), String> {
    let mut snap = args.snapshot();
    let mut app = App::default();
    app.clamp(snap.terminals.len());
    refresh_output(&mut snap, app.selected);
    let mut watcher = ModWatcher::new_with(args.mod_path(), herdr_data(&snap, &app))?;
    let mut hitboxes: Vec<Hitbox> = Vec::new();
    let mut last_action: Option<String> = None;
    // terminal.send results arrive here (sent off-thread: hc may
    // wait seconds for a draft/quiet period before delivering).
    let (send_tx, send_rx) = std::sync::mpsc::channel::<String>();
    // Live updates: background events.subscribe thread (live
    // only; demo never subscribes). Feed is (re)spawned whenever
    // the snapshot's socket appears/changes, stopped on demo.
    #[cfg_attr(not(unix), allow(unused_variables))]
    let (events_tx, events_rx) = std::sync::mpsc::channel::<hc::LiveEvent>();
    let mut feed: Option<(
        PathBuf,
        std::sync::Arc<std::sync::atomic::AtomicBool>,
    )> = None;
    let mut feed_state: Option<String> = None;
    let mut tick: u64 = 0;
    let mut prefix_pending = false;

    enable_raw_mode().map_err(|e| e.to_string())?;
    let mut stdout: Stdout = std::io::stdout();
    stdout
        .execute(EnterAlternateScreen)
        .and_then(|s| s.execute(EnableMouseCapture))
        .map_err(|e| e.to_string())?;
    let backend = ratatui::backend::CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend).map_err(|e| e.to_string())?;

    let result = (|| -> Result<(), String> {
        // Refresh snapshot + selected output + mod data together.
        macro_rules! refresh_all {
            () => {{
                let demo_output: Vec<(String, Vec<String>)> = if snap.live {
                    Vec::new()
                } else {
                    snap.terminals
                        .iter()
                        .map(|t| (t.address.clone(), t.output.clone()))
                        .collect()
                };
                let selected_address = app.selected_address(&snap);
                snap = args.snapshot();
                if let Some(address) = selected_address {
                    if let Some(i) =
                        snap.terminals.iter().position(|t| t.address == address)
                    {
                        app.selected = i;
                    }
                }
                // Keep demo echoes across a refresh.
                for (address, output) in demo_output {
                    if let Some(t) = snap
                        .terminals
                        .iter_mut()
                        .find(|t| t.address == address)
                    {
                        t.output = output;
                    }
                }
                app.clamp(snap.terminals.len());
                refresh_output(&mut snap, app.selected);
                watcher.set_data(herdr_data(&snap, &app));
                ensure_feed!();
            }};
        }
        // Spawn/stop the events thread to match the snapshot.
        macro_rules! ensure_feed {
            () => {{
                let want = if snap.live { snap.socket.clone() } else { None };
                let have = feed.as_ref().map(|(s, _)| s.clone());
                if want != have {
                    if let Some((_, stop)) = feed.take() {
                        stop.store(true, std::sync::atomic::Ordering::Relaxed);
                    }
                    feed_state = None;
                    if let Some(socket) = want {
                        let stop = std::sync::Arc::new(
                            std::sync::atomic::AtomicBool::new(false),
                        );
                        #[cfg(unix)]
                        hc::spawn_events(socket.clone(), events_tx.clone(), stop.clone());
                        feed = Some((socket, stop));
                    }
                }
            }};
        }
        ensure_feed!();
        loop {
            watcher.poll();
            tick += 1;
            // Poll the selected terminal's output ~1x/s when live.
            if snap.live && tick % 4 == 0 && refresh_output(&mut snap, app.selected) {
                watcher.set_data(herdr_data(&snap, &app));
            }
            // Drain live-update notifications; coalesce a burst
            // into one re-snapshot per loop tick (~4/s max).
            let mut events_changed = false;
            while let Ok(ev) = events_rx.try_recv() {
                match ev {
                    hc::LiveEvent::Subscribed => {
                        feed_state = Some("events: live".into());
                    }
                    hc::LiveEvent::Changed(_) => events_changed = true,
                    hc::LiveEvent::Disconnected(e) => {
                        feed_state =
                            Some(format!("events: reconnecting ({e})"));
                    }
                }
            }
            if events_changed {
                refresh_all!();
            }
            while let Ok(msg) = send_rx.try_recv() {
                last_action = Some(msg);
                if refresh_output(&mut snap, app.selected) {
                    watcher.set_data(herdr_data(&snap, &app));
                }
            }
            terminal
                .draw(|f| {
                    draw(
                        f,
                        &snap,
                        &watcher,
                        &mut hitboxes,
                        last_action.as_deref(),
                        &app,
                        events_label(&snap, feed_state.as_deref()),
                        &args.cfg,
                    )
                })
                .map_err(|e| e.to_string())?;
            // Wake for the next mod timer deadline (bounded, so
            // input/clicks/PTY polling are never starved).
            let poll_timeout = watcher
                .next_timer_in()
                .map(|d| d.clamp(Duration::from_millis(5), Duration::from_millis(250)))
                .unwrap_or(Duration::from_millis(250));
            if event::poll(poll_timeout).map_err(|e| e.to_string())? {
                match event::read().map_err(|e| e.to_string())? {
                    Event::Key(key) => {
                        if key.code == KeyCode::Char('c')
                            && key.modifiers.contains(KeyModifiers::CONTROL)
                        {
                            break;
                        }
                        // Config keybindings + mod hotkeys (incl.
                        // legacy prefix sequences) dispatch before
                        // the built-in keys. While the pane is
                        // focused, plain typing is never stolen:
                        // only the prefix key and ctrl/alt/cmd
                        // chords are intercepted.
                        let mut quit = false;
                        if let Some(chord) = chord_for_key(&key) {
                            let (mod_bindings, _) =
                                args.cfg.resolve_mod_hotkeys(&watcher.hotkeys);
                            let lookup = |c: &config::Chord| {
                                args.cfg
                                    .bindings
                                    .get(c)
                                    .cloned()
                                    .or_else(|| mod_bindings.get(c).cloned())
                            };
                            let has_prefix_bindings = args
                                .cfg
                                .bindings
                                .keys()
                                .chain(mod_bindings.keys())
                                .any(|c| c.prefix);
                            let mut action = None;
                            if prefix_pending {
                                prefix_pending = false;
                                let mut pc = chord.clone();
                                pc.prefix = true;
                                // Shifted letters arrive as the
                                // uppercase char with SHIFT; also
                                // try without shift for symbols.
                                action = lookup(&pc).or_else(|| {
                                    let mut alt = pc.clone();
                                    alt.shift = false;
                                    lookup(&alt)
                                });
                                if action.is_none() {
                                    last_action =
                                        Some(format!("prefix: no binding for {}", pc.describe()));
                                }
                            } else if has_prefix_bindings && chord == args.cfg.prefix {
                                prefix_pending = true;
                                last_action = Some(format!(
                                    "{} … (prefix)",
                                    args.cfg.prefix.describe()
                                ));
                            } else if !app.focused
                                || chord.ctrl
                                || chord.alt
                                || chord.cmd
                            {
                                action = lookup(&chord);
                            }
                            if let Some(action) = action {
                                last_action = Some(action.name());
                                match action {
                                    config::Action::Quit => quit = true,
                                    config::Action::Refresh => refresh_all!(),
                                    config::Action::SelectNext => {
                                        app.select_next(snap.terminals.len());
                                        refresh_output(&mut snap, app.selected);
                                        watcher.set_data(herdr_data(&snap, &app));
                                    }
                                    config::Action::SelectPrev => {
                                        app.select_prev();
                                        refresh_output(&mut snap, app.selected);
                                        watcher.set_data(herdr_data(&snap, &app));
                                    }
                                    config::Action::SelectIndex(i) => {
                                        if i < snap.terminals.len() {
                                            app.selected = i;
                                            refresh_output(&mut snap, app.selected);
                                            watcher.set_data(herdr_data(&snap, &app));
                                        }
                                    }
                                    config::Action::Focus => {
                                        if app.focus(snap.terminals.len()) {
                                            watcher.set_data(herdr_data(&snap, &app));
                                        }
                                    }
                                    config::Action::Unfocus => {
                                        app.unfocus();
                                        watcher.set_data(herdr_data(&snap, &app));
                                    }
                                    config::Action::ToggleSidebar => {
                                        args.cfg.sidebar_visible =
                                            !args.cfg.sidebar_visible;
                                    }
                                    config::Action::Help => {
                                        let mut keys: Vec<String> = args
                                            .cfg
                                            .bindings
                                            .iter()
                                            .chain(mod_bindings.iter())
                                            .map(|(c, a)| {
                                                format!("{}={}", c.describe(), a.name())
                                            })
                                            .collect();
                                        keys.sort();
                                        keys.dedup();
                                        last_action = Some(format!(
                                            "keys: q quit, r refresh, j/k select, Enter focus{}",
                                            if keys.is_empty() {
                                                String::new()
                                            } else {
                                                format!("; {}", keys.join(" "))
                                            }
                                        ));
                                    }
                                    config::Action::ReloadConfig => {
                                        args.cfg =
                                            config::Config::load(&args.overrides);
                                        last_action = Some(format!(
                                            "config reloaded (theme {})",
                                            args.cfg.palette.name
                                        ));
                                        refresh_all!();
                                    }
                                    config::Action::Unsupported(name) => {
                                        last_action =
                                            Some(format!("unsupported: {name}"));
                                    }
                                }
                            }
                        }
                        if quit {
                            break;
                        }
                        if prefix_pending {
                            // Swallow the prefix key itself.
                        } else if app.focused {
                            match key.code {
                                KeyCode::Esc => {
                                    app.unfocus();
                                    watcher.set_data(herdr_data(&snap, &app));
                                }
                                KeyCode::Enter => {
                                    if let Some(line) = app.submit() {
                                        if snap.live {
                                            if let (Some(socket), Some(address)) = (
                                                snap.socket.clone(),
                                                app.selected_address(&snap),
                                            ) {
                                                last_action =
                                                    Some(format!("sending to {address}…"));
                                                let tx = send_tx.clone();
                                                std::thread::spawn(move || {
                                                    let msg = match hc::send_line(
                                                        &socket, &address, &line,
                                                    ) {
                                                        Ok(()) => {
                                                            format!("sent to {address}")
                                                        }
                                                        Err(e) => format!("send failed: {e}"),
                                                    };
                                                    let _ = tx.send(msg);
                                                });
                                            }
                                        } else {
                                            demo_echo(&mut snap, app.selected, &line);
                                            watcher.set_data(herdr_data(&snap, &app));
                                        }
                                    }
                                }
                                KeyCode::Backspace => app.backspace(),
                                KeyCode::Char(c) => app.type_char(c),
                                _ => {}
                            }
                        } else {
                            match key.code {
                                KeyCode::Char('q') | KeyCode::Esc => break,
                                KeyCode::Char('r') => refresh_all!(),
                                KeyCode::Down | KeyCode::Char('j') => {
                                    app.select_next(snap.terminals.len());
                                    refresh_output(&mut snap, app.selected);
                                    watcher.set_data(herdr_data(&snap, &app));
                                }
                                KeyCode::Up | KeyCode::Char('k') => {
                                    app.select_prev();
                                    refresh_output(&mut snap, app.selected);
                                    watcher.set_data(herdr_data(&snap, &app));
                                }
                                KeyCode::Enter => {
                                    if app.focus(snap.terminals.len()) {
                                        watcher.set_data(herdr_data(&snap, &app));
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                    Event::Mouse(mouse)
                        if mouse.kind == MouseEventKind::Down(MouseButton::Left) =>
                    {
                        if let Some(action) =
                            ratatui_shell::action_at(&hitboxes, mouse.column, mouse.row)
                                .map(str::to_string)
                        {
                            last_action = Some(action.clone());
                            match action.as_str() {
                                "quit" => break,
                                "refresh" => refresh_all!(),
                                // Compat .on_click(fn) handlers
                                // registered by the mod itself.
                                _ => {
                                    watcher.click(&action);
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    })();

    if let Some((_, stop)) = &feed {
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    disable_raw_mode().ok();
    terminal.backend_mut().execute(DisableMouseCapture).ok();
    terminal.backend_mut().execute(LeaveAlternateScreen).ok();
    terminal.show_cursor().ok();
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_and_focus_transitions() {
        let mut app = App::default();
        assert_eq!(app.selected, 0);
        app.select_next(3);
        app.select_next(3);
        app.select_next(3); // clamps at the end
        assert_eq!(app.selected, 2);
        app.select_prev();
        assert_eq!(app.selected, 1);
        assert!(app.focus(3));
        assert!(app.focused);
        assert!(!app.focus(3), "already focused");
        assert!(app.unfocus());
        assert!(!app.unfocus());
        // No terminals: cannot focus, selection clamps, unfocuses.
        let mut app = App { selected: 5, focused: true, input: String::new() };
        app.clamp(0);
        assert_eq!(app.selected, 0);
        assert!(!app.focused);
        assert!(!app.focus(0));
    }

    #[test]
    fn focused_typing_and_demo_echo() {
        let mut snap = hc::demo_snapshot("test");
        let mut app = App::default();
        // Unfocused typing is ignored (q/r/j/k stay commands).
        app.type_char('q');
        assert!(app.input.is_empty());
        assert!(app.submit().is_none());

        assert!(app.focus(snap.terminals.len()));
        for c in "echo hi".chars() {
            app.type_char(c);
        }
        app.type_char('x');
        app.backspace();
        assert_eq!(app.input, "echo hi");
        let line = app.submit().unwrap();
        assert_eq!(line, "echo hi");
        assert!(app.input.is_empty());
        demo_echo(&mut snap, app.selected, &line);
        let output = &snap.terminals[0].output;
        assert!(output.iter().any(|l| l == "> echo hi"), "{output:?}");
        assert!(output.iter().any(|l| l.contains("demo")), "{output:?}");
        // Other terminals untouched.
        assert!(!snap.terminals[1].output.iter().any(|l| l.contains("echo hi")));
    }

    #[cfg(feature = "quickjs")]
    #[test]
    fn check_and_snapshot_async_mod_terminate() {
        // Render-function mod with a 1s interval: --check and
        // --snapshot evaluate once, never wait for timers.
        let args = Args {
            mod_path: Some(PathBuf::from("../../mods/example-async/mod.js")),
            demo: true,
            check: true,
            snapshot: false,
            overrides: config::Overrides { no_config: true, ..Default::default() },
            cfg: config::Config::default(),
        };
        check(&args).unwrap();
        snapshot(&args).unwrap();
    }

    #[test]
    fn help_has_grouped_sections_and_examples() {
        let help = usage();
        for needle in [
            "USAGE:",
            "RUN:",
            "CONFIG:",
            "DIAGNOSTICS:",
            "KEYS:",
            "EXAMPLES:",
            "--check",
            "--snapshot",
            "--skill",
            "--mod",
            "--config",
            "--no-config",
            "--demo",
            "docs/user-guide.md",
            "convert-mod",
        ] {
            assert!(help.contains(needle), "help missing {needle}:\n{help}");
        }
    }

    #[test]
    fn skill_text_covers_key_commands() {
        for needle in [
            "name: herdr-rtui",
            "--check",
            "--snapshot",
            "--demo",
            "--mod",
            "--config",
            "--skill",
            "convert-mod",
            "settings.json",
            "keys.json",
            "hc connected",
            "demo data",
            "Not supported",
            "docs/user-guide.md",
        ] {
            assert!(SKILL.contains(needle), "skill missing {needle}");
        }
    }

    #[test]
    fn herdr_data_carries_selection_and_output() {
        let snap = hc::demo_snapshot("test");
        let mut app = App::default();
        app.select_next(snap.terminals.len());
        app.focus(snap.terminals.len());
        let data = herdr_data(&snap, &app);
        assert_eq!(data.selected.as_deref(), Some("t2"));
        assert!(data.focused);
        assert_eq!(data.terminals[0].address, "t1");
        assert!(!data.terminals[0].output.is_empty());
    }
}

fn main() {
    let args = match parse_args() {
        Ok(Some(a)) => a,
        Ok(None) => return,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    let result = if args.snapshot {
        snapshot(&args)
    } else if args.check {
        check(&args)
    } else {
        run_tui(args)
    };
    if let Err(e) = result {
        eprintln!("herdr-rtui: {e}");
        std::process::exit(1);
    }
}
