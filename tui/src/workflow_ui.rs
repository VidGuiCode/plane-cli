use crate::{
    app::App,
    theme::Palette,
    ui::{clean, list, panel, scrollable},
    workflow::{EditMode, SearchHit},
};
use ratatui::{
    layout::{Constraint, Layout, Rect},
    style::Style,
    text::Line,
    widgets::{ListItem, Paragraph},
    Frame,
};
use unicode_width::UnicodeWidthStr;

pub fn draw(frame: &mut Frame, area: Rect, app: &mut App, palette: &Palette) -> Option<String> {
    let keys = if let Some(picker) = &mut app.choices {
        let body = query_bar(frame, area, &picker.query, palette);
        let rows: Vec<_> = picker
            .visible()
            .map(|item| {
                let mark = if picker.selected.contains(&item.id) {
                    "✓ "
                } else {
                    ""
                };
                ListItem::new(format!("{mark}{}", clean(&item.label)))
            })
            .collect();
        draw_results(
            frame,
            body,
            picker.title,
            "No matching choices.",
            rows,
            &mut picker.cursor,
            palette,
        );
        if picker.multiple {
            "Type to filter   Tab Mark   Enter Use selection   Esc Back"
        } else {
            "Type to filter   ↑↓ Choose   Enter Select   Esc Back"
        }
    } else if let Some(editor) = &mut app.editor {
        if let Some(preview) = &editor.preview {
            scrollable(
                frame,
                area,
                "Formatted preview",
                preview.lines(palette),
                palette,
                &mut editor.scroll,
            );
            "↑↓ Scroll   Ctrl+P or Esc Return to editor"
        } else {
            let mode = match editor.draft.mode {
                EditMode::Markdown => "Markdown",
                EditMode::Html => "HTML",
                EditMode::Text => "Plain text",
            };
            let block = panel(&format!("{} · {mode}", editor.title), palette);
            let inner = block.inner(area);
            frame.render_widget(block, area);
            let (line, _) = editor.line_position();
            let before_cursor = editor.draft.source[..editor.cursor]
                .rsplit('\n')
                .next()
                .unwrap_or_default();
            let x = UnicodeWidthStr::width(display_source(before_cursor).as_str());
            if !inner.is_empty() {
                let top = line.saturating_sub(usize::from(inner.height.saturating_sub(1)));
                let left = x.saturating_sub(usize::from(inner.width.saturating_sub(1)));
                let text = editor
                    .draft
                    .source
                    .split('\n')
                    .skip(top)
                    .take(usize::from(inner.height))
                    .map(|line| Line::from(display_source(line)))
                    .collect::<Vec<_>>();
                frame.render_widget(
                    Paragraph::new(text).scroll((0, left.min(u16::MAX as usize) as u16)),
                    inner,
                );
                frame.set_cursor_position((
                    inner.x + (x - left) as u16,
                    inner.y + (line - top) as u16,
                ));
            }
            match editor.draft.mode {
                EditMode::Html => {
                    "@ Mention   Ctrl+P Preview   Ctrl+T Markdown   Ctrl+S Use draft   Esc Save locally"
                }
                EditMode::Markdown => {
                    "Ctrl+P Preview   Ctrl+T HTML   Ctrl+S Use draft   Esc Save locally"
                }
                EditMode::Text => "Ctrl+P Preview   Ctrl+S Use draft   Esc Save locally",
            }
        }
    } else if let Some(review) = &mut app.review {
        scrollable(
            frame,
            area,
            "Review batch · CLI dry run",
            lines(&review.text),
            palette,
            &mut review.scroll,
        );
        if review.applicable {
            "↑↓ Scroll   Enter Apply batch   Esc Edit batch"
        } else {
            "↑↓ Scroll   Esc Edit batch · fix the reported errors before applying"
        }
    } else if let Some(output) = &app.action_preview {
        scrollable(
            frame,
            area,
            &output.title,
            lines(&output.text),
            palette,
            &mut app.detail_scroll,
        );
        if app.move_confirmation.is_some() {
            "↑↓ Scroll   Enter Confirm move   Esc Back to form"
        } else {
            "↑↓ Scroll   Esc Back to form"
        }
    } else if let Some(search) = &mut app.search {
        let body = query_bar(frame, area, &search.query, palette);
        let query = search.query.trim();
        let ready = search.submitted.as_deref() == Some(query);
        let rows = if ready {
            search
                .hits
                .iter()
                .map(|hit| {
                    ListItem::new(match hit {
                        SearchHit::Issue(issue) => {
                            format!("{}  {}", clean(&issue.identifier), clean(&issue.title))
                        }
                        SearchHit::Project(project) => format!(
                            "Project  {}  {}",
                            clean(project.label()),
                            clean(project.name.as_deref().unwrap_or_default())
                        ),
                    })
                })
                .collect()
        } else {
            Vec::new()
        };
        let title = if query.is_empty() {
            "Recent work items and projects"
        } else {
            "Workspace search"
        };
        let empty = if app.busy.is_some() {
            ""
        } else if !ready {
            "Press Enter to search identifiers, titles and descriptions."
        } else {
            "No results."
        };
        draw_results(frame, body, title, empty, rows, &mut search.cursor, palette);
        if ready {
            "↑↓ Choose   Enter Open   Esc Back"
        } else {
            "Enter Search workspace   Esc Back"
        }
    } else {
        return None;
    };
    Some(keys.into())
}

fn display_source(value: &str) -> String {
    clean(&value.replace('\t', "    "))
}

fn lines(value: &str) -> Vec<Line<'static>> {
    value.lines().map(|line| Line::from(clean(line))).collect()
}

fn query_bar(frame: &mut Frame, area: Rect, value: &str, palette: &Palette) -> Rect {
    let [query, body] = Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(area);
    frame.render_widget(
        Line::styled(
            format!(" Search  {}", clean(value)),
            Style::new().fg(palette.accent),
        ),
        query,
    );
    body
}

fn draw_results(
    frame: &mut Frame,
    area: Rect,
    title: &str,
    empty: &str,
    rows: Vec<ListItem<'static>>,
    cursor: &mut ratatui::widgets::ListState,
    palette: &Palette,
) {
    if rows.is_empty() {
        frame.render_widget(Paragraph::new(empty).block(panel(title, palette)), area);
    } else {
        frame.render_stateful_widget(list(title, rows.into_iter(), palette), area, cursor);
    }
}
