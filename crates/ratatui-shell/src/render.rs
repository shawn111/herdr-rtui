//! Render a [`UiNode`] tree into a Ratatui frame area.
//! Unknown node types render as a visible placeholder, never a panic:
//! a mod written for herdr-app should degrade, not crash the client.

use crate::UiNode;
use ratatui::layout::{Constraint, Direction, Layout, Margin, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::{Block, BorderType, Borders, List, Paragraph, Row, Table, Wrap};
use ratatui::Frame;

/// Pane border line style, Zellij-inspired: rounded corners by
/// default, the pane title embedded in the top border, the
/// focused pane's border accent-colored + bold and unfocused
/// panes dim (see [`PaneStyle`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BorderStyle {
    #[default]
    Rounded,
    Plain,
    Heavy,
    Double,
    None,
}

impl BorderStyle {
    /// Parse `rounded|plain|heavy|double|none` (aliases:
    /// `thick` = heavy, `square` = plain, `off` = none).
    pub fn parse(s: &str) -> Result<BorderStyle, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "rounded" => Ok(BorderStyle::Rounded),
            "plain" | "square" => Ok(BorderStyle::Plain),
            "heavy" | "thick" => Ok(BorderStyle::Heavy),
            "double" => Ok(BorderStyle::Double),
            "none" | "off" => Ok(BorderStyle::None),
            other => Err(format!(
                "invalid border_style {other:?} (rounded|plain|heavy|double|none)"
            )),
        }
    }
    pub fn name(&self) -> &'static str {
        match self {
            BorderStyle::Rounded => "rounded",
            BorderStyle::Plain => "plain",
            BorderStyle::Heavy => "heavy",
            BorderStyle::Double => "double",
            BorderStyle::None => "none",
        }
    }
    /// Ratatui border type, or `None` for borderless panes.
    pub fn border_type(&self) -> Option<BorderType> {
        match self {
            BorderStyle::Rounded => Some(BorderType::Rounded),
            BorderStyle::Plain => Some(BorderType::Plain),
            BorderStyle::Heavy => Some(BorderType::Thick),
            BorderStyle::Double => Some(BorderType::Double),
            BorderStyle::None => None,
        }
    }
}

/// How pane borders are drawn: line style + focused/unfocused
/// colors. The host passes its theme accent/border colors;
/// the default is rounded with a cyan accent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaneStyle {
    pub border: BorderStyle,
    pub accent: Color,
    pub unfocused: Color,
    /// Horizontal cells between a pane border and its content.
    /// Default 0 (tight, Zellij-like); vertical padding is
    /// always 0. Host-configurable 0..=2.
    pub padding: u16,
}

impl Default for PaneStyle {
    fn default() -> Self {
        PaneStyle {
            border: BorderStyle::Rounded,
            accent: Color::Cyan,
            unfocused: Color::DarkGray,
            padding: 0,
        }
    }
}

impl PaneStyle {
    /// Border style for one pane: focused = accent + bold,
    /// unfocused = dim.
    pub fn border_style(&self, focused: bool) -> Style {
        if focused {
            Style::default().fg(self.accent).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(self.unfocused).add_modifier(Modifier::DIM)
        }
    }
    /// Content area inside `block` for `area`: border inset,
    /// then `padding` cells horizontally, 0 vertically.
    pub fn inner_area(&self, block: &Block<'_>, area: Rect) -> Rect {
        block.inner(area).inner(Margin {
            horizontal: self.padding.min(2),
            vertical: 0,
        })
    }
    /// A pane block with the title embedded in the top border
    /// (`╭─ title ───╮`), Zellij-style. Borderless panes keep
    /// the title as a heading row (Block renders it, inner
    /// starts below it).
    pub fn block(&self, title: &str, focused: bool) -> Block<'_> {
        let title = title.trim();
        let block = Block::default()
            .border_style(self.border_style(focused))
            .title_style(self.border_style(focused));
        let block = match self.border.border_type() {
            Some(t) => block.borders(Borders::ALL).border_type(t),
            None => block.borders(Borders::NONE),
        };
        if title.is_empty() {
            block
        } else {
            block.title(format!(" {title} "))
        }
    }
}

/// A clickable region recorded while rendering a button.
/// `rect` is the visible label area (one row high), `action` is the
/// button's `on_click` name, e.g. `"refresh"` or `"quit"`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hitbox {
    pub rect: Rect,
    pub action: String,
}

impl Hitbox {
    pub fn contains(&self, x: u16, y: u16) -> bool {
        x >= self.rect.x
            && x < self.rect.x.saturating_add(self.rect.width)
            && y >= self.rect.y
            && y < self.rect.y.saturating_add(self.rect.height)
    }
}

/// Map a mouse click at (`x`, `y`) to a button action, if any.
/// Later hitboxes win, matching paint order.
pub fn action_at<'a>(hitboxes: &'a [Hitbox], x: u16, y: u16) -> Option<&'a str> {
    hitboxes.iter().rev().find(|h| h.contains(x, y)).map(|h| h.action.as_str())
}

/// Cell style from a node's compat style fields (`#rrggbb` fg/bg,
/// bold/dim/italic/underline). Unparseable colors are ignored.
fn node_style(node: &UiNode) -> Style {
    fn hex(s: &str) -> Option<Color> {
        let h = s.strip_prefix('#')?;
        let v = u32::from_str_radix(h, 16).ok()?;
        match h.len() {
            3 => Some(Color::Rgb(
                ((v >> 8) & 0xf) as u8 * 17,
                ((v >> 4) & 0xf) as u8 * 17,
                (v & 0xf) as u8 * 17,
            )),
            6 | 8 => Some(Color::Rgb(
                (v >> 16) as u8,
                (v >> 8) as u8,
                v as u8,
            )),
            _ => None,
        }
    }
    let mut style = Style::default();
    if let Some(c) = node.fg.as_deref().and_then(hex) {
        style = style.fg(c);
    }
    if let Some(c) = node.bg.as_deref().and_then(hex) {
        style = style.bg(c);
    }
    if node.bold {
        style = style.add_modifier(Modifier::BOLD);
    }
    if node.dim {
        style = style.add_modifier(Modifier::DIM);
    }
    if node.italic {
        style = style.add_modifier(Modifier::ITALIC);
    }
    if node.underline {
        style = style.add_modifier(Modifier::UNDERLINED);
    }
    style
}

pub fn render(frame: &mut Frame, area: Rect, node: &UiNode) {
    render_with_hitboxes(frame, area, node, &mut Vec::new());
}

/// Like [`render`], but records button hitboxes for click dispatch.
/// The caller should clear `hitboxes` before each frame.
pub fn render_with_hitboxes(frame: &mut Frame, area: Rect, node: &UiNode, hitboxes: &mut Vec<Hitbox>) {
    render_styled(frame, area, node, hitboxes, &PaneStyle::default());
}

/// Like [`render_with_hitboxes`], with host pane styling
/// (border line style + focused accent / unfocused dim).
pub fn render_styled(
    frame: &mut Frame,
    area: Rect,
    node: &UiNode,
    hitboxes: &mut Vec<Hitbox>,
    pane: &PaneStyle,
) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    match node.kind.as_str() {
        "v_flex" => flex(frame, area, node, Direction::Vertical, hitboxes, pane),
        "h_flex" => flex(frame, area, node, Direction::Horizontal, hitboxes, pane),
        "div" => {
            let inner = if node.title.is_some() || node.padding > 0 {
                let block = pane
                    .block(node.title.as_deref().unwrap_or_default(), node.focused)
                    .style(node_style(node));
                let inner = block.inner(area);
                frame.render_widget(block, area);
                // Tight: horizontal padding only, 0 vertical.
                // A mod's explicit padding and the host padding
                // combine as a minimum, not a sum.
                inner.inner(Margin {
                    horizontal: node.padding.max(pane.padding.min(2)),
                    vertical: 0,
                })
            } else {
                if node.bg.is_some() {
                    frame.render_widget(
                        Block::default().style(node_style(node)),
                        area,
                    );
                }
                area
            };
            flex(frame, inner, node, Direction::Vertical, hitboxes, pane);
        }
        "text" | "paragraph" => {
            frame.render_widget(
                Paragraph::new(node.text.clone().unwrap_or_default())
                    .style(node_style(node))
                    .wrap(Wrap { trim: false }),
                area,
            );
        }
        "button" => {
            let label = format!("[ {} ]", node.text.clone().unwrap_or_default());
            if let Some(action) = node.on_click.as_deref().filter(|a| !a.is_empty()) {
                let width = (label.chars().count() as u16).min(area.width);
                if width > 0 && area.height > 0 {
                    hitboxes.push(Hitbox {
                        rect: Rect { x: area.x, y: area.y, width, height: 1 },
                        action: action.to_string(),
                    });
                }
            }
            frame.render_widget(
                Paragraph::new(label)
                    .style(node_style(node).add_modifier(Modifier::BOLD)),
                area,
            );
        }
        "list" => {
            let items: Vec<String> = if node.items.is_empty() {
                node.children
                    .iter()
                    .map(|c| c.text.clone().unwrap_or_default())
                    .collect()
            } else {
                node.items.clone()
            };
            let list = List::new(items).style(node_style(node));
            match &node.title {
                Some(t) => {
                    let block = pane.block(t, node.focused);
                    let inner = pane.inner_area(&block, area);
                    frame.render_widget(block, area);
                    frame.render_widget(list, inner);
                }
                None => frame.render_widget(list, area),
            }
        }
        "table" => {
            if node.rows.is_empty() {
                return;
            }
            let widths: Vec<Constraint> = (0..node.rows[0].len())
                .map(|_| Constraint::Fill(1))
                .collect();
            let header = Row::new(node.rows[0].clone())
                .style(Style::default().add_modifier(Modifier::BOLD));
            let body: Vec<Row> = node.rows[1..].iter().map(|r| Row::new(r.clone())).collect();
            let table = Table::new(body, widths).header(header);
            match &node.title {
                Some(t) => {
                    let block = pane.block(t, node.focused);
                    let inner = pane.inner_area(&block, area);
                    frame.render_widget(block, area);
                    frame.render_widget(table, inner);
                }
                None => frame.render_widget(table, area),
            }
        }
        "pty_pane" => {
            let term = node.terminal.clone().unwrap_or_else(|| "?".into());
            let title = node.title.clone().unwrap_or_else(|| {
                format!(" pty: {term}{} ", if node.focused { " [focused: type, Enter send, Esc unfocus]" } else { "" })
            });
            let block = pane.block(&title, node.focused);
            let inner = pane.inner_area(&block, area);
            frame.render_widget(block, area);
            if inner.width == 0 || inner.height == 0 {
                return;
            }
            if node.lines.is_empty() {
                frame.render_widget(
                    Paragraph::new("(no output yet)"),
                    inner,
                );
                return;
            }
            // Tail view: last `height` lines, shifted up by scroll.
            let height = inner.height as usize;
            let end = node.lines.len().saturating_sub(node.scroll as usize);
            let start = end.saturating_sub(height);
            let visible: Vec<String> = node.lines[start..end]
                .iter()
                .map(|l| l.chars().take(inner.width as usize).collect())
                .collect();
            frame.render_widget(Paragraph::new(visible.join("\n")), inner);
        }
        other => {
            frame.render_widget(
                Paragraph::new(format!("<unsupported mod node: {other}>")),
                area,
            );
        }
    }
}

fn flex(frame: &mut Frame, area: Rect, node: &UiNode, dir: Direction, hitboxes: &mut Vec<Hitbox>, pane: &PaneStyle) {
    if node.children.is_empty() {
        if let Some(t) = &node.text {
            frame.render_widget(
                Paragraph::new(t.clone())
                    .style(node_style(node))
                    .wrap(Wrap { trim: false }),
                area,
            );
        }
        return;
    }
    let constraints: Vec<Constraint> = node
        .children
        .iter()
        .map(|c| Constraint::Fill(c.weight.max(1)))
        .collect();
    let chunks = Layout::default()
        .direction(dir)
        .constraints(constraints)
        .spacing(node.gap)
        .split(area);
    for (child, chunk) in node.children.iter().zip(chunks.iter()) {
        render_styled(frame, *chunk, child, hitboxes, pane);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{button, list, pty_pane, table, text, v_flex};
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;

    #[test]
    fn renders_tree_to_cells() {
        let tree = v_flex(vec![
            text("hello rtui"),
            button("Refresh"),
            list(vec!["t1 working".into()]),
            table(vec![
                vec!["id".into(), "status".into()],
                vec!["t1".into(), "working".into()],
            ]),
        ]);
        let mut term = Terminal::new(TestBackend::new(40, 16)).unwrap();
        term.draw(|f| render(f, f.area(), &tree)).unwrap();
        let buf = format!("{:?}", term.backend().buffer());
        assert!(buf.contains("hello rtui"), "{buf}");
        assert!(buf.contains("Refresh"), "{buf}");
    }

    #[test]
    fn records_button_hitboxes_and_maps_clicks() {
        let tree = v_flex(vec![
            text("hi"),
            button("Refresh (r)").on_click("refresh"),
            button("Quit (q)").on_click("quit"),
            button("No action"),
        ]);
        let mut term = Terminal::new(TestBackend::new(40, 12)).unwrap();
        let mut hitboxes = Vec::new();
        term.draw(|f| render_with_hitboxes(f, f.area(), &tree, &mut hitboxes))
            .unwrap();
        // Only buttons with an on_click action get a hitbox.
        assert_eq!(hitboxes.len(), 2, "{hitboxes:?}");
        assert_eq!(hitboxes[0].action, "refresh");
        assert_eq!(hitboxes[1].action, "quit");
        for h in &hitboxes {
            assert_eq!(h.rect.height, 1);
            // Clicking the label maps to its action...
            assert_eq!(action_at(&hitboxes, h.rect.x, h.rect.y), Some(h.action.as_str()));
            assert_eq!(
                action_at(&hitboxes, h.rect.x + h.rect.width - 1, h.rect.y),
                Some(h.action.as_str())
            );
            // ...but clicking right of / below the label does not.
            assert_eq!(action_at(&hitboxes, h.rect.x + h.rect.width, h.rect.y), None);
            assert_eq!(action_at(&hitboxes, h.rect.x, h.rect.y + 1), None);
        }
        assert_eq!(action_at(&hitboxes, 0, 0), None);
        assert_eq!(action_at(&[], 0, 0), None);
    }
    fn buffer_text(term: &Terminal<TestBackend>) -> String {
        let buf = term.backend().buffer();
        let mut out = String::new();
        for y in 0..buf.area.height {
            for x in 0..buf.area.width {
                out.push_str(buf[(x, y)].symbol());
            }
            out.push('\n');
        }
        out
    }

    #[test]
    fn border_style_parsing() {
        assert_eq!(BorderStyle::default(), BorderStyle::Rounded);
        for (input, want) in [
            ("rounded", BorderStyle::Rounded),
            (" Plain ", BorderStyle::Plain),
            ("square", BorderStyle::Plain),
            ("heavy", BorderStyle::Heavy),
            ("thick", BorderStyle::Heavy),
            ("double", BorderStyle::Double),
            ("none", BorderStyle::None),
            ("off", BorderStyle::None),
        ] {
            assert_eq!(BorderStyle::parse(input).unwrap(), want, "{input}");
            assert_eq!(BorderStyle::parse(want.name()).unwrap(), want);
        }
        assert!(BorderStyle::parse("wavy").is_err());
        assert!(BorderStyle::parse("").is_err());
    }

    #[test]
    fn border_symbols_title_and_focus() {
        // Zellij-style: title embedded in the top border,
        // focused border accent+bold, unfocused dim.
        for (style, corners) in [
            (BorderStyle::Rounded, "╭╮╰╯"),
            (BorderStyle::Plain, "┌┐└┘"),
            (BorderStyle::Heavy, "┏┓┗┛"),
            (BorderStyle::Double, "╔╗╚╝"),
        ] {
            let pane = PaneStyle { border: style, ..Default::default() };
            let mut node = pty_pane("t1", vec!["hello".into()]);
            node.focused = true;
            let mut term = Terminal::new(TestBackend::new(40, 5)).unwrap();
            term.draw(|f| render_styled(f, f.area(), &node, &mut Vec::new(), &pane))
                .unwrap();
            let buf = buffer_text(&term);
            for c in corners.chars() {
                assert!(buf.contains(c), "{style:?} missing {c}: {buf}");
            }
            assert!(buf.lines().next().unwrap().contains("pty: t1"), "{buf}");
            let cell = &term.backend().buffer()[(0, 0)];
            assert_eq!(cell.fg, Color::Cyan, "{style:?} focused accent");
            assert!(cell.modifier.contains(Modifier::BOLD), "{style:?}");
            // Unfocused: dim, not accent/bold.
            node.focused = false;
            let mut term = Terminal::new(TestBackend::new(40, 5)).unwrap();
            term.draw(|f| render_styled(f, f.area(), &node, &mut Vec::new(), &pane))
                .unwrap();
            let cell = &term.backend().buffer()[(0, 0)];
            assert_eq!(cell.fg, Color::DarkGray, "{style:?} unfocused");
            assert!(cell.modifier.contains(Modifier::DIM), "{style:?}");
            assert!(!cell.modifier.contains(Modifier::BOLD), "{style:?}");
        }
        // Borderless: no box glyphs, title + content still show.
        let pane = PaneStyle { border: BorderStyle::None, ..Default::default() };
        let node = pty_pane("t1", vec!["hello".into()]);
        let mut term = Terminal::new(TestBackend::new(40, 5)).unwrap();
        term.draw(|f| render_styled(f, f.area(), &node, &mut Vec::new(), &pane))
            .unwrap();
        let buf = buffer_text(&term);
        assert!(!buf.contains('╭') && !buf.contains('│'), "{buf}");
        assert!(buf.contains("pty: t1") && buf.contains("hello"), "{buf}");
    }

    #[test]
    fn padding_is_horizontal_only_and_tight_by_default() {
        assert_eq!(PaneStyle::default().padding, 0);
        let node = pty_pane("t1", vec!["hello".into()]);
        // Default: content flush against the border, first
        // inner row (0 vertical padding, 0 outer margin).
        let mut term = Terminal::new(TestBackend::new(20, 4)).unwrap();
        term.draw(|f| render(f, f.area(), &node)).unwrap();
        let buf = buffer_text(&term);
        assert!(buf.lines().nth(1).unwrap().starts_with("│hello"), "{buf}");
        // padding=2: 2 cells in horizontally, still row 1.
        let pane = PaneStyle { padding: 2, ..Default::default() };
        let mut term = Terminal::new(TestBackend::new(20, 4)).unwrap();
        term.draw(|f| render_styled(f, f.area(), &node, &mut Vec::new(), &pane))
            .unwrap();
        let buf = buffer_text(&term);
        assert!(buf.lines().nth(1).unwrap().starts_with("│  hello"), "{buf}");
        // inner_area: width shrinks by border+2*padding only.
        let block = pane.block("t", false);
        let inner = pane.inner_area(&block, Rect::new(0, 0, 20, 4));
        assert_eq!((inner.x, inner.y, inner.width, inner.height), (3, 1, 14, 2));
    }

    #[test]
    fn pty_pane_shows_tail_and_clips() {
        let lines: Vec<String> = (1..=10)
            .map(|i| format!("line{i} {}", "x".repeat(50)))
            .collect();
        let mut node = pty_pane("t1", lines);
        let mut term = Terminal::new(TestBackend::new(30, 6)).unwrap();
        term.draw(|f| render(f, f.area(), &node)).unwrap();
        let buf = buffer_text(&term);
        assert!(buf.contains("pty: t1"), "{buf}");
        // Inner height 4: tail lines 7..=10, earlier lines clipped.
        assert!(buf.contains("line10"), "{buf}");
        assert!(buf.contains("line7"), "{buf}");
        assert!(!buf.contains("line6"), "{buf}");
        // Long lines are clipped to the pane, not wrapped.
        assert!(!buf.contains(&"x".repeat(29)), "{buf}");

        // Scrolling up shows older lines instead of the tail.
        node.scroll = 4;
        let mut term = Terminal::new(TestBackend::new(30, 6)).unwrap();
        term.draw(|f| render(f, f.area(), &node)).unwrap();
        let buf = buffer_text(&term);
        assert!(buf.contains("line6"), "{buf}");
        assert!(!buf.contains("line10"), "{buf}");

        // Empty output is a placeholder, focused title is marked.
        let mut node = pty_pane("t2", Vec::new());
        node.focused = true;
        let mut term = Terminal::new(TestBackend::new(60, 4)).unwrap();
        term.draw(|f| render(f, f.area(), &node)).unwrap();
        let buf = buffer_text(&term);
        assert!(buf.contains("no output yet"), "{buf}");
        assert!(buf.contains("focused"), "{buf}");
    }
}
