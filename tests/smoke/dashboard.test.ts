import { execFile } from "node:child_process";
import { mkdtemp, readFile, readdir, rm, writeFile } from "node:fs/promises";
import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";
import { describe, expect, it } from "vitest";

const run = promisify(execFile);
const cli =
  process.env.PLANE_TUI_TEST_CLI ?? fileURLToPath(new URL("../../dist/cli.js", import.meta.url));
const python = process.platform === "win32" ? "python" : "python3";
const terminal = fileURLToPath(new URL("../../tui/tests/terminal.py", import.meta.url));
const binary = process.env.PLANE_TUI_TEST_BIN;
const workspace = "fixture";
const projectId = "10000000-0000-4000-8000-000000000001";
const issueId = "20000000-0000-4000-8000-000000000001";
const userId = "30000000-0000-4000-8000-000000000001";
const todo = { id: "40000000-0000-4000-8000-000000000001", name: "Todo", group: "unstarted" };
const shipping = { id: "40000000-0000-4000-8000-000000000002", name: "Shipping", group: "started" };
const prefix = `/api/v1/workspaces/${workspace}/projects`;
type TerminalStep = { expect: string } | { send: string } | { absent: string };

async function withFixture(
  mode: "normal" | "empty" | "denied" | "partial" | "retry-detail",
  test: (fixture: {
    command: (args: string[]) => Promise<string>;
    dashboard: (steps: TerminalStep[], options?: string[]) => Promise<void>;
    patches: string[];
  }) => Promise<void>,
) {
  const temp = await mkdtemp(path.join(os.tmpdir(), "plane-dashboard-"));
  const newProjectId = "10000000-0000-4000-8000-000000000002";
  const projects = [{ id: projectId, name: "Fixture project", identifier: "TUI" }];
  const states = [todo, shipping];
  const issue = {
    id: issueId,
    name: "Polish the launch checklist",
    sequence_id: 1,
    description_html: "<p>Prepare the release notes.</p>",
    assignees: [userId],
    state: todo,
    priority: "medium",
    start_date: "2026-12-01",
    target_date: "2026-12-04",
  };
  const second = { ...issue, id: "20000000-0000-4000-8000-000000000002", name: "Review demo layouts", sequence_id: 2 };
  async function body(req: import("node:http").IncomingMessage) {
    let json = "";
    for await (const chunk of req) json += chunk;
    return JSON.parse(json);
  }
  let denyNextDetail = mode === "retry-detail";
  const patches: string[] = [];
  const server = createServer(async (req, res) => {
    const route = req.url?.split("?")[0];
    const projectPath = `${prefix}/${projectId}`;
    res.setHeader("Content-Type", "application/json");
    function send(data: unknown, status = 200) {
      res.writeHead(status).end(JSON.stringify(data));
    }
    if (req.headers["x-api-key"] !== "fixture-token")
      return send({ error: "unauthenticated" }, 401);
    if (req.method === "GET") {
      if (route === "/api/v1/users/me/") return send({ id: userId, display_name: "Test User" });
      if (route === `${prefix}/`) return send(projects);
      if (route === `${prefix}/${newProjectId}/states/` || route === `${prefix}/${newProjectId}/issues/`)
        return send([]);
      if (route === `${projectPath}/issues/${second.id}/`) return send(second);
      if (route === `${projectPath}/cycles/`)
        return send([{ id: "60000000-0000-4000-8000-000000000001", name: "Fixture cycle", status: "current" }]);
      if (route === `${projectPath}/cycles/60000000-0000-4000-8000-000000000001/cycle-issues/`)
        return send({ results: [issue] });
      if (route === `${projectPath}/states/`) return send(mode === "empty" ? [] : states);
      if (route === `${projectPath}/labels/`) return send([]);
      if (route === `${projectPath}/issues/`)
        return send({ results: mode === "empty" ? [] : mode === "partial" ? [issue, second] : [issue] });
      if (route === `${projectPath}/issues/${issueId}/`) {
        if (denyNextDetail) {
          denyNextDetail = false;
          return send({ error: "Description unavailable" }, 403);
        }
        return send(issue);
      }
    }
    if (req.method === "POST" && route === `${prefix}/`) {
      const project = { ...await body(req), id: newProjectId };
      projects.push(project);
      return send(project, 201);
    }
    if (req.method === "PATCH" && route === `${prefix}/${newProjectId}/`) {
      const project = projects.find((item) => item.id === newProjectId);
      if (!project) return send({ error: "Unknown project" }, 404);
      Object.assign(project, await body(req));
      return send(project);
    }
    if (req.method === "PATCH" && route === `${projectPath}/issues/${second.id}/`)
      return send({ error: "Fixture issue is read-only" }, 403);
    if (req.method === "PATCH" && route === `${projectPath}/issues/${issueId}/`) {
      const change = await body(req) as { state?: string; priority?: string };
      if (change.state) patches.push(change.state);
      if (mode === "denied") return send({ error: "State change denied" }, 403);
      if (change.state !== undefined) {
        const state = states.find((candidate) => candidate.id === change.state);
        if (!state) return send({ error: "unknown state" }, 400);
        issue.state = state;
      }
      if (change.priority !== undefined) issue.priority = change.priority;
      return send(issue);
    }
    return send({ error: "unknown route", route }, 404);
  });
  try {
    await new Promise<void>((resolve, reject) => {
      server.once("error", reject);
      server.listen(0, "127.0.0.1", resolve);
    });
    const baseUrl = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
    const config = path.join(temp, "config.json");
    await writeFile(
      config,
      JSON.stringify({
        profiles: [{ name: "fixture", baseUrl, token: "fixture-token", apiStyle: "issues" }],
        context: {
          activeProfile: "fixture",
          activeWorkspace: workspace,
          activeProject: projectId,
          activeProjectIdentifier: "TUI",
        },
      }),
    );
    const env = Object.fromEntries(
      Object.entries(process.env).filter(([name]) => !name.toUpperCase().startsWith("PLANE_")),
    );
    Object.assign(env, { PLANE_CONFIG: config, TERM: "xterm-256color" });
    if (binary) env.PLANE_TUI_BIN = binary;

    await test({
      patches,
      command: async (args) =>
        (await run(process.execPath, [cli, ...args], { env, timeout: 6000 })).stdout,
      dashboard: async (steps, options = []) => {
        await run(
          python,
          [terminal, JSON.stringify(steps), process.execPath, cli, "dashboard", ...options],
          { env, timeout: 18000 },
        );
      },
    });
  } finally {
    await new Promise<void>((resolve) => server.close(() => resolve()));
    await rm(temp, { recursive: true, force: true });
  }
}

const runDemo = (
  steps: TerminalStep[],
  options: string[] = ["--layout", "list"],
  env: NodeJS.ProcessEnv = {},
) =>
  run(
    python,
    [terminal, JSON.stringify(steps), process.execPath, cli, "dashboard", "--demo", ...options],
    {
      env: { ...process.env, TERM: "xterm-256color", PLANE_TUI_BIN: binary, ...env },
      timeout: 18000,
    },
  );

describe("dashboard CLI contracts", () => {
  it("requires a terminal before attempting to launch the companion binary", async () => {
    await expect(run(process.execPath, [cli, "dashboard"])).rejects.toMatchObject({
      code: 3,
      stderr: expect.stringContaining("requires an interactive terminal"),
    });
  });
});

describe.skipIf(!binary)("Installed Plane dashboard", () => {
  it("opens a demo issue from the packaged companion and exits", async () => {
    await runDemo([
      { expect: "Review the homepage copy" },
      { send: "\r" },
      { expect: "Review checklist" },
      { send: "q" },
    ]);
  }, 20000);
});

describe.skipIf(!binary || process.platform === "win32")("Plane dashboard in a terminal", () => {
  const openIssue: TerminalStep[] = [
    { expect: "Polish the launch checklist" },
    { send: "\r" },
    { expect: "Prepare the release notes." },
  ];
  const changeState: TerminalStep[] = [
    { send: "s" },
    { expect: "Change state" },
    { expect: "Shipping" },
    { send: "j\r" },
  ];

  it("filters, reads and moves an issue, then confirms the persisted state through the CLI", async () => {
    await withFixture("normal", async ({ command, dashboard, patches }) => {
      await dashboard([
        { expect: "Polish the launch checklist" },
        { send: "/absent" },
        { expect: "No matching issues." },
        { send: "\u001b" },
        ...openIssue,
        ...changeState,
        { expect: "TUI-1 · Shipping" },
        { send: "q" },
      ]);
      expect(patches).toEqual([shipping.id]);
      expect(JSON.parse(await command(["issue", "get", issueId, "--json"]))).toMatchObject({
        state: "Shipping",
        state_id: shipping.id,
      });
    });
  }, 20000);

  it("opens the active cycle as a filtered work item view", async () => {
    await withFixture("normal", async ({ dashboard }) => {
      await dashboard([
        { expect: "Polish the launch checklist" },
        { send: "m" },
        { expect: "Quick views" },
        { send: "jjjj\r" },
        { expect: "Cycle 60000000-0000-4000-8000-000000000001" },
        { expect: "Polish the launch checklist" },
        { send: "q" },
      ]);
    });
  }, 20000);

  it("shows a denied update and retains the current state", async () => {
    await withFixture("denied", async ({ command, dashboard, patches }) => {
      await dashboard([
        ...openIssue,
        ...changeState,
        { expect: "State change denied" },
        { send: "q" },
      ]);
      expect(patches).toEqual([shipping.id]);
      expect(JSON.parse(await command(["issue", "get", issueId, "--json"]))).toMatchObject({
        state: "Todo",
      });
    });
  }, 20000);

  it("shows an empty inbox and opens the project picker", async () => {
    await withFixture("empty", async ({ command, dashboard, patches }) => {
      for (const args of [
        ["issue", "mine"],
        ["issue", "list"],
        ["state", "list"],
      ]) {
        expect(JSON.parse(await command([...args, "--json"]))).toEqual([]);
      }
      await dashboard([
        { expect: "No issues assigned to you in this project." },
        { send: "p" },
        { expect: "┌ Projects" },
        { expect: "› TUI  Fixture project" },
        { send: "\r" },
        { expect: "No issues assigned to you in this project." },
        { send: "q" },
      ]);
      expect(patches).toEqual([]);
    });
  }, 20000);

  it("opens in read-only mode with --dry-run", async () => {
    await withFixture("normal", async ({ dashboard, patches }) => {
      await dashboard(
        [{ expect: "Read-only" }, ...openIssue, { send: "s" }, { send: "q" }],
        ["--dry-run"],
      );
      expect(patches).toEqual([]);
    });
  }, 20000);

  it("uses resettable sample data independently of existing Plane configuration", async () => {
    const temp = await mkdtemp(path.join(os.tmpdir(), "plane-dashboard-demo-test-"));
    try {
      const config = path.join(temp, "config.json");
      const liveConfig = JSON.stringify({
        profiles: [],
        context: { activeWorkspace: "outside-demo" },
      });
      await writeFile(config, liveConfig);
      const env = {
        ...process.env,
        TERM: "xterm-256color",
        TMPDIR: temp,
        PLANE_TUI_BIN: binary,
        PLANE_CONFIG: config,
        PLANE_BASE_URL: "http://127.0.0.1:1",
        PLANE_API_TOKEN: "outside-demo-token",
        PLANE_API_STYLE: "work-items",
        PLANE_WORKSPACE: "outside-demo",
      };
      const demo = (steps: TerminalStep[]) =>
        run(
          python,
          [
            terminal,
            JSON.stringify(steps),
            process.execPath,
            cli,
            "dashboard",
            "--demo",
            "--layout",
            "list",
          ],
          {
            env,
            timeout: 18000,
          },
        );

      await demo([
        { expect: "Demo data" },
        { expect: "demo / STUDIO" },
        { expect: "Review the homepage copy" },
        { send: "\r" },
        { expect: "Read the hero and feature sections aloud." },
        { send: "s" },
        { expect: "Enter Apply state" },
        { send: "j\r" },
        { expect: "STUDIO-1 · In Progress" },
        { send: "\u001b" },
        { expect: "My issues (2)" },
        { send: "\t" },
        { expect: "Prepare the release screenshots" },
        { send: "p" },
        { expect: "Community Event" },
        { send: "j\r" },
        { expect: "Draft the event schedule" },
        { send: "q" },
      ]);
      await demo([
        { expect: "Review the homepage copy" },
        { expect: "Todo  ·  high" },
        { send: "q" },
      ]);
      expect(await readFile(config, "utf8")).toBe(liveConfig);
      expect(await readdir(temp)).toEqual(["config.json"]);
    } finally {
      await rm(temp, { recursive: true, force: true });
    }
  }, 40000);
  it("uses the board, filters, saved views and demo time report", async () => {
    await runDemo([
      { expect: "Review the homepage copy" },
      { send: "g" },
      { expect: "Draft the event schedule" },
      { send: "b" },
      { expect: "In Progress (1)" },
      { send: "f" },
      { expect: "Due by (YYYY-MM-DD or none)" },
      { send: "Demo User\tDesign\thigh\t2026-12-10\r" },
      { expect: "Todo (1)" },
      { expect: "Label Design" },
      { send: "V" },
      { expect: "View name" },
      { send: "Design queue\r" },
      { expect: "Dashboard preference saved." },
      { send: "b" },
      { expect: "My issues (1)" },
      { send: "v" },
      { expect: "Design queue" },
      { send: "\r" },
      { expect: "Todo (1)" },
      { expect: "Review the homepage copy" },
      { send: "x" },
      { expect: "Demo timer started." },
      { send: "x" },
      { expect: "Demo timer stopped." },
      { send: "h" },
      { expect: "Totals by issue" },
      { expect: "STUDIO-1" },
      { send: "q" },
    ]);
  }, 20000);

  it("creates and edits issues and comments from the action palette", async () => {
    await runDemo([
      { expect: "Review the homepage copy" },
      { send: "\t" },
      { expect: "Prepare the release screenshots" },
      { send: ":/create issue\r" },
      { expect: "Ctrl+U Clear field" },
      { send: "Write integration notes\tA draft for the team.\r" },
      { expect: "Create issue completed." },
      { send: "/Write integration notes\r" },
      { expect: "STUDIO-20" },
      { send: "\u001b" },
      { expect: "Review the homepage copy" },
      { send: ":/bulk edit issues\r" },
      { expect: "Issue references, comma-separated" },
      { send: "STUDIO-1,STUDIO-2\thigh\r" },
      { expect: "Bulk edit issues completed." },
      { send: ":/edit selected issue\r" },
      { expect: "Parent reference" },
      { send: "Review the revised homepage\r" },
      { expect: "Edit selected issue completed." },
      { expect: "Review the revised homepage" },
      { send: ":/add comment\r" },
      { expect: "Ctrl+U Clear field" },
      { send: "The updated draft is ready.\r" },
      { expect: "┌ Comments" },
      { expect: "The updated draft is ready." },
      { send: "q" },
    ]);
  }, 20000);

  it("browses project resources and switches demo workspaces and accounts", async () => {
    await runDemo([
      { expect: "Review the homepage copy" },
      { send: ":/list cycles\r" },
      { expect: "Launch week" },
      { send: "\u001b" },
      { send: ":/list modules\r" },
      { expect: "Website" },
      { send: "\u001b" },
      { send: ":/list labels\r" },
      { expect: "Design" },
      { send: "\u001b" },
      { send: ":/list project pages\r" },
      { expect: "Launch notes" },
      { send: "\u001b" },
      { send: "w" },
      { expect: "Demo Lab" },
      { send: "j\r" },
      { expect: "┌ Projects" },
      { expect: "Ideas Lab" },
      { send: "\r" },
      { expect: "No issues assigned to you in this project." },
      { send: "a" },
      { expect: "demo-guest" },
      { send: "j\r" },
      { expect: "┌ Projects" },
      { expect: "Ideas Lab" },
      { send: "\r" },
      { expect: "Gather ideas for the next prototype" },
      { send: "q" },
    ]);
  }, 20000);

  it("creates and edits resources and assigns an issue to a cycle and module", async () => {
    await runDemo([
      { expect: "Review the homepage copy" },
      { send: ":/create cycle\r" },
      { expect: "Cycle name" },
      { send: "Sprint One\r" },
      { expect: "id  " },
      { expect: "Sprint One" },
      { send: "\u001b" },
      { send: ":/add selected issue to a cycle\r" },
      { expect: "Cycle name or UUID" },
      { send: "Sprint One\r" },
      { expect: '"success": true' },
      { send: "\u001b" },
      { send: ":/list issues in a cycle\r" },
      { expect: "Cycle name or UUID" },
      { send: "Sprint One\r" },
      { expect: "Review the homepage copy" },
      { expect: "id  " },
      { send: "\u001b" },
      { send: ":/create module\r" },
      { expect: "Module name" },
      { send: "Release coordination\r" },
      { expect: "id  " },
      { send: "\u001b" },
      { send: ":/add selected issue to a module\r" },
      { expect: "Module name or UUID" },
      { send: "Release coordination\r" },
      { expect: '"success": true' },
      { send: "\u001b" },
      { send: ":/create label\r" },
      { expect: "Color (hex)" },
      { send: "Release draft\t#3355AA\r" },
      { expect: "color  #3355AA" },
      { send: "\u001b" },
      { send: ":/edit label\r" },
      { expect: "New color (hex)" },
      { send: "Release draft\tRelease ready\r" },
      { expect: "color  #3355AA" },
      { expect: "Release ready" },
      { send: "q" },
    ]);
  }, 20000);

  it("creates and reads a page, then archives and restores it", async () => {
    await runDemo([
      { expect: "Review the homepage copy" },
      { send: ":/create project page\r" },
      { expect: "Page content" },
      { send: "Team handbook\tThe quick start guide.\r" },
      { expect: "↑↓ Scroll   Esc Back" },
      { expect: "id  " },
      { expect: "The quick start guide." },
      { send: "\u001b" },
      { expect: "b Board   : Actions" },
      { send: ":" },
      { expect: "┌ Actions" },
      { send: "/archive project page" },
      { expect: "/ archive project page" },
      { send: "\r" },
      { expect: "Page name or UUID" },
      { send: "Team handbook\r" },
      { expect: "Enter Confirm" },
      { send: "\r" },
      { expect: "↑↓ Scroll   Esc Back" },
      { expect: '"action": "page.archive"' },
      { send: "\u001b" },
      { expect: "b Board   : Actions" },
      { send: ":" },
      { expect: "┌ Actions" },
      { send: "/restore project page" },
      { expect: "/ restore project page" },
      { send: "\r" },
      { expect: "Page name or UUID" },
      { send: "Team handbook\r" },
      { expect: "↑↓ Scroll   Esc Back" },
      { expect: '"action": "page.unarchive"' },
      { send: "\u001b" },
      { expect: "b Board   : Actions" },
      { send: ":" },
      { expect: "┌ Actions" },
      { send: "/read project page" },
      { expect: "/ read project page" },
      { send: "\r" },
      { expect: "Page name or UUID" },
      { send: "Team handbook\r" },
      { expect: "↑↓ Scroll   Esc Back" },
      { expect: "id  " },
      { expect: "The quick start guide." },
      { send: "q" },
    ]);
  }, 20000);

  it("shows a populated project board and opens a project section from the sidebar", async () => {
    await runDemo(
      [
        { expect: "Studio Refresh  /  Work Items" },
        { expect: "Product Documentation" },
        { expect: "Backlog (5)" },
        { expect: "Todo (5)" },
        { expect: "In Progress (5)" },
        { expect: "Done (4)" },
        { expect: "Design" },
        { send: "n" },
        { expect: "┌ New work item" },
        { expect: "State name or ID   Todo" },
        { send: "Confirm the prototype handoff\r" },
        { expect: "Create issue completed." },
        { send: "/STUDIO-20\r" },
        { expect: "Todo (1)" },
        { expect: "Confirm the prototype" },
        { send: "\u001b" },
        { expect: "Todo (6)" },
        { send: "\u0002" },
        { expect: "Ctrl+B Work Items" },
        { send: "j\r" },
        { expect: "Launch week" },
        { send: "q" },
      ],
      [],
      { PLANE_TEST_COLS: "154", PLANE_TEST_ROWS: "32" },
    );
  }, 20000);

  it("keeps the sidebar reachable in a narrow terminal", async () => {
    await runDemo(
      [
        { expect: "Studio Refresh  /  Work Items" },
        { expect: "Ctrl+B Sidebar" },
        { send: "\u0002" },
        { expect: "Product Documentation" },
        { expect: "Ctrl+B Work Items" },
        { send: "\u0002" },
        { expect: "All issues" },
        { send: "q" },
      ],
      [],
      { PLANE_TEST_COLS: "58", PLANE_TEST_ROWS: "24" },
    );
  }, 20000);

  it("renders a wide rich ticket, expands it, and follows a demo link preview", async () => {
    await runDemo(
      [
        { expect: "▌ STUDIO-1" },
        { send: "\r" },
        { expect: "z Expand" },
        { expect: "@Maya Chen" },
        { expect: "Review checklist" },
        { expect: "first paragraph under 45 words" },
        { expect: "homepage copy guide" },
        { expect: "• Make the first call to action" },
        { send: "z" },
        { expect: "z Restore" },
        { expect: "npm run test:content" },
        { expect: "Properties" },
        { send: "l" },
        { expect: "┌ Description links" },
        { expect: "https://example.test/studio/copy-guide" },
        { send: "\r" },
        { expect: "┌ Description link " },
        { expect: "https://example.test/studio/copy-guide" },
        { send: "\u001b" },
        { expect: "z Restore" },
        { send: "y" },
        { expect: "/demo/projects/STUDIO/issues/1" },
        { send: "\u001b" },
        { expect: "z Restore" },
        { send: "c" },
        { expect: "The draft is ready for feedback." },
        { send: "q" },
      ],
      [],
      { PLANE_TEST_COLS: "157", PLANE_TEST_ROWS: "43" },
    );
  }, 20000);

  it("uses the demo ticket actions for sub-items, attachments, votes, and subscriptions", async () => {
    await runDemo(
      [
        { expect: "Review the homepage copy" },
        { send: "\r" },
        { expect: "Review checklist" },
        { send: "n" },
        { expect: "┌ Add sub-item" },
        { send: "Check the about section\r" },
        { expect: "Add sub-item completed." },
        { send: ":/list sub-items\r" },
        { expect: "Check the about section" },
        { send: "\u001b" },
        { expect: "z Expand" },
        { send: ":/list attachments\r" },
        { expect: "Homepage review notes.pdf" },
        { send: "\u001b" },
        { expect: "z Expand" },
        { send: ":/upvote\r" },
        { expect: "Upvote saved." },
        { send: "\u001b" },
        { expect: "z Expand" },
        { send: ":/toggle subscription\r" },
        { expect: "Subscription on." },
        { send: "\u001b" },
        { expect: "z Expand" },
        { send: "v" },
        { expect: "2 up · 0 down" },
        { expect: "Subscription  On" },
        { send: "q" },
      ],
      ["--layout", "list"],
      { PLANE_TEST_ROWS: "34" },
    );
  }, 20000);

  it("searches descriptions and saves a rich draft with a resolved member and a link", async () => {
    await runDemo([
      { expect: "Review the homepage copy" },
      { send: "\u000bfirst paragraph under 45 words\r" },
      { expect: "┌ Workspace search" },
      { expect: "› STUDIO-1  Review the homepage copy" },
      { expect: "↑↓ Choose   Enter Open   Esc Back" },
      { send: "\r" },
      { expect: "z Expand" },
      { send: "e\t\u0005" },
      { expect: "Description (Markdown) · HTML" },
      { send: "\u0014" },
      { expect: "Description (Markdown) · Markdown" },
      { send: "\u0014" },
      { expect: "Description (Markdown) · HTML" },
      { send: "\r<h2>Team decision</h2><p>" },
      { send: "@" },
      { expect: "Mention a workspace member" },
      { send: "Maya Chen\r" },
      { expect: "Description (Markdown) · HTML" },
      { send: '<strong>Approved</strong> <a href="https://example.test/decision">Decision link</a></p>' },
      { send: "\u0010" },
      { expect: "Formatted preview" },
      { expect: "Team decision" },
      { expect: "Decision link" },
      { send: "\u0010" },
      { expect: "Description (Markdown) · HTML" },
      { send: "\u0013" },
      { expect: "Draft copied into the form" },
      { send: "\r" },
      { expect: "Edit selected issue completed." },
      { send: "z" },
      { expect: "Team decision" },
      { send: "l" },
      { expect: "https://example.test/decision" },
      { send: "q" },
    ], ["--layout", "list"], { PLANE_TEST_COLS: "135", PLANE_TEST_ROWS: "65" });
  }, 20000);

  it("previews and applies a marked batch, then shows persisted priorities in the table", async () => {
    await runDemo([
      { expect: "Review the homepage copy" },
      { send: "\t" },
      { expect: "Prepare the release screenshots" },
      { send: " j B" },
      { expect: "Batch edit marked work items" },
      { send: "\turgent\r" },
      { expect: "Review batch · CLI dry run" },
      { expect: "priority  \"urgent\"" },
      { send: "\r" },
      { expect: "Batch result" },
      { expect: "Esc Back   ? Help" },
      { expect: "updated" },
      { send: "\u001b" },
      { send: "do" },
      { expect: "Sort work items" },
      { send: "jj\r" },
      { expect: "All issues (19) · Priority" },
      { expect: "urgent" },
      { send: "q" },
    ], ["--layout", "list"], { PLANE_TEST_COLS: "123", PLANE_TEST_ROWS: "30" });
  }, 20000);

  it("validates a CLI import before creating issues and then finds the imported title", async () => {
    const temp = await mkdtemp(path.join(os.tmpdir(), "plane-dashboard-import-"));
    try {
      const file = path.join(temp, "new work.yaml");
      await writeFile(file, "- title: Prepare the terminal handbook\n  descriptionMarkdown: '# Welcome'\n");
      await runDemo([
        { expect: "Review the homepage copy" },
        { send: "I" },
        { expect: "JSON or YAML file path" },
        { send: file + "\r" },
        { expect: "Review batch · CLI dry run" },
        { expect: "Prepare the terminal handbook  ·  planned" },
        { expect: "description_html" },
        { send: "\r" },
        { expect: "Batch result" },
      { expect: "Esc Back   ? Help" },
        { expect: "Prepare the terminal handbook  ·  created" },
        { send: "\u001b" },
        { send: "\u000bterminal handbook\r" },
        { expect: "STUDIO-20  Prepare the terminal handbook" },
        { send: "\r" },
        { expect: "Welcome" },
        { send: "q" },
      ]);
    } finally {
      await rm(temp, { recursive: true, force: true });
    }
  }, 20000);

  it("closes and reopens a demo issue, then previews and copies it with a project picker", async () => {
    await runDemo([
      { expect: "Review the homepage copy" },
      { send: "\r" },
      { expect: "Review checklist" },
      { send: ":/close issue\r" },
      { expect: "Close issue completed." },
      { expect: "Done" },
      { send: ":/reopen issue\r" },
      { expect: "Reopen issue completed." },
      { send: ":/copy issue to project\r" },
      { expect: "Target project" },
      { send: "\u000c" },
      { expect: "Choose a destination project" },
      { send: "Community Event\r" },
      { expect: "20000000-0000-4000-8000-000000000002" },
      { send: "\u0010" },
      { expect: "CLI dry run" },
      { expect: "issue.copy" },
      { send: "\u001b" },
      { send: "\r" },
      { expect: "Copy issue to project completed." },
      { expect: "STUDIO-1 → EVENT-" },
      { send: "q" },
    ]);
  }, 20000);

  it("clears the submitted draft before opening another create form", async () => {
    await runDemo([
      { expect: "Review the homepage copy" },
      { send: "n" },
      { expect: "┌ New work item" },
      { send: "Reusable title\t\u0005" },
      { expect: "Description (Markdown) · Markdown" },
      { send: "First ticket only\u0013" },
      { expect: "Draft copied into the form" },
      { send: "\r" },
      { expect: "Create issue completed." },
      { send: "n" },
      { expect: "┌ New work item" },
      { send: "Reusable title\t\u0005" },
      { expect: "Description (Markdown) · Markdown" },
      { absent: "First ticket only" },
      { send: "\u0003" },
    ]);
  }, 20000);

  it("requires a move plan and preserves the form when backing out", async () => {
    await runDemo([
      { expect: "Review the homepage copy" },
      { send: "\r" },
      { expect: "Review checklist" },
      { send: "o" },
      { expect: "/demo/projects/STUDIO/issues/1" },
      { send: "\u001b" },
      { send: ":/move issue to project\r" },
      { expect: "Target project" },
      { send: "EVENT\r" },
      { expect: "Review move" },
      { expect: "Comments, attachments, links, relations, labels and assignees are left behind." },
      { send: "\u001b" },
      { expect: "Target project   EVENT" },
      { send: "\r" },
      { expect: "Enter Confirm move" },
      { send: "\r" },
      { expect: "STUDIO-1 → EVENT-7" },
      { send: "\u000bEVENT-7\r" },
      { expect: "› EVENT-7  Review the homepage copy" },
      { send: "\r" },
      { expect: "Review checklist" },
      { send: "q" },
    ]);
  }, 20000);

  it("assigns the selected cycle and module during issue creation", async () => {
    await runDemo([
      { expect: "Review the homepage copy" },
      { send: "n" },
      { expect: "┌ New work item" },
      { send: "Membership fixture\t\t\t\t\t\t\t\t\u000c" },
      { expect: "Choose a cycle" },
      { send: "Launch week\r\t\u000c" },
      { expect: "Choose a module" },
      { send: "Website\r" },
      { expect: "Module name or UUID" },
      { send: "\r" },
      { expect: "Create issue completed." },
      { send: ":/list issues in a cycle\r" },
      { expect: "Cycle name or UUID" },
      { send: "Launch week\r" },
      { expect: "│ STUDIO-20" },
      { expect: "Membership fixture" },
      { send: "\u001b" },
      { expect: "b Board   : Actions" },
      { send: ":/list issues in a module\r" },
      { expect: "Module name or UUID" },
      { send: "Website\r" },
      { expect: "│ STUDIO-20" },
      { expect: "Membership fixture" },
      { send: "q" },
    ], ["--layout", "list"], { PLANE_TEST_ROWS: "65" });
  }, 20000);

  it("creates and edits a project while retaining the CLI's active project", async () => {
    await withFixture("normal", async ({ dashboard, command }) => {
      await dashboard([
        { expect: "Polish the launch checklist" },
        { send: ":/create project\r" },
        { expect: "Project identifier" },
        { send: "New fixture\tNEW\r" },
        { expect: "Create project completed." },
        { send: ":/edit project\r" },
        { expect: "New name" },
        { send: "Renamed fixture\r" },
        { expect: "Edit project completed." },
        { expect: "Renamed fixture" },
        { send: "q" },
      ]);
      expect(JSON.parse(await command(["project", "list", "--json"]))).toEqual(
        expect.arrayContaining([expect.objectContaining({ name: "Renamed fixture", identifier: "NEW" })]),
      );
      expect(JSON.parse(await command(["where", "--json"])).context.project).toMatchObject({ id: projectId });
    });
  }, 20000);

  it("returns to the batch inputs and keeps only failed updates marked", async () => {
    await withFixture("partial", async ({ dashboard, command }) => {
      await dashboard([
        { expect: "Review demo layouts" },
        { send: " j B" },
        { expect: "Batch edit marked work items" },
        { send: "\t\t\tMissing fixture label\r" },
        { expect: "fix the reported errors before applying" },
        { send: "\u001b" },
        { expect: "Labels (comma-separated)   Missing fixture label" },
        { send: "\u0015\u001b[A\u001b[Aurgent\r" },
        { expect: "Enter Apply batch" },
        { send: "\r" },
        { expect: "TUI-1  ·  updated" },
        { expect: "TUI-2  ·  failed" },
        { expect: "Esc Back   ? Help" },
        { send: "\u001b" },
        { expect: "Priority   urgent" },
        { send: "\u001b" },
        { expect: "1 marked" },
        { expect: "✓ TUI-2" },
        { absent: "✓ TUI-1" },
        { send: "q" },
      ]);
      expect(JSON.parse(await command(["issue", "get", issueId, "--json"]))).toMatchObject({ priority: "urgent" });
    });
  }, 20000);

  it("retains the existing rich description when saving from the issue list", async () => {
    await runDemo([
      { expect: "Review the homepage copy" },
      { send: ":/edit selected issue\r" },
      { expect: "Parent reference" },
      { send: "\t\u0005" },
      { expect: "Description (Markdown) · HTML" },
      { expect: "<h2>Review checklist</h2>" },
      { send: "\u0013" },
      { expect: "Draft copied into the form" },
      { send: "\r" },
      { expect: "Edit selected issue completed." },
      { send: "\r" },
      { expect: "Review checklist" },
      { expect: "@Maya Chen" },
      { send: "l" },
      { expect: "https://example.test/studio/copy-guide" },
      { send: "q" },
    ], ["--layout", "list"], { PLANE_TEST_COLS: "120", PLANE_TEST_ROWS: "40" });
  }, 20000);

  it("keeps the form open when the description cannot be loaded and allows retry", async () => {
    await withFixture("retry-detail", async ({ dashboard }) => {
      await dashboard([
        { expect: "Polish the launch checklist" },
        { send: ":/edit selected issue\r" },
        { expect: "Parent reference" },
        { send: "\t\u0005" },
        { expect: "Description unavailable" },
        { expect: "Parent reference" },
        { absent: "Ctrl+S Use draft" },
        { send: "\u0005" },
        { expect: "<p>Prepare the release notes.</p>" },
        { send: "\u0003" },
      ]);
    });
  }, 20000);

  it("keeps the selected board card readable on the minimum 2× grid", async () => {
    await runDemo([
      { expect: "▌ STUDIO-1" },
      { send: "+" },
      { expect: "Large view" },
      { expect: "▌ STUDIO-1" },
      { expect: "Review the homepage copy" },
      { send: "+" },
      { expect: "Focus view" },
      { send: "j" },
      { expect: "Draft the first-run onboarding checklist" },
      { send: "\r" },
      { expect: "c Comments" },
      { expect: "Draft the first-run onboarding checklist" },
      { send: "q" },
    ], ["--layout", "board"], {
      TERM: "xterm-kitty", TMUX: undefined, STY: undefined,
      PLANE_TEST_OSC66: "1", PLANE_TEST_ROWS: "32", PLANE_TEST_COLS: "96",
    });
  }, 20000);

  it("restores sidebar and search projects with a saved cross-workspace view", async () => {
    await runDemo([
      { expect: "Review the homepage copy" },
      { send: "V" },
      { expect: "View name" },
      { send: "Saved Studio\r" },
      { expect: "Dashboard preference saved." },
      { send: "w" },
      { expect: "Demo Lab" },
      { send: "j\r" },
      { expect: "Ideas Lab" },
      { send: "\r" },
      { expect: "No issues assigned to you in this project." },
      { send: "v" },
      { expect: "Saved Studio" },
      { send: "\r" },
      { expect: "Review the homepage copy" },
      { expect: "Community Event" },
      { absent: "Ideas Lab" },
      { send: "\u000b" },
      { expect: "Project  STUDIO  Studio Refresh" },
      { absent: "Research Library" },
      { send: "\u001b" },
      { send: "q" },
    ], ["--layout", "list"], { PLANE_TEST_COLS: "145", PLANE_TEST_ROWS: "40" });
  }, 20000);

  it("accepts q and pasted text while filtering the action picker", async () => {
    await runDemo([
      { expect: "Review the homepage copy" },
      { send: ":/q" },
      { expect: "/ q" },
      { send: "\u007f\u001b[200~list comments\u001b[201~" },
      { expect: "› List comments" },
      { send: "\r" },
      { expect: "The draft is ready for feedback." },
      { send: "q" },
    ]);
  }, 20000);

  it("filters the loaded list on bracketed paste and restores it on Escape", async () => {
    await runDemo([
      { expect: "Review the homepage copy" },
      { send: "/\u001b[200~STUDIO-2\u001b[201~" },
      { expect: "My issues (1)" },
      { expect: "Check keyboard navigation" },
      { absent: "Review the homepage copy" },
      { send: "\u001b" },
      { expect: "My issues (2)" },
      { expect: "Review the homepage copy" },
      { send: "q" },
    ]);
  }, 20000);

  it("zooms the board and ticket and keeps punctuation available in text fields", async () => {
    await runDemo([
      { expect: "Review the homepage copy" },
      { send: "+" },
      { expect: "Large view" },
      { send: "+" },
      { expect: "Focus view" },
      { send: "\r" },
      { expect: "Review checklist" },
      { send: "e" },
      { expect: "Parent reference" },
      { send: "\tA+B-0 elpt" },
      { expect: "A+B-0 elpt" },
      { send: "\u001b" },
      { send: "-" },
      { expect: "Large view" },
      { send: "0" },
      { expect: "Review checklist" },
      { absent: "Large view" },
      { send: "q" },
    ], ["--layout", "list"], { PLANE_TEST_ROWS: "40", PLANE_TEST_COLS: "120" });
  }, 20000);

  it("uses a 2× logical cell grid in a terminal that answers the text-sizing probe", async () => {
    await runDemo([
      { expect: "Review the homepage copy" },
      { send: "+" },
      { expect: "Large view · 200%" },
      { expect: "Review the homepage copy" },
      { send: "0" },
      { expect: "Ctrl+K Search" },
      { absent: "200%" },
      { send: "q" },
    ], ["--layout", "list"], {
      TERM: "xterm-kitty", TMUX: undefined, STY: undefined,
      PLANE_TEST_OSC66: "1", PLANE_TEST_ROWS: "40", PLANE_TEST_COLS: "160",
    });
  }, 20000);

  it("lists all Solidtime palettes and applies a light theme", async () => {
    await runDemo(
      [
        { expect: "Review the homepage copy" },
        { send: "t" },
        ...[
          "Default",
          "Graphite",
          "Yaru",
          "Discord",
          "Spotify",
          "Crimson",
          "Midnight",
          "Evergreen",
          "Ember",
          "Paper",
          "Porcelain",
          "Sandstone",
          "Matcha",
        ].map((expect) => ({ expect })),
        { send: "\u001b[F\r" },
        { expect: "Dashboard preference saved." },
        { send: "t" },
        { expect: "Themes" },
        { expect: "› Matcha" },
        { send: "q" },
      ],
      ["--layout", "list", "--theme", "Midnight"],
    );
  }, 20000);
});
