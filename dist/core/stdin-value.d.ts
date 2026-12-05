/** Long text flags whose value a caller may send on stdin instead of in argv. */
export declare const STDIN_VALUE_FLAGS: readonly ["--description-markdown", "--description-html", "--message", "--content"];
/**
 * Replaces one `--value-from-stdin=<flag>` argument with `<flag>=<stdin text>`.
 *
 * The dashboard uses this for long descriptions, comments and page content.
 * One command-line argument is limited to 128 KiB on Linux and the whole
 * command line to about 32,000 characters on Windows. A value in process.argv
 * has no such limit.
 */
export declare function expandStdinValue(argv: string[], readStdin?: () => Promise<string>): Promise<string[]>;
//# sourceMappingURL=stdin-value.d.ts.map