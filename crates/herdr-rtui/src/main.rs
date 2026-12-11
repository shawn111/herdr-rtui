//! herdr-rtui: a Ratatui client for herdr-core, for machines where
//! herdr-app (GPUI/wgpu) is too slow on headless / no-GPU machines.
//!
//! Keys: q / Esc / Ctrl-C quit, r refresh hc + mod. Mouse: click
//! mod buttons ("refresh" / "quit" actions). Mod file hot-reloads;
//! mods read the current snapshot via the `herdr` global.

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
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{Block, Borders, List, Paragraph};
use ratatui::{Frame, Terminal};
use ratatui_shell::{HerdrData, HerdrEntry, Hitbox, ModWatcher};
use std::io::Stdout;
use std::path::PathBuf;
use std::time::Duration;

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn usage() -> &'static str {
    "herdr-rtui — Ratatui client for herdr-core (hc)\n\
     \n\
     USAGE:\n  herdr-rtui [--mod <path>] [--demo]\n  herdr-rtui --check [--mod <path>] [--demo]\n  herdr-rtui --snapshot [--mod <path>] [--demo]\n\
     \n\
     OPTIONS:\n  --mod <path>   mod.js to render (default: mods/example/mod.js)\n  \
     --demo         force demo sidebar data (ignore any hc socket)\n  \
     --check        no TTY: load mod, probe hc, print tree, exit\n  \
     --snapshot     no TTY: render one 100x30 frame as plain text, exit\n  \
     -h, --help     this help\n  -V, --version  version\n\
     \n\
     KEYS: q/Esc quit, r refresh. Mouse click mod buttons.\n     Mod hot-reloads on save.\n\
     hc: uses $HC_SOCKET / $XDG_RUNTIME_DIR/herdr-core/<session>.sock\n     \
     if present (terminal.list + machine.list); otherwise demo data,\n     \
     clearly labelled. It never starts an hc server."
}

struct Args {
    mod_path: PathBuf,
    demo: bool,
    check: bool,
    snapshot: bool,
}

fn parse_args() -> Result<Option<Args>, String> {
    let mut a = Args {
        mod_path: PathBuf::from("mods/example/mod.js"),
        demo: false,
        check: false,
        snapshot: false,
    };
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                println!("{}", usage());
                return Ok(None);
            }
            "-V" | "--version" => {
                println!("herdr-rtui {VERSION}");
                return Ok(None);
            }
            "--check" => a.check = true,
            "--snapshot" => a.snapshot = true,
            "--demo" => a.demo = true,
            "--mod" => {
                a.mod_path = PathBuf::from(it.next().ok_or("--mod needs a path")?);
            }
            other => return Err(format!("unknown argument: {other}\n\n{}", usage())),
        }
    }
    Ok(Some(a))
}

fn herdr_data(snap: &hc::Snapshot) -> HerdrData {
    let entries = |rows: &[hc::Entry]| {
        rows.iter()
            .map(|e| HerdrEntry::new(e.label.clone(), e.detail.clone()))
            .collect()
    };
    HerdrData {
        source: snap.source.clone(),
        live: snap.live,
        terminals: entries(&snap.terminals),
        machines: entries(&snap.machines),
    }
}

fn check(args: &Args) -> Result<(), String> {
    let snap = hc::snapshot(args.demo);
    let watcher = ModWatcher::new_with(args.mod_path.clone(), herdr_data(&snap))?;
    println!("herdr-rtui {VERSION} --check");
    println!("hc: {}", snap.source);
    println!("terminals ({}):", snap.terminals.len());
    for t in &snap.terminals {
        println!("  {} — {}", t.label, t.detail);
    }
    println!("machines ({}):", snap.machines.len());
    for m in &snap.machines {
        println!("  {} — {}", m.label, m.detail);
    }
    println!(
        "mod: {} ({} nodes, root={})",
        args.mod_path.display(),
        watcher.node.count(),
        watcher.node.kind
    );
    println!(
        "{}",
        serde_json::to_string_pretty(&watcher.node).map_err(|e| e.to_string())?
    );
    println!("check: ok");
    Ok(())
}

fn draw(
    f: &mut Frame,
    snap: &hc::Snapshot,
    watcher: &ModWatcher,
    hitboxes: &mut Vec<Hitbox>,
    last_action: Option<&str>,
) {
    hitboxes.clear();
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(1), Constraint::Length(1)])
        .split(f.area());
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(30), Constraint::Min(1)])
        .split(rows[0]);

    let mut items: Vec<String> = snap
        .terminals
        .iter()
        .map(|t| format!("{}  {}", t.label, t.detail))
        .collect();
    if !snap.machines.is_empty() {
        items.push("— machines —".into());
        items.extend(snap.machines.iter().map(|m| format!("{}  {}", m.label, m.detail)));
    }
    let sidebar = List::new(items).block(
        Block::default()
            .borders(Borders::ALL)
            .title(if snap.live { " terminals (hc) " } else { " terminals (DEMO) " }),
    );
    f.render_widget(sidebar, cols[0]);

    let main_block = Block::default()
        .borders(Borders::ALL)
        .title(format!(" mod: {} ", watcher.path.display()));
    let inner = main_block.inner(cols[1]);
    f.render_widget(main_block, cols[1]);
    ratatui_shell::render_with_hitboxes(f, inner, &watcher.node, hitboxes);

    let status = format!(
        " {} | mod reloads: {}{}{} | q quit, r refresh, click buttons ",
        snap.source,
        watcher.reloads,
        last_action.map(|a| format!(" | action: {a}")).unwrap_or_default(),
        watcher
            .last_error
            .as_ref()
            .map(|e| format!(" | mod error: {e}"))
            .unwrap_or_default()
    );
    f.render_widget(
        Paragraph::new(status).style(Style::default().add_modifier(Modifier::REVERSED)),
        rows[1],
    );
}

/// Render one frame to a plain-text snapshot (no TTY needed).
/// Used by CI (GitHub Actions + asciinema) to prove the TUI draws,
/// and to attach a readable snapshot artifact to the workflow run.
fn snapshot(args: &Args) -> Result<(), String> {
    let snap = hc::snapshot(args.demo);
    let watcher = ModWatcher::new_with(args.mod_path.clone(), herdr_data(&snap))?;
    let backend = ratatui::backend::TestBackend::new(100, 30);
    let mut terminal = Terminal::new(backend).map_err(|e| e.to_string())?;
    let mut hitboxes = Vec::new();
    terminal
        .draw(|f| draw(f, &snap, &watcher, &mut hitboxes, None))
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

fn run_tui(args: Args) -> Result<(), String> {
    let mut snap = hc::snapshot(args.demo);
    let mut watcher = ModWatcher::new_with(args.mod_path.clone(), herdr_data(&snap))?;
    let mut hitboxes: Vec<Hitbox> = Vec::new();
    let mut last_action: Option<String> = None;

    enable_raw_mode().map_err(|e| e.to_string())?;
    let mut stdout: Stdout = std::io::stdout();
    stdout
        .execute(EnterAlternateScreen)
        .and_then(|s| s.execute(EnableMouseCapture))
        .map_err(|e| e.to_string())?;
    let backend = ratatui::backend::CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend).map_err(|e| e.to_string())?;

    let result = (|| -> Result<(), String> {
        loop {
            watcher.poll();
            terminal
                .draw(|f| draw(f, &snap, &watcher, &mut hitboxes, last_action.as_deref()))
                .map_err(|e| e.to_string())?;
            if event::poll(Duration::from_millis(250)).map_err(|e| e.to_string())? {
                match event::read().map_err(|e| e.to_string())? {
                    Event::Key(key) => match key.code {
                        KeyCode::Char('q') | KeyCode::Esc => break,
                        KeyCode::Char('c')
                            if key.modifiers.contains(KeyModifiers::CONTROL) =>
                        {
                            break
                        }
                        KeyCode::Char('r') => {
                            snap = hc::snapshot(args.demo);
                            watcher.set_data(herdr_data(&snap));
                        }
                        _ => {}
                    },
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
                                "refresh" => {
                                    snap = hc::snapshot(args.demo);
                                    watcher.set_data(herdr_data(&snap));
                                }
                                _ => {}
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    })();

    disable_raw_mode().ok();
    terminal.backend_mut().execute(DisableMouseCapture).ok();
    terminal.backend_mut().execute(LeaveAlternateScreen).ok();
    terminal.show_cursor().ok();
    result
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
