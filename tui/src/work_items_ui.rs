use crate::{
    app::{App, BoardColumn, NavTarget},
    backend::Issue,
    theme::Palette,
    ui::{clean, list, panel},
};
use ratatui::{
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph},
    Frame,
};
use unicode_width::UnicodeWidthStr;

pub fn sidebar(frame: &mut Frame, area: Rect, app: &mut App, palette: &Palette) {
    let edge = if app.nav_focus {
        palette.accent
    } else {
        palette.border
    };
    let block = Block::default()
        .borders(Borders::RIGHT)
        .border_style(Style::new().fg(edge))
        .style(Style::new().fg(palette.text).bg(palette.surface));
    let interior = block.inner(area);
    frame.render_widget(block, area);

    let rows = app.nav_rows().into_iter().map(|row| {
        let (prefix, style) = match row.target {
            NavTarget::Heading => (
                "  ",
                Style::new().fg(palette.muted).add_modifier(Modifier::BOLD),
            ),
            NavTarget::New => (
                "  ",
                Style::new().fg(palette.accent).add_modifier(Modifier::BOLD),
            ),
            NavTarget::Project(_) if row.active => (
                "  ▾ ",
                Style::new().fg(palette.text).add_modifier(Modifier::BOLD),
            ),
            NavTarget::Project(_) => ("  ▸ ", Style::new().fg(palette.text)),
            _ if row.active => (
                "    ",
                Style::new()
                    .fg(palette.accent)
                    .bg(palette.highlight)
                    .add_modifier(Modifier::BOLD),
            ),
            _ if row.indent > 0 => ("    ", Style::new().fg(palette.muted)),
            _ => ("  ", Style::new().fg(palette.text)),
        };
        let line = Line::styled(format!("{prefix}{}", clean(&row.label)), style);
        if matches!(row.target, NavTarget::Heading) {
            ListItem::new(vec![Line::default(), line])
        } else {
            ListItem::new(line)
        }
    });
    let items = List::new(rows)
        .highlight_symbol("›")
        .highlight_spacing(ratatui::widgets::HighlightSpacing::Always)
        .highlight_style(
            Style::new()
                .fg(palette.text)
                .bg(palette.highlight)
                .add_modifier(Modifier::BOLD),
        );
    if app.nav_focus {
        frame.render_stateful_widget(items, interior, &mut app.nav_cursor);
    } else {
        let mut idle = ListState::default().with_offset(app.nav_cursor.offset());
        frame.render_stateful_widget(items, interior, &mut idle);
    }
}

pub fn draw(frame: &mut Frame, area: Rect, app: &mut App, palette: &Palette) -> String {
    let scope = if app.mine { "My issues" } else { "All issues" };
    let marked = if app.marked.is_empty() {
        String::new()
    } else {
        format!(" · {} marked", app.marked.len())
    };
    let label = format!("{scope} ({}){marked}", app.visible.len());
    let [toolbar, work] = Layout::vertical([Constraint::Length(3), Constraint::Min(0)]).areas(area);
    draw_toolbar(frame, toolbar, app, palette);

    let has_filters = [
        &app.filters.assignee,
        &app.filters.label,
        &app.filters.priority,
        &app.filters.due,
        &app.filters.state,
        &app.filters.updated,
        &app.filters.cycle,
        &app.filters.module,
    ]
    .iter()
    .any(|field| !field.is_empty());
    let work = if app.searching() || !app.query.is_empty() || has_filters {
        let [search, rows] =
            Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(work);
        let extra = [
            ("Assignee", &app.filters.assignee),
            ("Label", &app.filters.label),
            ("Priority", &app.filters.priority),
            ("Due", &app.filters.due),
            ("State", &app.filters.state),
            ("Updated", &app.filters.updated),
            ("Cycle", &app.filters.cycle),
            ("Module", &app.filters.module),
        ]
        .into_iter()
        .filter(|(_, field)| !field.is_empty())
        .map(|(label, field)| format!("  {label} {}", clean(field)))
        .collect::<String>();
        frame.render_widget(
            Line::styled(
                format!(" / {}{extra}", clean(&app.query)),
                Style::new().fg(palette.accent),
            ),
            search,
        );
        rows
    } else {
        work
    };

    let show_board = app.board
        && (!app.visible.is_empty()
            || (!has_filters && app.query.is_empty() && !app.states.is_empty()));
    if show_board {
        draw_board(frame, work, app, palette);
    } else if app.visible.is_empty() {
        let hint = if app.busy.is_some() {
            ""
        } else if app.scope.is_none() && !app.workspace_wide {
            "Press p to choose a project."
        } else if has_filters || !app.query.is_empty() {
            "No matching issues."
        } else if app.mine && !app.workspace_wide {
            "No issues assigned to you in this project."
        } else if app.mine {
            "No issues assigned to you in this workspace."
        } else {
            "No issues in this scope."
        };
        frame.render_widget(Paragraph::new(hint).block(panel(&label, palette)), work);
    } else if app.table {
        draw_table(frame, work, &label, app, palette);
    } else {
        let items = app.visible.iter().map(|&index| {
            let issue = &app.issues[index];
            issue_row(
                issue,
                palette,
                app.marked.contains_key(&issue.id),
                app.zoom.card_spacing(),
            )
        });
        frame.render_stateful_widget(list(&label, items, palette), work, &mut app.selection);
    }

    if app.searching() {
        "Enter Keep filter   Esc Cancel".into()
    } else if area.width < 78 {
        "Ctrl+B Sidebar   Enter Open   b Board   d Table   ? Help".into()
    } else if app.board {
        "←→ Columns   Enter Open   b List   d Table   Space Mark   B Batch   : Actions   ? Help"
            .into()
    } else {
        "Enter Open   f Filters   o Sort   b Board   : Actions   d Table   Space Mark   B Batch   I Import".into()
    }
}

fn draw_toolbar(frame: &mut Frame, area: Rect, app: &App, palette: &Palette) {
    let project = if app.workspace_wide {
        "Workspace"
    } else {
        app.scope
            .as_ref()
            .map(|scope| {
                scope
                    .project
                    .name
                    .as_deref()
                    .unwrap_or_else(|| scope.project.label())
            })
            .unwrap_or("Projects")
    };
    let label = format!("  {}  /  ", clean(project));
    let count = format!(" {} ", app.visible.len());
    let overall = [Line::from(vec![
        Span::styled(label, Style::new().fg(palette.muted)),
        Span::styled(
            "Work Items",
            Style::new().fg(palette.text).add_modifier(Modifier::BOLD),
        ),
        Span::raw("  "),
        Span::styled(count, Style::new().fg(palette.accent).bg(palette.highlight)),
    ])];
    let [title, tool_row] =
        Layout::vertical([Constraint::Length(1), Constraint::Length(2)]).areas(area);
    frame.render_widget(Paragraph::new(overall.to_vec()), title);
    let active = Style::new()
        .fg(palette.accent)
        .bg(palette.highlight)
        .add_modifier(Modifier::BOLD);
    let inactive = Style::new().fg(palette.muted);
    let (board, list_style, table) = if app.board {
        (active, inactive, inactive)
    } else if app.table {
        (inactive, inactive, active)
    } else {
        (inactive, active, inactive)
    };
    let tab = if app.mine { "My issues" } else { "All issues" };
    let mut controls = vec![
        Span::raw("  "),
        Span::styled(" List ", list_style),
        Span::raw(" "),
        Span::styled(" Board ", board),
        Span::styled(" Table ", table),
        Span::styled(format!("   {tab}  ·  Tab"), inactive),
        Span::styled("    / Search    f Filters", inactive),
    ];
    if !app.marked.is_empty() {
        controls.push(Span::styled(
            format!("    {} marked", app.marked.len()),
            active,
        ));
    }
    if !app.read_only && app.scope.is_some() && area.width >= 74 {
        controls.push(Span::raw("   "));
        controls.push(Span::styled(" n New work item ", active));
    }
    let rule = Block::default()
        .borders(Borders::BOTTOM)
        .border_style(Style::new().fg(palette.border));
    frame.render_widget(Paragraph::new(Line::from(controls)).block(rule), tool_row);
}

pub fn ticket_context(frame: &mut Frame, area: Rect, app: &App, palette: &Palette) {
    let [heading, content] =
        Layout::vertical([Constraint::Length(2), Constraint::Min(0)]).areas(area);
    frame.render_widget(
        Line::styled(" Work Items", Style::new().fg(palette.muted)),
        heading,
    );
    if app.board {
        draw_board(frame, content, app, palette);
    } else {
        let items = app.visible.iter().map(|&index| {
            issue_row(
                &app.issues[index],
                palette,
                app.marked.contains_key(&app.issues[index].id),
                0,
            )
        });
        let mut state = app.selection.clone();
        frame.render_stateful_widget(list("Work Items", items, palette), content, &mut state);
    }
}

fn draw_board(frame: &mut Frame, body: Rect, app: &App, palette: &Palette) {
    let columns = app.columns();
    if columns.is_empty() {
        return;
    }
    let selected_column = app.active_column(&columns);
    let count =
        usize::from(((body.width + 1) / app.zoom.board_column_width()).max(1)).min(columns.len());
    let start = selected_column
        .saturating_sub(count - 1)
        .min(columns.len() - count);
    let areas = Layout::horizontal(vec![Constraint::Ratio(1, count as u32); count])
        .spacing(1)
        .split(body);
    for (offset, (column, &area)) in columns[start..start + count]
        .iter()
        .zip(areas.iter())
        .enumerate()
    {
        draw_column(
            frame,
            area,
            column,
            app,
            palette,
            start + offset == selected_column,
        );
    }
}

fn draw_column(
    frame: &mut Frame,
    area: Rect,
    column: &BoardColumn<'_>,
    app: &App,
    palette: &Palette,
    active: bool,
) {
    let (symbol, symbol_color) = match column.group {
        Some("started") => ("◔", palette.in_progress),
        Some("completed") => ("●", palette.completed),
        Some("cancelled") => ("×", palette.muted),
        Some("backlog") => ("◌", palette.muted),
        _ => ("○", palette.muted),
    };
    let heading = Line::from(vec![
        Span::styled(format!(" {symbol} "), Style::new().fg(symbol_color)),
        Span::styled(
            format!("{} ({}) ", clean(column.name), column.rows.len()),
            Style::new().fg(palette.text).add_modifier(Modifier::BOLD),
        ),
    ]);
    let block = Block::bordered()
        .style(Style::new().bg(palette.surface).fg(palette.text))
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(Style::new().fg(if active {
            palette.accent
        } else {
            palette.border
        }))
        .title(heading);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let may_create = active
        && !app.read_only
        && app.scope.is_some()
        && !app.workspace_wide
        && app.detail.is_none();
    let [cards, create] = Layout::vertical([
        Constraint::Min(0),
        Constraint::Length(u16::from(may_create && inner.height > 1)),
    ])
    .areas(inner);
    if may_create {
        frame.render_widget(
            Line::styled(" n + New work item", Style::new().fg(palette.accent)),
            create,
        );
    }
    if column.rows.is_empty() {
        frame.render_widget(
            Line::styled(" No work items", Style::new().fg(palette.muted)),
            cards,
        );
        return;
    }
    let width = usize::from(cards.width).saturating_sub(3);
    let spacing = app.zoom.card_spacing().min(cards.height.saturating_sub(6));
    let visible_slots = usize::from(cards.height / (6 + spacing)).max(1);
    let position = column
        .rows
        .iter()
        .position(|&row| app.selection.selected() == Some(row));
    let offset = position
        .map(|position| position.saturating_sub(visible_slots - 1))
        .unwrap_or(0);
    let items = column
        .rows
        .iter()
        .skip(offset)
        .take(visible_slots + 1)
        .map(|&row| {
            let issue = &app.issues[app.visible[row]];
            board_card(
                issue,
                palette,
                width,
                app.marked.contains_key(&issue.id),
                spacing,
                cards.height,
            )
        });
    let mut state = ListState::default().with_selected(position.map(|position| position - offset));
    frame.render_stateful_widget(
        List::new(items)
            .highlight_symbol("▌")
            .highlight_spacing(ratatui::widgets::HighlightSpacing::Always)
            .highlight_style(Style::new().bg(palette.highlight).fg(palette.text)),
        cards,
        &mut state,
    );
}

fn board_card(
    issue: &Issue,
    palette: &Palette,
    width: usize,
    marked: bool,
    spacing: u16,
    available_rows: u16,
) -> ListItem<'static> {
    let meta_style = Style::new().fg(palette.muted);
    let mut lines = vec![Line::styled(
        format!(
            " {}{}",
            if marked { "✓ " } else { "" },
            clean(&issue.identifier)
        ),
        meta_style,
    )];
    if spacing > 0 {
        lines.push(Line::default());
    }
    let title = wrap_title(&clean(&issue.title), width.saturating_sub(1));
    lines.extend(
        title
            .into_iter()
            .map(|text| Line::styled(format!(" {text}"), Style::new().fg(palette.text))),
    );
    if spacing > 1 {
        lines.push(Line::default());
    }
    let priority = issue
        .priority
        .as_deref()
        .filter(|priority| *priority != "none")
        .unwrap_or("—");
    let due = issue
        .due
        .as_deref()
        .map(|value| format!(" · {}", clean(value)))
        .unwrap_or_default();
    lines.push(Line::from(vec![
        Span::styled(
            format!(" {}", clean(priority)),
            Style::new().fg(palette.accent),
        ),
        Span::styled(due, meta_style),
    ]));
    let labels = issue
        .labels
        .iter()
        .filter(|label| !issue.label_ids.contains(label))
        .map(|label| clean(label))
        .collect::<Vec<_>>();
    let tags = match (labels.first(), issue.labels.len()) {
        (Some(label), 1) => label.clone(),
        (Some(label), count) => format!("{label} +{}", count - 1),
        (None, 0) => String::new(),
        (None, count) => format!("{count} labels"),
    };
    lines.push(Line::styled(format!(" {tags}"), meta_style));
    lines.push(Line::styled(
        " ".repeat(width + 2),
        Style::new().bg(palette.surface),
    ));
    lines.truncate(usize::from(available_rows));
    ListItem::new(lines).style(Style::new().bg(palette.track).fg(palette.text))
}

fn draw_table(frame: &mut Frame, area: Rect, label: &str, app: &mut App, palette: &Palette) {
    use ratatui::widgets::{Row, Table, TableState};
    let compact = area.width < 64;
    let mut widths = vec![
        Constraint::Length(14),
        Constraint::Min(10),
        Constraint::Length(14),
    ];
    let mut headers = vec!["Work item", "Title", "State"];
    if !compact {
        widths.extend([Constraint::Length(8), Constraint::Length(10)]);
        headers.extend(["Priority", "Due"]);
    }
    let rows = app.visible.iter().map(|&index| {
        let issue = &app.issues[index];
        let mark = if app.marked.contains_key(&issue.id) {
            "✓ "
        } else {
            ""
        };
        let mut cells = vec![
            format!("{mark}{}", clean(&issue.identifier)),
            clean(&issue.title),
            clean(&issue.state),
        ];
        if !compact {
            cells.extend([
                clean(issue.priority.as_deref().unwrap_or("—")),
                clean(issue.due.as_deref().unwrap_or("—")),
            ]);
        }
        Row::new(cells).bottom_margin(app.zoom.card_spacing())
    });
    let mut state = TableState::default()
        .with_selected(app.selection.selected())
        .with_offset(app.selection.offset());
    frame.render_stateful_widget(
        Table::new(rows, widths)
            .block(panel(&format!("{label} · {}", app.sort.label()), palette))
            .header(
                Row::new(headers)
                    .style(Style::new().fg(palette.accent).add_modifier(Modifier::BOLD)),
            )
            .row_highlight_style(Style::new().fg(palette.text).bg(palette.highlight)),
        area,
        &mut state,
    );
    *app.selection.offset_mut() = state.offset();
}

fn issue_row(issue: &Issue, palette: &Palette, marked: bool, spacing: u16) -> ListItem<'static> {
    let summary = format!(
        "{}  ·  {}",
        clean(&issue.state),
        clean(issue.priority.as_deref().unwrap_or("none"))
    );
    let due = issue
        .due
        .as_deref()
        .map(|due| format!("  ·  Due {}", clean(due)))
        .unwrap_or_default();
    let mut lines = vec![
        Line::from(vec![
            Span::styled(
                format!(
                    "{}{}",
                    if marked { "✓ " } else { "" },
                    clean(&issue.identifier)
                ),
                Style::new().fg(palette.accent),
            ),
            Span::raw(format!("  {}", clean(&issue.title))),
        ]),
        Line::styled(format!("{summary}{due}"), Style::new().fg(palette.muted)),
    ];
    lines.extend((0..spacing).map(|_| Line::default()));
    ListItem::new(lines)
}

fn wrap_title(title: &str, width: usize) -> [String; 2] {
    if title.width() <= width {
        return [title.into(), String::new()];
    }
    let mut rows = [String::new(), String::new()];
    let mut row = 0;
    for word in title.split_whitespace() {
        if !rows[row].is_empty() && rows[row].width() + 1 + word.width() > width {
            if row == 1 {
                rows[row].push('…');
                break;
            }
            row = 1;
        }
        if !rows[row].is_empty() {
            rows[row].push(' ');
        }
        rows[row].push_str(word);
    }
    rows
}
