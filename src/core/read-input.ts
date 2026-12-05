import { readFileSync, readSync } from "node:fs";

/**
 * Reads a file, or stdin when `source` is "-".
 *
 * `readFileSync(0)` fails with EAGAIN when stdin is a non-blocking pipe and no data
 * is ready yet. This reads stdin in chunks and waits briefly on EAGAIN.
 */
export function readInputSync(source: string): string {
  return source === "-" ? readStdinSync() : readFileSync(source, "utf8");
}

function readStdinSync(): string {
  const chunks: Buffer[] = [];
  const buffer = Buffer.alloc(65536);
  const pause = new Int32Array(new SharedArrayBuffer(4));
  for (;;) {
    let count: number;
    try {
      count = readSync(0, buffer, 0, buffer.length, null);
    } catch (error) {
      const code = (error as NodeJS.ErrnoException).code;
      if (code === "EAGAIN") {
        Atomics.wait(pause, 0, 0, 10);
        continue;
      }
      if (code === "EOF") break;
      throw error;
    }
    if (count === 0) break;
    chunks.push(Buffer.from(buffer.subarray(0, count)));
  }
  return Buffer.concat(chunks).toString("utf8");
}
