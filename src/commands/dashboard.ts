import { spawn } from "node:child_process";
import path from "node:path";
import { getConfigPath } from "../core/config-store.js";
import { constants } from "node:os";
import { fileURLToPath } from "node:url";
import { Command, Option } from "commander";
import { withDashboardDemo } from "../core/dashboard-demo.js";
import { exitWithError, NonInteractiveError } from "../core/errors.js";
import { hasArg, isDryRunEnabled, isNonInteractiveMode } from "../core/runtime.js";

export function createDashboardCommand(): Command {
  return new Command("dashboard")
    .description("Open the Plane terminal dashboard")
    .option("--demo", "Use an isolated workspace with sample projects and issues")
    .option("--theme <name>", "Use a Solidtime palette for this session")
    .addOption(
      new Option("--layout <layout>", "Open in board or list view").choices(["board", "list"]),
    )
    .action(
      async ({ demo, theme, layout }: { demo?: boolean; theme?: string; layout?: string }) => {
        try {
          if (isNonInteractiveMode()) {
            throw new NonInteractiveError("The dashboard requires an interactive terminal.");
          }

          const binary =
            process.env.PLANE_TUI_BIN ||
            (process.platform === "win32" ? "plane-tui.exe" : "plane-tui");
          const cli = fileURLToPath(new URL("../cli.js", import.meta.url));
          const args = ["--cli", process.execPath, cli];
          if (isDryRunEnabled()) args.push("--read-only");
          if (hasArg("--no-resolver-cache")) args.push("--no-resolver-cache");
          if (demo) args.push("--demo");
          if (theme) args.push("--theme", theme);
          if (layout) args.push("--layout", layout);

          const launch = (env?: NodeJS.ProcessEnv) =>
            new Promise<number>((resolve, reject) => {
              const childEnv = env ?? process.env;
              const config = childEnv.PLANE_CONFIG ?? getConfigPath();
              const child = spawn(binary, args, {
                stdio: "inherit",
                env: {
                  ...childEnv,
                  PLANE_TUI_PREFERENCES: path.join(path.dirname(config), "dashboard.json"),
                },
              });
              child.once("error", reject);
              child.once("close", (code, signal) =>
                resolve(code ?? (signal ? 128 + constants.signals[signal] : 1)),
              );
            });
          process.exitCode = demo ? await withDashboardDemo(launch) : await launch();
        } catch (error) {
          const code = (error as NodeJS.ErrnoException).code;
          // Windows reports EINVAL when PLANE_TUI_BIN names a .cmd or .bat file, which
          // cannot start without a shell. The dashboard never uses a shell.
          if (code === "ENOENT" || (code === "EINVAL" && process.platform === "win32")) {
            exitWithError(
              new Error(
                "Dashboard unavailable. Install plane-tui or set PLANE_TUI_BIN to its executable (not a .cmd or .bat file).",
              ),
            );
          }
          exitWithError(error);
        }
      },
    );
}
