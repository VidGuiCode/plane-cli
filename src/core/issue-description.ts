import { readInputSync } from "./read-input.js";
import { getErrorMessage, ValidationError } from "./errors.js";
import { markdownToHtml } from "./markdown.js";

export interface IssueDescription {
  description?: string;
  descriptionHtml?: string;
  descriptionFile?: string;
  descriptionMarkdown?: string;
}

/**
 * Removes whitespace-only text between tags. Plane's editor turns each such
 * text node (for example "\n" between "</li>" and "<li>") into an empty
 * paragraph or an empty list item. Content inside <pre> stays unchanged.
 */
export function compactHtml(html: string): string {
  return html
    .split(/(<pre[\s>][\s\S]*?<\/pre>)/i)
    .map((part, index) =>
      index % 2 === 1
        ? part
        : part
            .replace(/>\s+</g, "><")
            .replace(/^\s+(?=<)/, "")
            .replace(/(?<=>)\s+$/, ""),
    )
    .join("")
    .trim();
}

export function readIssueDescription(fields: IssueDescription): string | undefined {
  const { description, descriptionHtml, descriptionFile, descriptionMarkdown } = fields;
  if (
    [description, descriptionHtml, descriptionFile, descriptionMarkdown].filter(
      (value) => value !== undefined,
    ).length > 1
  ) {
    throw new ValidationError(
      "--description, --description-html, --description-file, and --description-markdown are mutually exclusive.",
    );
  }
  if (descriptionMarkdown !== undefined) {
    return descriptionMarkdown === "" ? "" : markdownToHtml(descriptionMarkdown);
  }
  if (descriptionHtml !== undefined) {
    return compactHtml(descriptionHtml);
  }
  if (descriptionFile === undefined) {
    return description === undefined ? undefined : `<p>${description}</p>`;
  }

  let input: string;
  try {
    input = readInputSync(descriptionFile);
  } catch (error) {
    const source = descriptionFile === "-" ? "stdin" : JSON.stringify(descriptionFile);
    throw new ValidationError(`Cannot read description from ${source}: ${getErrorMessage(error)}`);
  }
  const html = input
    .replace(/^\uFEFF/, "")
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/\r\n|\r|\n/g, "<br>");
  return `<p>${html}</p>`;
}
