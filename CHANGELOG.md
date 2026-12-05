# Changelog

## Unreleased

- `plane dashboard` opens an optional keyboard-driven inbox for browsing, filtering, and changing the state of project issues.
- `plane dashboard --demo` starts a local workspace with sample projects and issues that reset when you quit.
- The dashboard supports workspace-wide issues, a workflow board, filters, saved views, account and workspace selection, and issue and project actions. It includes all 13 Solidtime palettes and a demo timer with history and totals.
- The dashboard has a workspace sidebar, a Work Items toolbar, and a board with workflow lanes and compact issue cards. Demo mode opens a populated board with sample work across six projects.
- Open tickets use a wider reading pane with formatted descriptions, links, and mentions. The ticket toolbar provides editing, comments, sub-items, sharing, and feedback controls, with rich samples in demo mode.
- Empty results from `issue list`, `issue mine`, `project list`, and `state list` return `[]` in JSON mode.
- Empty results from `comment list`, `cycle list`, `label list`, `module list`, `workspace list`, and `account list` also return `[]` in JSON mode.
- `account list --safe` lists saved accounts without tokens.
- `issue panel` reads and changes ticket links, votes, and subscriptions. Dry runs report `apiVersion` and the relative `path`.
- `issue get --json` includes `descriptionText`. Expanded state objects now fill `state_id` (before: `null`). `discover members` includes `userId`.
- Hidden `--value-from-stdin=<flag>` reads the value of `--description-markdown`, `--description-html`, `--message`, or `--content` from stdin. The dashboard uses it, so long descriptions do not hit command-line length limits.
- Dashboard: temporary configuration copies are removed on quit and on panic, and copies older than one hour are removed on start. The settings file is readable only by its owner. A worker error is reported as a failed request. The account picker says that Enter also sets the CLI default account.
- `plane dashboard --demo` removes its temporary directory on SIGTERM and SIGHUP.
- GitHub Actions in all workflows are pinned by commit SHA.
- Reading stdin (`--description-file -`, `--file -`, `--from-json -`) no longer fails with EAGAIN when stdin is a non-blocking pipe.
- `--description-markdown` keeps one list when blank lines separate the items. Before, `1. a` and `2. b` with a blank line between became two lists, each numbered 1.
- `--description-html` removes whitespace-only text between tags (outside `<pre>`). Plane changed each line break between tags into an empty paragraph or an empty list item.

- `module add` and `cycle add` accept a repeatable `--issues <refs>` option (comma-separated) as an alternative to the positional issue list: `plane module add "Website Deployment" --issues ROADMAP-157,158`.
- Markdown descriptions: `--description-markdown <markdown>` on `issue create`/`update` (and `descriptionMarkdown` in bulk specs) converts a safe Markdown subset to HTML; `issue get --markdown` renders the stored description back as Markdown.
- `issue list` and `issue mine` accept `--project ALL` to list issues across every project in the workspace in one call, with all existing filters (`--search`, `--state`, `--priority`, `--assignee`, `--updated-since`, `--fields`, `--columns`) applied per project.
- `issue list` and `issue mine` accept `--search <query>` to filter by keyword in the title, identifier (e.g. `ROADMAP-42`), or stripped description, case-insensitively.
- Structured JSON errors and failed batch rows include the command, retryability, and suggested remediation when available (`command`, `retryable`, `suggestedFix`).
- `discover issue-inputs` advertises the batch surfaces in its `automation` block: `issue update --from-json`, `issue bulk-create --file`, missing-label options, and the description input flags.

## 0.6.0

- Create issues in bulk from JSON or YAML, with read-only validation and dry-run previews.
- Create or skip missing named labels during single issue creation and bulk import.
- Read issue descriptions from UTF-8 files or stdin.

## 0.5.1

### Performance

- **Reuse lookup results across commands** — saved accounts cache project, state, member, and label lookups for 60 seconds. A name miss refreshes the list. A 404 or a successful write to lookup metadata clears affected entries. Use `--no-resolver-cache` to force a fresh lookup for a command.

## 0.5.0

### Features

- **Update issues from JSON** — `plane issue update --from-json <file|->` reads distinct updates from a JSON file or standard input and applies them in one process. The CLI validates the input before writing, reuses project and workspace lookups, and reports individual results in input order. `--dry-run` previews the requests. A failed row gives the command a nonzero exit status while other valid rows can succeed.

## 0.4.6

Fixes the rewrite workflow gaps reported on 2026-10-20.

### Bug fixes

- **Raw HTML input:** `issue create/update --description-html <html>` and `page create/update --content-html <html>` send HTML unchanged, preserving headings and lists without an extra paragraph wrapper. Text and HTML flags are mutually exclusive, including empty values. Updates accept empty text or HTML to clear content; issue round-trip verification now rejects a clear that the API silently ignored.
- **Clear issue parents:** `issue update <ref> --parent none` sends `parent: null` without resolving `none` as an issue. Assigning parents still works, returned parent values are checked, and bulk parent updates remain unsupported.
- **Page update method:** uses `PUT` by default, matching the [current API reference](https://developers.plane.so/api-reference/page/update-project-page). The documented endpoint accepts `name`, `description_html`, or both; content replaces the page body, and omitted fields are not sent. `--method PATCH` retains compatibility with instances that expose PATCH. Dry-run shows the selected method, and there is no automatic fallback between methods.
- **Endpoint diagnostics:** page update/delete errors report the actual method, path, and HTTP status rather than claiming all editions lack these operations. Help text and README reflect instance/version differences. Discovery retains its conservative baseline operation list; a list probe cannot establish update/delete support.
- **Project UUID references:** `project use <uuid>` and `--project <uuid>` resolve IDs copied from browser URLs while preserving identifier/name matching.

### Included since the previous published release (v0.4.4)

The v0.4.5 changes below were implemented locally but were not published separately. They are included in v0.4.6: page archive/unarchive, required HTML in page creation, `--access`, and discovery's baseline page operations. The earlier universal update/delete limitation described under v0.4.5 is superseded by this release's documented PUT support and endpoint-specific diagnostics.

### Validation

- **Validation:** 167 tests passed and 7 opt-in live tests were skipped. The build, lint, formatting, and an offline install and smoke test of the v0.4.6 tarball passed. Regression tests cover outgoing HTML, empty updates, parent assignment and clearing, method selection, dry-run output, and error handling. A separate live check confirmed page updates via `PUT` on one configured Plane instance.

## 0.4.5 (included in 0.4.6)

Added support for the project-page operations documented at the time for Plane Cloud and Commercial/Airgapped editions on the token-authenticated `/api/v1` API. The Community self-hosted instance tested at the time returned 404. Mocked-transport tests cover the documented API behavior. Live verification against a Cloud or Commercial instance is pending.

### Features
- **`plane page archive <page>` / `plane page unarchive <page>`** — the documented page lifecycle operations (`POST`/`DELETE …/pages/{id}/archive/`, 204 No Content responses; bodyless POST via a new internal `postVoid` client verb). Accepts name or UUID like `get` does, supports `--dry-run` and `--json` (success envelope `{ success, action, pageId, projectId, workspace }`), and is the supported alternative to delete.
- **`page create` commercial-correct body** — the documented create endpoint requires `description_html`, so it is always sent (default `<p></p>` when no `--content`); a contentless create is no longer a 400 against commercial instances. New `--access <0|1>` option (0 = public, default; 1 = private), validated before any network call.

### Error Messages
- **`page update` / `page delete` diagnostics** — added specific messages for 404 and 405 responses based on the API documentation available at the time. The v0.4.6 behavior above supersedes those messages. [Original upstream issue](https://github.com/makeplane/plane/issues/8598)

### Polish
- **`capabilities.pages` reports the operation level** — when the pages probe succeeds, `discover context`/`issue-inputs` include `operations: ["list", "get", "create", "archive"]` (static per the documented public API; `archive` covers both directions of the archive/unarchive sub-endpoint); unsupported/unknown keeps `{ supported, reason }` plus `operations: []` for schema stability.

### Testing
- New `tests/commands/page.test.ts` (archive/unarchive dry-run previews, 204 success envelopes, 404 wrap; create body defaults and `--access` validation; update/delete 404/405 wraps and passthrough of other statuses). `discover.test.ts` extended for the `operations` array.

## 0.4.4

Closes the two verification items left open by v0.4.3 (both implemented offline against documented field names, never confirmed live) plus one agent-facing discovery nicety. The local research notes are `context/research/lessons-learned/pages-support-root-cause.md` and `context/research/lessons-learned/production-use-gap-report.md`.

### Polish
- **`discover` advertises Plane Pages (un)support** — `discover context` and `discover issue-inputs` now include an additive `capabilities.pages` field (`{ supported, reason }`) so AI agents can skip the Pages surface instead of probing and hitting a 404. The probe is a lightweight, non-fatal GET of the project-pages endpoint: a 404 reports `supported: false`, a success reports `supported: true`, and any probe error (or no project in context) reports `supported: null` — the probe can never make `discover` fail, and `--json` output stays pure JSON.

### Verification
- **Module `lead` write key confirmed live** — verified against a real work-items instance that `module update`/`create --lead` must send body key `lead` (not `lead_id`): `PATCH { lead }` persists on read-back, while `PATCH { lead_id }` is silently ignored. The v0.4.3 mapping was already correct; the code comment is updated from "unverified offline" to live-confirmed. No behavior change.
- **Member-role field shape confirmed live** — the token-authenticated workspace `members/` endpoint returns role as a top-level `role` field (no nested/annotated shape on this instance), which the v0.4.3 `getMemberRole` helper already reads correctly. No behavior change. (Note: the endpoint reports the same role value for every member on that instance — an upstream public-API data quirk, not a field-mapping bug the CLI can remap.)

## 0.4.3

Clears the actionable items from the 2026-07-10 production-use gap report. The local research note is `context/research/lessons-learned/production-use-gap-report.md`.

### Bug fixes
- **Ambiguous sequence refs no longer resolve to the wrong issue** — `findIssueBySeq` picked the first of any issues sharing a `sequence_id` (real in migrated/imported projects) and mutated it while reporting success. It now aborts on duplicates, listing every candidate by UUID + state + title, and requires an unambiguous UUID. **P1 / data-integrity.**
- **`members list` no longer shows every member as "Viewer"** — role was read as a raw top-level field while name/email tolerate three API shapes. Added a `getMemberRole` helper (nested `member.role` → annotated `member__role` → top-level `role`) and render `-` when role is genuinely absent.
- **Unknown `--fields` names no longer fail silently** — `issue get`/`list`/`mine` now emit a stderr warning naming unrecognized fields and listing the valid normalized names; stdout stays pure JSON.

### Features
- **`plane module update` / `plane cycle update`** — update a module (`--name`, `--description`, `--status`, `--start`→`start_date`, `--target`→`target_date`, `--lead`) or cycle (`--name`, `--description`, `--start`→`start_date`, `--end`→`end_date`) in place. The same property options were added to module/cycle `create` and `ensure`, so structures can be born fully specified. Both `update` commands require at least one option and support `--dry-run`/`--json`.
- **`--module` / `--cycle` on `issue create`** — join a module/cycle at creation. Membership is resolved up-front and POSTed after create; `--dry-run` previews the create plus each membership call, and a membership failure after the issue exists reports partial success with a non-zero exit and the created UUID.

### Polish
- **Tracking columns on `issue list` / `issue mine`** — added `--columns <list>` (id, title, state, priority, due, start, assignee, labels, uuid, created, updated); the default table now includes `DUE`. Unknown column names error before any network call.

### Confirmations
- Single-issue mutations (`issue update`/`close`/`reopen`/`delete`, `module add`/`remove`, `cycle add`/`remove`) now print the resolved issue UUID, so a wrong target is visible even when resolution is unambiguous.

### Testing
- Added resolver tests for duplicate-sequence resolution, `getMemberRole` across all member shapes, and unknown-field detection; command tests for the `--fields` stderr warning, `--columns`, `issue create --module/--cycle` dry-run, and `module`/`cycle update` dry-run.

## 0.4.2

Stability and workflow release. Clears confirmed open bugs, adds idempotent label creation, and hardens CI and the release process.

### Bug fixes
- Fixed the doubled identifier on `issue close` / `reopen` / `delete` — confirmation strings now print `PROJ-N` once, derived from the resolved sequence id instead of the raw argument
- Fixed normalized `--json` output so `label_ids` exposes label UUIDs and `labels` exposes names

### Features
- Added `plane label ensure <name> [color]` — idempotent label creation for agent workflows, mirroring `module ensure` / `cycle ensure`; advertised in `discover issue-inputs`

### Workflow / Reliability
- CI now runs lint + format:check on every push and PR, catching style/format drift before release
- The smoke test reads the version from `package.json`, removing the hardcoded-version footgun
- Automated release on tag push: pushing a `vX.Y.Z` tag builds, tests, verify-packs, creates the GitHub release, and uploads the `.tgz`
- Documented the Windows / PowerShell install workaround (`plane.cmd` / execution policy) in the README

## 0.4.1

### Bug fixes
- Fixed cycle issue membership commands to use Plane's `cycle-issues` endpoint for `cycle current`, `cycle issues`, `cycle add`, and `cycle remove`
- Improved the 404 hint for cycle membership endpoint failures so a resolved cycle is not reported as missing

### Testing
- Added command tests for cycle issue listing and removal through the `cycle-issues` endpoint

## 0.4.0

### Features
- Added `plane module ensure <name>` and `plane cycle ensure <name>` for idempotent automation workflows
- Added bulk module and cycle assignment with comma-separated issue refs, e.g. `plane module add ROADMAP-157,158,159 "Website Deployment"`
- Added `plane page search <query>` and name-based `plane page get <page>` lookup
- Updated `discover issue-inputs` to advertise comma-separated issue refs, ensure commands, and bulk assignment commands

### Reliability
- Added runtime round-trip assertions for `issue update` so the CLI exits non-zero if Plane silently ignores requested fields
- Fixed `cycle create` to include `project_id` in the request body
- Improved page endpoint compatibility errors when a Plane instance/API version returns 404 for project pages

### Testing
- Added command-level tests for cycle/module ensure, bulk assignment, and issue update round-trip validation

## 0.3.2

### Bug fixes
- Fixed `--due` flag silently dropped on `issue create`, `issue update`, and `issue move` — the request body sent `due_date: "..."` but Plane's API expects `target_date` and silently ignored the wrong key, leaving the due date unset despite the CLI printing `Updated` and exiting zero. Same class of bug as the v0.3.1 `--label` fix
- Fixed `issue get` never displaying the due date — the `Due:` line read `issue.due_date` (the wrong field) so it was always skipped
- Fixed `--json` output field `dueDate` always returning `null` — the normalizer at `resolvers.ts` was reading the wrong source field

### Testing
- Added `tests/smoke/due-date-roundtrip.test.ts` — live regression test gated on `PLANE_CLI_LIVE_TESTS=1` + `PLANE_TEST_PROJECT`, round-trips `--due` on create, update, and clear (`--due none`), mirroring the `label-roundtrip` pattern from v0.3.1
- Added `tests/smoke/issue-update-audit.test.ts` — silent-drop audit for other `issue update` flags: `--priority`, `--description`, `--assignee me`, `--state` (opt-in), `--parent` (opt-in). Guards against future field-name mismatches like the v0.3.1 / v0.3.2 bugs

## 0.3.1

### Bug fixes
- Fixed `--label` flag silently dropped on `issue create`, `issue update`, `label add`, and `label remove` — the request body sent `label_ids: [...]` but Plane's API expects `labels: [...]` and silently ignored the wrong key, leaving issues with no labels attached despite the CLI exiting zero (fixes #19)

### Features
- Added `--label-id <uuid>` on `issue create` and `issue update` as an alternative to `--label` — skips name resolution (no extra API call), and validates the UUID format up front

### Polish
- `--label` help text now says "case-insensitive" so users know they can pass `security`, `Security`, or `SECURITY` interchangeably
- `discover issue-inputs` now lists `labels` (not `label_ids`) as an optional field, matching the actual API payload key

## 0.3.0

### Features
- Added `plane project create <name> --identifier <ID> --description "..." --network 0|2` — full project CRUD from the CLI (fixes #13)
- Added `plane project update` — rename, change description, or update visibility on the active project (fixes #14)
- Added `plane issue move <issue> --to-project <identifier>` — cross-project move via copy+delete with state mapped by group; `--copy` skips the delete (fixes #15)
- Bulk operations: `plane issue update PROJ-1,2,3 --state Done` resolves all refs first, then patches in parallel (fixes #16)
- Multi-filter on `issue list` and `issue mine`: `--state`, `--priority`, and `--assignee` accept comma-separated values, applied in-memory (fixes #17)

## 0.2.6

### Bug fixes
- Fixed `issue create` and `page create` hanging in non-interactive mode when optional fields (description, content) have no default — `ask()` now receives an empty-string default so it returns immediately in non-TTY environments (fixes #8)

### Features
- Added `--name` as an alias for `--title` on `issue update` — matches the Plane API field name, useful for AI agents that discover fields via `plane discover issue-inputs` (fixes #9)
- Added `view` alias for `issue get` and `page get` — `plane issue view PROJ-42` and `plane page view <id>` now work alongside `get` (fixes #10)
- Improved `stripHtml()` to preserve paragraph breaks, line breaks, and list structure instead of collapsing everything to a single line (fixes #11)
- Richer `cycle` and `module` output: types now include progress counters (`totalIssues`, `completedIssues`, etc.), `module list` table shows NAME/STATUS/START/TARGET columns, and `discover cycles`/`discover modules` expose progress fields (fixes #12)

## 0.2.5

### Features
- Added `--assignee me` — resolves the special token `me` to the current authenticated user on `issue list`, `issue create`, and `issue update` (fixes #1)
- Added `plane issue mine` — shortcut for listing issues assigned to the current user (fixes #2)
- Added `plane cycle current` — shows the active cycle and its issues (fixes #3)
- Added `--updated-since <date>` filter on `issue list` — filters issues by last-updated date, useful for "what changed today" queries (fixes #4)
- Added post-pack release verification script (`npm run verify-pack`) — installs the `.tgz` into a temp directory and runs smoke tests before publishing (fixes #5)

### Output consistency
- `issue list --json`, `issue get --json`, `cycle issues --json`, and `module issues --json` now return normalized camelCase fields (state name, identifier string, label names) instead of raw API shapes, closing the gap between `--json` and `--json --fields` (fixes #6)

### Error messages
- API errors now include actionable hints based on HTTP status code (401→check token, 404→verify identifiers, 429→rate limited) (fixes #7)
- Resolver error messages now include more context (e.g., which workspace was searched)

## 0.2.4

### Bug fixes
- Fixed `plane issue list --fields` and `plane issue get --fields` returning empty objects `{}` for every issue — the raw Plane API fields (`id`, `name`, `priority`, `assignees`, `sequence_id`, `updated_at`, etc.) were not accessible by their exact API names because the projection only checked a curated alias map; all raw issue fields are now spread directly into the projection lookup so any field the API returns can be requested by its exact name
- Fixed `--fields` failing when the shell (e.g. PowerShell) splits a comma-separated list like `id,name,title` into separate arguments; the parser now splits on both commas and whitespace so the value is correctly reassembled regardless of how the shell passes it

## 0.2.3

### Bug fixes
- Fixed `plane issue list --fields` and `plane issue get --fields` producing empty objects `{}` when field names match the raw Plane API format — `--fields` now accepts both the normalized camelCase names and common raw API aliases: `name`→`title`, `sequence_id`→`sequence`, `state_name`/`state_id`→`state`, `project_id`→`projectId`, `updated_at`→`updatedAt`, `created_at`→`createdAt`, `due_date`→`dueDate`, `start_date`→`startDate`, `label_ids`→`labels`
- Added `projectId` as a selectable field in `--fields` output (accepts `project_id` alias)

## 0.2.2

### Bug fixes
- Fixed `plane members list` still showing blank NAME and EMAIL columns after 0.2.1 — the most common Plane API format returns members with top-level `display_name` and `email` fields (and `member` as a plain UUID string, not an object); the previous fix only handled the double-underscore annotation format and a nested `member` object, missing this third shape entirely
- Fixed `plane issue list --assignee` still failing with "Member not found" — same root cause; `getMemberDisplayName` and `getMemberEmail` now correctly extract from top-level `display_name`/`email` when `member` is a string UUID
- Fixed `getMemberId` to return the string value of `member` when it is a UUID (rather than falling back to the membership record `id`), so issue assignee filtering passes the correct user UUID to the API

## 0.2.1

### Bug fixes
- Fixed infinite pagination loop that caused `plane discover projects`, `plane issue list`, and all `plane discover` sub-commands to hang indefinitely — Plane API always returns a `next_cursor` even on the last page; the loop now correctly checks `next_page_results` to stop
- Fixed `plane issue list --assignee` crashing with `TypeError: Cannot read properties of undefined (reading 'toLowerCase')` — newer Plane instances return workspace members as a nested `member` object (`member.display_name`, `member.email`) rather than flat `member__display_name`/`member__email` fields; both formats are now handled transparently
- Fixed `plane members list` showing `undefined` for name and email columns — same nested vs flat member format issue
- Fixed `plane discover members` and `plane discover issue-inputs` emitting `undefined` for `displayName`/`email` fields — same root cause
- Fixed `plane help` failing with "too many arguments. Expected 0 arguments but got 1" — Commander.js v13 suppresses the implicit `help` subcommand when `.action()` is registered on the root command; explicitly re-enabled with `.helpCommand(true)`
- Fixed `plane profile` showing `Status: Inactive` for active users — `is_active` is not always present in the `/users/me/` response; `undefined` now defaults to Active instead of Inactive
- Fixed `plane profile` showing `Role: undefined` — `/users/me/` does not return a role (it is workspace-scoped); removed the Role line from plain-text output and from the JSON shape
- Fixed `resolveMember` returning the workspace membership UUID instead of the user UUID on newer API — `member.id` (user UUID) is now preferred over the top-level `id` (membership record UUID) for issue assignee filtering

## 0.2.0

### AI and automation
- Added `plane discover` as the canonical AI-first discovery surface
- Added `plane discover context`, `plane discover projects`, and `plane discover issue-inputs`
- Added normalized discovery commands for states, members, labels, cycles, and modules
- Added `plane profile` and normalized `plane where --json` output
- Added global `--dry-run`, `--no-interactive`, and `--compact` flags
- Added structured JSON error output for JSON-aware workflows
- Added dry-run JSON payload output for issue, comment, page, label, module, cycle, account, project, workspace, login, logout, and issue-open flows
- Added `--json` coverage to more mutating and local-context commands
- Added `--fields` support to `plane issue list` and `plane issue get` for reduced JSON payloads
- Fixed short issue reference resolution so it pages through all issues instead of stopping at 100
- Documented the AI cold-start workflow in README
- Promoted `discover` in CLI help and added a bare `plane` AI start hint

## 0.1.7

### New Commands
- `plane completion <bash|zsh|fish>` — generate shell completion scripts
- `plane issue open <ref>` — open an issue in the default browser
- `plane cycle create <name>` — create a new cycle
- `plane cycle delete <cycle>` — delete a cycle by name or UUID
- `plane module create <name>` — create a new module
- `plane module delete <module>` — delete a module by name or UUID
- `plane label update <label> --name <name> --color <color>` — update an existing label
- `plane comment update <commentId> <issue> --message <text>` — update an existing comment
- `plane page create <name>` — create a new page
- `plane page update <id>` — update an existing page
- `plane page delete <id>` — delete a page by UUID

### API & Authentication
- API style detection now tries `work-items` first, falls back to `issues`
- Added `--api-style` flag to `plane login` command for explicit control
- Added `PLANE_CONFIG` environment variable support for custom config file path

### Developer Experience
- Added ESLint + Prettier configuration for code quality
- Added unit tests for core modules using Vitest
- Added retry logic and rate limiting in API client

## 0.1.6

- Fix install on Windows: switch to GitHub release tarballs (`npm install -g https://github.com/.../releases/download/v{x}/plane-cli-{x}.tgz`); npm installs HTTPS tarballs as real directories — no junctions, no broken paths
- `plane upgrade` now installs from the GitHub release tarball for the same reason

## 0.1.5

- Fix GitHub install on Windows: npm creates a broken directory junction (not a real copy) for git dependencies that have no `prepare` script; adding a no-op `prepare` script forces npm to do a full pack-and-install, producing a real directory
- `dist/` is still committed — no build step required during install

## 0.1.4

- Fix install failure on Windows: `npm install -g github:VidGuiCode/plane-cli` was creating a broken junction to a temporary git-clone directory that npm later cleaned up; now uses tagged installs (`#v{version}`) so npm fetches a proper GitHub archive tarball instead of cloning
- `plane upgrade` now installs the exact tagged version (`github:VidGuiCode/plane-cli#v{latest}`) to benefit from the same fix

## 0.1.3

- Env var support: `PLANE_BASE_URL`, `PLANE_API_TOKEN`, `PLANE_WORKSPACE`, `PLANE_API_STYLE` — no config file needed in CI/automation
- `plane issue delete` — delete an issue by ref
- `plane issue close` / `plane issue reopen` — move to first completed/backlog state automatically
- `plane label create <name> <color>` / `plane label delete <name>` — manage labels
- `plane label add` / `plane label remove` — now accept names instead of raw UUIDs
- `plane module add <issue> <module>` — name-based, consistent with `cycle add`
- `plane comment delete <id> <issue>` — delete a comment by UUID
- Removed legacy `plane module assign` (replaced by `plane module add`)
- `plane upgrade` — check for updates and upgrade in one command
- Update hint shown on `plane` splash when a newer version is available
- Rebuilt and shipped updated `dist/`

## 0.1.2

- Fixed GitHub installs by shipping the built `dist/` output in the repository
- Removed the install-time `prepare` build hook that was failing during `npm install -g github:...`
- Included the CI workflow fix for `setup-node` cache configuration in a repo without `package-lock.json`

## 0.1.1

- Added `plane comment list <issue>` so comments can be discovered and deleted from the CLI
- Updated docs and command references to reflect the shipped command surface
- Clarified that `plane-cli` works with self-hosted Plane and Plane Cloud via personal access tokens
- Added an npm `prepare` build hook so GitHub installs produce the `plane` binary correctly

## 0.1.0

- First public release of `plane-cli`
- Interactive and non-interactive login with saved local accounts
- Active account, workspace, and project context management
- Read/write issue workflows: list, get, create, update, delete, close, reopen
- Project, workspace, members, modules, cycles, labels, comments, pages, and states commands
- Support for both self-hosted `issues` and Plane Cloud `work-items` API styles
- JSON output, table output, custom help formatting, and env var overrides for automation
