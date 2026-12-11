//! Render a [`UiNode`] tree into a Ratatui frame area.
//! Unknown node types render as a visible placeholder, never a panic:
//! a mod written for herdr-app should degrade, not crash the client.

use crate::UiNode;
use ratatui::layout::{Constraint, Direction, Layout, Margin, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{Block, Borders, List, Paragraph, Row, Table, Wrap};
use ratatui::Frame;

pub fn render(frame: &mut Frame, area: Rect, node: &UiNode) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    match node.kind.as_str() {
        "v_flex" => flex(frame, area, node, Direction::Vertical),
        "h_flex" => flex(frame, area, node, Direction::Horizontal),
        "div" => {
            let inner = if node.title.is_some() || node.padding > 0 {
                let block = Block::default()
                    .borders(Borders::ALL)
                    .title(node.title.clone().unwrap_or_default());
                let inner = block.inner(area);
                frame.render_widget(block, area);
                inner.inner(Margin {
                    horizontal: node.padding,
                    vertical: node.padding.min(1),
                })
            } else {
                area
            };
            flex(frame, inner, node, Direction::Vertical);
        }
        "text" | "paragraph" => {
            frame.render_widget(
                Paragraph::new(node.text.clone().unwrap_or_default())
                    .wrap(Wrap { trim: false }),
                area,
            );
        }
        "button" => {
            let label = format!("[ {} ]", node.text.clone().unwrap_or_default());
            frame.render_widget(
                Paragraph::new(label).style(Style::default().add_modifier(Modifier::BOLD)),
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
            let list = List::new(items);
            let list = match &node.title {
                Some(t) => list.block(Block::default().borders(Borders::ALL).title(t.clone())),
                None => list,
            };
            frame.render_widget(list, area);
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
            let table = match &node.title {
                Some(t) => table.block(Block::default().borders(Borders::ALL).title(t.clone())),
                None => table,
            };
            frame.render_widget(table, area);
        }
        other => {
            frame.render_widget(
                Paragraph::new(format!("<unsupported mod node: {other}>")),
                area,
            );
        }
    }
}

fn flex(frame: &mut Frame, area: Rect, node: &UiNode, dir: Direction) {
    if node.children.is_empty() {
        if let Some(t) = &node.text {
            frame.render_widget(Paragraph::new(t.clone()).wrap(Wrap { trim: false }), area);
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
        render(frame, *chunk, child);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{button, list, table, text, v_flex};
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
}
