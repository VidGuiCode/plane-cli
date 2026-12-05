# Command reference

[Documentation](README.md) · [Setup](setup.md) · [Automation](automation.md)

Run `plane --help` for the command groups or `plane issue update --help` for a command's arguments and flags.

| Group | Subcommands |
| --- | --- |
| `account` | `list`, `use`, `show`, `remove` |
| `workspace` | `list`, `use` |
| `project` | `list`, `use`, `show`, `create`, `update` |
| `issue` | `list`, `mine`, `get` (`view`), `create`, `bulk-create`, `update`, `move`, `delete`, `close`, `reopen`, `open` |
| `cycle` | `list`, `current`, `issues`, `create`, `update`, `ensure`, `add`, `remove`, `delete` |
| `module` | `list`, `issues`, `create`, `update`, `ensure`, `add`, `remove`, `delete` |
| `label` | `list`, `create`, `ensure`, `update`, `delete`, `add`, `remove` |
| `comment` | `list`, `add`, `update`, `delete` |
| `page` | `list`, `get` (`view`), `search`, `create`, `archive`, `unarchive`, `update`, `delete` |
| `state`, `members` | `list` |
| `discover` | `context`, `projects`, `issue-inputs`, `states`, `members`, `labels`, `cycles`, `modules` |

Standalone commands include `login`, `logout`, `profile`, `where`, `dashboard`, `upgrade`, and `completion <bash|zsh|fish>`.

## Terminal dashboard

Build the companion binary from a checkout with Node.js and stable Rust installed.

```bash
npm ci
npm run build
cargo build --locked --release --manifest-path tui/Cargo.toml
PLANE_TUI_BIN="$PWD/tui/target/release/plane-tui" node dist/cli.js dashboard --demo
```

In PowerShell, set `$env:PLANE_TUI_BIN = (Resolve-Path .\tui\target\release\plane-tui.exe).Path` before running `node dist/cli.js dashboard --demo`. With the updated CLI installed and the companion binary on your PATH, run `plane dashboard --demo` directly.

To prepare a native dashboard package from an already built checkout, run `node tui/scripts/package.mjs`. Its output directory contains the existing npm CLI package, the native `plane-tui` executable, and SHA-256 checksums. Tagged releases build separate dashboard archives for macOS (Intel and Apple Silicon), Linux (x64 and ARM64), and Windows (x64). Extract the archive for your platform, install its CLI tarball with npm, and put the companion executable on PATH or point `PLANE_TUI_BIN` at it.

Demo mode opens a populated board in Studio Refresh, one of six sample projects across two local workspaces. Open `STUDIO-1` or `STUDIO-2` to see formatted work items and try the ticket controls. Issues, comments, project resources, preferences, and time entries reset each time you open it. Creating or editing a project in demo mode displays the CLI dry run. Use `--layout list` to start in the list or `--layout board` to open a configured workspace's board.

The dashboard opens your assigned issues in the active project. Project and workspace choices apply to the session. Account switching selects the active CLI account. Use `--dry-run` to browse in read-only mode.

| Key | Action |
| --- | --- |
| ↑ / ↓ or `k` / `j` | Navigate or scroll |
| ← / → | Move between board columns |
| Ctrl+B | Focus the workspace sidebar or return to Work Items |
| `+` / `-` / `0` | Enlarge the view, shrink it, or reset. Hold Ctrl while typing in an editor or form |
| Enter | Open an issue or accept the selected choice |
| `n` | Create a work item, or add a sub-item from an open ticket |
| `/` | Filter the loaded list by issue identifier or title |
| Ctrl+K | Search project names and work item identifiers, titles, and descriptions across the workspace. An empty query shows recent work items and projects |
| `f` | Filter by assignee, label, priority, state, due date, or last update. A project also supports cycle and module filters |
| `m` | Open quick views, including the current cycle in a project |
| `d` / `o` | Toggle the table or choose a sort order |
| Space / `B` | Mark work items and preview a batch update |
| `I` | Validate a JSON or YAML import for the selected project |
| Tab | Toggle between my issues and all issues |
| `g` / `b` | Toggle workspace scope or the board |
| `p` / `w` / `a` | Choose a project, workspace, or account |
| `v` / `V` | Open or save a view |
| `s` | Choose a workflow state for the issue, then press Enter to apply it |
| `:` | Open Actions. Press `/` to find an action by name |
| `t` | Choose a theme |
| `x` / `h` | Start or stop the demo timer, or open demo time history and totals |
| `r` | Refresh the current list or issue |
| `?` | Show keyboard shortcuts |
| Esc | Go back, cancel a picker, or clear the filter |
| `q` | Quit outside the filter editor |

Use Actions to create and edit projects, manage work items and comments, and work with cycles, modules, labels, or pages. You can choose a cycle or module in the new work item form. Project administration uses the selected dashboard project. Project page operations depend on the Plane API available on the configured instance.

Moving a ticket requires reviewing the CLI's plan and confirming it. The CLI creates a new ticket in the destination and deletes the original. It carries over the title, description, priority and dates, and maps the state. Comments, attachments, links, relations, labels and assignees are left behind. Deleting a ticket also requires confirmation.

Zoom gives work items more space and hides side panels in Focus view. When the dashboard detects OSC 66 text sizing and the terminal window has enough rows and columns, the larger views also double the text size. Other terminals keep their configured font size. In macOS Terminal, use Command-Plus and Command-Minus for font size.

In a form, press Ctrl+L to look up available values such as members, labels, workflow states, and destination projects. In multi-value pickers, Tab marks each value and Enter fills the field. Press Ctrl+E on a description or comment to write across multiple lines. Ctrl+P previews the text or shows the CLI dry run from a form. Ctrl+T switches the editor between Markdown and HTML source. In HTML mode, `@` looks up a workspace member. Ctrl+S copies the draft into the form. Enter submits the form. Esc in the editor keeps the draft locally so you can resume it later.

Batch edits and imports always open a CLI dry run before sending changes. Esc returns to the form with its values intact. After a partial update, failed work items remain marked and closing the report returns to the edit form. Views and unsent drafts are local dashboard preferences. A successfully submitted draft is cleared.

An open ticket has a larger reading pane with headings, emphasis, links, mentions, lists, and code. Use `z` to expand or restore it, `e` to edit, `c` for comments, `l` for description links, `y` for the sharing URL, `o` to open the ticket in Plane, and `v` for votes and subscription status. The `:` menu includes attached links, attachments, activity, relations, and sub-items. Live votes, subscriptions, and relations need Plane API v2 and the corresponding token scopes. Description links open a URL preview in demo mode.

The theme picker includes the Plane palette and Solidtime's Default, Graphite, Yaru, Discord, Spotify, Crimson, Midnight, Evergreen, Ember, Paper, Porcelain, Sandstone, and Matcha palettes. Pass a session override such as `plane dashboard --demo --theme Matcha` when launching.

## Issue references and lists

Use `42` for an issue in the active project, `PROJ-42` to identify a project and sequence number, or a full issue UUID. If an imported project contains duplicate sequence numbers, use the UUID of the issue you intend to change.

Commands that support multiple issue refs accept comma-separated values. For example, `plane issue update PROJ-42,PROJ-43 --priority high` applies the same update to both issues. To apply distinct changes, use [JSON batch updates](automation.md#update-issues-from-json). `module add` and `cycle add` also accept a repeatable `--issues <refs>` option instead of the positional list: `plane module add "Website Deployment" --issues ROADMAP-157,158`.

Use `--columns` to choose table columns for `issue list` or `issue mine`. With `--json`, use `--fields` to select fields from `issue list`, `issue mine`, or `issue get`. Use `--search <query>` on `issue list` or `issue mine` to filter by keyword in the title, identifier (`PROJ-42`), or stripped description, case-insensitively. It combines with `--state`, `--priority`, `--assignee`, and `--updated-since`.

Pass `--project ALL` to `issue list` or `issue mine` to list issues across every project in the workspace in one call. All filters apply per project, and each row keeps its own `PROJ-N` identifier and `projectId`.

| JSON field | API alias |
| --- | --- |
| `projectId` | `project_id` |
| `sequence` | `sequence_id` |
| `title` | `name` |
| `state` | `state_name` (name), `state_id` (ID) |
| `labels` | `label_ids` (UUIDs) |
| `dueDate` | `target_date` |
| `startDate` | `start_date` |
| `createdAt` | `created_at` |
| `updatedAt` | `updated_at` |

Common fields also include `id`, `identifier`, `priority`, `assignees`, `parent`, and `description`.
The single-issue JSON response also includes a plain-text `descriptionText` field.

## Rich text and parent links

Use `--description-html` for issue descriptions and `--content-html` for project pages. Each is mutually exclusive with its plain-text counterpart (`--description` or `--content`). Plane CLI sends supplied HTML as-is, and Plane may sanitize it when storing it. You can pass an empty value on update to clear the content.

```bash
plane issue create --title "Release plan" --description-html '<h2>Plan</h2><ul><li>Ship</li></ul>'
plane issue update PROJ-42 --description-html '<h2>Updated plan</h2><p>Ready</p>'
plane page create "Release plan" --content-html '<h2>Plan</h2><p>Ready</p>'
plane issue update PROJ-42 --parent none
```

Use a parent issue ref to set a parent or `none` to clear it. When passing refs on the command line, change a parent on one issue at a time.

Use `--description-file <path>` on issue creation or update to read a UTF-8 plain-text description and preserve its line breaks. Use `--description-file -` to read from stdin and pass `--title` when creating an issue this way. Choose one of `--description`, `--description-html`, `--description-file`, and `--description-markdown`.

`--description-markdown <markdown>` converts a Markdown subset (headings, lists, bold/italic, inline code, links, blockquotes, fenced code) to HTML before sending; raw HTML in the input is escaped. Use `issue get --markdown` to read a stored description back as Markdown.

```bash
plane issue create --title "Release plan" --description-file plan.txt
plane issue update PROJ-42 --description-file - < revised-plan.txt
```

`issue create --validate-only` checks issue inputs and existing resources and returns a JSON preview. A missing named label fails validation by default. Use `--create-labels` to create missing names or `--ignore-missing-labels` to skip them. The same flags apply to bulk creation. [Create issues in bulk](automation.md#create-issues-from-json-or-yaml)

## Project pages

Plane CLI uses the project-pages public API. Availability varies by Plane edition and API version. Run `plane discover context --project PROJ` and check `capabilities.pages` to see whether the list endpoint is available. The probe reports baseline operations and cannot confirm update or delete support.

`page update <page-uuid>` uses `PUT` by default. Pass `--method PATCH` for an instance that supports PATCH. The selected method appears in the dry-run preview. You can update just the name, just the body, or both. Supplying content replaces the whole body. HTTP 404 or 405 errors identify the method and path.

Use `plane page archive "Release plan"` to retire a page and `plane page unarchive "Release plan"` to restore it.
