#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    Show,
    Refresh,
    Comments,
}

#[derive(Clone, Copy)]
pub struct Field {
    pub label: &'static str,
    pub flag: Option<&'static str>,
    pub required: bool,
}

#[derive(Clone, Copy)]
pub struct Action {
    pub title: &'static str,
    pub command: &'static [&'static str],
    pub fields: &'static [Field],
    pub write: bool,
    pub destructive: bool,
    pub selected_issue: bool,
    pub effect: Effect,
}

const fn field(label: &'static str, flag: &'static str, required: bool) -> Field {
    Field {
        label,
        flag: Some(flag),
        required,
    }
}
const fn positional(label: &'static str) -> Field {
    Field {
        label,
        flag: None,
        required: true,
    }
}

macro_rules! action {
    ($title:literal, $group:literal, $verb:literal, $effect:ident, $write:expr, $delete:expr, $selected:expr, [$($fields:expr),* $(,)?]) => {
        Action {
            title: $title, command: &[$group, $verb], fields: &[$($fields),*],
            effect: Effect::$effect, write: $write, destructive: $delete, selected_issue: $selected,
        }
    };
}

const TITLE: Field = field("Title", "--title", false);
const DESCRIPTION: Field = field("Description (Markdown)", "--description-markdown", false);
const PRIORITY: Field = field(
    "Priority (urgent, high, medium, low, none)",
    "--priority",
    false,
);
const STATE: Field = field("State name or ID", "--state", false);
const DUE: Field = field("Due date (YYYY-MM-DD or none when editing)", "--due", false);
const START: Field = field(
    "Start date (YYYY-MM-DD or none when editing)",
    "--start",
    false,
);
const ASSIGNEE: Field = field("Assignee (name, email, UUID, or me)", "--assignee", false);
const LABEL: Field = field("Label name", "--label", false);
const NAME: Field = field("New name", "--name", false);
const TEXT: Field = field("Description", "--description", false);
const CONTENT: Field = field("Page content", "--content", false);
const COLOR: Field = field("New color (hex)", "--color", false);

pub const ACTIONS: &[Action] = &[
    action!(
        "Create project",
        "project",
        "create",
        Show,
        true,
        false,
        false,
        [
            positional("Project name"),
            field("Project identifier", "--identifier", true),
            TEXT,
            field("Visibility (0 public, 2 private)", "--network", false)
        ]
    ),
    action!(
        "Edit project",
        "project",
        "update",
        Show,
        true,
        false,
        false,
        [
            NAME,
            TEXT,
            field("Visibility (0 public, 2 private)", "--network", false)
        ]
    ),
    action!(
        "Open ticket in Plane",
        "issue",
        "open",
        Show,
        false,
        false,
        true,
        []
    ),
    action!(
        "Close issue",
        "issue",
        "close",
        Refresh,
        true,
        false,
        true,
        []
    ),
    action!(
        "Reopen issue",
        "issue",
        "reopen",
        Refresh,
        true,
        false,
        true,
        []
    ),
    action!(
        "Delete issue",
        "issue",
        "delete",
        Refresh,
        true,
        true,
        true,
        []
    ),
    action!(
        "Move issue to project",
        "issue",
        "move",
        Refresh,
        true,
        true,
        true,
        [field("Target project", "--to-project", true)]
    ),
    Action {
        title: "Copy issue to project",
        command: &["issue", "move", "--copy"],
        fields: &[field("Target project", "--to-project", true)],
        write: true,
        destructive: false,
        selected_issue: true,
        effect: Effect::Refresh,
    },
    action!(
        "Current cycle",
        "cycle",
        "current",
        Show,
        false,
        false,
        false,
        []
    ),
    action!(
        "Create issue",
        "issue",
        "create",
        Refresh,
        true,
        false,
        false,
        [
            field("Title", "--title", true),
            DESCRIPTION,
            PRIORITY,
            STATE,
            ASSIGNEE,
            LABEL,
            START,
            DUE,
            field("Cycle name or UUID", "--cycle", false),
            field("Module name or UUID", "--module", false)
        ]
    ),
    action!(
        "Edit selected issue",
        "issue",
        "update",
        Refresh,
        true,
        false,
        true,
        [
            TITLE,
            DESCRIPTION,
            PRIORITY,
            STATE,
            ASSIGNEE,
            LABEL,
            START,
            DUE,
            field("Parent reference (or none)", "--parent", false)
        ]
    ),
    action!(
        "Bulk edit issues",
        "issue",
        "update",
        Refresh,
        true,
        false,
        false,
        [
            positional("Issue references, comma-separated"),
            PRIORITY,
            STATE,
            ASSIGNEE,
            LABEL,
            START,
            DUE
        ]
    ),
    action!(
        "List comments",
        "comment",
        "list",
        Show,
        false,
        false,
        true,
        []
    ),
    action!(
        "Add comment",
        "comment",
        "add",
        Comments,
        true,
        false,
        true,
        [field("Comment", "--message", true)]
    ),
    action!(
        "Edit comment",
        "comment",
        "update",
        Comments,
        true,
        false,
        true,
        [
            positional("Comment ID"),
            field("Comment", "--message", true)
        ]
    ),
    action!(
        "Delete comment",
        "comment",
        "delete",
        Comments,
        true,
        true,
        true,
        [positional("Comment ID")]
    ),
    action!(
        "List cycles",
        "cycle",
        "list",
        Show,
        false,
        false,
        false,
        []
    ),
    action!(
        "List issues in a cycle",
        "cycle",
        "issues",
        Show,
        false,
        false,
        false,
        [positional("Cycle name or UUID")]
    ),
    action!(
        "Create cycle",
        "cycle",
        "create",
        Show,
        true,
        false,
        false,
        [
            positional("Cycle name"),
            TEXT,
            START,
            field("End date", "--end", false)
        ]
    ),
    action!(
        "Edit cycle",
        "cycle",
        "update",
        Show,
        true,
        false,
        false,
        [
            positional("Cycle name or UUID"),
            NAME,
            TEXT,
            START,
            field("End date", "--end", false)
        ]
    ),
    action!(
        "Add selected issue to a cycle",
        "cycle",
        "add",
        Show,
        true,
        false,
        true,
        [positional("Cycle name or UUID")]
    ),
    action!(
        "Remove selected issue from a cycle",
        "cycle",
        "remove",
        Show,
        true,
        false,
        true,
        [positional("Cycle name or UUID")]
    ),
    action!(
        "Delete cycle",
        "cycle",
        "delete",
        Show,
        true,
        true,
        false,
        [positional("Cycle name or UUID")]
    ),
    action!(
        "List modules",
        "module",
        "list",
        Show,
        false,
        false,
        false,
        []
    ),
    action!(
        "List issues in a module",
        "module",
        "issues",
        Show,
        false,
        false,
        false,
        [positional("Module name or UUID")]
    ),
    action!(
        "Create module",
        "module",
        "create",
        Show,
        true,
        false,
        false,
        [
            positional("Module name"),
            TEXT,
            field("Status", "--status", false),
            START,
            field("Target date", "--target", false),
            field("Lead", "--lead", false)
        ]
    ),
    action!(
        "Edit module",
        "module",
        "update",
        Show,
        true,
        false,
        false,
        [
            positional("Module name or UUID"),
            NAME,
            TEXT,
            field("Status", "--status", false),
            START,
            field("Target date", "--target", false),
            field("Lead", "--lead", false)
        ]
    ),
    action!(
        "Add selected issue to a module",
        "module",
        "add",
        Show,
        true,
        false,
        true,
        [positional("Module name or UUID")]
    ),
    action!(
        "Remove selected issue from a module",
        "module",
        "remove",
        Show,
        true,
        false,
        true,
        [positional("Module name or UUID")]
    ),
    action!(
        "Delete module",
        "module",
        "delete",
        Show,
        true,
        true,
        false,
        [positional("Module name or UUID")]
    ),
    action!(
        "List labels",
        "label",
        "list",
        Show,
        false,
        false,
        false,
        []
    ),
    action!(
        "Create label",
        "label",
        "create",
        Show,
        true,
        false,
        false,
        [positional("Label name"), positional("Color (hex)")]
    ),
    action!(
        "Edit label",
        "label",
        "update",
        Show,
        true,
        false,
        false,
        [positional("Label name or UUID"), NAME, COLOR]
    ),
    action!(
        "Add label to selected issue",
        "label",
        "add",
        Refresh,
        true,
        false,
        true,
        [positional("Label name or UUID")]
    ),
    action!(
        "Remove label from selected issue",
        "label",
        "remove",
        Refresh,
        true,
        false,
        true,
        [positional("Label name or UUID")]
    ),
    action!(
        "Delete label",
        "label",
        "delete",
        Show,
        true,
        true,
        false,
        [positional("Label name or UUID")]
    ),
    action!(
        "List project pages",
        "page",
        "list",
        Show,
        false,
        false,
        false,
        []
    ),
    action!(
        "Read project page",
        "page",
        "get",
        Show,
        false,
        false,
        false,
        [positional("Page name or UUID")]
    ),
    action!(
        "Search project pages",
        "page",
        "search",
        Show,
        false,
        false,
        false,
        [positional("Search query")]
    ),
    action!(
        "Create project page",
        "page",
        "create",
        Show,
        true,
        false,
        false,
        [
            positional("Page name"),
            CONTENT,
            field("Access (0 public, 1 private)", "--access", false)
        ]
    ),
    action!(
        "Edit project page",
        "page",
        "update",
        Show,
        true,
        false,
        false,
        [positional("Page UUID"), NAME, CONTENT]
    ),
    action!(
        "Archive project page",
        "page",
        "archive",
        Show,
        true,
        true,
        false,
        [positional("Page name or UUID")]
    ),
    action!(
        "Restore project page",
        "page",
        "unarchive",
        Show,
        true,
        false,
        false,
        [positional("Page name or UUID")]
    ),
    action!(
        "Delete project page",
        "page",
        "delete",
        Show,
        true,
        true,
        false,
        [positional("Page UUID")]
    ),
];

pub struct Invocation {
    pub action: Action,
    pub description_html: bool,
    pub description_edited: bool,
    pub issue: Option<String>,
    pub values: Vec<String>,
}

impl Invocation {
    pub fn moves_issue(&self) -> bool {
        self.action.command == ["issue", "move"]
    }

    pub fn args(&self) -> Result<Vec<String>, String> {
        let mut args = self
            .action
            .command
            .iter()
            .map(|value| (*value).to_owned())
            .collect::<Vec<_>>();
        let comment_id_first =
            self.action.effect == Effect::Comments && self.action.command[1] != "add";
        let creating_child =
            self.action.selected_issue && self.action.command == ["issue", "create"];
        if self.action.selected_issue && !comment_id_first {
            let issue = self.issue.clone().ok_or("Select an issue first.")?;
            if creating_child {
                args.push(format!("--parent={issue}"));
            } else {
                args.push(issue);
            }
        }
        for (field, raw) in self.action.fields.iter().zip(&self.values) {
            let value = raw.trim();
            if value.is_empty()
                && !(self.description_edited && field.flag == Some("--description-markdown"))
            {
                if field.required {
                    return Err(format!("{} is required.", field.label));
                }
                continue;
            }
            if let Some(flag) = field.flag {
                // Pickers provide stable identifiers; Commander accepts repeatable flags.
                if matches!(flag, "--assignee" | "--label") && value.contains(',') {
                    args.extend(
                        value
                            .split(',')
                            .map(str::trim)
                            .filter(|item| !item.is_empty())
                            .map(|item| format!("{flag}={item}")),
                    );
                    continue;
                }
                let flag = if (self.description_html
                    || (self.description_edited && value.is_empty()))
                    && flag == "--description-markdown"
                {
                    "--description-html"
                } else {
                    flag
                };
                let original = if matches!(
                    flag,
                    "--description-markdown" | "--description-html" | "--message" | "--content"
                ) {
                    raw
                } else {
                    value
                };
                args.push(format!("{flag}={original}"));
            } else if value.starts_with('-') {
                return Err(format!("{} cannot start with a dash.", field.label));
            } else {
                args.push(value.to_owned());
            }
        }
        if comment_id_first {
            args.push(self.issue.clone().ok_or("Select an issue first.")?);
        }
        if self.action.command == ["issue", "update"]
            && !self.description_edited
            && self
                .action
                .fields
                .iter()
                .zip(&self.values)
                .all(|(field, value)| field.flag.is_none() || value.trim().is_empty())
        {
            return Err("Fill in at least one field to update.".into());
        }
        Ok(args)
    }
}

pub const SUB_ITEM: Action = action!(
    "Add sub-item",
    "issue",
    "create",
    Refresh,
    true,
    false,
    true,
    [
        field("Title", "--title", true),
        DESCRIPTION,
        PRIORITY,
        STATE,
        ASSIGNEE,
        DUE,
        field("Cycle name or UUID", "--cycle", false),
        field("Module name or UUID", "--module", false)
    ]
);

const fn panel_action(
    title: &'static str,
    command: &'static [&'static str],
    write: bool,
    fields: &'static [Field],
) -> Action {
    Action {
        title,
        command,
        fields,
        write,
        destructive: false,
        selected_issue: true,
        effect: Effect::Show,
    }
}

pub const TICKET_ACTIONS: &[Action] = &[
    SUB_ITEM,
    panel_action(
        "Share work item",
        &["issue", "panel", "--section", "share"],
        false,
        &[],
    ),
    panel_action(
        "Attached links",
        &["issue", "panel", "--section", "links"],
        false,
        &[],
    ),
    panel_action(
        "Add external link",
        &["issue", "panel", "--section", "add-link"],
        true,
        &[
            field("URL", "--url", true),
            field("Link title", "--title", false),
        ],
    ),
    panel_action(
        "List attachments",
        &["issue", "panel", "--section", "attachments"],
        false,
        &[],
    ),
    panel_action(
        "View activity",
        &["issue", "panel", "--section", "activity"],
        false,
        &[],
    ),
    panel_action(
        "View relations",
        &["issue", "panel", "--section", "relations"],
        false,
        &[],
    ),
    panel_action(
        "List sub-items",
        &["issue", "panel", "--section", "sub-items"],
        false,
        &[],
    ),
    panel_action(
        "Votes and subscription",
        &["issue", "panel", "--section", "feedback"],
        false,
        &[],
    ),
    panel_action(
        "Upvote",
        &["issue", "panel", "--section", "upvote"],
        true,
        &[],
    ),
    panel_action(
        "Downvote",
        &["issue", "panel", "--section", "downvote"],
        true,
        &[],
    ),
    panel_action(
        "Withdraw vote",
        &["issue", "panel", "--section", "clear-vote"],
        true,
        &[],
    ),
    panel_action(
        "Toggle subscription",
        &["issue", "panel", "--section", "subscription"],
        true,
        &[],
    ),
];
