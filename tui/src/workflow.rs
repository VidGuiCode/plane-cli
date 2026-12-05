use crate::{
    backend::{Issue, Project, Scope},
    rich_text::RichText,
};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::widgets::ListState;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::path::PathBuf;

#[derive(Clone)]
pub enum SearchHit {
    Issue(Box<Issue>),
    Project(Project),
}

pub struct Search {
    pub query: String,
    pub submitted: Option<String>,
    pub hits: Vec<SearchHit>,
    pub cursor: ListState,
    pub open_when_ready: bool,
}

impl Search {
    pub fn new(hits: Vec<SearchHit>) -> Self {
        let cursor = first_result(hits.len());
        Self {
            query: String::new(),
            submitted: Some(String::new()),
            hits,
            cursor,
            open_when_ready: false,
        }
    }

    pub fn results(&mut self, hits: Vec<SearchHit>) {
        self.cursor = first_result(hits.len());
        self.hits = hits;
    }
}

pub fn first_result(count: usize) -> ListState {
    ListState::default().with_selected((count > 0).then_some(0))
}

pub fn walk(cursor: &mut ListState, count: usize, delta: isize) {
    if count > 0 {
        let current = cursor.selected().unwrap_or_default();
        cursor.select(Some(current.saturating_add_signed(delta).min(count - 1)));
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ChoiceKind {
    Members,
    Labels,
    States,
    Projects,
    Cycles,
    Modules,
    Issues,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ChoiceTarget {
    Form,
    Mention,
}

#[derive(Clone, Debug)]
pub struct Choice {
    pub label: String,
    pub id: String,
}

pub struct ChoicePicker {
    pub title: &'static str,
    pub target: ChoiceTarget,
    pub multiple: bool,
    pub rows: Vec<Choice>,
    pub query: String,
    pub cursor: ListState,
    pub selected: std::collections::BTreeSet<String>,
}

impl ChoicePicker {
    pub fn visible(&self) -> impl Iterator<Item = &Choice> {
        let query = self.query.to_lowercase();
        self.rows.iter().filter(move |choice| {
            choice.label.to_lowercase().contains(&query)
                || choice.id.to_lowercase().contains(&query)
        })
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum EditMode {
    #[default]
    Markdown,
    Html,
    Text,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Draft {
    pub source: String,
    pub mode: EditMode,
}

pub struct Editor {
    pub draft: Draft,
    pub cursor: usize,
    pub title: &'static str,
    pub key: String,
    pub preview: Option<RichText>,
    pub scroll: u16,
    preferred_column: Option<usize>,
}

impl Editor {
    pub fn new(title: &'static str, key: String, draft: Draft) -> Self {
        let cursor = draft.source.len();
        Self {
            draft,
            cursor,
            title,
            key,
            preview: None,
            scroll: 0,
            preferred_column: None,
        }
    }

    pub fn insert(&mut self, value: &str) {
        let value: String = value
            .replace("\r\n", "\n")
            .chars()
            .filter(|&ch| ch == '\n' || ch == '\t' || !ch.is_control())
            .collect();
        self.draft.source.insert_str(self.cursor, &value);
        self.cursor += value.len();
        self.preferred_column = None;
    }

    pub fn mention(&mut self, member: &Choice) {
        if self.draft.mode != EditMode::Html {
            return;
        }
        let entity = escape_html(&member.id);
        let name = escape_html(&member.label);
        self.insert(&format!(r#"<mention-component id="{entity}" entity_identifier="{entity}" entity_type="user" entity_name="{name}"></mention-component>"#));
    }

    pub fn can_mention(&self) -> bool {
        self.draft.source[..self.cursor]
            .chars()
            .next_back()
            .is_none_or(|ch| ch.is_whitespace() || ">(".contains(ch))
    }

    fn line_bounds(&self) -> (usize, usize) {
        let source = &self.draft.source;
        let start = source[..self.cursor].rfind('\n').map_or(0, |at| at + 1);
        let end = source[self.cursor..]
            .find('\n')
            .map_or(source.len(), |at| self.cursor + at);
        (start, end)
    }

    pub fn line_position(&self) -> (usize, usize) {
        let (start, _) = self.line_bounds();
        let line = self.draft.source[..start]
            .chars()
            .filter(|&ch| ch == '\n')
            .count();
        let column = self.draft.source[start..self.cursor].chars().count();
        (line, column)
    }

    fn vertical(&mut self, up: bool) {
        let (start, end) = self.line_bounds();
        let source = &self.draft.source;
        let column = *self
            .preferred_column
            .get_or_insert(source[start..self.cursor].chars().count());
        let target = if up && start > 0 {
            let end = start - 1;
            (source[..end].rfind('\n').map_or(0, |at| at + 1), end)
        } else if !up && end < source.len() {
            let start = end + 1;
            (
                start,
                source[start..]
                    .find('\n')
                    .map_or(source.len(), |at| start + at),
            )
        } else {
            return;
        };
        self.cursor = source[target.0..target.1]
            .char_indices()
            .nth(column)
            .map_or(target.1, |(at, _)| target.0 + at);
    }

    pub fn input(&mut self, event: KeyEvent) {
        let source = &self.draft.source;
        let previous = source[..self.cursor]
            .char_indices()
            .next_back()
            .map(|(at, _)| at);
        let next = source[self.cursor..]
            .chars()
            .next()
            .map(|ch| self.cursor + ch.len_utf8());
        match event.code {
            KeyCode::Up => {
                self.vertical(true);
                return;
            }
            KeyCode::Down => {
                self.vertical(false);
                return;
            }
            KeyCode::Home => self.cursor = self.line_bounds().0,
            KeyCode::End => self.cursor = self.line_bounds().1,
            KeyCode::Left => self.cursor = previous.unwrap_or(self.cursor),
            KeyCode::Right => self.cursor = next.unwrap_or(self.cursor),
            KeyCode::Backspace => {
                if let Some(at) = previous {
                    self.draft.source.drain(at..self.cursor);
                    self.cursor = at;
                }
            }
            KeyCode::Delete => {
                if let Some(at) = next {
                    self.draft.source.drain(self.cursor..at);
                }
            }
            KeyCode::Enter => self.insert("\n"),
            KeyCode::Tab => self.insert("    "),
            KeyCode::Char(ch)
                if !event
                    .modifiers
                    .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
            {
                self.insert(&ch.to_string())
            }
            _ => {}
        }
        self.preferred_column = None;
    }
}

pub fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

#[derive(Clone)]
pub struct Batch {
    pub workspace: String,
    pub groups: Vec<(Project, Vec<Value>)>,
    pub identifiers: std::collections::BTreeMap<String, String>,
    pub import: Option<(Scope, PathBuf, String)>,
}

impl Batch {
    pub fn edits(
        workspace: String,
        targets: &[(Project, String, String)],
        updates: &[String],
    ) -> Result<Self, String> {
        let mut fields = Map::new();
        for (index, (field, value)) in ["state", "priority", "assignee", "label", "due", "start"]
            .into_iter()
            .zip(updates)
            .enumerate()
        {
            if value.trim().is_empty() {
                continue;
            }
            let value = if index == 2 || index == 3 {
                Value::Array(
                    value
                        .split(',')
                        .map(str::trim)
                        .filter(|entry| !entry.is_empty())
                        .map(|entry| Value::String(entry.to_owned()))
                        .collect(),
                )
            } else {
                Value::String(value.trim().to_owned())
            };
            fields.insert(field.to_owned(), value);
        }
        if fields.is_empty() {
            return Err("Enter at least one change.".into());
        }
        let mut batch = Self {
            workspace,
            groups: Vec::new(),
            identifiers: Default::default(),
            import: None,
        };
        for (project, id, identifier) in targets {
            batch.identifiers.insert(id.clone(), identifier.clone());
            let mut row = fields.clone();
            row.insert("issue".into(), Value::String(id.clone()));
            if let Some((_, rows)) = batch
                .groups
                .iter_mut()
                .find(|(group, _)| group.id == project.id)
            {
                rows.push(Value::Object(row));
            } else {
                batch
                    .groups
                    .push((project.clone(), vec![Value::Object(row)]));
            }
        }
        Ok(batch)
    }
}

pub struct BatchReview {
    pub batch: Batch,
    pub text: String,
    pub applicable: bool,
    pub scroll: u16,
}

#[derive(Clone)]
pub struct DescriptionPreview {
    pub scope: Scope,
    pub issue: Option<String>,
    pub draft: Draft,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cursor_moves_by_unicode_characters_and_keeps_line_position() {
        let mut editor = Editor::new(
            "Description",
            "work".into(),
            Draft {
                source: "å😊b\nother".into(),
                mode: EditMode::Markdown,
            },
        );
        for key in [
            KeyCode::Home,
            KeyCode::Right,
            KeyCode::Right,
            KeyCode::Up,
            KeyCode::Backspace,
        ] {
            editor.input(KeyEvent::new(key, KeyModifiers::NONE));
        }
        assert_eq!(editor.draft.source, "åb\nother");
        assert_eq!(editor.line_position(), (0, 1));
    }
}
