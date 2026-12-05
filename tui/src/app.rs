use crate::{
    actions::{Action, Effect, Invocation, ACTIONS, SUB_ITEM, TICKET_ACTIONS},
    backend::{Account, ActionScope, Issue, Project, Request, Response, Scope, State, Workspace},
    preferences::{Filters, Preferences, Preset, Sort, View},
    rich_text::Link,
    theme::Theme,
    workflow::{BatchReview, ChoicePicker, Draft, Editor, Search, SearchHit},
    zoom::Zoom,
};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::widgets::ListState;
use serde_json::Value;
use std::{collections::BTreeMap, time::Instant};

#[path = "app_workflow.rs"]
mod workflow_state;

pub enum Picker {
    Presets,
    Sort,
    Projects(Vec<Project>),
    Workspaces(Vec<Workspace>),
    Accounts(Vec<Account>),
    TicketLinks(Vec<Link>),
    States {
        issue_id: String,
        states: Vec<State>,
    },
    Actions(Vec<Action>),
    Themes(Vec<&'static str>),
    Views,
}

pub enum NavTarget {
    Heading,
    New,
    Workspaces,
    Projects,
    WorkspaceIssues,
    WorkItems,
    Views,
    Resources(&'static str),
    Project(Project),
}

pub struct NavRow {
    pub label: String,
    pub target: NavTarget,
    pub active: bool,
    pub indent: u8,
}

pub struct BoardColumn<'a> {
    pub name: &'a str,
    pub group: Option<&'a str>,
    pub rows: Vec<usize>,
}

pub enum FormPurpose {
    Filters,
    SaveView,
    BatchEdit,
    Import,
    Apply(Action),
}

pub struct Form {
    pub title: &'static str,
    pub fields: Vec<&'static str>,
    pub values: Vec<String>,
    pub focus: usize,
    pub confirming: bool,
    pub description_html: bool,
    pub description_edited: bool,
    pub submitted_draft: Option<(String, Draft)>,
    purpose: FormPurpose,
}

pub struct Output {
    pub title: String,
    pub text: String,
}

struct Timer {
    label: String,
    started: Instant,
}

#[derive(Default)]
pub struct TimeLog {
    active: Option<Timer>,
    history: Vec<(String, u64)>,
}

pub struct App {
    pub account: Option<String>,
    pub workspace: Option<String>,
    pub scope: Option<Scope>,
    pub mine: bool,
    pub workspace_wide: bool,
    pub board: bool,
    pub zoom: Zoom,
    pub scaled_text: bool,
    pub table: bool,
    pub sort: Sort,
    pub search: Option<Search>,
    pub choices: Option<ChoicePicker>,
    pub editor: Option<Editor>,
    pub review: Option<BatchReview>,
    pub action_preview: Option<Output>,
    pub move_confirmation: Option<(ActionScope, Invocation)>,
    pending_action: Option<Form>,
    resume_batch: Option<Form>,
    pub marked: BTreeMap<String, (Project, String, String)>,
    recent: Vec<SearchHit>,
    pub projects: Vec<Project>,
    pub states: Vec<State>,
    board_lane: Option<String>,
    pub nav_focus: bool,
    pub nav_cursor: ListState,
    pub issues: Vec<Issue>,
    pub visible: Vec<usize>,
    pub selection: ListState,
    pub detail: Option<Issue>,
    pub detail_scroll: u16,
    pub detail_expanded: bool,
    pub output: Option<Output>,
    pub picker: Option<Picker>,
    pub choice: ListState,
    pub form: Option<Form>,
    pub query: String,
    pub filters: Filters,
    editing: Option<String>,
    pub action_query: Option<String>,
    after_reload: Option<String>,
    pub notice: String,
    pub busy: Option<&'static str>,
    pub read_only: bool,
    pub demo: bool,
    pub quit: bool,
    pub theme: Theme,
    pub preferences: Preferences,
    time: TimeLog,
}

impl App {
    pub fn new(read_only: bool, demo: bool, board: bool, theme: Option<Theme>) -> Self {
        let preferences = Preferences::load();
        Self {
            account: None,
            workspace: None,
            scope: None,
            mine: !(demo && board),
            workspace_wide: false,
            board,
            zoom: Zoom::default(),
            scaled_text: false,
            table: false,
            sort: Sort::default(),
            search: None,
            choices: None,
            editor: None,
            review: None,
            action_preview: None,
            move_confirmation: None,
            pending_action: None,
            resume_batch: None,
            marked: BTreeMap::new(),
            recent: Vec::new(),
            projects: Vec::new(),
            states: Vec::new(),
            board_lane: None,
            nav_focus: false,
            nav_cursor: ListState::default(),
            issues: Vec::new(),
            visible: Vec::new(),
            selection: ListState::default(),
            detail: None,
            detail_scroll: 0,
            detail_expanded: false,
            output: None,
            picker: None,
            choice: ListState::default(),
            form: None,
            query: String::new(),
            filters: Filters::default(),
            editing: None,
            action_query: None,
            after_reload: None,
            notice: String::new(),
            busy: None,
            read_only,
            demo,
            quit: false,
            theme: theme
                .or_else(|| Theme::parse(&preferences.theme))
                .unwrap_or_default(),
            preferences,
            time: TimeLog::default(),
        }
    }

    pub fn searching(&self) -> bool {
        self.editing.is_some()
    }

    pub fn selected_issue(&self) -> Option<&Issue> {
        self.selection
            .selected()
            .and_then(|row| self.visible.get(row))
            .map(|&index| &self.issues[index])
    }

    fn current_issue(&self) -> Option<&Issue> {
        self.detail.as_ref().or_else(|| self.selected_issue())
    }

    fn issue_scope(&self, issue: &Issue) -> Option<Scope> {
        if let Some(id) = &issue.project_id {
            return Some(Scope {
                workspace: self.workspace.clone()?,
                project: self
                    .projects
                    .iter()
                    .find(|project| &project.id == id)
                    .cloned()
                    .unwrap_or_else(|| Project {
                        id: id.clone(),
                        identifier: None,
                        name: None,
                    }),
            });
        }
        self.scope.clone()
    }

    pub fn columns(&self) -> Vec<BoardColumn<'_>> {
        let mut columns = self
            .states
            .iter()
            .map(|state| BoardColumn {
                name: &state.name,
                group: state.group.as_deref(),
                rows: Vec::new(),
            })
            .collect::<Vec<_>>();
        columns.sort_by_key(|column| match column.group {
            Some("backlog") => 0,
            Some("unstarted") => 1,
            Some("started") => 2,
            Some("completed") => 3,
            Some("cancelled") => 4,
            _ => 5,
        });
        for (row, &index) in self.visible.iter().enumerate() {
            let state = self.issues[index].state.as_str();
            if let Some(column) = columns.iter_mut().find(|column| column.name == state) {
                column.rows.push(row);
            } else {
                columns.push(BoardColumn {
                    name: state,
                    group: None,
                    rows: vec![row],
                });
            }
        }
        columns
    }

    pub fn active_column(&self, columns: &[BoardColumn<'_>]) -> usize {
        let selected = self.selection.selected();
        columns
            .iter()
            .position(|column| {
                selected.is_some_and(|row| column.rows.contains(&row))
                    || (selected.is_none() && self.board_lane.as_deref() == Some(column.name))
            })
            .unwrap_or(0)
    }

    pub fn nav_rows(&self) -> Vec<NavRow> {
        let row = |label: &str, target, active, indent| NavRow {
            label: label.to_owned(),
            target,
            active,
            indent,
        };
        let mut rows = vec![];
        if !self.read_only && self.scope.is_some() {
            rows.push(row("+ New work item", NavTarget::New, false, 0));
        }
        rows.extend([
            row("Workspace", NavTarget::Heading, false, 0),
            row("Projects", NavTarget::Projects, false, 0),
            row(
                "Work items",
                NavTarget::WorkspaceIssues,
                self.workspace_wide,
                0,
            ),
            row("Views", NavTarget::Views, false, 0),
            row("Switch workspace", NavTarget::Workspaces, false, 0),
            row("Projects", NavTarget::Heading, false, 0),
        ]);
        for project in &self.projects {
            let active = self
                .scope
                .as_ref()
                .is_some_and(|scope| scope.project.id == project.id);
            rows.push(row(
                project.name.as_deref().unwrap_or_else(|| project.label()),
                NavTarget::Project(project.clone()),
                active && !self.workspace_wide,
                0,
            ));
            if active {
                rows.extend([
                    row(
                        "Work Items",
                        NavTarget::WorkItems,
                        !self.workspace_wide && self.output.is_none(),
                        1,
                    ),
                    row(
                        "Cycles",
                        NavTarget::Resources("List cycles"),
                        self.output
                            .as_ref()
                            .is_some_and(|output| output.title == "Cycles"),
                        1,
                    ),
                    row(
                        "Modules",
                        NavTarget::Resources("List modules"),
                        self.output
                            .as_ref()
                            .is_some_and(|output| output.title == "Modules"),
                        1,
                    ),
                    row("Views", NavTarget::Views, false, 1),
                    row(
                        "Pages",
                        NavTarget::Resources("List project pages"),
                        self.output
                            .as_ref()
                            .is_some_and(|output| output.title == "Pages"),
                        1,
                    ),
                    row(
                        "Labels",
                        NavTarget::Resources("List labels"),
                        self.output
                            .as_ref()
                            .is_some_and(|output| output.title == "Labels"),
                        1,
                    ),
                ]);
            }
        }
        rows
    }

    fn nav_key(&mut self, key: KeyCode) -> Option<Request> {
        if matches!(key, KeyCode::Esc | KeyCode::Right) {
            self.nav_focus = false;
            return None;
        }
        let rows = self.nav_rows();
        let current = self.nav_cursor.selected().unwrap_or(0);
        let is_entry = |index: &usize| !matches!(rows[*index].target, NavTarget::Heading);
        let next = match key {
            KeyCode::Up | KeyCode::Char('k') => (0..current).rev().find(is_entry),
            KeyCode::Down | KeyCode::Char('j') => (current + 1..rows.len()).find(is_entry),
            KeyCode::Home => (0..rows.len()).find(is_entry),
            KeyCode::End => (0..rows.len()).rev().find(is_entry),
            _ => None,
        };
        if let Some(next) = next {
            self.nav_cursor.select(Some(next));
        }
        if key != KeyCode::Enter {
            return None;
        }
        let entry = rows.into_iter().nth(current)?;
        self.nav_focus = false;
        match entry.target {
            NavTarget::New => self.new_issue(),
            NavTarget::Workspaces => Some(Request::Workspaces),
            NavTarget::Projects => self.workspace.clone().map(Request::Projects),
            NavTarget::WorkspaceIssues => {
                self.output = None;
                self.detail = None;
                self.workspace_wide = true;
                self.clear_scoped_filters();
                self.reload()
            }
            NavTarget::WorkItems => {
                self.output = None;
                self.detail = None;
                if self.workspace_wide {
                    self.workspace_wide = false;
                    self.reload()
                } else {
                    None
                }
            }
            NavTarget::Views => {
                self.open_picker(Picker::Views, 0);
                None
            }
            NavTarget::Resources(title) => {
                let action = ACTIONS.iter().find(|action| action.title == title)?;
                self.detail = None;
                self.invoke(*action, Vec::new(), false, false)
            }
            NavTarget::Project(project) => self.select_project(project),
            NavTarget::Heading => None,
        }
    }

    fn new_issue(&mut self) -> Option<Request> {
        if self.read_only || self.scope.is_none() {
            return None;
        }
        let action = *ACTIONS
            .iter()
            .find(|action| action.command == ["issue", "create"])?;
        let columns = self.columns();
        let state = if self.board && !self.workspace_wide {
            columns
                .get(self.active_column(&columns))
                .map(|column| column.name.to_owned())
        } else {
            None
        };
        let values = action
            .fields
            .iter()
            .map(|field| match field.flag {
                Some("--state") => state.clone().unwrap_or_default(),
                Some("--assignee") if self.mine => "me".to_owned(),
                _ => String::new(),
            })
            .collect();
        self.start_form(
            "New work item",
            action.fields.iter().map(|field| field.label).collect(),
            values,
            FormPurpose::Apply(action),
        );
        None
    }

    fn refilter(&mut self, selected_id: Option<&str>) {
        let query = self.query.to_lowercase();
        self.visible = self
            .issues
            .iter()
            .enumerate()
            .filter_map(|(index, issue)| {
                (query.is_empty()
                    || issue.identifier.to_lowercase().contains(&query)
                    || issue.title.to_lowercase().contains(&query))
                .then_some(index)
            })
            .collect();

        match self.sort {
            Sort::Original => {}
            Sort::Due => self
                .visible
                .sort_by_key(|&index| self.issues[index].due.as_deref().unwrap_or("9999")),
            Sort::Priority => {
                self.visible
                    .sort_by_key(|&index| match self.issues[index].priority.as_deref() {
                        Some("urgent") => 0,
                        Some("high") => 1,
                        Some("medium") => 2,
                        Some("low") => 3,
                        _ => 4,
                    })
            }
            Sort::Updated => self.visible.sort_by_key(|&index| {
                std::cmp::Reverse(self.issues[index].updated_at.as_deref().unwrap_or(""))
            }),
            Sort::Identifier => self.visible.sort_by_key(|&index| {
                let key = self.issues[index].identifier.as_str();
                key.rsplit_once('-').map_or((key, 0), |(prefix, number)| {
                    (prefix, number.parse::<u64>().unwrap_or_default())
                })
            }),
        }
        let selected = selected_id.and_then(|id| {
            self.visible
                .iter()
                .position(|&index| self.issues[index].id == id)
        });
        if let Some(selected) = selected.or_else(|| (!self.visible.is_empty()).then_some(0)) {
            self.selection.select(Some(selected));
        } else {
            self.selection = ListState::default();
        }
    }

    fn issue_request(&self) -> Option<Request> {
        let project = if self.workspace_wide {
            None
        } else {
            Some(self.scope.as_ref()?.project.clone())
        };
        Some(Request::Issues {
            workspace: self.workspace.clone()?,
            project,
            mine: self.mine,
            filters: self.filters.clone(),
        })
    }

    fn reload(&mut self) -> Option<Request> {
        self.issues.clear();
        self.states.clear();
        self.refilter(None);
        self.issue_request()
    }

    fn select_project(&mut self, project: Project) -> Option<Request> {
        self.scope = Some(Scope {
            workspace: self.workspace.clone()?,
            project,
        });
        self.workspace_wide = false;
        self.board_lane = None;
        self.clear_scoped_filters();
        self.marked.clear();
        self.detail = None;
        self.output = None;
        self.query.clear();
        self.reload()
    }

    fn open_picker(&mut self, picker: Picker, current: usize) {
        self.choice =
            ListState::default().with_selected((self.picker_len(&picker) > 0).then_some(current));
        self.picker = Some(picker);
    }

    pub fn picker_len(&self, picker: &Picker) -> usize {
        match picker {
            Picker::Projects(rows) => rows.len(),
            Picker::Workspaces(rows) => rows.len(),
            Picker::Accounts(rows) => rows.len(),
            Picker::TicketLinks(rows) => rows.len(),
            Picker::States { states, .. } => states.len(),
            Picker::Actions(rows) => self.action_rows(rows).count(),
            Picker::Themes(rows) => rows.len(),
            Picker::Views => self.preferences.views.len(),
            Picker::Sort => Sort::ITEMS.len(),
            Picker::Presets => Preset::ITEMS.len(),
        }
    }

    fn reset_action_selection(&mut self) {
        let count = self
            .picker
            .as_ref()
            .map_or(0, |picker| self.picker_len(picker));
        self.choice = crate::workflow::first_result(count);
    }

    pub fn action_rows<'a>(&'a self, rows: &'a [Action]) -> impl Iterator<Item = &'a Action> {
        let query = self
            .action_query
            .as_deref()
            .unwrap_or("")
            .trim()
            .to_lowercase();
        rows.iter()
            .filter(move |action| action.title.to_lowercase().contains(&query))
    }

    pub fn complete(&mut self, response: Result<Response, String>) -> Option<Request> {
        self.busy = None;
        self.notice.clear();
        match response {
            Ok(Response::Context {
                account,
                workspace,
                project,
                projects,
            }) => {
                self.account = account;
                self.workspace = workspace;
                self.projects = projects;
                return match project {
                    Some(project) => {
                        let found = self
                            .projects
                            .iter()
                            .find(|row| row.id == project.id)
                            .cloned()
                            .unwrap_or(project);
                        self.select_project(found)
                    }
                    None if !self.projects.is_empty() => {
                        self.open_picker(Picker::Projects(self.projects.clone()), 0);
                        None
                    }
                    None => Some(
                        self.workspace
                            .clone()
                            .map_or(Request::Workspaces, Request::Projects),
                    ),
                };
            }
            Ok(Response::ViewProjects(projects, mut view)) => {
                if let Some(saved) = &view.project {
                    view.project = projects.iter().find(|row| row.id == saved.id).cloned();
                    if view.project.is_none() && !view.workspace_wide {
                        self.notice = "The saved project is unavailable in this workspace.".into();
                        return None;
                    }
                }
                self.projects = projects;
                self.recent.clear();
                return self.restore_view(*view);
            }
            Ok(Response::Projects(projects)) => {
                let current = self.scope.as_ref().and_then(|scope| {
                    projects
                        .iter()
                        .position(|project| project.id == scope.project.id)
                });
                self.projects = projects;
                self.open_picker(
                    Picker::Projects(self.projects.clone()),
                    current.unwrap_or(0),
                );
            }
            Ok(Response::Workspaces(rows)) => {
                let current = rows
                    .iter()
                    .position(|row| Some(&row.slug) == self.workspace.as_ref())
                    .unwrap_or(0);
                self.open_picker(Picker::Workspaces(rows), current);
            }
            Ok(Response::Accounts(rows)) => self.open_picker(Picker::Accounts(rows), 0),
            Ok(Response::AccountChanged) => {
                self.recent.clear();
                self.marked.clear();
                self.account = None;
                self.workspace = None;
                self.scope = None;
                self.projects.clear();
                self.detail = None;
                self.output = None;
                self.workspace_wide = false;
                self.reload();
                return Some(Request::Context);
            }
            Ok(Response::Issues { issues, states }) => {
                let selected = self.selected_issue().map(|issue| issue.id.clone());
                self.issues = issues;
                self.states = states;
                self.refilter(selected.as_deref());
                if let Some(feedback) = self.after_reload.take() {
                    self.notice = feedback;
                }
            }
            Ok(Response::EditorIssue(issue)) => return self.start_editor(Some(&issue)),
            Ok(Response::Detail(mut issue)) => {
                self.replace_issue(&mut issue);
                self.remember(&issue);
                self.detail = Some(issue);
                self.detail_scroll = 0;
            }
            Ok(Response::States(states)) => {
                if let Some(issue) = self.current_issue() {
                    let issue_id = issue.id.clone();
                    let current = states
                        .iter()
                        .position(|state| Some(&state.id) == issue.state_id.as_ref());
                    self.open_picker(Picker::States { issue_id, states }, current.unwrap_or(0));
                }
            }
            Ok(Response::LinkOpened) => self.notice = "Sent link to the default browser.".into(),
            Ok(Response::Change(mut issue, feedback)) => {
                self.replace_issue(&mut issue);
                if self.detail.is_some() {
                    self.detail = Some(issue);
                }
                self.notice = feedback;
            }
            Ok(Response::Action {
                title,
                result,
                effect,
                updated,
                warning,
            }) => {
                self.finish_action();
                if let Some(warning) = warning {
                    self.append_notice(&warning);
                }
                if effect == Effect::Refresh {
                    let feedback = result["source"]
                        .as_str()
                        .zip(result["result"].as_str())
                        .map_or_else(
                            || format!("{title} completed."),
                            |(from, to)| format!("{title} completed. {from} → {to}"),
                        );
                    self.append_notice(&feedback);
                    self.after_reload = Some(std::mem::take(&mut self.notice));
                    if let Some(mut updated) = updated {
                        self.replace_issue(&mut updated);
                        if self.detail.is_some() {
                            self.detail = Some(*updated);
                        }
                    }
                    if matches!(title.as_str(), "Delete issue" | "Move issue to project") {
                        if let Some(id) = self.current_issue().map(|issue| issue.id.clone()) {
                            self.recent.retain(
                                |hit| !matches!(hit, SearchHit::Issue(issue) if issue.id == id),
                            );
                            self.marked.remove(&id);
                        }
                        self.detail = None;
                    }
                    self.output = None;
                    return self.issue_request();
                }
                let title = match title.as_str() {
                    "List cycles" => "Cycles".into(),
                    "List modules" => "Modules".into(),
                    "List project pages" => "Pages".into(),
                    "List labels" => "Labels".into(),
                    _ => title,
                };
                self.show(title, format_result(&result));
            }
            Ok(Response::CurrentCycle(cycle)) => {
                if let Some(cycle) = cycle {
                    self.query.clear();
                    self.mine = false;
                    self.filters = Filters {
                        cycle,
                        ..Filters::default()
                    };
                    return self.reload();
                }
                self.notice = "No active cycle found in this project.".into();
            }
            Ok(Response::Search(hits)) => {
                if let Some(search) = &mut self.search {
                    search.results(hits);
                    if std::mem::take(&mut search.open_when_ready) {
                        return self.open_search_hit();
                    }
                }
            }
            Ok(Response::Choices(kind, target, multiple, rows)) => {
                self.receive_choices(kind, target, multiple, rows)
            }
            Ok(Response::DescriptionPreview(preview)) => {
                if let Some(editor) = &mut self.editor {
                    editor.preview = Some(preview);
                    editor.scroll = 0;
                }
            }
            Ok(Response::ActionPreview(value, move_confirmation)) => {
                let mut text = format_result(&value);
                let title = if move_confirmation.is_some() {
                    let source = value["context"]["source"]
                        .as_str()
                        .unwrap_or("Selected ticket");
                    let target = value["context"]["targetProject"]
                        .as_str()
                        .unwrap_or("target project");
                    text = format!(
                        "{source} → {target}\n\nPlane creates a new ticket and deletes the original. The new ticket keeps the title, description, priority and dates. The CLI maps the state to the target project.\n\nComments, attachments, links, relations, labels and assignees are left behind. The original is then deleted.\n\n{text}"
                    );
                    "Review move"
                } else {
                    "CLI dry run"
                };
                self.move_confirmation = move_confirmation;
                self.action_preview = Some(Output {
                    title: title.into(),
                    text,
                });
                self.detail_scroll = 0;
            }
            Ok(Response::ProjectChanged(project, message)) => {
                self.finish_action();
                self.append_notice(&message);
                self.after_reload = Some(std::mem::take(&mut self.notice));
                if let Some(row) = self.projects.iter_mut().find(|row| row.id == project.id) {
                    row.clone_from(&project);
                } else {
                    self.projects.push(project.clone());
                }
                if let Some(scope) = &mut self.scope {
                    if scope.project.id == project.id {
                        scope.project = project;
                        return self.issue_request();
                    }
                }
                return self.select_project(project);
            }
            Ok(Response::BatchReview(review)) => self.review = Some(review),
            Ok(Response::BatchApplied { text, updated }) => {
                let form = self.form.take();
                for id in updated {
                    self.marked.remove(&id);
                }
                self.resume_batch = form.filter(|form| {
                    matches!(form.purpose, FormPurpose::BatchEdit) && !self.marked.is_empty()
                });
                self.show("Batch result", text);
                return self.issue_request();
            }
            Err(error) => {
                if let Some(mut form) = self.pending_action.take() {
                    form.confirming = false;
                    self.form = Some(form);
                }
                if let Some(search) = &mut self.search {
                    search.submitted = None;
                    search.open_when_ready = false;
                }
                self.notice = self.after_reload.take().map_or_else(
                    || error.clone(),
                    |feedback| format!("{feedback} Refresh failed. {error}"),
                );
            }
        }
        None
    }

    fn append_notice(&mut self, message: &str) {
        if !self.notice.is_empty() {
            self.notice.push(' ');
        }
        self.notice.push_str(message);
    }

    fn finish_action(&mut self) {
        let submitted = self
            .pending_action
            .take()
            .and_then(|form| form.submitted_draft);
        if let Some((key, _)) =
            submitted.filter(|(key, draft)| self.preferences.drafts.get(key) == Some(draft))
        {
            self.preferences.drafts.remove(&key);
            if let Err(error) = self.preferences.save() {
                self.append_notice(&format!("Could not clear the local draft: {error}"));
            }
        }
    }

    fn close_output(&mut self) {
        if self
            .output
            .take()
            .is_some_and(|output| output.title == "Batch result")
        {
            self.form = self.resume_batch.take();
        }
        self.detail_scroll = 0;
    }

    fn replace_issue(&mut self, issue: &mut Issue) {
        if let Some(row) = self.issues.iter_mut().find(|row| row.id == issue.id) {
            if row.label_ids == issue.label_ids {
                issue.labels.clone_from(&row.labels);
            }
            row.clone_from(issue);
        }
        self.refilter(Some(&issue.id));
    }

    fn show(&mut self, title: impl Into<String>, text: String) {
        self.output = Some(Output {
            title: title.into(),
            text,
        });
        self.detail_scroll = 0;
    }

    fn change_zoom(&mut self, event: KeyEvent) -> bool {
        let editing = self.editor.is_some()
            || self.form.is_some()
            || self.choices.is_some()
            || self.search.is_some()
            || self.editing.is_some()
            || self.action_query.is_some();
        let control = event.modifiers.contains(KeyModifiers::CONTROL);
        if event.modifiers.contains(KeyModifiers::ALT) || (editing && !control) {
            return false;
        }
        let zoom = match event.code {
            KeyCode::Char('+') => self.zoom.increase(),
            KeyCode::Char('=') if control => self.zoom.increase(),
            KeyCode::Char('-' | '−') => self.zoom.decrease(),
            KeyCode::Char('0') => Zoom::Normal,
            _ => return false,
        };
        self.zoom = zoom;
        true
    }

    pub fn key(&mut self, event: KeyEvent) -> Option<Request> {
        let key = event.code;
        if key == KeyCode::Char('c') && event.modifiers.contains(KeyModifiers::CONTROL) {
            self.quit = true;
            return None;
        }
        if self.change_zoom(event) {
            return None;
        }
        if self.busy.is_some() {
            if let Some(search) = &mut self.search {
                match key {
                    KeyCode::Esc => self.search = None,
                    KeyCode::Enter => search.open_when_ready = true,
                    _ => {}
                }
                return None;
            }
            if key == KeyCode::Esc && self.output.is_some() {
                self.close_output();
            }
            if key == KeyCode::Char('q')
                && self.search.is_none()
                && self.form.is_none()
                && self.editor.is_none()
            {
                self.quit = true;
            }
            return None;
        }
        if self.choices.is_some() {
            return self.choice_key(event);
        }
        if self.editor.is_some() {
            return self.editor_key(event);
        }
        if self.review.is_some() {
            return self.review_key(key);
        }
        if self.action_preview.is_some() {
            if key == KeyCode::Enter && !self.read_only {
                if let Some((scope, call)) = self.move_confirmation.take() {
                    self.action_preview = None;
                    self.pending_action = self.form.take();
                    return Some(Request::Action(scope, call, self.demo));
                }
            }
            if key == KeyCode::Esc {
                self.action_preview = None;
                self.move_confirmation = None;
                self.detail_scroll = 0;
            } else {
                self.scroll(key);
            }
            return None;
        }
        if self.search.is_some() {
            return self.search_key(event);
        }
        if self.form.is_some() {
            return self.form_key(event);
        }
        if key == KeyCode::Char('k') && event.modifiers.contains(KeyModifiers::CONTROL) {
            self.start_search();
            return None;
        }

        if let Some(previous) = &mut self.editing {
            match key {
                KeyCode::Esc => {
                    self.query = std::mem::take(previous);
                    self.editing = None;
                }
                KeyCode::Enter => self.editing = None,
                KeyCode::Backspace => {
                    self.query.pop();
                }
                KeyCode::Char(character) if text_key(event) => self.query.push(character),
                _ => return None,
            }
            self.refilter(None);
            return None;
        }
        if matches!(self.picker, Some(Picker::Actions(_))) {
            if key == KeyCode::Char('/') && self.action_query.is_none() {
                self.action_query = Some(String::new());
                return None;
            }
            if let Some(query) = &mut self.action_query {
                let changed = match key {
                    KeyCode::Esc => {
                        self.action_query = None;
                        true
                    }
                    KeyCode::Backspace => {
                        query.pop();
                        true
                    }
                    KeyCode::Char(character) if text_key(event) => {
                        query.push(character);
                        true
                    }
                    _ => false,
                };
                if changed {
                    self.reset_action_selection();
                    return None;
                }
            }
        }
        if key == KeyCode::Char('q') {
            self.quit = true;
            return None;
        }
        if self.picker.is_some() {
            return self.picker_key(key);
        }

        if event.modifiers == KeyModifiers::CONTROL && key == KeyCode::Char('b') {
            if self.nav_focus {
                self.nav_focus = false;
                return None;
            }
            let rows = self.nav_rows();
            let start = rows
                .iter()
                .position(|row| matches!(row.target, NavTarget::WorkItems) && row.active)
                .or_else(|| {
                    rows.iter()
                        .position(|row| !matches!(row.target, NavTarget::Heading))
                });
            self.nav_cursor.select(start);
            self.nav_focus = true;
            return None;
        }
        if self.nav_focus {
            return self.nav_key(key);
        }

        match key {
            KeyCode::Char(':') => {
                self.action_query = None;
                let has_selected = self.current_issue().is_some();
                let has_project = self.scope.is_some();
                let actions = ACTIONS
                    .iter()
                    .chain(TICKET_ACTIONS)
                    .copied()
                    .filter(|action| {
                        if self.detail.is_some() && !action.selected_issue {
                            return false;
                        }
                        (!self.read_only || !action.write)
                            && if action.command == ["project", "create"] {
                                self.workspace.is_some()
                            } else if action.command == ["project", "update"] {
                                has_project && !self.workspace_wide
                            } else if action.selected_issue {
                                has_selected
                            } else {
                                has_project
                            }
                    })
                    .collect();
                self.open_picker(Picker::Actions(actions), 0);
                None
            }
            KeyCode::Char('n')
                if !self.read_only && self.detail.is_some() && self.output.is_none() =>
            {
                self.open_ticket_action(SUB_ITEM)
            }
            KeyCode::Char('n') if !self.read_only && self.output.is_none() => self.new_issue(),
            KeyCode::Char('z')
                if self.detail.is_some() && self.output.is_none() && text_key(event) =>
            {
                self.detail_expanded = !self.detail_expanded;
                None
            }
            KeyCode::Char('e')
                if !self.read_only && self.detail.is_some() && self.output.is_none() =>
            {
                self.open_ticket_action(
                    *ACTIONS
                        .iter()
                        .find(|action| action.title == "Edit selected issue")?,
                )
            }
            KeyCode::Char('c') if self.detail.is_some() && self.output.is_none() => self
                .open_ticket_action(
                    *ACTIONS
                        .iter()
                        .find(|action| action.title == "List comments")?,
                ),
            KeyCode::Char('o') if self.detail.is_some() && self.output.is_none() => self
                .open_ticket_action(
                    *ACTIONS
                        .iter()
                        .find(|action| action.command == ["issue", "open"])?,
                ),
            KeyCode::Char('l') if self.detail.is_some() && self.output.is_none() => {
                let links = self.detail.as_ref()?.rich_text.links.clone();
                self.open_picker(Picker::TicketLinks(links), 0);
                None
            }
            KeyCode::Char('y') if self.detail.is_some() && self.output.is_none() => self
                .open_ticket_action(
                    *TICKET_ACTIONS
                        .iter()
                        .find(|action| action.title == "Share work item")?,
                ),
            KeyCode::Char('v') if self.detail.is_some() && self.output.is_none() => self
                .open_ticket_action(
                    *TICKET_ACTIONS
                        .iter()
                        .find(|action| action.title == "Votes and subscription")?,
                ),
            KeyCode::Char('a') if !self.read_only => Some(Request::Accounts),
            KeyCode::Char('w') => Some(Request::Workspaces),
            KeyCode::Char('t') => {
                self.open_picker(Picker::Themes(Theme::names().collect()), self.theme.0);
                None
            }
            KeyCode::Char('?') => {
                self.show("Keyboard shortcuts", HELP.to_owned());
                None
            }
            KeyCode::Char('x') if self.demo && !self.read_only => {
                self.toggle_timer();
                None
            }
            KeyCode::Char('h') if self.demo => {
                self.show("Time history and report", self.time_report());
                None
            }
            _ if self.output.is_some() => {
                if key == KeyCode::Esc {
                    self.close_output();
                } else {
                    self.scroll(key);
                }
                None
            }
            KeyCode::Char('p') if self.detail.is_none() => {
                self.workspace.clone().map(Request::Projects)
            }
            KeyCode::Char('s') if !self.read_only => self
                .current_issue()
                .and_then(|issue| self.issue_scope(issue))
                .map(Request::States),
            KeyCode::Char('r') => {
                if let Some(issue) = &self.detail {
                    Some(Request::Detail(self.issue_scope(issue)?, issue.id.clone()))
                } else {
                    self.issue_request()
                        .or_else(|| self.workspace.clone().map(Request::Projects))
                        .or(Some(Request::Context))
                }
            }
            _ if self.detail.is_some() => {
                if key == KeyCode::Esc {
                    self.detail = None;
                    self.detail_expanded = false;
                    self.refilter(self.selected_issue().map(|row| row.id.clone()).as_deref());
                } else {
                    self.scroll(key);
                }
                None
            }
            KeyCode::Tab if self.workspace_wide || self.scope.is_some() => {
                self.mine = !self.mine;
                self.reload()
            }
            KeyCode::Char('g') if self.workspace.is_some() => {
                if self.workspace_wide && self.scope.is_none() {
                    return self.workspace.clone().map(Request::Projects);
                }
                self.workspace_wide = !self.workspace_wide;
                self.clear_scoped_filters();
                self.reload()
            }
            KeyCode::Char(' ') if !self.read_only => {
                self.toggle_mark();
                None
            }
            KeyCode::Char('B') if !self.read_only => {
                self.start_batch();
                None
            }
            KeyCode::Char('I')
                if !self.read_only && self.scope.is_some() && !self.workspace_wide =>
            {
                self.start_form(
                    "Import work items",
                    vec!["JSON or YAML file path"],
                    vec![String::new()],
                    FormPurpose::Import,
                );
                None
            }
            KeyCode::Char('m') if text_key(event) => {
                self.open_picker(Picker::Presets, 0);
                None
            }
            KeyCode::Char('o') => {
                let index = Sort::ITEMS
                    .iter()
                    .position(|&sort| sort == self.sort)
                    .unwrap_or_default();
                self.open_picker(Picker::Sort, index);
                None
            }
            KeyCode::Char('d') => {
                self.table = !self.table;
                self.board = false;
                self.refilter(None);
                None
            }
            KeyCode::Char('b') => {
                self.board = !self.board;
                self.table = false;
                if !self.board && self.selection.selected().is_none() {
                    self.refilter(None);
                }
                None
            }
            KeyCode::Char('f') => {
                let values = [
                    &self.filters.assignee,
                    &self.filters.label,
                    &self.filters.priority,
                    &self.filters.due,
                    &self.filters.state,
                    &self.filters.updated,
                    &self.filters.cycle,
                    &self.filters.module,
                ]
                .into_iter()
                .cloned()
                .collect();
                self.start_form(
                    "Filters",
                    vec![
                        "Assignee (name, email, UUID, or me)",
                        "Label name or UUID",
                        "Priority",
                        "Due by (YYYY-MM-DD or none)",
                        "State name",
                        "Updated since (YYYY-MM-DD)",
                        "Project cycle (name or UUID)",
                        "Project module (name or UUID)",
                    ],
                    values,
                    FormPurpose::Filters,
                );
                None
            }
            KeyCode::Char('v') => {
                self.open_picker(Picker::Views, 0);
                None
            }
            KeyCode::Char('V') => {
                self.start_form(
                    "Save view",
                    vec!["View name"],
                    vec![String::new()],
                    FormPurpose::SaveView,
                );
                None
            }
            KeyCode::Char('/') => {
                self.editing = Some(self.query.clone());
                None
            }
            KeyCode::Esc if !self.query.is_empty() => {
                self.query.clear();
                self.refilter(None);
                None
            }
            KeyCode::Enter => {
                let issue = self.selected_issue()?;
                Some(Request::Detail(self.issue_scope(issue)?, issue.id.clone()))
            }
            _ => {
                if self.board {
                    self.board_key(key);
                } else {
                    move_selection(&mut self.selection, self.visible.len(), key);
                }
                None
            }
        }
    }

    fn board_key(&mut self, key: KeyCode) {
        let columns = self.columns();
        let current = self.active_column(&columns);
        let Some(column) = columns.get(current) else {
            return;
        };
        let row = self
            .selection
            .selected()
            .and_then(|selected| column.rows.iter().position(|&row| row == selected))
            .unwrap_or(0);
        let (column, row) = match key {
            KeyCode::Left => (current.saturating_sub(1), row),
            KeyCode::Right => ((current + 1).min(columns.len() - 1), row),
            KeyCode::Up | KeyCode::Char('k') => (current, row.saturating_sub(1)),
            KeyCode::Down | KeyCode::Char('j') => (current, row + 1),
            KeyCode::PageUp => (current, row.saturating_sub(4)),
            KeyCode::PageDown => (current, row + 4),
            KeyCode::Home => (current, 0),
            KeyCode::End => (current, column.rows.len().saturating_sub(1)),
            _ => return,
        };
        let target = &columns[column];
        let lane = target.name.to_owned();
        let next = target
            .rows
            .get(row.min(target.rows.len().saturating_sub(1)))
            .copied();
        self.board_lane = Some(lane);
        self.selection.select(next);
    }

    fn picker_key(&mut self, key: KeyCode) -> Option<Request> {
        if key == KeyCode::Esc {
            self.picker = None;
            return None;
        }
        let picker = self.picker.as_ref()?;
        let length = self.picker_len(picker);
        if key != KeyCode::Enter {
            move_selection(&mut self.choice, length, key);
            return None;
        }
        let index = self.choice.selected()?;
        match self.picker.take()? {
            Picker::Projects(rows) => self.select_project(rows.get(index)?.clone()),
            Picker::Workspaces(rows) => {
                self.recent.clear();
                self.marked.clear();
                self.clear_scoped_filters();
                self.workspace = Some(rows.get(index)?.slug.clone());
                self.scope = None;
                self.projects.clear();
                self.workspace_wide = false;
                self.detail = None;
                self.output = None;
                self.reload();
                self.workspace.clone().map(Request::Projects)
            }
            Picker::Accounts(rows) => Some(Request::UseAccount(rows.get(index)?.name.clone())),
            Picker::TicketLinks(links) => {
                let link = links.get(index)?.clone();
                if self.demo {
                    self.show(
                        "Description link",
                        format!("{}\n\n{}", link.label, link.target),
                    );
                    None
                } else {
                    Some(Request::OpenLink(link))
                }
            }
            Picker::States { issue_id, states } => {
                let state = states.get(index)?.clone();
                let issue = self.current_issue()?;
                if issue.state_id.as_ref() == Some(&state.id) {
                    return None;
                }
                Some(Request::Change(self.issue_scope(issue)?, issue_id, state))
            }
            Picker::Actions(rows) => {
                let action = *self.action_rows(&rows).nth(index)?;
                self.action_query = None;
                self.open_ticket_action(action)
            }
            Picker::Themes(rows) => {
                self.theme = Theme::parse(rows.get(index)?).unwrap_or_default();
                self.preferences.theme = self.theme.name().to_owned();
                self.save_preferences();
                None
            }
            Picker::Presets => self.apply_preset(*Preset::ITEMS.get(index)?),
            Picker::Sort => {
                self.sort = *Sort::ITEMS.get(index)?;
                let selected = self.selected_issue().map(|issue| issue.id.clone());
                self.refilter(selected.as_deref());
                None
            }
            Picker::Views => {
                let view = self.preferences.views.get(index)?.clone();
                if view.account.is_some() && view.account != self.account {
                    self.notice = "Switch to the account that owns this saved view.".into();
                    return None;
                }
                if let Some(workspace) = &view.workspace {
                    if self.workspace.as_ref() != Some(workspace) {
                        return Some(Request::ProjectsForView(workspace.clone(), Box::new(view)));
                    }
                }
                self.restore_view(view)
            }
        }
    }

    fn restore_view(&mut self, view: View) -> Option<Request> {
        if let Some(workspace) = view.workspace {
            self.scope = view.project.map(|project| Scope {
                workspace: workspace.clone(),
                project,
            });
            self.workspace = Some(workspace);
            self.marked.clear();
        }
        self.detail = None;
        self.output = None;
        self.board_lane = None;
        self.filters = view.filters;
        self.query = view.query;
        self.mine = view.mine;
        self.workspace_wide = view.workspace_wide;
        self.board = view.board;
        self.table = view.table;
        self.sort = view.sort;
        self.reload()
    }

    fn open_ticket_action(&mut self, action: Action) -> Option<Request> {
        if action.fields.is_empty() && !action.destructive {
            return self.invoke(action, Vec::new(), false, false);
        }
        let fields = action.fields.iter().map(|field| field.label).collect();
        let values = if action.title == "Edit selected issue" && self.detail.is_some() {
            action
                .fields
                .iter()
                .map(|field| {
                    if field.flag == Some("--title") {
                        self.detail
                            .as_ref()
                            .map(|issue| issue.title.clone())
                            .unwrap_or_default()
                    } else {
                        String::new()
                    }
                })
                .collect()
        } else {
            vec![String::new(); action.fields.len()]
        };
        self.start_form(action.title, fields, values, FormPurpose::Apply(action));
        None
    }

    fn start_form(
        &mut self,
        title: &'static str,
        fields: Vec<&'static str>,
        values: Vec<String>,
        purpose: FormPurpose,
    ) {
        self.notice.clear();
        self.form = Some(Form {
            title,
            fields,
            values,
            focus: 0,
            confirming: false,
            description_html: false,
            description_edited: false,
            submitted_draft: None,
            purpose,
        });
    }

    fn form_key(&mut self, event: KeyEvent) -> Option<Request> {
        if event.modifiers == KeyModifiers::CONTROL {
            match event.code {
                KeyCode::Char('l') => return self.form_choices(),
                KeyCode::Char('e') => return self.start_editor(None),
                KeyCode::Char('p') => return self.form_preview(),
                _ => {}
            }
        }
        let form = self.form.as_mut()?;
        let editable = !form.confirming && !form.fields.is_empty();
        match event.code {
            KeyCode::Esc => {
                self.form = None;
            }
            KeyCode::Tab | KeyCode::Down if editable => {
                form.focus = (form.focus + 1) % form.fields.len()
            }
            KeyCode::BackTab | KeyCode::Up if editable => {
                form.focus = (form.focus + form.fields.len() - 1) % form.fields.len()
            }
            KeyCode::Backspace if editable => {
                form.values[form.focus].pop();
            }
            KeyCode::Char('u') if editable && event.modifiers.contains(KeyModifiers::CONTROL) => {
                form.values[form.focus].clear()
            }
            KeyCode::Char(character) if editable && text_key(event) => {
                form.values[form.focus].push(character)
            }
            KeyCode::Enter => return self.submit(),
            _ => {}
        }
        None
    }

    fn submit(&mut self) -> Option<Request> {
        let mut form = self.form.take()?;
        let values = form
            .values
            .iter()
            .map(|value| value.trim().to_owned())
            .collect::<Vec<_>>();
        match form.purpose {
            FormPurpose::Filters => {
                if !values[3].is_empty()
                    && !values[3].eq_ignore_ascii_case("none")
                    && !valid_date(&values[3])
                {
                    self.notice = "Use a due date in YYYY-MM-DD format or none.".into();
                    self.form = Some(form);
                    return None;
                }
                if !values[5].is_empty() && !valid_date(&values[5]) {
                    self.notice = "Use an updated-since date in YYYY-MM-DD format.".into();
                    self.form = Some(form);
                    return None;
                }
                if self.workspace_wide && (!values[6].is_empty() || !values[7].is_empty()) {
                    self.notice = "Choose a project to filter by cycle or module.".into();
                    self.form = Some(form);
                    return None;
                }
                self.filters = Filters {
                    assignee: values[0].clone(),
                    label: values[1].clone(),
                    priority: values[2].clone(),
                    due: values[3].clone(),
                    state: values[4].clone(),
                    updated: values[5].clone(),
                    cycle: values[6].clone(),
                    module: values[7].clone(),
                };
                self.reload()
            }
            FormPurpose::SaveView => {
                let name = &values[0];
                if name.is_empty() {
                    self.notice = "Enter a name for the view.".into();
                    self.form = Some(form);
                    return None;
                }
                let view = View {
                    name: name.clone(),
                    filters: self.filters.clone(),
                    query: self.query.clone(),
                    mine: self.mine,
                    workspace_wide: self.workspace_wide,
                    board: self.board,
                    table: self.table,
                    sort: self.sort,
                    account: self.account.clone(),
                    workspace: self.workspace.clone(),
                    project: self.scope.as_ref().map(|scope| scope.project.clone()),
                };
                self.preferences
                    .views
                    .retain(|saved| !saved.name.eq_ignore_ascii_case(name));
                self.preferences.views.push(view);
                self.save_preferences();
                None
            }
            FormPurpose::BatchEdit | FormPurpose::Import => {
                let request = self.batch_request(&form, &values);
                self.form = Some(form);
                request
            }
            FormPurpose::Apply(action) => {
                if action.command == ["issue", "move"] {
                    self.form = Some(form);
                    return self.form_preview();
                }
                if action.destructive && !form.confirming {
                    form.confirming = true;
                    self.form = Some(form);
                    return None;
                }
                let request = self.invoke(
                    action,
                    form.values.clone(),
                    form.description_html,
                    form.description_edited,
                );
                if request.is_none() {
                    form.confirming = false;
                    self.form = Some(form);
                } else {
                    self.pending_action = Some(form);
                }
                request
            }
        }
    }

    fn invoke(
        &mut self,
        action: Action,
        values: Vec<String>,
        description_html: bool,
        description_edited: bool,
    ) -> Option<Request> {
        let (scope, invocation) =
            self.invocation(action, values, description_html, description_edited)?;
        if let Err(error) = invocation.args() {
            self.notice = error;
            return None;
        }
        Some(Request::Action(scope, invocation, self.demo))
    }

    fn invocation(
        &self,
        action: Action,
        mut values: Vec<String>,
        description_html: bool,
        description_edited: bool,
    ) -> Option<(ActionScope, Invocation)> {
        let selected = self.current_issue();
        let scope = if action.command == ["project", "create"] {
            ActionScope::Workspace(self.workspace.clone()?)
        } else if action.selected_issue {
            ActionScope::Project(self.issue_scope(selected?)?)
        } else {
            ActionScope::Project(self.scope.clone()?)
        };
        if action.command == ["issue", "update"] {
            if let Some(detail) = &self.detail {
                if values.first().is_some_and(|title| title == &detail.title) {
                    values[0].clear();
                }
            }
        }
        Some((
            scope,
            Invocation {
                action,
                issue: selected.map(|issue| issue.id.clone()),
                values,
                description_html,
                description_edited,
            },
        ))
    }

    fn save_preferences(&mut self) {
        self.notice = match self.preferences.save() {
            Ok(()) => "Dashboard preference saved.".into(),
            Err(error) => format!("Could not save dashboard preferences: {error}"),
        };
    }

    fn scroll(&mut self, key: KeyCode) {
        self.detail_scroll = match key {
            KeyCode::Down | KeyCode::Char('j') => self.detail_scroll.saturating_add(1),
            KeyCode::Up | KeyCode::Char('k') => self.detail_scroll.saturating_sub(1),
            KeyCode::PageDown => self.detail_scroll.saturating_add(10),
            KeyCode::PageUp => self.detail_scroll.saturating_sub(10),
            KeyCode::Home => 0,
            _ => self.detail_scroll,
        };
    }

    fn toggle_timer(&mut self) {
        if let Some(timer) = self.time.active.take() {
            self.time
                .history
                .push((timer.label, timer.started.elapsed().as_secs()));
            self.notice = "Demo timer stopped.".into();
        } else if let Some(issue) = self.current_issue() {
            self.time.active = Some(Timer {
                label: issue.identifier.clone(),
                started: Instant::now(),
            });
            self.notice = "Demo timer started.".into();
        } else {
            self.notice = "Select an issue to start a demo timer.".into();
        }
    }

    pub fn timer_status(&self) -> Option<String> {
        self.time.active.as_ref().map(|timer| {
            format!(
                "{} · {}",
                timer.label,
                duration(timer.started.elapsed().as_secs())
            )
        })
    }

    fn time_report(&self) -> String {
        if self.time.history.is_empty() {
            return "No completed demo timers.".into();
        }
        let mut totals = BTreeMap::new();
        for (label, seconds) in &self.time.history {
            *totals.entry(label).or_insert(0) += seconds;
        }
        let mut report = vec!["Completed timers".to_owned()];
        report.extend(
            self.time
                .history
                .iter()
                .rev()
                .map(|(label, seconds)| format!("{label}  {}", duration(*seconds))),
        );
        report.push("\nTotals by issue".into());
        report.extend(
            totals
                .iter()
                .map(|(label, seconds)| format!("{label}  {}", duration(*seconds))),
        );
        report.join("\n")
    }
}

fn text_key(event: KeyEvent) -> bool {
    !event
        .modifiers
        .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
}

fn valid_date(value: &str) -> bool {
    let parts = value.split('-').collect::<Vec<_>>();
    parts.len() == 3
        && parts[0].len() == 4
        && parts[0].parse::<u16>().is_ok()
        && parts[1].len() == 2
        && parts[1]
            .parse::<u8>()
            .is_ok_and(|month| (1..=12).contains(&month))
        && parts[2].len() == 2
        && parts[2]
            .parse::<u8>()
            .is_ok_and(|day| (1..=31).contains(&day))
}

fn duration(seconds: u64) -> String {
    format!(
        "{:02}:{:02}:{:02}",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    )
}

fn format_result(result: &Value) -> String {
    if let Some(rows) = result.as_array() {
        if rows.is_empty() {
            return "No results.".into();
        }
        return rows
            .iter()
            .map(format_result)
            .collect::<Vec<_>>()
            .join("\n\n");
    }
    let Some(record) = result.as_object() else {
        return result
            .as_str()
            .map_or_else(|| result.to_string(), str::to_owned);
    };
    let mut lines = Vec::new();
    for field in [
        "identifier",
        "name",
        "title",
        "id",
        "state",
        "status",
        "color",
        "start_date",
        "end_date",
        "target_date",
        "created_at",
        "comment_html",
        "comment_stripped",
        "description_stripped",
        "description_html",
        "summary",
        "url",
        "asset_url",
        "verb",
        "field",
        "new_value",
    ] {
        if let Some(value) = record
            .get(field)
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
        {
            let value = if field.ends_with("_html") {
                plain_html(value)
            } else {
                value.to_owned()
            };
            if [
                "name",
                "title",
                "identifier",
                "comment_html",
                "comment_stripped",
                "description_stripped",
                "description_html",
                "summary",
                "url",
                "asset_url",
                "verb",
                "field",
                "new_value",
            ]
            .contains(&field)
            {
                if !lines.contains(&value) {
                    lines.push(value);
                }
            } else {
                lines.push(format!("{}  {value}", field.replace('_', " ")));
            }
        }
    }
    if lines.is_empty() {
        if record.is_empty() {
            return "No results.".into();
        }
        serde_json::to_string_pretty(result).unwrap_or_default()
    } else {
        lines.join("\n")
    }
}

fn plain_html(html: &str) -> String {
    let mut text = String::new();
    let mut tag = false;
    for character in html.replace("</p>", "\n").replace("<br>", "\n").chars() {
        match character {
            '<' => tag = true,
            '>' if tag => tag = false,
            _ if !tag => text.push(character),
            _ => {}
        }
    }
    text.trim().to_owned()
}

fn move_selection(state: &mut ListState, length: usize, key: KeyCode) {
    let Some(current) = state.selected() else {
        return;
    };
    let last = length.saturating_sub(1);
    let next = match key {
        KeyCode::Down | KeyCode::Char('j') => (current + 1).min(last),
        KeyCode::Up | KeyCode::Char('k') => current.saturating_sub(1),
        KeyCode::PageDown => (current + 10).min(last),
        KeyCode::PageUp => current.saturating_sub(10),
        KeyCode::Home => 0,
        KeyCode::End => last,
        _ => return,
    };
    state.select(Some(next));
}

const HELP: &str = "+ / - / 0  Enlarge view, shrink view, or reset. Use Ctrl while editing.\nCtrl+K  Search across the workspace, or open a recent issue\nd  Table   o  Sort   m  Quick views   Space  Mark   B  Batch edit   I  Import\nCtrl+L  Pick a form value   Ctrl+E  Multiline editor\nCtrl+P  Preview or dry run   Ctrl+T  Switch Markdown/HTML in the editor\nz  Expand or restore the open ticket\ne  Edit ticket    c  Comments    n  New item or sub-item\nl  Description links    y  Share link    o  Open in Plane    v  Feedback in ticket\nCtrl+B  Focus sidebar or return to Work Items\nn  New work item\nEnter  Open selected issue or apply a selection\n↑ ↓  Navigate or scroll\n← →  Switch board columns\n/  Filter title or identifier\nf  Assignee, label, priority, and due date filters\nTab  My issues / All issues\ng  Project / Workspace inbox\nb  List / Board\np  Projects\nw  Workspaces\na  Saved accounts\n:  Issue, comment and project actions\nv  Open a saved view\nV  Save the current view\nt  Themes\nx  Start or stop the demo timer\nh  Demo time history and report\nr  Refresh\nEsc  Back or cancel\nq  Quit";
