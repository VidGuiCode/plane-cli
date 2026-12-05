"""Send keystrokes to the installed CLI through a pseudoterminal."""

import codecs
import errno
import json
import os
import re
import sys
import time
import unicodedata
from contextlib import contextmanager


# Adapted from the Solidtime TUI terminal driver (VidGuiCode, MIT).
class Screen:
    """Read the cursor-addressed character updates emitted by Ratatui."""

    csi = re.compile(r"\x1b\[([0-?]*)([ -/]*)([@-~])")
    osc = re.compile(r"\x1b\]66;s=(\d+):w=(\d+);([^\x1b]*)\x1b\\")

    def __init__(self, rows=35, columns=120, report_cursor=None):
        self.rows, self.columns = rows, columns
        self.report_cursor = report_cursor
        self.clear()
        self.pending = ""
        self.decoder = codecs.getincrementaldecoder("utf-8")("replace")

    def clear(self):
        self.grid = [[" "] * self.columns for _ in range(self.rows)]
        self.row = self.column = 0
        self.scale = 1

    def feed(self, data):
        text = self.pending + self.decoder.decode(data)
        self.pending = ""
        i = 0
        while i < len(text):
            ch = text[i]
            if ch == "\x1b":
                if self.report_cursor is not None and text[i:].startswith("\x1b]"):
                    scaled = self.osc.match(text, i)
                    if scaled is None:
                        self.pending = text[i:]
                        break
                    scale, width, symbol = scaled.groups()
                    self.scale = int(scale)
                    if self.column < self.columns and self.row < self.rows:
                        self.grid[self.row][self.column] = symbol
                    self.column += int(width) * self.scale
                    i = scaled.end()
                    continue
                match = self.csi.match(text, i)
                if not match:
                    if text[i:].startswith("\x1b[") or i + 1 == len(text):
                        self.pending = text[i:]
                        break
                    i += 2
                    continue
                args, _, action = match.groups()
                if action in ("H", "f"):
                    row, col = (args.split(";") + ["", ""])[:2]
                    self.row = min(int(row or "1") - 1, self.rows - 1)
                    self.column = min(int(col or "1") - 1, self.columns - 1)
                elif action in ("A", "B", "C", "D", "G", "d"):
                    distance = int(args or "1")
                    if action == "G":
                        self.column = min(distance - 1, self.columns - 1)
                    elif action == "d":
                        self.row = min(distance - 1, self.rows - 1)
                    elif action == "A":
                        self.row = max(0, self.row - distance)
                    elif action == "B":
                        self.row = min(self.rows - 1, self.row + distance)
                    elif action == "C":
                        self.column = min(self.columns - 1, self.column + distance)
                    else:
                        self.column = max(0, self.column - distance)
                elif action == "J" and args in ("2", "3"):
                    self.clear()
                elif action == "n" and args == "6" and self.report_cursor is not None:
                    self.report_cursor(f"\x1b[{self.row + 1};{self.column + 1}R")
                elif action == "K":
                    start = 0 if args in ("1", "2") else self.column
                    end = self.column + 1 if args == "1" else self.columns
                    self.grid[self.row][start:end] = [" "] * (end - start)
                i = match.end()
                continue
            if ch == "\r":
                self.column = 0
            elif ch == "\n":
                self.row = min(self.row + 1, self.rows - 1)
            elif ch.isprintable() and self.column < self.columns:
                if unicodedata.combining(ch) and self.column:
                    self.grid[self.row][self.column - 1] += ch
                else:
                    self.grid[self.row][self.column] = ch
                    self.column += 1
                    if unicodedata.east_asian_width(ch) in ("W", "F") and self.column < self.columns:
                        self.grid[self.row][self.column] = ""
                        self.column += 1
            i += 1

    def text(self):
        return "\n".join("".join(row[::self.scale]).rstrip() for row in self.grid[::self.scale])


@contextmanager
def posix_terminal(command, rows, cols):
    import fcntl
    import pty
    import select
    import signal
    import struct
    import termios

    pid, fd = pty.fork()
    if pid == 0:
        try:
            fcntl.ioctl(0, termios.TIOCSWINSZ, struct.pack("HHHH", rows, cols, 0, 0))
            os.execv(command[0], command)
        except BaseException as error:
            os.write(2, f"Could not start {command[0]}: {error}\n".encode())
        finally:
            # Never return into the parent's code in the forked child.
            os._exit(127)

    def read(timeout):
        if not select.select([fd], [], [], timeout)[0]:
            raise TimeoutError("The dashboard did not finish in time")
        try:
            return os.read(fd, 65536)
        except OSError as error:
            if error.errno == errno.EIO:
                return b""
            raise

    def wait(_deadline):
        nonlocal pid
        _, status = os.waitpid(pid, 0)
        pid = None
        return status

    try:
        yield read, lambda value: os.write(fd, value.encode()), wait
    finally:
        os.close(fd)
        if pid is not None:
            try:
                os.killpg(pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            os.waitpid(pid, 0)


@contextmanager
def windows_terminal(command, rows, cols):
    from queue import Empty, Queue
    from threading import Thread
    from winpty import PtyProcess

    process = PtyProcess.spawn(command, env=dict(os.environ), dimensions=(rows, cols))
    queue = Queue()

    def collect():
        try:
            while True:
                data = process.read(65536)
                if data:
                    queue.put(data.encode())
        except EOFError:
            queue.put(b"")
        except Exception as error:
            queue.put(error)

    Thread(target=collect, daemon=True).start()

    def read(timeout):
        try:
            data = queue.get(timeout=timeout)
        except Empty as error:
            if not process.isalive():
                return b""
            raise TimeoutError("The dashboard did not finish in time") from error
        if isinstance(data, Exception):
            raise data
        return data

    def wait(deadline):
        while process.isalive():
            if time.monotonic() >= deadline:
                raise TimeoutError("The dashboard did not exit")
            time.sleep(0.01)
        return process.exitstatus

    try:
        yield read, process.write, wait
    finally:
        process.close(force=True)


def drive(steps, command):
    rows = int(os.environ.get("PLANE_TEST_ROWS", "26"))
    cols = int(os.environ.get("PLANE_TEST_COLS", "100"))
    windows = os.name == "nt"
    open_terminal = windows_terminal if windows else posix_terminal
    output = bytearray()
    deadline = time.monotonic() + 15

    with open_terminal(command, rows, cols) as (read, write, wait):
        screen = Screen(rows, cols, write if os.environ.get("PLANE_TEST_OSC66") == "1" else None)
        try:
            for index, step in enumerate(steps, start=1):
                if "send" in step:
                    write(step["send"])
                    if step["send"] == "\x1b":
                        time.sleep(0.1)
                    continue
                if "absent" in step:
                    if step["absent"] in screen.text():
                        raise AssertionError(f"Step {index}: unexpectedly showed {step['absent']!r}")
                    continue
                while True:
                    matched = step["expect"] in screen.text()
                    remaining = max(0, deadline - time.monotonic())
                    if matched and remaining <= 0:
                        break
                    try:
                        # Ratatui can deliver a screen diff in several reads. Wait for
                        # the current frame to settle before sending the next keystroke.
                        chunk = read(min(remaining, 0.045) if matched else remaining)
                    except TimeoutError as error:
                        if matched:
                            break
                        raise TimeoutError(f"Step {index}: waiting for {step['expect']!r}") from error
                    if not chunk:
                        raise RuntimeError(f"Dashboard closed before showing {step['expect']!r}")
                    output.extend(chunk)
                    screen.feed(chunk)

            while chunk := read(max(0, deadline - time.monotonic())):
                output.extend(chunk)
            status = wait(deadline)
            if status != 0:
                raise RuntimeError(f"Dashboard exited with status {status}")
            if not windows and b"\x1b[?1049l" not in output:
                raise RuntimeError("The dashboard did not leave the alternate screen")
        except Exception:
            print(screen.text(), file=sys.stderr)
            raise


if __name__ == "__main__":
    drive(json.loads(sys.argv[1]), sys.argv[2:])
