use crate::{
    actions::{Effect, Invocation},
    preferences::{Filters, View},
    rich_text::{Link, RichText},
    workflow::{
        Batch, BatchReview, Choice, ChoiceKind, ChoiceTarget, DescriptionPreview, EditMode,
        SearchHit,
    },
};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::Value;
use std::{
    env,
    ffi::{OsStr, OsString},
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};

type Result<T> = std::result::Result<T, String>;

#[derive(Deserialize)]
struct Where {
    context: Context,
}

#[derive(Deserialize)]
struct Context {
    account: Option<ContextAccount>,
    workspace: Option<Workspace>,
    project: Option<Project>,
}

#[derive(Deserialize)]
struct ContextAccount {
    name: String,
}

#[derive(Deserialize)]
pub struct Workspace {
    pub slug: String,
    pub name: Option<String>,
}

#[derive(Deserialize)]
pub struct Account {
    pub name: String,
    #[serde(rename = "baseUrl")]
    pub base_url: String,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Project {
    pub id: String,
    pub identifier: Option<String>,
    pub name: Option<String>,
}

impl Project {
    pub fn label(&self) -> &str {
        self.identifier.as_deref().unwrap_or(&self.id)
    }
}

#[derive(Clone, Deserialize)]
pub struct Issue {
    pub id: String,
    pub identifier: String,
    pub title: String,
    pub state: String,
    pub state_id: Option<String>,
    #[serde(rename = "projectId")]
    pub project_id: Option<String>,
    #[serde(default)]
    pub assignees: Vec<String>,
    #[serde(default)]
    pub labels: Vec<String>,
    #[serde(default)]
    pub label_ids: Vec<String>,
    pub priority: Option<String>,
    #[serde(rename = "dueDate")]
    pub due: Option<String>,
    #[serde(rename = "startDate")]
    pub start: Option<String>,
    #[serde(rename = "descriptionText")]
    pub description: Option<String>,
    pub description_html: Option<String>,
    pub parent: Option<String>,
    #[serde(rename = "updatedAt")]
    pub updated_at: Option<String>,
    #[serde(skip)]
    pub rich_text: RichText,
    #[serde(skip)]
    pub assignee_names: Vec<String>,
}

#[derive(Clone, Deserialize)]
pub struct State {
    pub id: String,
    pub name: String,
    pub group: Option<String>,
}

#[derive(Clone)]
pub struct Scope {
    pub workspace: String,
    pub project: Project,
}

pub enum ActionScope {
    Workspace(String),
    Project(Scope),
}

pub enum Request {
    Context,
    Projects(String),
    ProjectsForView(String, Box<View>),
    Issues {
        workspace: String,
        project: Option<Project>,
        mine: bool,
        filters: Filters,
    },
    Workspaces,
    Accounts,
    UseAccount(String),
    Action(ActionScope, Invocation, bool),
    Detail(Scope, String),
    EditorIssue(Scope, String),
    States(Scope),
    Change(Scope, String, State),
    OpenLink(Link),
    Search(String, String),
    CurrentCycle(Scope),
    Choices(Scope, ChoiceKind, ChoiceTarget, bool),
    PreviewDescription(DescriptionPreview),
    PreviewAction(ActionScope, Invocation),
    EditBatch(Batch, bool),
    ImportBatch(Scope, PathBuf),
}

pub enum Response {
    Context {
        account: Option<String>,
        workspace: Option<String>,
        project: Option<Project>,
        projects: Vec<Project>,
    },
    Projects(Vec<Project>),
    ViewProjects(Vec<Project>, Box<View>),
    Workspaces(Vec<Workspace>),
    Accounts(Vec<Account>),
    AccountChanged,
    Action {
        title: String,
        result: Value,
        effect: Effect,
        updated: Option<Box<Issue>>,
        warning: Option<String>,
    },
    Issues {
        issues: Vec<Issue>,
        states: Vec<State>,
    },
    Detail(Issue),
    EditorIssue(Issue),
    States(Vec<State>),
    Change(Issue, String),
    LinkOpened,
    Search(Vec<SearchHit>),
    CurrentCycle(Option<String>),
    Choices(ChoiceKind, ChoiceTarget, bool, Vec<Choice>),
    DescriptionPreview(RichText),
    ActionPreview(Value, Option<(ActionScope, Invocation)>),
    ProjectChanged(Project, String),
    BatchReview(BatchReview),
    BatchApplied {
        text: String,
        updated: Vec<String>,
    },
}

#[derive(Clone)]
pub struct Backend {
    node: OsString,
    cli: PathBuf,
    no_resolver_cache: bool,
    selected_account: Arc<AtomicBool>,
    project_context: Option<(PathBuf, String)>,
}

impl Backend {
    pub fn new(node: OsString, cli: PathBuf, no_resolver_cache: bool) -> Self {
        Self {
            node,
            cli,
            no_resolver_cache,
            selected_account: Arc::new(AtomicBool::new(false)),
            project_context: None,
        }
    }

    pub fn run(&self, request: Request) -> Result<Response> {
        match request {
            Request::Context => {
                let context = self.json::<Where>(&["where"], &[])?.context;
                let saved = context.workspace.map(|workspace| workspace.slug);
                let workspace = (!self.selected_account.load(Ordering::Relaxed))
                    .then(|| env::var("PLANE_WORKSPACE").ok())
                    .flatten()
                    .or_else(|| saved.clone())
                    .filter(|workspace| !workspace.is_empty());
                let project = context
                    .project
                    .filter(|_| saved.is_some() && saved == workspace);
                let projects = workspace
                    .as_deref()
                    .and_then(|workspace| {
                        self.json::<Vec<Project>>(&["project", "list"], &["--workspace", workspace])
                            .ok()
                    })
                    .unwrap_or_default();
                Ok(Response::Context {
                    account: context.account.map(|account| account.name),
                    workspace,
                    project,
                    projects,
                })
            }
            Request::Projects(workspace) => self
                .json(&["project", "list"], &["--workspace", &workspace])
                .map(Response::Projects),
            Request::ProjectsForView(workspace, view) => self
                .json(&["project", "list"], &["--workspace", &workspace])
                .map(|projects| Response::ViewProjects(projects, view)),
            Request::Issues {
                workspace,
                project,
                mine,
                filters,
            } => {
                let mut issues = self.issues(&workspace, project.as_ref(), mine, &filters)?;
                let states = project
                    .as_ref()
                    .and_then(|project| {
                        let scope = Scope {
                            workspace: workspace.clone(),
                            project: project.clone(),
                        };
                        self.scoped::<Vec<State>>(&scope, &["state", "list"], &[])
                            .ok()
                    })
                    .unwrap_or_default();
                if project.is_some() {
                    self.fill_label_names(&workspace, &mut issues);
                }
                Ok(Response::Issues { issues, states })
            }
            Request::Workspaces => self
                .json(&["workspace", "list"], &[])
                .map(Response::Workspaces),
            Request::Accounts => self
                .json(&["account", "list"], &["--safe"])
                .map(Response::Accounts),
            Request::UseAccount(name) => {
                self.json::<Value>(&["account", "use", &name], &[])?;
                self.selected_account.store(true, Ordering::Relaxed);
                Ok(Response::AccountChanged)
            }
            Request::Action(scope, call, demo) => {
                let mut title = call.action.title;
                let command = call.action.command;
                if command == ["issue", "open"] {
                    if demo {
                        let result = self.invoke(&scope, &call, true)?;
                        return Ok(Response::Action {
                            title: "Open ticket in Plane".into(),
                            result,
                            effect: Effect::Show,
                            updated: None,
                            warning: None,
                        });
                    }
                    // Ask the CLI to resolve the ticket URL, then open it without a shell.
                    let result = self.invoke(&scope, &call, true)?;
                    let target = result["url"]
                        .as_str()
                        .ok_or("The CLI returned no ticket URL.")?;
                    if !target.starts_with("https://") && !target.starts_with("http://") {
                        return Err("The CLI returned an invalid ticket URL.".into());
                    }
                    return self.run(Request::OpenLink(Link {
                        label: title.into(),
                        target: target.into(),
                    }));
                }
                if demo && matches!(command, ["project", "create" | "update"]) {
                    let result = self.invoke(&scope, &call, true)?;
                    return Ok(Response::Action {
                        title: "Project preview · Demo data".into(),
                        result,
                        effect: Effect::Show,
                        updated: None,
                        warning: None,
                    });
                }
                let mut result = self.invoke(&scope, &call, false).map_err(|error| {
                    if call.moves_issue() {
                        format!("{error} Check both projects before retrying. The destination ticket may have been created.")
                    } else { error }
                })?;
                if matches!(command, ["project", "create" | "update"]) {
                    let project = serde_json::from_value(result)
                        .map_err(|error| format!("{title} returned an invalid project: {error}"))?;
                    return Ok(Response::ProjectChanged(
                        project,
                        format!("{title} completed."),
                    ));
                }

                let mut warning = result["membership"]["errors"].as_array().map(|errors| {
                    let errors = errors
                        .iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join(" ");
                    format!("The ticket was created. Cycle or module assignment failed. {errors}")
                });
                let mut updated = None;
                if let ActionScope::Project(project) = &scope {
                    if let Some(id) = &call.issue {
                        if call.action.effect == Effect::Comments {
                            match self.scoped(project, &["comment", "list", id], &[]) {
                                Ok(comments) => result = comments,
                                Err(error) => {
                                    warning =
                                        Some(format!("Comment saved. Refresh failed. {error}"))
                                }
                            }
                            title = "Comments";
                        }
                        if call.action.effect == Effect::Refresh
                            && call.action.selected_issue
                            && !matches!(
                                command,
                                ["issue", "create" | "delete"] | ["issue", "move"]
                            )
                        {
                            updated = self.detail(project, id).ok().map(Box::new);
                        }
                    }
                }
                Ok(Response::Action {
                    title: title.into(),
                    result,
                    effect: call.action.effect,
                    updated,
                    warning,
                })
            }
            Request::EditorIssue(scope, id) => self.detail(&scope, &id).map(Response::EditorIssue),
            Request::Detail(scope, id) => self.detail(&scope, &id).map(Response::Detail),
            Request::States(scope) => self
                .scoped(&scope, &["state", "list"], &[])
                .map(Response::States),
            Request::Change(scope, id, state) => self.change(&scope, &id, &state),
            Request::CurrentCycle(scope) => {
                let current: Value = self.scoped(&scope, &["cycle", "current"], &[])?;
                Ok(Response::CurrentCycle(
                    current["cycle"]["id"].as_str().map(str::to_owned),
                ))
            }
            Request::Search(workspace, query) => {
                let needle = query.trim().to_lowercase();
                let mut hits = self
                    .json::<Vec<Project>>(&["project", "list"], &["--workspace", &workspace])
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|project| {
                        project.label().to_lowercase().contains(&needle)
                            || project
                                .name
                                .as_ref()
                                .is_some_and(|name| name.to_lowercase().contains(&needle))
                    })
                    .map(SearchHit::Project)
                    .collect::<Vec<_>>();
                let query_arg = format!("--search={query}");
                let mut issues = self.json::<Vec<Issue>>(
                    &["issue", "list"],
                    &[
                        "--workspace",
                        &workspace,
                        "--project",
                        "ALL",
                        &query_arg,
                        "--fields",
                        ISSUE_FIELDS,
                    ],
                )?;
                issues.sort_by_key(|issue| {
                    let identifier = issue.identifier.to_lowercase();
                    let title = issue.title.to_lowercase();
                    if identifier == needle {
                        0
                    } else if identifier.starts_with(&needle) {
                        1
                    } else if title.starts_with(&needle) {
                        2
                    } else if title.contains(&needle) {
                        3
                    } else {
                        4
                    }
                });
                let exact = issues
                    .first()
                    .is_some_and(|issue| issue.identifier.eq_ignore_ascii_case(&query));
                let issues = issues
                    .into_iter()
                    .take(100)
                    .map(|issue| SearchHit::Issue(Box::new(issue)));
                if exact {
                    hits = issues.chain(hits).collect();
                } else {
                    hits.extend(issues);
                }
                Ok(Response::Search(hits))
            }
            Request::Choices(scope, kind, target, multiple) => {
                let rows = self.choices(&scope, kind)?;
                Ok(Response::Choices(kind, target, multiple, rows))
            }
            Request::PreviewDescription(preview) => self
                .description_preview(preview)
                .map(Response::DescriptionPreview),
            Request::PreviewAction(scope, call) => {
                let preview = self.invoke(&scope, &call, true)?;
                if call.moves_issue() && preview["dryRun"].as_bool() != Some(true) {
                    return Err("The CLI did not return a move plan.".into());
                }
                let move_plan = call.moves_issue().then_some((scope, call));
                Ok(Response::ActionPreview(preview, move_plan))
            }
            Request::EditBatch(batch, apply) => self.batch(batch, apply),
            Request::ImportBatch(scope, file) => {
                let absolute = file
                    .canonicalize()
                    .map_err(|error| format!("Could not find import file: {error}"))?;
                let text = std::fs::read_to_string(&absolute)
                    .map_err(|error| format!("Could not read import file: {error}"))?;
                let batch = Batch {
                    workspace: scope.workspace.clone(),
                    groups: Vec::new(),
                    identifiers: Default::default(),
                    import: Some((scope, absolute, text)),
                };
                self.batch(batch, false)
            }
            Request::OpenLink(link) => {
                let program = if cfg!(target_os = "macos") {
                    "open"
                } else if cfg!(windows) {
                    "explorer.exe"
                } else {
                    "xdg-open"
                };
                // The parsed link has an HTTP(S) scheme. Pass it as its own argument.
                let mut child = Command::new(program)
                    .arg(&link.target)
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .spawn()
                    .map_err(|error| format!("Could not open link: {error}"))?;
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
                Ok(Response::LinkOpened)
            }
        }
    }

    fn choices(&self, scope: &Scope, kind: ChoiceKind) -> Result<Vec<Choice>> {
        let rows: Vec<Value> = match kind {
            ChoiceKind::Members => {
                let result = self
                    .json::<Value>(&["discover", "members"], &["--workspace", &scope.workspace])?;
                result["items"]
                    .as_array()
                    .cloned()
                    .ok_or("Plane CLI returned no member list.")?
            }
            ChoiceKind::Projects => {
                self.json(&["project", "list"], &["--workspace", &scope.workspace])?
            }
            ChoiceKind::Labels => self.scoped(scope, &["label", "list"], &[])?,
            ChoiceKind::States => self.scoped(scope, &["state", "list"], &[])?,
            ChoiceKind::Cycles => self.scoped(scope, &["cycle", "list"], &[])?,
            ChoiceKind::Modules => self.scoped(scope, &["module", "list"], &[])?,
            ChoiceKind::Issues => self.scoped(
                scope,
                &["issue", "list"],
                &["--fields", "id,identifier,title"],
            )?,
        };
        Ok(rows
            .into_iter()
            .filter_map(|row| {
                let (id, label) = match kind {
                    ChoiceKind::Members => (row["userId"].as_str(), row["displayName"].as_str()),
                    ChoiceKind::Issues => (row["identifier"].as_str(), row["title"].as_str()),
                    ChoiceKind::States => (row["name"].as_str(), row["name"].as_str()),
                    _ => (row["id"].as_str(), row["name"].as_str()),
                };
                let id = id?;
                let label = label.filter(|label| !label.is_empty())?;
                let label = if kind == ChoiceKind::Issues {
                    format!("{id}  {label}")
                } else {
                    label.to_owned()
                };
                Some(Choice {
                    id: id.into(),
                    label,
                })
            })
            .collect())
    }

    fn description_preview(&self, preview: DescriptionPreview) -> Result<RichText> {
        let draft = &preview.draft;
        match draft.mode {
            EditMode::Html => Ok(RichText::from_description_with_members(
                Some(&draft.source),
                None,
                &Default::default(),
            )),
            EditMode::Text => Ok(RichText::from_description_with_members(
                None,
                Some(&draft.source),
                &Default::default(),
            )),
            EditMode::Markdown => {
                let arg = format!("--description-markdown={}", draft.source);
                let mut command = vec!["issue"];
                if let Some(id) = &preview.issue {
                    command.extend(["update", id]);
                } else {
                    command.extend(["create", "--title=Draft preview"]);
                }
                command.push(&arg);
                let result: Value = self.scoped_command(&preview.scope, &command, true)?;
                let html = result["body"]["description_html"]
                    .as_str()
                    .ok_or("The CLI preview did not include a description.")?;
                Ok(RichText::from_description_with_members(
                    Some(html),
                    None,
                    &Default::default(),
                ))
            }
        }
    }

    fn batch(&self, mut batch: Batch, apply: bool) -> Result<Response> {
        let mut results = Vec::new();
        if let Some((scope, file, payload)) = &batch.import {
            let command = ["issue", "bulk-create", "--file", "-"];
            let args = [
                "--workspace",
                &scope.workspace,
                "--project",
                &scope.project.id,
            ];
            let result: Value =
                self.json_call(&command, &args, !apply, Some(payload), file.parent(), true)?;
            results.push((scope.project.label().to_owned(), result));
        } else {
            for (project, entries) in &mut batch.groups {
                let label = project.label().to_owned();
                let has_state = !apply && entries.iter().any(|entry| entry["state"].is_string());
                if has_state {
                    let scope = Scope {
                        workspace: batch.workspace.clone(),
                        project: project.clone(),
                    };
                    let states: Vec<State> = self.scoped(&scope, &["state", "list"], &[])?;
                    for entry in entries.iter_mut() {
                        if let Some(input) = entry["state"].as_str() {
                            let state = states
                                .iter()
                                .find(|state| {
                                    state.id == input || state.name.eq_ignore_ascii_case(input)
                                })
                                .ok_or_else(|| format!("{label} has no state named {input}."))?;
                            entry["state"] = Value::String(state.id.clone());
                        }
                    }
                }
                let json = serde_json::to_string(entries).map_err(|error| error.to_string())?;
                let command = ["issue", "update", "--from-json", "-"];
                let args = ["--workspace", &batch.workspace, "--project", &project.id];
                match self.json_call(&command, &args, !apply, Some(&json), None, true) {
                    Ok(result) => results.push((label, result)),
                    Err(error) if apply => results.push((label, serde_json::json!({ "failed": entries.len(), "results": [{ "status": "failed", "error": error }] }))),
                    Err(error) => return Err(format!("{label}: {error}")),
                }
            }
        }
        let mut report = Vec::new();
        let mut updated = Vec::new();
        let mut any_rows = false;
        let mut failed = false;
        for (project, value) in results {
            report.push(project);
            if value["failed"].as_u64().unwrap_or_default() > 0 {
                failed = true;
            }
            let rows = value["results"]
                .as_array()
                .ok_or("Plane CLI returned no batch results.")?;
            for row in rows {
                any_rows = true;
                let id = row["identifier"]
                    .as_str()
                    .or_else(|| row["title"].as_str())
                    .or_else(|| {
                        row["issue"]
                            .as_str()
                            .map(|id| batch.identifiers.get(id).map_or(id, String::as_str))
                    })
                    .unwrap_or("Work item");
                let status = row["status"].as_str().unwrap_or("unknown");
                if status == "updated" {
                    if let Some(id) = row["issueId"].as_str().or_else(|| row["issue"].as_str()) {
                        updated.push(id.to_owned());
                    }
                }
                if !apply && status != "planned" && status != "validated" {
                    failed = true;
                }
                report.push(format!("  {id}  ·  {status}"));
                if let Some(body) = row["body"]
                    .as_object()
                    .or_else(|| row["payload"].as_object())
                {
                    for (field, value) in body {
                        report.push(format!("    {field}  {value}"));
                    }
                }
                if let Some(requests) = row["requests"].as_array() {
                    for request in requests {
                        let method = request["method"].as_str().unwrap_or_default();
                        let path = request["path"].as_str().unwrap_or_default();
                        report.push(format!("    {method} {path}"));
                        if let Some(body) = request["body"].as_object() {
                            for (field, value) in body {
                                report.push(format!("      {field}  {value}"));
                            }
                        }
                    }
                }
                if let Some(errors) = row["membershipErrors"].as_array() {
                    for error in errors.iter().filter_map(Value::as_str) {
                        report.push(format!("    {error}"));
                    }
                }
                if let Some(error) = row["error"].as_str().or_else(|| row["message"].as_str()) {
                    report.push(format!("    {error}"));
                }
            }
            report.push(String::new());
        }
        let text = report.join("\n");
        if apply {
            Ok(Response::BatchApplied { text, updated })
        } else {
            Ok(Response::BatchReview(BatchReview {
                batch,
                text,
                applicable: any_rows && !failed,
                scroll: 0,
            }))
        }
    }

    fn issues(
        &self,
        workspace: &str,
        project: Option<&Project>,
        mine: bool,
        filters: &Filters,
    ) -> Result<Vec<Issue>> {
        let project_id = project.map(|project| project.id.as_str()).unwrap_or("ALL");
        let mut args = vec![
            "--workspace",
            workspace,
            "--project",
            project_id,
            "--fields",
            ISSUE_FIELDS,
        ];
        for (flag, value) in [
            ("--priority", &filters.priority),
            ("--state", &filters.state),
            ("--updated-since", &filters.updated),
        ] {
            if !value.is_empty() {
                args.extend([flag, value]);
            }
        }
        if project.is_none() && (!filters.cycle.is_empty() || !filters.module.is_empty()) {
            return Err("Cycle and module filters need a project scope.".into());
        }
        let assignee_filter = !filters.assignee.is_empty();
        let my_id = if mine && assignee_filter {
            let context = self.json::<Value>(&["where"], &[])?;
            Some(
                context["context"]["user"]["id"]
                    .as_str()
                    .ok_or("Current user is unavailable.")?
                    .to_owned(),
            )
        } else {
            None
        };
        let verb = if mine && !assignee_filter {
            "mine"
        } else {
            "list"
        };
        if assignee_filter {
            args.extend(["--assignee", &filters.assignee]);
        }
        let mut issues = self.json::<Vec<Issue>>(&["issue", verb], &args)?;
        if let Some(my_id) = my_id {
            issues.retain(|issue| issue.assignees.contains(&my_id));
        }
        if !filters.due.is_empty() {
            issues.retain(|issue| {
                if filters.due.eq_ignore_ascii_case("none") {
                    issue.due.is_none()
                } else {
                    issue.due.as_ref().is_some_and(|date| date <= &filters.due)
                }
            });
        }
        if !filters.label.is_empty() {
            let project_ids = issues
                .iter()
                .filter_map(|issue| issue.project_id.as_deref())
                .collect::<std::collections::BTreeSet<_>>();
            let mut matching_ids = Vec::new();
            for id in project_ids {
                let labels = self.json::<Vec<Value>>(
                    &["label", "list"],
                    &["--workspace", workspace, "--project", id],
                )?;
                matching_ids.extend(
                    labels
                        .iter()
                        .filter(|label| {
                            label["name"]
                                .as_str()
                                .is_some_and(|name| name.eq_ignore_ascii_case(&filters.label))
                        })
                        .filter_map(|label| label["id"].as_str().map(str::to_owned)),
                );
            }
            issues.retain(|issue| {
                issue.labels.iter().chain(&issue.label_ids).any(|label| {
                    label.eq_ignore_ascii_case(&filters.label) || matching_ids.contains(label)
                })
            });
        }
        for (group, selection) in [("cycle", &filters.cycle), ("module", &filters.module)] {
            if selection.is_empty() {
                continue;
            }
            if selection.starts_with('-') {
                return Err(format!("The {group} filter cannot start with a dash."));
            }
            let rows: Vec<Issue> = self.json(
                &[group, "issues", selection],
                &["--workspace", workspace, "--project", project_id],
            )?;
            let membership = rows
                .iter()
                .map(|issue| issue.id.as_str())
                .collect::<std::collections::HashSet<_>>();
            issues.retain(|issue| membership.contains(issue.id.as_str()));
        }
        Ok(issues)
    }

    fn fill_label_names(&self, workspace: &str, issues: &mut [Issue]) {
        use std::collections::{BTreeMap, BTreeSet};

        let projects = issues
            .iter()
            .filter(|issue| {
                issue
                    .labels
                    .iter()
                    .any(|label| issue.label_ids.contains(label))
            })
            .filter_map(|issue| issue.project_id.clone())
            .collect::<BTreeSet<_>>();
        let mut names = BTreeMap::new();
        for project in projects {
            let Ok(labels) = self.json::<Vec<Value>>(
                &["label", "list"],
                &["--workspace", workspace, "--project", &project],
            ) else {
                continue;
            };
            for label in labels {
                if let (Some(id), Some(name)) = (label["id"].as_str(), label["name"].as_str()) {
                    names.insert(id.to_owned(), name.to_owned());
                }
            }
        }
        for issue in issues {
            for label in &mut issue.labels {
                if let Some(name) = names.get(label) {
                    label.clone_from(name);
                }
            }
        }
    }

    fn detail(&self, scope: &Scope, id: &str) -> Result<Issue> {
        let mut issue: Issue = self.scoped(
            scope,
            &["issue", "get", id],
            &[
                "--fields",
                &format!("{ISSUE_FIELDS},descriptionText,description_html,parent"),
            ],
        )?;
        let mut members = std::collections::BTreeMap::new();
        if !issue.assignees.is_empty()
            || issue
                .description_html
                .as_deref()
                .is_some_and(|html| html.contains("mention"))
        {
            if let Ok(directory) =
                self.json::<Value>(&["discover", "members"], &["--workspace", &scope.workspace])
            {
                if let Some(items) = directory["items"].as_array() {
                    for item in items {
                        if let (Some(id), Some(name)) = (
                            item["userId"].as_str().or_else(|| item["id"].as_str()),
                            item["displayName"].as_str().filter(|name| !name.is_empty()),
                        ) {
                            members.insert(id.to_owned(), name.to_owned());
                        }
                    }
                }
            }
        }
        issue.assignee_names = issue
            .assignees
            .iter()
            .filter_map(|id| members.get(id).cloned())
            .collect();
        issue.rich_text = RichText::from_description_with_members(
            issue.description_html.as_deref(),
            issue.description.as_deref(),
            &members,
        );
        Ok(issue)
    }

    fn change(&self, scope: &Scope, id: &str, state: &State) -> Result<Response> {
        let update = self.scoped::<serde_json::Value>(
            scope,
            &["issue", "update", id],
            &["--state", &state.id],
        );
        // A lost response can leave the update applied. Read it back before reporting.
        let issue = self.detail(scope, id).map_err(|error| {
            let update = update
                .as_ref()
                .err()
                .map(|message| format!("{message} "))
                .unwrap_or_default();
            format!(
                "{update}Could not verify the current state. Refresh before trying again. {error}"
            )
        })?;
        let feedback = if issue.state_id.as_deref() == Some(&state.id) {
            format!("{} · {}", issue.identifier, issue.state)
        } else if let Err(error) = update {
            error
        } else {
            format!("Plane returned state {} after the update.", issue.state)
        };
        Ok(Response::Change(issue, feedback))
    }

    fn scoped<T: DeserializeOwned>(
        &self,
        scope: &Scope,
        command: &[&str],
        options: &[&str],
    ) -> Result<T> {
        let mut args = vec![
            "--workspace",
            &scope.workspace,
            "--project",
            &scope.project.id,
        ];
        args.extend_from_slice(options);
        self.json(command, &args)
    }

    fn invoke(&self, scope: &ActionScope, call: &Invocation, dry_run: bool) -> Result<Value> {
        let args = call.args()?;
        let command = args.iter().map(String::as_str).collect::<Vec<_>>();
        match scope {
            ActionScope::Workspace(workspace) => self.json_call(
                &command,
                &["--workspace", workspace],
                dry_run,
                None,
                None,
                false,
            ),
            ActionScope::Project(scope) if call.action.command == ["project", "update"] => {
                // project update resolves the active project from CLI configuration.
                let config = TemporaryProjectConfig::new()?;
                let mut scoped = self.clone();
                scoped.project_context = Some((config.path(), scope.workspace.clone()));
                scoped.no_resolver_cache = true;
                scoped.json::<Value>(&["project", "use", &scope.project.id], &[])?;
                scoped.json_call(
                    &command,
                    &["--workspace", &scope.workspace],
                    dry_run,
                    None,
                    None,
                    false,
                )
            }
            ActionScope::Project(scope) => self.scoped_command(scope, &command, dry_run),
        }
    }

    fn scoped_command<T: DeserializeOwned>(
        &self,
        scope: &Scope,
        command: &[&str],
        dry_run: bool,
    ) -> Result<T> {
        self.json_call(
            command,
            &[
                "--workspace",
                &scope.workspace,
                "--project",
                &scope.project.id,
            ],
            dry_run,
            None,
            None,
            false,
        )
    }

    fn json<T: DeserializeOwned>(&self, command: &[&str], options: &[&str]) -> Result<T> {
        self.json_call(command, options, false, None, None, false)
    }

    fn json_call<T: DeserializeOwned>(
        &self,
        command: &[&str],
        options: &[&str],
        dry_run: bool,
        input: Option<&str>,
        cwd: Option<&Path>,
        allow_partial: bool,
    ) -> Result<T> {
        let mut child = Command::new(&self.node);
        child.arg(&self.cli).args(["--no-interactive", "--compact"]);
        if self.selected_account.load(Ordering::Relaxed) {
            for key in [
                "PLANE_BASE_URL",
                "PLANE_API_TOKEN",
                "PLANE_API_STYLE",
                "PLANE_WORKSPACE",
            ] {
                child.env_remove(key);
            }
        }
        if self.no_resolver_cache {
            child.arg("--no-resolver-cache");
        }
        if dry_run {
            child.arg("--dry-run");
        }
        if let Some(directory) = cwd {
            child.current_dir(directory);
            // Preserve a relative configuration override when changing directory for import file references.
            if let Some(config) = env::var_os("PLANE_CONFIG") {
                if let Ok(path) = std::path::absolute(config) {
                    child.env("PLANE_CONFIG", path);
                }
            }
        }
        if let Some((config, workspace)) = &self.project_context {
            child
                .env("PLANE_CONFIG", config)
                .env("PLANE_WORKSPACE", workspace);
        }
        // Long text goes on stdin: one argument is limited to 128 KiB on Linux and the
        // whole command line to about 32,000 characters on Windows.
        let (cli_args, text_input) = move_long_text_to_stdin(command, input.is_none());
        let input = input.or(text_input.as_deref());
        child
            .args(cli_args.iter().map(OsStr::new))
            .args(options)
            .args(if command.starts_with(&["discover"]) {
                &[][..]
            } else {
                &["--json"][..]
            });
        let output = if let Some(input) = input {
            let mut process = child
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(|error| format!("Could not run Plane CLI: {error}"))?;
            let stdin = process.stdin.take();
            std::thread::scope(|scope| {
                scope.spawn(move || {
                    if let Some(mut stdin) = stdin {
                        let _ = stdin.write_all(input.as_bytes());
                    }
                });
                process.wait_with_output()
            })
        } else {
            child.output()
        }
        .map_err(|error| format!("Could not run Plane CLI: {error}"))?;
        let creating_issue = command.starts_with(&["issue", "create"]) && !dry_run;
        if (allow_partial || creating_issue) && output.status.code() == Some(1) {
            if let Ok(summary) = serde_json::from_slice::<Value>(&output.stdout) {
                if (allow_partial && summary["results"].is_array())
                    || (creating_issue
                        && summary["issue"].is_object()
                        && summary["membership"]["ok"].as_bool() == Some(false))
                {
                    return serde_json::from_value(summary).map_err(|error| error.to_string());
                }
            }
        }
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            if let Ok(error) = serde_json::from_str::<CliError>(&stderr) {
                let hint = error
                    .suggested_fix
                    .map(|hint| format!(" {hint}"))
                    .unwrap_or_default();
                return Err(format!("{}{hint}", error.message));
            }
            return Err(if stderr.trim().is_empty() {
                format!("Plane CLI exited with {}.", output.status)
            } else {
                stderr.trim().to_owned()
            });
        }
        if command == ["cycle", "current"]
            && String::from_utf8_lossy(&output.stdout).trim()
                == "No active cycle found in this project."
        {
            return serde_json::from_value(Value::String(
                "No active cycle found in this project.".into(),
            ))
            .map_err(|error| error.to_string());
        }
        serde_json::from_slice(&output.stdout)
            .map_err(|error| format!("Invalid JSON from plane {}: {error}", command[0]))
    }
}

struct TemporaryProjectConfig(PathBuf);

impl TemporaryProjectConfig {
    fn new() -> Result<Self> {
        use std::{
            fs,
            time::{SystemTime, UNIX_EPOCH},
        };
        let source = env::var_os("PLANE_CONFIG")
            .map(PathBuf::from)
            .or_else(|| {
                let preferences = PathBuf::from(env::var_os("PLANE_TUI_PREFERENCES")?);
                Some(preferences.parent()?.join("config.json"))
            })
            .ok_or("Could not locate Plane CLI configuration.")?;
        let content = match fs::read(source) {
            Ok(content) => content,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                br#"{"profiles":[],"context":{}}"#.to_vec()
            }
            Err(error) => return Err(format!("Could not read Plane CLI configuration: {error}")),
        };
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let directory =
            env::temp_dir().join(format!("{TEMPORARY_PREFIX}{}-{nonce}", std::process::id()));
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder
            .create(&directory)
            .map_err(|error| format!("Could not create temporary project context: {error}"))?;
        if let Ok(mut live) = LIVE_TEMPORARY_DIRECTORIES.lock() {
            live.push(directory.clone());
        }
        let temporary = Self(directory);
        let mut options = fs::OpenOptions::new();
        options.create_new(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        options
            .open(temporary.path())
            .and_then(|mut file| file.write_all(&content))
            .map_err(|error| format!("Could not save temporary project context: {error}"))?;
        Ok(temporary)
    }

    fn path(&self) -> PathBuf {
        self.0.join("config.json")
    }
}

impl Drop for TemporaryProjectConfig {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
        if let Ok(mut live) = LIVE_TEMPORARY_DIRECTORIES.lock() {
            live.retain(|directory| directory != &self.0);
        }
    }
}

/// Temporary copies of the CLI configuration hold account tokens. A worker thread
/// owns each copy, so this list lets the main thread remove them when the user
/// quits while a request still runs.
static LIVE_TEMPORARY_DIRECTORIES: std::sync::Mutex<Vec<PathBuf>> =
    std::sync::Mutex::new(Vec::new());

const TEMPORARY_PREFIX: &str = "plane-tui-context-";

/// Removes every temporary configuration copy of this process. Call it on exit and on panic.
pub fn remove_temporary_files() {
    let directories = match LIVE_TEMPORARY_DIRECTORIES.lock() {
        Ok(mut live) => std::mem::take(&mut *live),
        Err(poisoned) => std::mem::take(&mut *poisoned.into_inner()),
    };
    for directory in directories {
        let _ = std::fs::remove_dir_all(directory);
    }
}

/// Removes copies that an earlier process left behind, for example after it was killed.
pub fn remove_stale_temporary_files() {
    let Ok(entries) = std::fs::read_dir(env::temp_dir()) else {
        return;
    };
    let cutoff = std::time::SystemTime::now() - std::time::Duration::from_secs(60 * 60);
    for entry in entries.flatten() {
        let stale = entry
            .file_name()
            .to_str()
            .is_some_and(|name| name.starts_with(TEMPORARY_PREFIX))
            && entry
                .metadata()
                .and_then(|metadata| metadata.modified())
                .is_ok_and(|modified| modified < cutoff);
        if stale {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

const STDIN_TEXT_FLAGS: [&str; 4] = [
    "--description-markdown=",
    "--description-html=",
    "--message=",
    "--content=",
];

/// Replaces the first long text argument with `--value-from-stdin=<flag>` and returns its text.
fn move_long_text_to_stdin(command: &[&str], stdin_free: bool) -> (Vec<String>, Option<String>) {
    let mut text = None;
    let args = command
        .iter()
        .map(|arg| {
            if stdin_free && text.is_none() {
                if let Some(prefix) = STDIN_TEXT_FLAGS.iter().find(|flag| arg.starts_with(**flag)) {
                    text = Some(arg[prefix.len()..].to_owned());
                    return format!("--value-from-stdin={}", &prefix[..prefix.len() - 1]);
                }
            }
            (*arg).to_owned()
        })
        .collect();
    (args, text)
}

#[cfg(test)]
mod stdin_text_tests {
    use super::move_long_text_to_stdin;

    #[test]
    fn moves_the_first_long_text_argument_to_stdin() {
        let text = "a".repeat(200_000);
        let arg = format!("--description-markdown={text}");
        let (args, input) =
            move_long_text_to_stdin(&["issue", "update", "1", &arg, "--title=T"], true);
        assert_eq!(
            args,
            [
                "issue",
                "update",
                "1",
                "--value-from-stdin=--description-markdown",
                "--title=T"
            ]
        );
        assert_eq!(input.as_deref(), Some(text.as_str()));
    }

    #[test]
    fn keeps_arguments_when_stdin_is_in_use() {
        let (args, input) = move_long_text_to_stdin(&["comment", "add", "--message=hi"], false);
        assert_eq!(args, ["comment", "add", "--message=hi"]);
        assert!(input.is_none());
    }
}

#[derive(Deserialize)]
struct CliError {
    message: String,
    #[serde(rename = "suggestedFix")]
    suggested_fix: Option<String>,
}

const ISSUE_FIELDS: &str = "id,identifier,title,state,state_id,priority,dueDate,startDate,projectId,assignees,labels,label_ids,updatedAt";
