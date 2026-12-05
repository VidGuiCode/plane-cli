import { Command, Option } from "commander";
import { fetchAll, type PlaneApiClient } from "../core/api-client.js";
import { createClient, loadConfig, requireActiveWorkspace } from "../core/config-store.js";
import { exitWithError, ValidationError } from "../core/errors.js";
import { printJson } from "../core/output.js";
import { resolveIssueRef, resolveProject } from "../core/resolvers.js";
import { isDryRunEnabled } from "../core/runtime.js";

const sections = [
  "share",
  "links",
  "add-link",
  "attachments",
  "activity",
  "relations",
  "sub-items",
  "feedback",
  "upvote",
  "downvote",
  "clear-vote",
  "subscription",
] as const;
type Section = (typeof sections)[number];

export function issueWebUrl(base: string, workspace: string, project: string, sequence: number) {
  return `${base.replace(/\/$/, "")}/${encodeURIComponent(workspace)}/projects/${encodeURIComponent(project)}/issues/${sequence}`;
}

export function createIssuePanelCommand(): Command {
  return new Command("panel")
    .description("Read work item context and manage links, votes, or your subscription")
    .argument("<issue>", "Work item identifier or UUID")
    .addOption(
      new Option("--section <name>", "Work item panel or action")
        .choices(sections)
        .makeOptionMandatory(),
    )
    .option("--title <title>", "Title when adding a link")
    .option("--url <url>", "HTTP or HTTPS URL when adding a link")
    .option("--workspace <slug>", "Workspace slug")
    .option("--project <ref>", "Project identifier, name, or UUID")
    .option("--json", "Output JSON")
    .action(
      async (
        reference: string,
        options: {
          section: Section;
          title?: string;
          url?: string;
          workspace?: string;
          project?: string;
          json?: boolean;
        },
      ) => {
        try {
          const config = loadConfig();
          const client = createClient(config);
          const workspace = options.workspace ?? requireActiveWorkspace(config);
          const project = options.project
            ? await resolveProject(client, workspace, options.project)
            : undefined;
          const scope = await resolveIssueRef(
            client,
            workspace,
            project?.id ?? config.context.activeProject,
            project?.identifier ?? config.context.activeProjectIdentifier,
            client.issuesSegment(),
            reference,
          );
          const projectPath = `workspaces/${encodeURIComponent(workspace)}/projects/${encodeURIComponent(scope.projectId)}`;
          const itemPath = `${projectPath}/${client.issuesSegment()}/${encodeURIComponent(scope.issueId)}`;
          const v2Path = `${projectPath}/work-items/${encodeURIComponent(scope.issueId)}`;
          const v2 = client.forApiVersion("v2");
          const section = options.section;

          switch (section) {
            case "share": {
              const item = await client.get<{ sequence_id: number }>(`${itemPath}/`);
              const url = issueWebUrl(
                client.baseUrl,
                workspace,
                scope.identifier,
                item.sequence_id,
              );
              printJson({ url });
              return;
            }
            case "links":
            case "attachments":
            case "activity":
              printJson(
                await fetchAll(
                  client,
                  `${itemPath}/${section === "activity" ? "activities" : section}/`,
                ),
              );
              return;
            case "relations": {
              const relations = await v2.get<Record<string, string[]>>(`${v2Path}/relations/`);
              printJson(
                Object.fromEntries(Object.entries(relations).filter(([, ids]) => ids.length > 0)),
              );
              return;
            }
            case "sub-items": {
              const issues = await fetchAll<{
                id: string;
                name: string;
                parent: string | null;
                sequence_id: number;
              }>(client, `${projectPath}/${client.issuesSegment()}/`);
              printJson(
                issues
                  .filter((issue) => issue.parent === scope.issueId)
                  .map((issue) => ({
                    id: issue.id,
                    identifier: `${scope.identifier}-${issue.sequence_id}`,
                    name: issue.name,
                  })),
              );
              return;
            }
            case "add-link": {
              let url: URL;
              try {
                url = new URL(options.url ?? "");
              } catch {
                throw new ValidationError("Enter a valid HTTP or HTTPS URL.");
              }
              if (!["http:", "https:"].includes(url.protocol) || url.username || url.password) {
                throw new ValidationError(
                  "Enter an HTTP or HTTPS URL without embedded credentials.",
                );
              }
              const body = { url: url.href, ...(options.title ? { title: options.title } : {}) };
              const path = `${itemPath}/links/`;
              printJson(
                isDryRunEnabled()
                  ? { dryRun: true, method: "POST", apiVersion: "v1", path, body }
                  : await client.forApiVersion("v1", 0).post(path, body),
              );
              return;
            }
            case "feedback": {
              const [user, votes, subscribers] = await Promise.all([
                client.get<{ id: string }>("users/me/"),
                listVotes(v2, `${v2Path}/votes/`),
                v2.get<{ subscriber_ids: string[] }>(`${v2Path}/subscribers/`),
              ]);
              const mine = votes.find((vote) => vote.actor_id === user.id)?.vote;
              const up = votes.filter((vote) => vote.vote === 1).length;
              const down = votes.filter((vote) => vote.vote === -1).length;
              printJson({
                summary: `${up} up · ${down} down\nYour vote  ${mine === 1 ? "Up" : mine === -1 ? "Down" : "None"}\nSubscription  ${subscribers.subscriber_ids.includes(user.id) ? "On" : "Off"}`,
              });
              return;
            }
            case "upvote":
            case "downvote":
            case "clear-vote": {
              const path = `${v2Path}/votes/`;
              const body =
                section === "clear-vote" ? undefined : { vote: section === "upvote" ? 1 : -1 };
              if (isDryRunEnabled()) {
                printJson({
                  dryRun: true,
                  method: body ? "POST" : "DELETE",
                  apiVersion: "v2",
                  path,
                  body,
                });
                return;
              }
              if (body) await v2.post(path, body);
              else await v2.delete(path);
              printJson({
                summary: body
                  ? body.vote === 1
                    ? "Upvote saved."
                    : "Downvote saved."
                  : "Vote withdrawn.",
              });
              return;
            }
            case "subscription": {
              const path = `${v2Path}/subscribers/`;
              const [user, subscribers] = await Promise.all([
                client.get<{ id: string }>("users/me/"),
                v2.get<{ subscriber_ids: string[] }>(path),
              ]);
              const subscribed = subscribers.subscriber_ids.includes(user.id);
              const body = subscribed ? { remove: [user.id] } : { add: [user.id] };
              if (isDryRunEnabled()) {
                printJson({ dryRun: true, method: "PATCH", apiVersion: "v2", path, body });
                return;
              }
              const result = await v2.patch<{ subscriber_ids: string[] }>(path, body);
              const nowSubscribed = result.subscriber_ids.includes(user.id);
              printJson({ summary: nowSubscribed ? "Subscription on." : "Subscription off." });
              return;
            }
          }
        } catch (error) {
          exitWithError(error, Boolean(options.json));
        }
      },
    );
}

type Vote = { actor_id: string; vote: number };

async function listVotes(client: PlaneApiClient, path: string): Promise<Vote[]> {
  const votes: Vote[] = [];
  const seen = new Set<string>();
  let cursor: string | undefined;
  do {
    const query = new URLSearchParams({
      paginate: "cursor",
      per_page: "100",
      order_by: "created_at",
    });
    if (cursor) query.set("cursor", cursor);
    const page = await client.get<{ data: Vote[]; has_more: boolean; next_cursor: string | null }>(
      `${path}?${query}`,
    );
    votes.push(...page.data);
    cursor = page.has_more ? (page.next_cursor ?? undefined) : undefined;
    if (cursor) {
      if (seen.has(cursor)) throw new ValidationError("Plane returned a repeated vote cursor.");
      seen.add(cursor);
    }
  } while (cursor);
  return votes;
}
