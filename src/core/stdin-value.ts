import { ValidationError } from "./errors.js";

/** Long text flags whose value a caller may send on stdin instead of in argv. */
export const STDIN_VALUE_FLAGS = [
  "--description-markdown",
  "--description-html",
  "--message",
  "--content",
] as const;

const PREFIX = "--value-from-stdin=";

/**
 * Replaces one `--value-from-stdin=<flag>` argument with `<flag>=<stdin text>`.
 *
 * The dashboard uses this for long descriptions, comments and page content.
 * One command-line argument is limited to 128 KiB on Linux and the whole
 * command line to about 32,000 characters on Windows. A value in process.argv
 * has no such limit.
 */
export async function expandStdinValue(
  argv: string[],
  readStdin: () => Promise<string> = readAllStdin,
): Promise<string[]> {
  const indexes = argv.flatMap((arg, index) => (arg.startsWith(PREFIX) ? [index] : []));
  if (indexes.length === 0) return argv;
  if (indexes.length > 1) {
    throw new ValidationError("Use --value-from-stdin only once per command.");
  }
  const [index] = indexes;
  const flag = argv[index].slice(PREFIX.length);
  if (!(STDIN_VALUE_FLAGS as readonly string[]).includes(flag)) {
    throw new ValidationError(
      `--value-from-stdin accepts only ${STDIN_VALUE_FLAGS.join(", ")}; received ${JSON.stringify(flag)}.`,
    );
  }
  const value = (await readStdin()).replace(/^\uFEFF/, "");
  return [...argv.slice(0, index), `${flag}=${value}`, ...argv.slice(index + 1)];
}

/** Reads stdin as a stream. A synchronous read fails with EAGAIN on a non-blocking pipe. */
async function readAllStdin(): Promise<string> {
  const chunks: Buffer[] = [];
  for await (const chunk of process.stdin) chunks.push(Buffer.from(chunk as Buffer));
  return Buffer.concat(chunks).toString("utf8");
}
