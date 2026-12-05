import { describe, expect, it } from "vitest";
import { compactHtml, readIssueDescription } from "../../src/core/issue-description.js";

describe("compactHtml", () => {
  it("removes whitespace between tags so Plane does not add empty blocks", () => {
    const html = "<h2>Goal</h2>\n<p>Text</p>\n<ol>\n  <li>One</li>\n  <li>Two</li>\n</ol>\n";
    expect(compactHtml(html)).toBe("<h2>Goal</h2><p>Text</p><ol><li>One</li><li>Two</li></ol>");
  });

  it("keeps whitespace inside text and inside pre blocks", () => {
    const html = "<p>a <code>b</code> c</p>\n<pre><code>x\n  y\n</code></pre>\n<p>d</p>";
    expect(compactHtml(html)).toBe(
      "<p>a <code>b</code> c</p><pre><code>x\n  y\n</code></pre><p>d</p>",
    );
  });

  it("is applied to --description-html input", () => {
    expect(readIssueDescription({ descriptionHtml: "<ul>\n<li>a</li>\n</ul>" })).toBe(
      "<ul><li>a</li></ul>",
    );
  });
});
