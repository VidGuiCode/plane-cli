use crate::{backend::Project, workflow::Draft};
use serde::{Deserialize, Serialize};
use std::{env, fs, io, path::PathBuf};

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Filters {
    pub assignee: String,
    pub label: String,
    pub priority: String,
    pub due: String,
    pub state: String,
    pub updated: String,
    pub cycle: String,
    pub module: String,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct View {
    pub name: String,
    pub filters: Filters,
    pub query: String,
    pub mine: bool,
    pub workspace_wide: bool,
    pub board: bool,
    #[serde(default)]
    pub table: bool,
    #[serde(default)]
    pub sort: Sort,
    #[serde(default)]
    pub account: Option<String>,
    #[serde(default)]
    pub workspace: Option<String>,
    #[serde(default)]
    pub project: Option<Project>,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
pub enum Sort {
    #[default]
    Original,
    Due,
    Priority,
    Updated,
    Identifier,
}
impl Sort {
    pub const ITEMS: [Self; 5] = [
        Self::Original,
        Self::Due,
        Self::Priority,
        Self::Updated,
        Self::Identifier,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Original => "Default order",
            Self::Due => "Due date",
            Self::Priority => "Priority",
            Self::Updated => "Last updated",
            Self::Identifier => "Identifier",
        }
    }
}

#[derive(Clone, Copy)]
pub enum Preset {
    Mine,
    All,
    Blocked,
    Unscheduled,
    CurrentCycle,
}

impl Preset {
    pub const ITEMS: [Self; 5] = [
        Self::Mine,
        Self::All,
        Self::Blocked,
        Self::Unscheduled,
        Self::CurrentCycle,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Mine => "Assigned to me",
            Self::All => "All work items",
            Self::Blocked => "Blocked state",
            Self::Unscheduled => "No due date",
            Self::CurrentCycle => "Current cycle",
        }
    }
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Preferences {
    pub theme: String,
    pub views: Vec<View>,
    pub drafts: std::collections::BTreeMap<String, Draft>,
}

impl Preferences {
    fn path() -> Option<PathBuf> {
        env::var_os("PLANE_TUI_PREFERENCES").map(PathBuf::from)
    }

    pub fn load() -> Self {
        Self::path()
            .and_then(|path| fs::read(path).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> io::Result<()> {
        let path =
            Self::path().ok_or_else(|| io::Error::other("Dashboard settings path unavailable"))?;
        if let Some(parent) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            fs::create_dir_all(parent)?;
        }
        let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
        // The file holds unsent ticket drafts and account names: only the owner may read it.
        let mut options = fs::OpenOptions::new();
        options.create(true).write(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        {
            use std::io::Write;
            let mut file = options.open(&temporary)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                file.set_permissions(fs::Permissions::from_mode(0o600))?;
            }
            file.write_all(&serde_json::to_vec_pretty(self)?)?;
        }
        let result = fs::rename(&temporary, path);
        if result.is_err() {
            let _ = fs::remove_file(temporary);
        }
        result
    }
}
