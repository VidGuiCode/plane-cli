use crate::{app::App, theme::Palette, ui::clean};
use ratatui::{
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Padding, Paragraph, Wrap},
    Frame,
};

pub fn draw(frame: &mut Frame, area: Rect, app: &mut App, palette: &Palette) {
    let Some(issue) = &app.detail else { return };
    let scroll = &mut app.detail_scroll;
    let spacing = app.zoom.card_spacing();
    let padding = if area.width >= 70 { 3 + spacing } else { 1 };
    let block = Block::bordered()
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(Style::new().fg(palette.border))
        .style(Style::new().fg(palette.text).bg(palette.surface))
        .padding(Padding::horizontal(padding));
    let interior = block.inner(area);
    frame.render_widget(block, area);
    let [toolbar, reader] =
        Layout::vertical([Constraint::Length(3), Constraint::Min(0)]).areas(interior);
    draw_toolbar(frame, toolbar, app.read_only, app.detail_expanded, palette);

    let muted = Style::new().fg(palette.muted);
    let strong = Style::new().fg(palette.text).add_modifier(Modifier::BOLD);
    let accent = Style::new().fg(palette.accent);
    let mut lines = vec![
        Line::default(),
        Line::styled(clean(&issue.identifier), muted),
        Line::default(),
        Line::styled(clean(&issue.title), strong),
        Line::default(),
    ];

    let state = issue.state.as_str();
    let priority = issue
        .priority
        .as_deref()
        .filter(|priority| *priority != "none")
        .unwrap_or("None");
    let assignees = if issue.assignee_names.is_empty() {
        match issue.assignees.len() {
            0 => "Unassigned".to_owned(),
            1 => "Assigned".to_owned(),
            count => format!("{count} assigned"),
        }
    } else {
        clean(&issue.assignee_names.join(", "))
    };
    lines.push(Line::from(vec![
        Span::styled("○ ", accent),
        Span::styled(clean(state), strong),
        Span::styled("    │    Priority ", muted),
        Span::styled(title_case(priority), strong),
        Span::styled("    │    ", muted),
        Span::styled(assignees, strong),
    ]));
    lines.push(Line::styled(
        format!(
            "Start {}    ·    Due {}",
            clean(issue.start.as_deref().unwrap_or("—")),
            clean(issue.due.as_deref().unwrap_or("—")),
        ),
        muted,
    ));
    lines.push(Line::default());
    lines.push(Line::default());

    lines.extend((0..spacing).map(|_| Line::default()));
    lines.extend(issue.rich_text.lines(palette));
    lines.push(Line::default());
    lines.push(Line::styled("────────────────────────", muted));
    lines.push(Line::styled("Properties", strong));
    let labels = issue
        .labels
        .iter()
        .filter(|label| !issue.label_ids.contains(label))
        .map(|label| clean(label))
        .collect::<Vec<_>>();
    let labels = if labels.is_empty() && !issue.labels.is_empty() {
        format!("{} labels", issue.labels.len())
    } else if labels.is_empty() {
        "—".into()
    } else {
        labels.join("  ·  ")
    };
    lines.push(Line::from(vec![
        Span::styled("Labels   ", muted),
        Span::styled(labels, accent),
    ]));
    if let Some(parent) = &issue.parent {
        lines.push(Line::from(vec![
            Span::styled("Parent   ", muted),
            Span::raw(clean(parent)),
        ]));
    }
    if let Some(updated) = &issue.updated_at {
        let date = updated.split('T').next().unwrap_or(updated);
        lines.push(Line::styled(format!("Updated  {}", clean(date)), muted));
    }

    let text = Paragraph::new(lines).wrap(Wrap { trim: false });
    let count = text.line_count(reader.width).min(u16::MAX as usize) as u16;
    *scroll = (*scroll).min(count.saturating_sub(reader.height));
    frame.render_widget(text.scroll((*scroll, 0)), reader);
}

fn draw_toolbar(frame: &mut Frame, area: Rect, read_only: bool, expanded: bool, palette: &Palette) {
    let [primary, secondary, divider] = Layout::vertical([Constraint::Length(1); 3]).areas(area);
    let narrow = area.width < 68;
    let mut first = vec![
        ("Esc", "Back"),
        ("z", if expanded { "Restore" } else { "Expand" }),
        ("c", "Comments"),
    ];
    let mut second = vec![
        ("l", "Links"),
        ("y", "Share"),
        ("v", "Feedback"),
        (":", "More"),
        ("o", "Plane"),
    ];
    if !read_only {
        first.extend([("e", "Edit"), ("s", "State")]);
        if narrow {
            second.push(("n", "Sub-item"));
        } else {
            first.push(("n", "Add sub-item"));
        }
    }
    for (keys, row) in [(first, primary), (second, secondary)] {
        let mut spans = Vec::new();
        for (index, (key, label)) in keys.into_iter().enumerate() {
            if index > 0 {
                spans.push(Span::raw(if narrow { "  " } else { "    " }));
            }
            spans.push(Span::styled(
                key,
                Style::new().fg(palette.accent).add_modifier(Modifier::BOLD),
            ));
            spans.push(Span::styled(
                format!(" {label}"),
                Style::new().fg(palette.muted),
            ));
        }
        frame.render_widget(Line::from(spans), row);
    }
    frame.render_widget(
        Block::default()
            .borders(Borders::BOTTOM)
            .border_style(Style::new().fg(palette.border)),
        divider,
    );
}

fn title_case(text: &str) -> String {
    let mut chars = text.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    first.to_uppercase().collect::<String>() + chars.as_str()
}
