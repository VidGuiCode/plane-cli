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
export declare function compactHtml(html: string): string;
export declare function readIssueDescription(fields: IssueDescription): string | undefined;
//# sourceMappingURL=issue-description.d.ts.map