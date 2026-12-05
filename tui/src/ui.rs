use crate::{
    app::{App, Picker},
    theme::Palette,
    ticket_ui, work_items_ui, workflow_ui,
    zoom::Zoom,
};
use ratatui::{
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span, Text},
    widgets::{Block, List, ListItem, ListState, Padding, Paragraph, Wrap},
    Frame,
};
use unicode_width::UnicodeWidthStr;

pub fn draw(frame: &mut Frame, app: &mut App) {
    let area = frame.area();
    let palette = app.theme.palette();
    frame.render_widget(Block::default().style(palette.base()), area);
    let status_height = if app.notice.is_empty() || app.busy.is_some() {
        1
    } else {
        2
    };
    let [header, workspace_body, status, controls] = Layout::vertical([
        Constraint::Length(2),
        Constraint::Min(1),
        Constraint::Length(status_height),
        Constraint::Length(1),
    ])
    .areas(area);

    let project = if app.workspace_wide {
        "All projects"
    } else {
        app.scope
            .as_ref()
            .map(|scope| scope.project.label())
            .unwrap_or("Choose a project")
    };
    let workspace = app
        .workspace
        .as_deref()
        .map(|name| format!("  {} /", clean(name)))
        .unwrap_or_default();
    let mode = if app.read_only { "  Read-only" } else { "" };
    let demo = if app.demo { "  Demo data" } else { "" };
    let zoom = app.zoom.indicator(app.scaled_text);
    let timer = app
        .timer_status()
        .map(|timer| format!("  ·  {timer}"))
        .unwrap_or_default();
    let context = format!("{workspace} {}{demo}{mode}{zoom}{timer}", clean(project));
    let shortcut_hint = "Ctrl+K Search   Ctrl+B Sidebar   +/- Zoom   ?  ";
    let shortcut_width = shortcut_hint.width();
    let show_shortcuts = usize::from(area.width) >= (context.width() + 6 + shortcut_width).max(84);
    let [title, shortcuts] = Layout::horizontal([
        Constraint::Min(0),
        Constraint::Length(if show_shortcuts {
            shortcut_width as u16
        } else {
            0
        }),
    ])
    .areas(header);
    frame.render_widget(
        Line::from(vec![
            Span::styled(
                " Plane",
                Style::new().fg(palette.accent).add_modifier(Modifier::BOLD),
            ),
            Span::raw(format!(
                "{workspace} {}{demo}{mode}{zoom}{timer}",
                clean(project)
            )),
        ]),
        title,
    );
    frame.render_widget(
        Line::styled(shortcut_hint, Style::new().fg(palette.muted)).right_aligned(),
        shortcuts,
    );

    let expanded = app.detail.is_some() && app.detail_expanded && !app.nav_focus;
    let wide = area.width >= 106 && !expanded && (app.zoom != Zoom::Focus || app.nav_focus);
    let body = if wide {
        let sidebar_width = if area.width >= 136 { 27 } else { 23 };
        let [navigation, content] =
            Layout::horizontal([Constraint::Length(sidebar_width), Constraint::Min(0)])
                .spacing(1)
                .areas(workspace_body);
        work_items_ui::sidebar(frame, navigation, app, &palette);
        content
    } else {
        workspace_body
    };

    let mut keys = if let Some(keys) = workflow_ui::draw(frame, body, app, &palette) {
        keys
    } else if app.nav_focus {
        if wide {
            work_items_ui::draw(frame, body, app, &palette);
        } else {
            work_items_ui::sidebar(frame, body, app, &palette);
        }
        "↑↓ Navigate   Enter Open   Ctrl+B Work Items   Esc Back   q Quit".into()
    } else if let Some(form) = &app.form {
        let items = form.fields.iter().zip(&form.values).map(|(field, value)| {
            ListItem::new(Line::from(vec![
                Span::styled(format!("{field}   "), Style::new().fg(palette.accent)),
                Span::raw(clean(value)),
            ]))
        });
        if form.fields.is_empty() {
            frame.render_widget(
                Paragraph::new("This action changes the selected work item.")
                    .block(panel(form.title, &palette)),
                body,
            );
        } else {
            let mut selection = ListState::default().with_selected(Some(form.focus));
            frame.render_stateful_widget(list(form.title, items, &palette), body, &mut selection);
        }
        if form.confirming {
            "Enter Confirm   Ctrl+P Dry run   Esc Cancel".into()
        } else {
            "Ctrl+L Pick  Ctrl+E Editor  Ctrl+P Dry run  Tab Next  Enter Submit  Esc Cancel  Ctrl+U Clear field"
                .into()
        }
    } else if let Some(picker) = &app.picker {
        let picker_body = if let (Picker::Actions(_), Some(query)) = (picker, &app.action_query) {
            let [filter, rows] =
                Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(body);
            frame.render_widget(
                Line::from(format!(" / {}", clean(query))).style(Style::new().fg(palette.accent)),
                filter,
            );
            rows
        } else {
            body
        };
        let (label, items, empty, controls) = picker_rows(picker, app);
        if items.is_empty() {
            frame.render_widget(
                Paragraph::new(empty).block(panel(label, &palette)),
                picker_body,
            );
        } else {
            frame.render_stateful_widget(
                list(label, items.into_iter().map(ListItem::new), &palette),
                picker_body,
                &mut app.choice,
            );
        }
        controls.to_owned()
    } else if let Some(output) = &app.output {
        let lines = output
            .text
            .lines()
            .map(|line| Line::from(clean(line)))
            .collect::<Vec<_>>();
        let title = clean(&output.title);
        scrollable(frame, body, &title, lines, &palette, &mut app.detail_scroll);
        "↑↓ Scroll   Esc Back   ? Help   q Quit".into()
    } else if app.detail.is_some() {
        let reader = if wide && body.width >= 96 && app.zoom == Zoom::Normal {
            let [issues, reader] =
                Layout::horizontal([Constraint::Length(30), Constraint::Min(64)])
                    .spacing(1)
                    .areas(body);
            work_items_ui::ticket_context(frame, issues, app, &palette);
            reader
        } else {
            body
        };
        ticket_ui::draw(frame, reader, app, &palette);
        "↑↓ Scroll   PgUp/PgDn   Esc Back   ? Help   q Quit".into()
    } else {
        work_items_ui::draw(frame, body, app, &palette)
    };
    frame.render_widget(
        Block::default().style(Style::new().bg(palette.track)),
        controls,
    );
    if let Some(busy) = app.busy {
        keys = if app.search.is_some() {
            "Enter Open first result   Esc Cancel"
        } else {
            "Ctrl+C Quit"
        }
        .into();
        frame.render_widget(
            Paragraph::new(format!(" {busy}")).style(Style::new().fg(palette.accent)),
            status,
        );
    } else {
        frame.render_widget(
            Paragraph::new(format!(" {}", clean(&app.notice))).wrap(Wrap { trim: true }),
            status,
        );
    }
    frame.render_widget(
        Paragraph::new(format!(" {keys}")).style(Style::new().fg(palette.muted)),
        controls,
    );
}

fn picker_rows(
    picker: &Picker,
    app: &App,
) -> (&'static str, Vec<String>, &'static str, &'static str) {
    let (label, items, empty) = match picker {
        Picker::Presets => (
            "Quick views",
            crate::preferences::Preset::ITEMS
                .iter()
                .map(|item| item.label().to_owned())
                .collect(),
            "",
        ),
        Picker::Sort => (
            "Sort work items",
            crate::preferences::Sort::ITEMS
                .iter()
                .map(|item| item.label().to_owned())
                .collect(),
            "",
        ),
        Picker::Projects(rows) => (
            "Projects",
            rows.iter()
                .map(|row| match &row.name {
                    Some(name) => format!("{}  {}", clean(row.label()), clean(name)),
                    None => clean(row.label()),
                })
                .collect(),
            "No projects in this workspace.",
        ),
        Picker::Workspaces(rows) => (
            "Workspaces",
            rows.iter()
                .map(|row| {
                    row.name
                        .as_deref()
                        .map(|name| format!("{}  {}", clean(name), clean(&row.slug)))
                        .unwrap_or_else(|| clean(&row.slug))
                })
                .collect(),
            "No workspaces available.",
        ),
        Picker::Accounts(rows) => (
            // `account use` saves the choice in the CLI configuration, so say so before Enter.
            "Accounts · Enter also sets the CLI default account",
            rows.iter()
                .map(|row| format!("{}  {}", clean(&row.name), clean(&row.base_url)))
                .collect(),
            "No saved Plane accounts.",
        ),
        Picker::TicketLinks(rows) => {
            return (
                "Description links",
                rows.iter()
                    .map(|link| format!("{}  ·  {}", clean(&link.label), clean(&link.target)))
                    .collect(),
                "No links in this description.",
                if app.demo {
                    "↑↓ Navigate   Enter View URL   Esc Back"
                } else {
                    "↑↓ Navigate   Enter Open in browser   Esc Back"
                },
            )
        }
        Picker::Actions(rows) => {
            return (
                "Actions",
                app.action_rows(rows)
                    .map(|row| row.title.to_owned())
                    .collect(),
                if app.action_query.is_some() {
                    "No matching actions."
                } else {
                    "Select a project or issue to see available actions."
                },
                "↑↓ Navigate   / Search actions   Enter Select   Esc Back",
            )
        }
        Picker::Themes(rows) => (
            "Themes",
            rows.iter().map(|row| (*row).to_owned()).collect(),
            "No themes available.",
        ),
        Picker::Views => (
            "Saved views",
            app.preferences
                .views
                .iter()
                .map(|row| clean(&row.name))
                .collect(),
            "Press V in the inbox to save a view.",
        ),
        Picker::States { states, .. } => {
            return (
                "Change state",
                states.iter().map(|state| clean(&state.name)).collect(),
                "This project has no workflow states.",
                "↑↓ Navigate   Enter Apply state   Esc Back   q Quit",
            )
        }
    };
    (
        label,
        items,
        empty,
        "↑↓ Navigate   Enter Select   Esc Back   q Quit",
    )
}

pub(super) fn scrollable(
    frame: &mut Frame,
    area: Rect,
    title: &str,
    lines: Vec<Line<'_>>,
    palette: &Palette,
    scroll: &mut u16,
) {
    let text = Paragraph::new(Text::from(lines))
        .block(panel(title, palette))
        .wrap(Wrap { trim: false });
    let count = text.line_count(area.width).min(u16::MAX as usize) as u16;
    *scroll = (*scroll).min(count.saturating_sub(area.height));
    frame.render_widget(text.scroll((*scroll, 0)), area);
}

pub(super) fn panel(title: &str, palette: &Palette) -> Block<'static> {
    Block::bordered()
        .title(format!(" {title} "))
        .style(Style::new().bg(palette.surface).fg(palette.text))
        .border_style(Style::new().fg(palette.border))
        .padding(Padding::horizontal(1))
}

pub(super) fn list<'a>(
    title: &str,
    items: impl Iterator<Item = ListItem<'a>>,
    palette: &Palette,
) -> List<'a> {
    List::new(items)
        .block(panel(title, palette).title_style(Style::new().fg(palette.accent)))
        .highlight_symbol("› ")
        .highlight_style(Style::new().bg(palette.highlight).fg(palette.text))
}

pub(super) fn clean(text: &str) -> String {
    text.chars()
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .collect()
}
