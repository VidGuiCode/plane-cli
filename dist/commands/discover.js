import { Command } from "commander";
import { createClient, getActiveAccount, loadConfig, requireActiveWorkspace, } from "../core/config-store.js";
import { exitWithError } from "../core/errors.js";
import { fetchIssueInputOptions, fetchMembers, fetchProjects, probePagesSupport, resolveProjectContext, } from "../core/discovery.js";
import { getMemberDisplayName, getMemberEmail, getMemberId } from "../core/resolvers.js";
import { printJson } from "../core/output.js";
const PRIORITIES = ["urgent", "high", "medium", "low", "none"];
export function createDiscoverCommand() {
    const command = new Command("discover")
        .description("Machine-readable discovery helpers for AI and automation")
        .action(() => command.help());
    command
        .command("context")
        .description("Show normalized account, workspace, project, and user context")
        .option("--workspace <slug>", "Workspace slug (overrides active context)")
        .option("--project <identifier-or-name>", "Project identifier or name (overrides active context)")
        .action(async (opts) => {
        try {
            const config = loadConfig();
            const client = createClient(config);
            const account = getActiveAccount(config);
            const workspace = opts.workspace ?? requireActiveWorkspace(config);
            const project = opts.project
                ? await resolveProjectContext(client, config, workspace, opts.project)
                : config.context.activeProject
                    ? await resolveProjectContext(client, config, workspace)
                    : null;
            const user = await client.get("users/me/");
            const pages = project
                ? await probePagesSupport(client, workspace, project.projectId)
                : { supported: null, reason: "no project in context to probe", operations: [] };
            printJson({
                schemaVersion: 1,
                kind: "context",
                capabilities: { pages },
                context: {
                    account: account
                        ? {
                            name: account.name,
                            baseUrl: account.baseUrl,
                            apiStyle: account.apiStyle,
                        }
                        : null,
                    workspace: workspace ? { slug: workspace } : null,
                    project: project
                        ? {
                            id: project.projectId,
                            identifier: project.projectIdentifier,
                            name: project.projectName ?? null,
                        }
                        : null,
                    user: {
                        id: user.id,
                        email: user.email,
                        displayName: user.display_name,
                        firstName: user.first_name ?? null,
                        lastName: user.last_name ?? null,
                        isActive: user.is_active ?? null,
                        role: user.role ?? null,
                    },
                },
            });
        }
        catch (err) {
            exitWithError(err, true);
        }
    });
    command
        .command("projects")
        .description("List normalized project metadata for the active workspace")
        .option("--workspace <slug>", "Workspace slug (overrides active context)")
        .action(async (opts) => {
        try {
            const config = loadConfig();
            const client = createClient(config);
            const workspace = opts.workspace ?? requireActiveWorkspace(config);
            const projects = await fetchProjects(client, workspace);
            printJson({
                schemaVersion: 1,
                kind: "projects",
                context: {
                    workspace: { slug: workspace },
                    activeProjectId: config.context.activeProject ?? null,
                },
                projects: projects.map((project) => ({
                    id: project.id,
                    identifier: project.identifier,
                    name: project.name,
                    description: project.description ?? null,
                    isMember: project.is_member,
                    counts: {
                        members: project.total_members,
                        cycles: project.total_cycles,
                        modules: project.total_modules,
                    },
                    isActive: project.id === config.context.activeProject,
                })),
            });
        }
        catch (err) {
            exitWithError(err, true);
        }
    });
    command
        .command("issue-inputs")
        .description("Fetch all normalized metadata needed for issue create/update automation")
        .option("--workspace <slug>", "Workspace slug (overrides active context)")
        .option("--project <identifier-or-name>", "Project identifier or name (overrides active context)")
        .action(async (opts) => {
        try {
            const config = loadConfig();
            const client = createClient(config);
            const account = getActiveAccount(config);
            const workspace = opts.workspace ?? requireActiveWorkspace(config);
            const project = await resolveProjectContext(client, config, workspace, opts.project);
            const [projects, inputs, pages] = await Promise.all([
                fetchProjects(client, workspace),
                fetchIssueInputOptions(client, workspace, project.projectId),
                probePagesSupport(client, workspace, project.projectId),
            ]);
            const resolvedProject = projects.find((candidate) => candidate.id === project.projectId) ?? null;
            const completed = inputs.states.find((state) => state.group === "completed") ?? null;
            const reopen = inputs.states.find((state) => state.group === "backlog") ??
                inputs.states.find((state) => state.group === "unstarted") ??
                null;
            printJson({
                schemaVersion: 1,
                kind: "issue-inputs",
                capabilities: { pages },
                context: {
                    account: account
                        ? {
                            name: account.name,
                            baseUrl: account.baseUrl,
                            apiStyle: account.apiStyle,
                        }
                        : null,
                    workspace: { slug: workspace },
                    project: {
                        id: project.projectId,
                        identifier: project.projectIdentifier,
                        name: project.projectName ?? resolvedProject?.name ?? null,
                    },
                },
                selectors: {
                    project: {
                        accepted: ["identifier", "name", "uuid"],
                        allProjects: "issue list / issue mine accept --project ALL to span all workspace projects",
                    },
                    issue: {
                        accepted: ["sequence", "project-sequence", "uuid", "comma-separated-list"],
                        examples: [
                            "42",
                            `${project.projectIdentifier}-42`,
                            "550e8400-e29b-41d4-a716-446655440000",
                            "157,158,159",
                            `${project.projectIdentifier}-157,${project.projectIdentifier}-158`,
                        ],
                    },
                    state: { accepted: ["id", "name"] },
                    member: { accepted: ["displayName", "email"] },
                    label: { accepted: ["name", "color"] },
                    cycle: { accepted: ["id", "name"] },
                    module: { accepted: ["id", "name"] },
                },
                issue: {
                    fields: {
                        required: ["name"],
                        optional: [
                            "description_html",
                            "priority",
                            "state",
                            "assignees",
                            "labels",
                            "parent",
                            "target_date",
                            "start_date",
                        ],
                    },
                    enums: {
                        priority: PRIORITIES,
                        dateFormat: "YYYY-MM-DD",
                    },
                    defaults: {
                        completedStateId: completed?.id ?? null,
                        reopenStateId: reopen?.id ?? null,
                    },
                },
                automation: {
                    idempotentCreate: {
                        module: {
                            command: "plane module ensure <name>",
                            selector: "module.name",
                            behavior: "returns existing module by case-insensitive name, or creates it",
                        },
                        cycle: {
                            command: "plane cycle ensure <name>",
                            selector: "cycle.name",
                            behavior: "returns existing cycle by case-insensitive name, or creates it",
                        },
                        label: {
                            command: "plane label ensure <name> [color]",
                            selector: "label.name",
                            behavior: "returns existing label by case-insensitive name, or creates it",
                        },
                    },
                    bulkAssignment: {
                        module: {
                            command: "plane module add <issues> <module>",
                            issueRefs: "comma-separated sequence, project-sequence, or UUID refs",
                            module: "module id or name",
                            alternative: "plane module add <module> --issues <refs> (repeatable)",
                        },
                        cycle: {
                            command: "plane cycle add <issues> <cycle>",
                            issueRefs: "comma-separated sequence, project-sequence, or UUID refs",
                            cycle: "cycle id or name",
                            alternative: "plane cycle add <cycle> --issues <refs> (repeatable)",
                        },
                    },
                    batchUpdate: {
                        command: "plane issue update --from-json <file|->",
                        input: "JSON array with one row per issue: { issue, ...updateFields }",
                        behavior: "applies distinct updates to multiple issues in one process; --dry-run previews",
                    },
                    bulkCreate: {
                        command: "plane issue bulk-create --file <json|yaml|->",
                        input: "JSON or YAML array of issue specs",
                        options: [
                            "--validate-only",
                            "--dry-run",
                            "--create-labels",
                            "--ignore-missing-labels",
                        ],
                    },
                    missingLabelOptions: {
                        command: "plane issue create --label <name>",
                        options: ["--create-labels", "--ignore-missing-labels", "--validate-only"],
                        behavior: "missing named labels fail by default; these flags create, skip, or preflight them",
                    },
                    descriptionInput: {
                        options: ["--description", "--description-html", "--description-file <path|->"],
                        behavior: "choose one; --description-file reads UTF-8 text from a file or stdin",
                    },
                },
                inputs: {
                    states: inputs.states.map((state) => ({
                        id: state.id,
                        name: state.name,
                        group: state.group,
                        color: state.color,
                    })),
                    members: inputs.members.map((member) => ({
                        id: member.id,
                        displayName: getMemberDisplayName(member),
                        email: getMemberEmail(member) ?? null,
                        role: member.role,
                    })),
                    labels: inputs.labels.map((label) => ({
                        id: label.id,
                        name: label.name,
                        color: label.color,
                    })),
                    cycles: inputs.cycles.map((cycle) => ({
                        id: cycle.id,
                        name: cycle.name,
                        status: cycle.status ?? null,
                        startDate: cycle.start_date ?? null,
                        endDate: cycle.end_date ?? null,
                        totalIssues: cycle.total_issues ?? null,
                        completedIssues: cycle.completed_issues ?? null,
                    })),
                    modules: inputs.modules.map((module) => ({
                        id: module.id,
                        name: module.name,
                        status: module.status ?? null,
                        startDate: module.start_date ?? null,
                        targetDate: module.target_date ?? null,
                        totalIssues: module.total_issues ?? null,
                        completedIssues: module.completed_issues ?? null,
                    })),
                },
            });
        }
        catch (err) {
            exitWithError(err, true);
        }
    });
    for (const resource of ["states", "members", "labels", "cycles", "modules"]) {
        command
            .command(resource)
            .description(`List normalized ${resource} for AI discovery`)
            .option("--workspace <slug>", "Workspace slug (overrides active context)")
            .option("--project <identifier-or-name>", "Project identifier or name (overrides active context where required)")
            .action(async (opts) => {
            try {
                const config = loadConfig();
                const client = createClient(config);
                const workspace = opts.workspace ?? requireActiveWorkspace(config);
                if (resource === "members") {
                    const account = getActiveAccount(config);
                    const members = await fetchMembers(client, workspace);
                    printJson({
                        schemaVersion: 1,
                        kind: resource,
                        context: {
                            account: account
                                ? {
                                    name: account.name,
                                    baseUrl: account.baseUrl,
                                    apiStyle: account.apiStyle,
                                }
                                : null,
                            workspace: { slug: workspace },
                        },
                        items: members.map((member) => ({
                            id: member.id,
                            userId: getMemberId(member),
                            displayName: getMemberDisplayName(member),
                            email: getMemberEmail(member) ?? null,
                            role: member.role,
                        })),
                    });
                    return;
                }
                const project = await resolveProjectContext(client, config, workspace, opts.project);
                const inputs = await fetchIssueInputOptions(client, workspace, project.projectId);
                const items = resource === "states"
                    ? inputs.states.map((state) => ({
                        id: state.id,
                        name: state.name,
                        group: state.group,
                        color: state.color,
                    }))
                    : resource === "labels"
                        ? inputs.labels.map((label) => ({
                            id: label.id,
                            name: label.name,
                            color: label.color,
                        }))
                        : resource === "cycles"
                            ? inputs.cycles.map((cycle) => ({
                                id: cycle.id,
                                name: cycle.name,
                                status: cycle.status ?? null,
                                startDate: cycle.start_date ?? null,
                                endDate: cycle.end_date ?? null,
                                totalIssues: cycle.total_issues ?? null,
                                completedIssues: cycle.completed_issues ?? null,
                            }))
                            : inputs.modules.map((module) => ({
                                id: module.id,
                                name: module.name,
                                status: module.status ?? null,
                                startDate: module.start_date ?? null,
                                targetDate: module.target_date ?? null,
                                totalIssues: module.total_issues ?? null,
                                completedIssues: module.completed_issues ?? null,
                            }));
                printJson({
                    schemaVersion: 1,
                    kind: resource,
                    context: {
                        workspace: { slug: workspace },
                        project: {
                            id: project.projectId,
                            identifier: project.projectIdentifier,
                            name: project.projectName ?? null,
                        },
                    },
                    items,
                });
            }
            catch (err) {
                exitWithError(err, true);
            }
        });
    }
    return command;
}
//# sourceMappingURL=discover.js.map