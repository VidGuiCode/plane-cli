/**
 * Reads a file, or stdin when `source` is "-".
 *
 * `readFileSync(0)` fails with EAGAIN when stdin is a non-blocking pipe and no data
 * is ready yet. This reads stdin in chunks and waits briefly on EAGAIN.
 */
export declare function readInputSync(source: string): string;
//# sourceMappingURL=read-input.d.ts.map