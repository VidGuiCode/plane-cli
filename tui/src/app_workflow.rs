use super::*;
use crate::{
    rich_text::RichText,
    workflow::{
        first_result, walk, Batch, Choice, ChoiceKind, ChoiceTarget, DescriptionPreview, Draft,
        EditMode,
    },
};

impl App {
    pub(super) fn clear_scoped_filters(&mut self) {
        self.filters.cycle.clear();
        self.filters.module.clear();
    }

    pub(super) fn apply_preset(&mut self, preset: Preset) -> Option<Request> {
        if matches!(preset, Preset::CurrentCycle) {
            if let Some(scope) = self.scope.clone().filter(|_| !self.workspace_wide) {
                return Some(Request::CurrentCycle(scope));
            }
            self.notice = "Choose a project to see its current cycle.".into();
            return None;
        }
        self.query.clear();
        self.filters = Filters::default();
        self.mine = matches!(preset, Preset::Mine);
        match preset {
            Preset::Blocked => self.filters.state = "Blocked".into(),
            Preset::Unscheduled => self.filters.due = "none".into(),
            _ => {}
        }
        self.reload()
    }

    pub(super) fn remember(&mut self, issue: &Issue) {
        self.recent
            .retain(|hit| !matches!(hit, SearchHit::Issue(previous) if previous.id == issue.id));
        let mut brief = issue.clone();
        brief.description = None;
        brief.description_html = None;
        brief.rich_text = RichText::default();
        self.recent.insert(0, SearchHit::Issue(Box::new(brief)));
        self.recent.truncate(8);
    }

    pub(super) fn start_search(&mut self) {
        if self.workspace.is_none() {
            self.notice = "Choose a workspace first.".into();
            return;
        }
        let mut rows = self.recent.clone();
        rows.extend(
            self.projects
                .iter()
                .take(12)
                .cloned()
                .map(SearchHit::Project),
        );
        self.nav_focus = false;
        self.search = Some(Search::new(rows));
    }

    pub(super) fn search_key(&mut self, event: KeyEvent) -> Option<Request> {
        let search = self.search.as_mut()?;
        match event.code {
            KeyCode::Esc => self.search = None,
            KeyCode::Up => walk(&mut search.cursor, search.hits.len(), -1),
            KeyCode::Down => walk(&mut search.cursor, search.hits.len(), 1),
            KeyCode::PageUp => walk(&mut search.cursor, search.hits.len(), -8),
            KeyCode::PageDown => walk(&mut search.cursor, search.hits.len(), 8),
            KeyCode::Backspace => {
                search.query.pop();
            }
            KeyCode::Char(ch) if text_key(event) => search.query.push(ch),
            KeyCode::Enter => {
                let query = search.query.trim();
                if query.is_empty() && search.submitted.as_deref() != Some("") {
                    self.start_search();
                } else if search.submitted.as_deref() != Some(query) {
                    let query = query.to_owned();
                    let workspace = self.workspace.clone()?;
                    search.submitted = Some(query.clone());
                    search.results(Vec::new());
                    return Some(Request::Search(workspace, query));
                } else {
                    return self.open_search_hit();
                }
            }
            _ => {}
        }
        None
    }

    pub(super) fn open_search_hit(&mut self) -> Option<Request> {
        let search = self.search.as_ref()?;
        let hit = search.hits.get(search.cursor.selected()?)?.clone();
        self.search = None;
        self.picker = None;
        self.output = None;
        match hit {
            SearchHit::Issue(issue) => Some(Request::Detail(self.issue_scope(&issue)?, issue.id)),
            SearchHit::Project(project) => self.select_project(project),
        }
    }

    fn form_scope(&self) -> Option<Scope> {
        if let Some(FormPurpose::Apply(action)) = self.form.as_ref().map(|form| &form.purpose) {
            if action.selected_issue {
                return self.issue_scope(self.current_issue()?);
            }
        }
        self.scope.clone().or_else(|| {
            Some(Scope {
                workspace: self.workspace.clone()?,
                project: self.projects.first()?.clone(),
            })
        })
    }

    pub(super) fn form_choices(&mut self) -> Option<Request> {
        let form = self.form.as_ref()?;
        if form.confirming {
            return None;
        }
        let kind = match &form.purpose {
            FormPurpose::Apply(action) => {
                let field = action.fields.get(form.focus)?;
                match (field.flag, action.command.first().copied()) {
                    (Some("--assignee" | "--lead"), _) => {
                        (ChoiceKind::Members, field.flag == Some("--assignee"))
                    }
                    (Some("--label"), _) => (ChoiceKind::Labels, true),
                    (Some("--state"), _) => (ChoiceKind::States, false),
                    (Some("--to-project"), _) => (ChoiceKind::Projects, false),
                    (Some("--parent"), _) => (ChoiceKind::Issues, false),
                    (Some("--cycle"), _) => (ChoiceKind::Cycles, false),
                    (Some("--module"), _) => (ChoiceKind::Modules, false),
                    (None, Some("cycle")) if field.label == "Cycle name or UUID" => {
                        (ChoiceKind::Cycles, false)
                    }
                    (None, Some("module")) if field.label == "Module name or UUID" => {
                        (ChoiceKind::Modules, false)
                    }
                    (None, Some("label")) if field.label == "Label name or UUID" => {
                        (ChoiceKind::Labels, false)
                    }
                    _ => return None,
                }
            }
            FormPurpose::Filters => match (form.focus, self.workspace_wide) {
                (0, _) => (ChoiceKind::Members, false),
                (1, false) => (ChoiceKind::Labels, false),
                (4, false) => (ChoiceKind::States, false),
                (6, false) => (ChoiceKind::Cycles, false),
                (7, false) => (ChoiceKind::Modules, false),
                _ => return None,
            },
            FormPurpose::BatchEdit => match form.focus {
                0 if self.marked_project().is_some() => (ChoiceKind::States, false),
                2 => (ChoiceKind::Members, true),
                3 if self.marked_project().is_some() => (ChoiceKind::Labels, true),
                _ => return None,
            },
            _ => return None,
        };
        let scope =
            if matches!(form.purpose, FormPurpose::BatchEdit) && kind.0 != ChoiceKind::Members {
                Scope {
                    workspace: self.workspace.clone()?,
                    project: self.marked_project()?.clone(),
                }
            } else {
                self.form_scope()?
            };
        Some(Request::Choices(scope, kind.0, ChoiceTarget::Form, kind.1))
    }

    fn marked_project(&self) -> Option<&Project> {
        let project = &self.marked.values().next()?.0;
        self.marked
            .values()
            .all(|(other, _, _)| other.id == project.id)
            .then_some(project)
    }

    pub(super) fn receive_choices(
        &mut self,
        kind: ChoiceKind,
        target: ChoiceTarget,
        multiple: bool,
        rows: Vec<Choice>,
    ) {
        let title = match kind {
            ChoiceKind::Members if target == ChoiceTarget::Mention => "Mention a workspace member",
            ChoiceKind::Members => "Choose assignees",
            ChoiceKind::Labels => "Choose labels",
            ChoiceKind::States => "Choose a state",
            ChoiceKind::Projects => "Choose a destination project",
            ChoiceKind::Cycles => "Choose a cycle",
            ChoiceKind::Modules => "Choose a module",
            ChoiceKind::Issues => "Choose a parent work item",
        };
        let selected = if multiple {
            self.form
                .as_ref()
                .and_then(|form| form.values.get(form.focus))
                .map(|value| {
                    value
                        .split(',')
                        .map(str::trim)
                        .filter(|id| rows.iter().any(|row| row.id == *id))
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default()
        } else {
            Default::default()
        };
        self.choices = Some(ChoicePicker {
            title,
            target,
            multiple,
            cursor: first_result(rows.len()),
            rows,
            query: String::new(),
            selected,
        });
    }

    pub(super) fn choice_key(&mut self, event: KeyEvent) -> Option<Request> {
        let picker = self.choices.as_mut()?;
        let count = picker.visible().count();
        let current = picker
            .cursor
            .selected()
            .and_then(|index| picker.visible().nth(index))
            .cloned();
        match event.code {
            KeyCode::Esc => self.choices = None,
            KeyCode::Up => walk(&mut picker.cursor, count, -1),
            KeyCode::Down => walk(&mut picker.cursor, count, 1),
            KeyCode::Backspace => {
                picker.query.pop();
                picker.cursor = first_result(picker.visible().count());
            }
            KeyCode::Tab if picker.multiple => {
                let choice = current?;
                if !picker.selected.remove(&choice.id) {
                    picker.selected.insert(choice.id);
                }
            }
            KeyCode::Char(ch) if text_key(event) => {
                picker.query.push(ch);
                picker.cursor = first_result(picker.visible().count());
            }
            KeyCode::Enter => {
                if picker.target == ChoiceTarget::Mention {
                    self.editor.as_mut()?.mention(&current?);
                } else {
                    let form = self.form.as_mut()?;
                    let field = form.values.get_mut(form.focus)?;
                    *field = if picker.multiple && !picker.selected.is_empty() {
                        picker
                            .selected
                            .iter()
                            .cloned()
                            .collect::<Vec<_>>()
                            .join(",")
                    } else {
                        current?.id
                    };
                }
                self.choices = None;
            }
            _ => {}
        }
        None
    }

    pub(super) fn start_editor(&mut self, loaded: Option<&Issue>) -> Option<Request> {
        let form = self.form.as_ref()?;
        let FormPurpose::Apply(action) = form.purpose else {
            return None;
        };
        let field = action.fields.get(form.focus)?;
        let Some(flag @ ("--description-markdown" | "--message" | "--content")) = field.flag else {
            return None;
        };
        if form.confirming {
            return None;
        }
        let scope = self.form_scope()?;
        let issue = action
            .selected_issue
            .then(|| self.current_issue())
            .flatten();
        let key = serde_json::json!([
            self.account,
            scope.workspace,
            scope.project.id,
            issue.map(|issue| &issue.id),
            action.title,
            flag,
            if action.effect == Effect::Comments || action.command == ["issue", "create"] {
                form.values.first()
            } else {
                None
            },
        ])
        .to_string();
        let mode = match flag {
            "--description-markdown" if form.description_html => EditMode::Html,
            "--description-markdown" => EditMode::Markdown,
            _ => EditMode::Text,
        };
        let mut draft = Draft {
            source: form.values[form.focus].clone(),
            mode,
        };
        if !form.description_edited && draft.source.is_empty() {
            if let Some(saved) = self.preferences.drafts.get(&key) {
                draft = saved.clone();
            } else if flag == "--description-markdown" && action.command == ["issue", "update"] {
                let Some(detail) = loaded.or(self.detail.as_ref()) else {
                    return Some(Request::EditorIssue(scope, issue?.id.clone()));
                };
                if let Some(html) = &detail.description_html {
                    draft.source.clone_from(html);
                    draft.mode = EditMode::Html;
                } else if let Some(text) = &detail.description {
                    draft.source.clone_from(text);
                }
            }
        }
        self.editor = Some(Editor::new(field.label, key, draft));
        None
    }

    pub fn paste(&mut self, input: &str) {
        if self.busy.is_some() {
            return;
        }
        let clean_line = || {
            input
                .chars()
                .filter(|ch| !ch.is_control())
                .collect::<String>()
        };
        if let Some(picker) = &mut self.choices {
            picker.query.push_str(&clean_line());
            picker.cursor = first_result(picker.visible().count());
        } else if let Some(editor) = &mut self.editor {
            if editor.preview.is_none() {
                editor.insert(input);
            }
        } else if let Some(search) = &mut self.search {
            search.query.push_str(&clean_line());
        } else if let Some(form) = &mut self.form {
            if !form.confirming {
                if let Some(value) = form.values.get_mut(form.focus) {
                    value.push_str(&clean_line());
                }
            }
        } else if self.editing.is_some() {
            self.query.push_str(&clean_line());
            self.refilter(None);
        } else if let Some(query) = &mut self.action_query {
            query.push_str(&clean_line());
            self.reset_action_selection();
        }
    }

    pub(super) fn editor_key(&mut self, event: KeyEvent) -> Option<Request> {
        let scope = self.form_scope();
        let issue = self.current_issue().map(|issue| issue.id.clone());
        let form = self.form.as_mut()?;
        let editor = self.editor.as_mut()?;
        let ctrl = event.modifiers == KeyModifiers::CONTROL;
        let preview = ctrl && event.code == KeyCode::Char('p');
        match event.code {
            key if editor.preview.is_some() && (key == KeyCode::Esc || preview) => {
                editor.preview = None;
                editor.scroll = 0;
            }
            KeyCode::Esc | KeyCode::Char('s') if event.code == KeyCode::Esc || ctrl => {
                let editor = self.editor.take()?;
                if ctrl {
                    form.submitted_draft = Some((editor.key.clone(), editor.draft.clone()));
                    form.values[form.focus].clone_from(&editor.draft.source);
                    if let FormPurpose::Apply(action) = form.purpose {
                        if action.fields[form.focus].flag == Some("--description-markdown") {
                            form.description_html = editor.draft.mode == EditMode::Html;
                            form.description_edited = true;
                        }
                    }
                }
                self.preferences.drafts.insert(editor.key, editor.draft);
                self.notice = match self.preferences.save() {
                    Ok(()) if ctrl => "Draft copied into the form. Enter submits it.".into(),
                    Ok(()) => "Draft saved locally.".into(),
                    Err(error) => format!("Could not save draft locally: {error}"),
                };
            }
            KeyCode::Char('p') if preview => {
                let issue = issue.filter(|_| matches!(form.purpose, FormPurpose::Apply(action) if action.command == ["issue", "update"]));
                return Some(Request::PreviewDescription(DescriptionPreview {
                    scope: scope?,
                    issue,
                    draft: editor.draft.clone(),
                }));
            }
            _ if editor.preview.is_some() => {
                editor.scroll = scroll_offset(editor.scroll, event.code)
            }
            KeyCode::Char('t') if ctrl && editor.draft.mode != EditMode::Text => {
                editor.draft.mode = if editor.draft.mode == EditMode::Html {
                    EditMode::Markdown
                } else {
                    EditMode::Html
                };
                self.notice = "Preview to check the source in the new format.".into();
            }
            KeyCode::Char('@')
                if editor.draft.mode == EditMode::Html
                    && editor.can_mention()
                    && text_key(event) =>
            {
                return Some(Request::Choices(
                    scope?,
                    ChoiceKind::Members,
                    ChoiceTarget::Mention,
                    false,
                ));
            }
            _ => editor.input(event),
        }
        None
    }

    pub(super) fn form_preview(&mut self) -> Option<Request> {
        let form = self.form.as_ref()?;
        match form.purpose {
            FormPurpose::BatchEdit | FormPurpose::Import => {
                let values = form.values.clone();
                let form = self.form.take()?;
                let request = self.batch_request(&form, &values);
                self.form = Some(form);
                request
            }
            FormPurpose::Apply(action)
                if matches!(
                    action.command,
                    ["issue", "create" | "update" | "delete" | "move"]
                        | ["issue", "move", "--copy"]
                        | ["comment", "add" | "update" | "delete"]
                        | ["project", "create" | "update"]
                ) =>
            {
                let (scope, invocation) = self.invocation(
                    action,
                    form.values.clone(),
                    form.description_html,
                    form.description_edited,
                )?;
                if let Err(error) = invocation.args() {
                    self.notice = error;
                    return None;
                }
                Some(Request::PreviewAction(scope, invocation))
            }
            _ => None,
        }
    }

    pub(super) fn toggle_mark(&mut self) {
        let Some(issue) = self.selected_issue() else {
            return;
        };
        let Some(scope) = self.issue_scope(issue) else {
            return;
        };
        let (id, label) = (issue.id.clone(), issue.identifier.clone());
        if self.marked.remove(&id).is_none() {
            self.marked.insert(id.clone(), (scope.project, id, label));
        }
    }

    pub(super) fn start_batch(&mut self) {
        if self.marked.is_empty() {
            self.notice = "Mark work items with Space first.".into();
        } else {
            self.start_form(
                "Batch edit marked work items",
                vec![
                    "State (name in each project)",
                    "Priority",
                    "Assignees (comma-separated)",
                    "Labels (comma-separated)",
                    "Due date (YYYY-MM-DD or none)",
                    "Start date (YYYY-MM-DD or none)",
                ],
                vec![String::new(); 6],
                FormPurpose::BatchEdit,
            );
        }
    }

    pub(super) fn batch_request(&mut self, form: &Form, values: &[String]) -> Option<Request> {
        match form.purpose {
            FormPurpose::Import if !values[0].trim().is_empty() => Some(Request::ImportBatch(
                self.scope.clone()?,
                values[0].trim().into(),
            )),
            FormPurpose::Import => {
                self.notice = "Enter the path to a JSON or YAML file.".into();
                None
            }
            FormPurpose::BatchEdit => {
                let targets = self.marked.values().cloned().collect::<Vec<_>>();
                match Batch::edits(self.workspace.clone()?, &targets, values) {
                    Ok(batch) => Some(Request::EditBatch(batch, false)),
                    Err(error) => {
                        self.notice = error;
                        None
                    }
                }
            }
            _ => None,
        }
    }

    pub(super) fn review_key(&mut self, key: KeyCode) -> Option<Request> {
        let review = self.review.as_mut()?;
        match key {
            KeyCode::Esc => self.review = None,
            KeyCode::Enter if review.applicable && !self.read_only => {
                return Some(Request::EditBatch(self.review.take()?.batch, true));
            }
            _ => review.scroll = scroll_offset(review.scroll, key),
        }
        None
    }
}

fn scroll_offset(scroll: u16, key: KeyCode) -> u16 {
    match key {
        KeyCode::Up | KeyCode::Char('k') => scroll.saturating_sub(1),
        KeyCode::Down | KeyCode::Char('j') => scroll.saturating_add(1),
        KeyCode::PageUp => scroll.saturating_sub(10),
        KeyCode::PageDown => scroll.saturating_add(10),
        KeyCode::Home => 0,
        _ => scroll,
    }
}
