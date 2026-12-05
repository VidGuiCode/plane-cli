import { describe, expect, it } from "vitest";
import { expandStdinValue } from "../../src/core/stdin-value.js";

describe("expandStdinValue", async () => {
  it("returns argv unchanged without the option", async () => {
    const argv = ["node", "plane", "issue", "update", "1", "--title=A"];
    await expect(expandStdinValue(argv, async () => "unused")).resolves.toBe(argv);
  });

  it("replaces the option with the flag and the full stdin text", async () => {
    const long = "x".repeat(300_000) + "\n- item";
    const result = await expandStdinValue(
      [
        "node",
        "plane",
        "issue",
        "update",
        "1",
        "--value-from-stdin=--description-markdown",
        "--json",
      ],
      async () => `\uFEFF${long}`,
    );
    expect(result).toEqual([
      "node",
      "plane",
      "issue",
      "update",
      "1",
      `--description-markdown=${long}`,
      "--json",
    ]);
  });

  it("rejects flags that are not long text flags", async () => {
    await expect(
      expandStdinValue(["node", "plane", "--value-from-stdin=--title"], async () => ""),
    ).rejects.toThrow(/accepts only/);
  });

  it("rejects the option more than once", async () => {
    await expect(
      expandStdinValue(
        ["node", "plane", "--value-from-stdin=--message", "--value-from-stdin=--content"],
        async () => "",
      ),
    ).rejects.toThrow(/only once/);
  });
});
