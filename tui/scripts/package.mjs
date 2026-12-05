import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../../", import.meta.url));
const parent = path.resolve(process.argv[2] ?? path.join(root, "tui", "target", "packages"));
const dashboard = process.platform === "win32" ? "plane-tui.exe" : "plane-tui";
const cargoTarget = path.resolve(process.env.CARGO_TARGET_DIR ?? path.join(root, "tui", "target"));
const npm = process.platform === "win32" ? "npm.cmd" : "npm";
const { version } = JSON.parse(readFileSync(path.join(root, "package.json"), "utf8"));
const release = path.join(parent, `plane-dashboard-${version}-${process.platform}-${process.arch}`);

mkdirSync(parent, { recursive: true });
const staging = mkdtempSync(path.join(parent, ".plane-dashboard-"));
try {
  execFileSync("cargo", ["build", "--release", "--locked", "--manifest-path", "tui/Cargo.toml"], {
    cwd: root,
    stdio: "inherit",
  });
  const result = execFileSync(npm, ["pack", "--json", "--ignore-scripts"], {
    cwd: root,
    encoding: "utf8",
    // The Windows npm shim is a .cmd file. The temporary directory is passed as
    // npm configuration on that platform, so shell interpolation is unnecessary.
    shell: process.platform === "win32",
    env: { ...process.env, npm_config_pack_destination: staging },
  });
  const [{ filename }] = JSON.parse(result);
  copyFileSync(path.join(cargoTarget, "release", dashboard), path.join(staging, dashboard));
  const hashes = [filename, dashboard].map((file) => {
    const hash = createHash("sha256").update(readFileSync(path.join(staging, file))).digest("hex");
    return `${hash}  ${file}`;
  });
  writeFileSync(path.join(staging, "SHA256SUMS"), hashes.join("\n") + "\n");
  renameSync(staging, release);
  console.log(release);
} finally {
  rmSync(staging, { recursive: true, force: true });
}
