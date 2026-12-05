import { randomUUID } from "node:crypto";
import { rmSync } from "node:fs";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { createServer } from "node:http";
import os from "node:os";
import path from "node:path";
const workspace = "demo";
const token = "plane-dashboard-demo";
const user = { id: "10000000-0000-4000-8000-000000000001", display_name: "Demo User" };
const guest = { id: "10000000-0000-4000-8000-000000000002", display_name: "Demo Guest" };
const workspaces = [
    { slug: workspace, name: "Demo Workspace" },
    { slug: "demo-lab", name: "Demo Lab" },
];
const projects = [
    { id: "20000000-0000-4000-8000-000000000001", identifier: "STUDIO", name: "Studio Refresh" },
    { id: "20000000-0000-4000-8000-000000000002", identifier: "EVENT", name: "Community Event" },
    { id: "20000000-0000-4000-8000-000000000003", identifier: "LAB", name: "Ideas Lab" },
    { id: "20000000-0000-4000-8000-000000000004", identifier: "DOCS", name: "Product Documentation" },
    { id: "20000000-0000-4000-8000-000000000005", identifier: "OPS", name: "Studio Operations" },
    { id: "20000000-0000-4000-8000-000000000006", identifier: "RESEARCH", name: "Research Library" },
];
const projectLists = {
    [workspace]: [projects[0], projects[1], projects[3], projects[4]],
    "demo-lab": [projects[2], projects[5]],
};
const labels = [
    { id: "50000000-0000-4000-8000-000000000001", name: "Design", color: "#8B5CF6" },
    { id: "50000000-0000-4000-8000-000000000002", name: "Frontend", color: "#0891B2" },
    { id: "50000000-0000-4000-8000-000000000003", name: "Accessibility", color: "#059669" },
    { id: "50000000-0000-4000-8000-000000000004", name: "Content", color: "#D97706" },
    { id: "50000000-0000-4000-8000-000000000005", name: "Quality", color: "#DB2777" },
];
const teammates = [
    {
        id: "10000000-0000-4000-8000-000000000003",
        display_name: "Maya Chen",
        email: "maya@example.test",
    },
    {
        id: "10000000-0000-4000-8000-000000000004",
        display_name: "Noah Weber",
        email: "noah@example.test",
    },
    {
        id: "10000000-0000-4000-8000-000000000005",
        display_name: "Lea Martin",
        email: "lea@example.test",
    },
];
const states = [
    { id: "30000000-0000-4000-8000-000000000001", name: "Backlog", group: "backlog" },
    { id: "30000000-0000-4000-8000-000000000002", name: "Todo", group: "unstarted" },
    { id: "30000000-0000-4000-8000-000000000003", name: "In Progress", group: "started" },
    { id: "30000000-0000-4000-8000-000000000004", name: "Done", group: "completed" },
    { id: "30000000-0000-4000-8000-000000000005", name: "Cancelled", group: "cancelled" },
];
const homepageReview = `
<p><mention-component entity_identifier="${teammates[0].id}" entity_name="Maya Chen" entity_type="user"></mention-component>
please weigh in. Read the hero and feature sections aloud. Flag anything that needs a clearer example.</p>
<h2>Review checklist</h2>
<p>Keep the <strong>first paragraph under 45 words</strong>. Compare it with the
<a href="https://example.test/studio/copy-guide">homepage copy guide</a>.</p>
<ul>
  <li>Make the first call to action <em>specific</em>.</li>
  <li>Use <code>Studio Refresh</code> as the project name.</li>
  <li>Check the copy at phone and desktop widths.</li>
</ul>
<h3>Handoff</h3>
<blockquote>Put broader wording changes in the comments so the team can review them together.</blockquote>
<pre><code>npm run preview
npm run test:content</code></pre>
`;
const keyboardReview = `
<h2>Keyboard pass</h2>
<p><mention-component entity_identifier="${teammates[1].id}" entity_type="user"></mention-component>
walk through the primary navigation, project picker, and account settings with the keyboard.</p>
<ol>
  <li>Open the sidebar and verify the focus marker.</li>
  <li>Switch to another project, then return to the board.</li>
  <li>Open an issue and try <kbd>z</kbd> at two terminal widths.</li>
</ol>
<p><strong>Pass criteria</strong> Every control has a visible label and a visible focus state.</p>
<p><a href="https://example.test/studio/keyboard-checklist">Keyboard test sheet</a></p>
`;
const richExamples = [
    {
        project: projects[3],
        title: "Write a quick start for issue triage",
        html: `<h2>Before you start</h2><p><span data-type="mention" data-id="${teammates[2].id}" data-label="Lea Martin">@Lea Martin</span>, review this against the <a href="https://example.test/docs/triage">triage guide</a>.</p><h3>Steps</h3><ol><li>Open <strong>Work Items</strong>.</li><li>Filter for <code>priority:high</code>.</li><li>Assign an owner before moving a ticket to <em>In Progress</em>.</li></ol><blockquote>A short title makes the board easier to scan.</blockquote>`,
    },
    {
        project: projects[3],
        title: "Review Markdown and links in the release notes",
        html: `<h2>Editorial pass</h2><p>Confirm all <strong>breaking changes</strong> are called out. Compare <a href="https://example.test/docs/releases">release notes</a> with the internal checklist.</p><h3>Examples</h3><pre><code>plane issue get DOCS-6 --markdown
plane dashboard --demo</code></pre><ul><li><u>Verify each link target</u>.</li><li><s>Duplicate the migration guide</s> Link to it instead.</li></ul>`,
    },
    {
        project: projects[1],
        title: "Confirm the accessibility briefing with event hosts",
        html: `<h2>Host briefing</h2><p><mention-component entity_name="Noah Weber" entity_identifier="${teammates[1].id}" entity_type="user"></mention-component>, use the <a href="https://example.test/events/briefing">host checklist</a> at the prep call.</p><ul><li data-checked="true">Check the venue entrance</li><li data-checked="false">Confirm captioning for the main session</li></ul><p><strong>Follow-up</strong> Add the signed-off checklist to this work item.</p>`,
    },
];
function sampleIssues() {
    const samples = [
        {
            project: projects[0],
            sequence: 1,
            title: "Review the homepage copy",
            description: homepageReview,
            state: states[1],
            priority: "high",
            assigned: true,
            due: "2026-12-10",
        },
        {
            project: projects[0],
            sequence: 2,
            title: "Check keyboard navigation",
            description: keyboardReview,
            state: states[2],
            priority: "medium",
            assigned: true,
            due: "2026-12-11",
        },
        {
            project: projects[0],
            sequence: 3,
            title: "Prepare the release screenshots",
            description: "<p>Capture the desktop and mobile layouts once the copy is final.</p>",
            state: states[0],
            priority: "low",
            assigned: false,
            due: null,
        },
        {
            project: projects[1],
            sequence: 1,
            title: "Draft the event schedule",
            description: "<p>Check room availability and add breaks between sessions.</p>",
            state: states[1],
            priority: "medium",
            assigned: true,
            due: null,
        },
        {
            project: projects[2],
            sequence: 1,
            title: "Gather ideas for the next prototype",
            description: "<p>Capture the team’s ideas for the next round.</p>",
            state: states[0],
            priority: "low",
            assigned: false,
            due: null,
        },
    ];
    const baseline = samples.map((sample, index) => ({
        id: `40000000-0000-4000-8000-00000000000${index + 1}`,
        project: sample.project.id,
        sequence_id: sample.sequence,
        name: sample.title,
        description_html: sample.description,
        state: sample.state.id,
        priority: sample.priority,
        assignees: sample.assigned ? [user.id] : sample.project === projects[2] ? [guest.id] : [],
        labels: index === 0 ? [labels[0].id] : index === 1 ? [labels[2].id] : [],
        start_date: null,
        target_date: sample.due,
    }));
    const issues = [...baseline, ...extraIssues()];
    for (const [index, example] of richExamples.entries()) {
        const sequence = Math.max(0, ...issues
            .filter((issue) => issue.project === example.project.id)
            .map((issue) => issue.sequence_id)) + 1;
        issues.push({
            id: `42000000-0000-4000-8000-${String(index + 1).padStart(12, "0")}`,
            project: example.project.id,
            sequence_id: sequence,
            name: example.title,
            description_html: example.html,
            state: states[1].id,
            priority: index === 0 ? "high" : "medium",
            assignees: [teammates[index].id],
            labels: [labels[3].id],
            start_date: "2026-12-04",
            target_date: "2026-12-15",
        });
    }
    return issues;
}
const studioWork = [
    ["Audit empty states in the project picker", "backlog", "medium", [0, 2]],
    ["Test contrast across light themes", "backlog", "low", [0, 2]],
    ["Investigate slow board rendering for large projects", "backlog", "high", [1, 4]],
    ["Document the handoff for shared workspaces", "backlog", "low", [3]],
    ["Draft the first-run onboarding checklist", "unstarted", "high", [0, 3]],
    ["Review the replacement icon set", "unstarted", "medium", [0]],
    ["Write the project permissions guide", "unstarted", "low", [3]],
    ["Check mobile layouts for the settings screens", "unstarted", "medium", [1, 4]],
    ["Build the new project navigation", "started", "high", [1]],
    ["Verify the issue detail layout at narrow widths", "started", "high", [1, 2]],
    ["Reconcile duplicate labels in the design backlog", "started", "medium", [0]],
    ["Run the release candidate smoke checks", "started", "urgent", [4]],
    ["Finalize workspace navigation labels", "completed", "medium", [0, 3]],
    ["Publish the updated type scale", "completed", "low", [0]],
    ["Fix the focus ring on the issue form", "completed", "high", [1, 2]],
    ["Confirm the export dialog copy", "completed", "low", [3]],
];
const otherWork = [
    [1, "Confirm speakers for the opening session", "unstarted", "high", 3],
    [1, "Send the venue accessibility checklist", "started", "medium", 2],
    [1, "Reserve the small breakout room", "completed", "low", 4],
    [1, "Draft a rainy-day schedule", "backlog", "low", 3],
    [3, "Document keyboard shortcuts", "started", "medium", 2],
    [3, "Refresh the API authentication examples", "unstarted", "high", 3],
    [3, "Review the setup guide with a new teammate", "backlog", "medium", 4],
    [3, "Publish the June changelog", "completed", "low", 3],
    [4, "Review access for shared demo accounts", "started", "high", 4],
    [4, "Update the weekly handoff template", "unstarted", "medium", 3],
    [4, "Archive last quarter’s test assets", "completed", "low", 4],
    [4, "Check the workshop equipment list", "backlog", "low", 4],
    [5, "Index interview notes by product area", "unstarted", "medium", 3],
    [5, "Summarize findings from the navigation study", "started", "high", 2],
    [5, "Create a template for usability sessions", "completed", "low", 0],
    [2, "Prototype a compact detail pane", "unstarted", "medium", 1],
    [2, "Compare exports from two terminal fonts", "backlog", "low", 0],
];
function extraIssues() {
    const sequences = [3, 1, 1, 0, 0, 0];
    const entries = [
        ...studioWork.map(([name, group, priority, labelIds]) => ({
            project: 0,
            name,
            group,
            priority,
            labelIds,
        })),
        ...otherWork.map(([project, name, group, priority, labelId]) => ({
            project,
            name,
            group,
            priority,
            labelIds: [labelId],
        })),
    ];
    return entries.map((entry, index) => ({
        id: `41000000-0000-4000-8000-${String(index + 1).padStart(12, "0")}`,
        project: projects[entry.project].id,
        sequence_id: ++sequences[entry.project],
        name: entry.name,
        description_html: `<p>${entry.name}.</p><p>Review the result with a teammate and capture the outcome in the project notes.</p>`,
        state: states.find((state) => state.group === entry.group).id,
        priority: entry.priority,
        assignees: index % 5 === 0 ? [] : [teammates[index % teammates.length].id],
        labels: entry.labelIds.map((id) => labels[id].id),
        start_date: entry.group === "started" ? "2026-12-01" : null,
        target_date: index % 4 === 0 ? null : `2026-12-${String(7 + (index % 16)).padStart(2, "0")}`,
    }));
}
function seedProject(projectId) {
    const issues = sampleIssues()
        .filter((issue) => issue.project === projectId)
        .map((issue) => ({ ...issue }));
    if (projectId !== projects[0].id)
        return { issues, labels: [...labels], cycles: [], modules: [], pages: [] };
    issues[0].updated_at = "2026-12-04T11:30:00Z";
    issues[0].assignees = [user.id, teammates[0].id];
    issues[0].links = [
        {
            id: randomUUID(),
            title: "Homepage copy guide",
            url: "https://example.test/studio/copy-guide",
        },
    ];
    issues[0].attachments = [{ id: randomUUID(), name: "Homepage review notes.pdf", size: 41320 }];
    issues[0].activities = [
        {
            id: randomUUID(),
            verb: "updated",
            field: "description",
            new_value: "Added the review checklist.",
        },
    ];
    issues[0].relations = { "relates to": [issues[1].id] };
    issues[0].votes = [{ id: randomUUID(), vote: 1, actor_id: teammates[0].id }];
    issues[0].subscriber_ids = [teammates[0].id];
    issues[0].comments = [
        { id: randomUUID(), comment_html: "<p>The draft is ready for feedback.</p>" },
    ];
    return {
        issues,
        labels: [...labels],
        cycles: [{ id: randomUUID(), name: "Launch week", issueIds: [issues[0].id] }],
        modules: [
            { id: randomUUID(), name: "Website", status: "in-progress", issueIds: [issues[0].id] },
        ],
        pages: [
            {
                id: randomUUID(),
                name: "Launch notes",
                description_html: "<p>Collect feedback before the release.</p>",
            },
        ],
    };
}
function collection(method, rows, payload, id) {
    const index = id ? rows.findIndex((row) => row.id === id) : -1;
    if (method === "GET") {
        if (!id)
            return [{ results: rows }, 200];
        if (index >= 0)
            return [rows[index], 200];
    }
    if (method === "POST" && !id) {
        const row = { ...payload, id: randomUUID() };
        rows.push(row);
        return [row, 201];
    }
    if (index >= 0 && (method === "PATCH" || method === "PUT")) {
        rows[index] = { ...rows[index], ...payload, id: rows[index].id };
        return [rows[index], 200];
    }
    if (index >= 0 && method === "DELETE") {
        rows.splice(index, 1);
        return [null, 204];
    }
    return [{ error: "Unknown demo resource" }, 404];
}
function projectResponse(data, [segment, id, subresource, childId], method, payload, actorId) {
    const resource = segment === "work-items" ? "issues" : segment;
    if (resource === "states" && method === "GET")
        return [states, 200];
    if (!["issues", "labels", "cycles", "modules", "pages"].includes(resource))
        return [{ error: "Unsupported demo resource" }, 404];
    const rows = data[resource];
    const row = rows.find((item) => item.id === id);
    if (resource === "issues" && row) {
        if (subresource === "links" || subresource === "attachments" || subresource === "activities") {
            const entries = (row[subresource] ??= []);
            return collection(method, entries, payload, childId);
        }
        if (subresource === "relations" && method === "GET")
            return [row.relations ?? {}, 200];
        if (subresource === "votes") {
            const votes = (row.votes ??= []);
            const mine = votes.find((vote) => vote.actor_id === actorId);
            if (method === "GET")
                return [{ data: votes, has_more: false, next_cursor: null }, 200];
            if (method === "POST" && (payload.vote === 1 || payload.vote === -1)) {
                const vote = mine ?? { id: randomUUID(), actor_id: actorId };
                vote.vote = payload.vote;
                if (!mine)
                    votes.push(vote);
                return [vote, 200];
            }
            if (method === "DELETE") {
                row.votes = votes.filter((vote) => vote.actor_id !== actorId);
                return [null, 204];
            }
        }
        if (subresource === "subscribers") {
            const subscribers = (row.subscriber_ids ??= []);
            if (method === "GET")
                return [{ subscriber_ids: subscribers }, 200];
            if (method === "PATCH") {
                const removed = Array.isArray(payload.remove) ? payload.remove : [];
                const added = Array.isArray(payload.add) ? payload.add : [];
                row.subscriber_ids = [
                    ...new Set([...subscribers.filter((id) => !removed.includes(id)), ...added]),
                ];
                return [{ subscriber_ids: row.subscriber_ids }, 200];
            }
        }
    }
    if (subresource === "comments" && resource === "issues" && row) {
        const comments = (row.comments ??= []);
        return collection(method, comments, payload, childId);
    }
    if (subresource === "archive" &&
        resource === "pages" &&
        row &&
        (method === "POST" || method === "DELETE")) {
        row.archived_at = method === "POST" ? new Date().toISOString() : null;
        return [null, 204];
    }
    if (((subresource === "cycle-issues" && resource === "cycles") ||
        (subresource === "module-issues" && resource === "modules")) &&
        row) {
        const ids = (row.issueIds ?? []);
        if (method === "GET")
            return [{ results: data.issues.filter((issue) => ids.includes(issue.id)) }, 200];
        if (method === "POST" && Array.isArray(payload.issues)) {
            row.issueIds = [
                ...new Set([
                    ...ids,
                    ...payload.issues.filter((issueId) => data.issues.some((issue) => issue.id === issueId)),
                ]),
            ];
            return [{ success: true }, 200];
        }
        if (method === "DELETE" && childId) {
            row.issueIds = ids.filter((issueId) => issueId !== childId);
            return [null, 204];
        }
        return [{ error: "Unsupported demo membership request" }, 400];
    }
    if (subresource)
        return [{ error: "Unknown demo subresource" }, 404];
    if (resource === "issues" && (method === "POST" || method === "PATCH")) {
        if (payload.state !== undefined && !states.some((state) => state.id === payload.state)) {
            return [{ error: "Unknown demo state" }, 400];
        }
        if (method === "POST") {
            const highest = Math.max(0, ...rows.map((entry) => Number(entry.sequence_id)));
            payload = {
                state: states[1].id,
                assignees: [],
                labels: [],
                priority: "none",
                ...payload,
                sequence_id: highest + 1,
            };
        }
    }
    return collection(method, rows, payload, id);
}
export async function withDashboardDemo(launch) {
    const directory = await mkdtemp(path.join(os.tmpdir(), "plane-dashboard-demo-"));
    // `finally` does not run when the process gets a termination signal.
    const signals = ["SIGTERM", "SIGHUP"];
    const onSignal = (signal) => {
        rmSync(directory, { recursive: true, force: true });
        process.exit(128 + (os.constants.signals[signal] ?? 0));
    };
    for (const signal of signals)
        process.once(signal, onSignal);
    const projectData = new Map(projects.map((project) => [project.id, seedProject(project.id)]));
    const server = createServer(async (req, res) => {
        function send(data, status = 200) {
            if (status === 204)
                return res.writeHead(status).end();
            return res
                .writeHead(status, { "Content-Type": "application/json" })
                .end(JSON.stringify(data));
        }
        try {
            const requestToken = req.headers["x-api-key"];
            if (requestToken !== token && requestToken !== `${token}-guest`)
                return send({ error: "Unauthorized" }, 401);
            const route = req.url?.split("?")[0];
            if (req.method === "GET" && route === "/api/v1/users/me/")
                return send(requestToken === token ? user : guest);
            if (req.method === "GET" && route === "/api/v1/workspaces/")
                return send(workspaces);
            const [, slug, resource, projectId, rest] = /^\/api\/v[12]\/workspaces\/([^/]+)\/([^/]+)\/(?:([^/]+)\/(.*))?$/.exec(route ?? "") ?? [];
            const available = projectLists[slug];
            if (!available)
                return send({ error: "Unknown demo workspace" }, 404);
            if (req.method === "GET" && resource === "members")
                return send([user, guest, ...teammates]);
            if (req.method === "GET" && resource === "projects" && !projectId)
                return send(available);
            const project = available.find((item) => item.id === projectId);
            const data = project && resource === "projects" ? projectData.get(project.id) : undefined;
            if (!data)
                return send({ error: "Unknown demo project" }, 404);
            if (!rest && req.method === "GET")
                return send(project);
            let body = "";
            if (["POST", "PUT", "PATCH"].includes(req.method ?? "")) {
                for await (const chunk of req)
                    body += chunk;
            }
            const payload = body ? JSON.parse(body) : {};
            if (!payload || Array.isArray(payload) || typeof payload !== "object")
                return send({ error: "Invalid demo body" }, 400);
            const [result, status] = projectResponse(data, (rest ?? "").split("/").filter(Boolean), req.method, payload, requestToken === token ? user.id : guest.id);
            return send(result, status);
        }
        catch {
            return send({ error: "Invalid demo request" }, 400);
        }
    });
    try {
        await new Promise((resolve, reject) => {
            server.once("error", reject);
            server.listen(0, "127.0.0.1", resolve);
        });
        const baseUrl = `http://127.0.0.1:${server.address().port}`;
        const configPath = path.join(directory, "config.json");
        const config = {
            profiles: [
                { name: workspace, baseUrl, token, apiStyle: "issues", defaultWorkspace: workspace },
                {
                    name: "demo-guest",
                    baseUrl,
                    token: `${token}-guest`,
                    apiStyle: "issues",
                    defaultWorkspace: "demo-lab",
                },
            ],
            context: {
                activeProfile: workspace,
                activeWorkspace: workspace,
                activeProject: projects[0].id,
                activeProjectIdentifier: projects[0].identifier,
            },
        };
        await writeFile(configPath, JSON.stringify(config), { mode: 0o600 });
        const env = Object.fromEntries(Object.entries(process.env).filter(([key]) => {
            const name = key.toUpperCase();
            return (!name.startsWith("PLANE_") && !["HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY"].includes(name));
        }));
        env.PLANE_CONFIG = configPath;
        return await launch(env);
    }
    finally {
        await new Promise((resolve) => {
            server.close(() => resolve());
            server.closeAllConnections();
        });
        for (const signal of signals)
            process.off(signal, onSignal);
        await rm(directory, { recursive: true, force: true });
    }
}
//# sourceMappingURL=dashboard-demo.js.map