#!/usr/bin/env python3
"""PTY smoke test for nerdtype."""
import fcntl
import os
import pty
import re
import select
import signal
import struct
import sys
import termios
import time

BIN = os.path.abspath("target/release/nerdtype")
ANSI = re.compile(rb"\x1b\[[0-9;?]*[A-Za-z]")
ROW = re.compile(rb"\x1b\[(\d+);1H")
OSC = re.compile(rb"\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)")
OVERLAY = re.compile(
    rb"\x1b\[(\d+);(\d+)H\x1b\[[0-9;]*m\x1b\[48;2;[0-9;]+m\x1b\]66;s=(\d+);([^\x1b]*)\x1b\\"
)
QUAD_TO_SPACE = str.maketrans("▀▄", "  ")
START = b"\x1b[?2026h"
END = b"\x1b[?2026l"


def spawn(args, cols=100, rows=30):
    pid, fd = pty.fork()
    if pid == 0:
        fcntl.ioctl(0, termios.TIOCSWINSZ, struct.pack("HHHH", rows, cols, 0, 0))
        os.execv(BIN, [BIN] + args)
    return pid, fd


def drain(fd, seconds):
    out = b""
    end = time.time() + seconds
    while time.time() < end:
        r, _, _ = select.select([fd], [], [], 0.05)
        if r:
            try:
                chunk = os.read(fd, 65536)
            except OSError:
                break
            if not chunk:
                break
            out += chunk
    return out


def last_frame(data):
    """Return rows of the last *complete* synchronized frame in data."""
    pos = 0
    last = None
    while True:
        s = data.find(START, pos)
        if s == -1:
            break
        e = data.find(END, s)
        if e == -1:
            break
        last = data[s + len(START):e]
        pos = e + len(END)
    if last is None:
        return None
    last = OSC.sub(b"", last)
    rows = {}
    parts = ROW.split(last)
    for i in range(1, len(parts) - 1, 2):
        rownum = int(parts[i])
        content = ANSI.sub(b"", parts[i + 1]).decode("utf-8", "replace")
        # Quadrant block glyphs are background dither pixels, not text.
        content = content.translate(QUAD_TO_SPACE)
        rows[rownum - 1] = content
    return rows


def last_frame_raw(data):
    """Return the raw bytes of the last complete synchronized frame."""
    pos = 0
    last = None
    while True:
        s = data.find(START, pos)
        if s == -1:
            break
        e = data.find(END, s)
        if e == -1:
            break
        last = data[s + len(START):e]
        pos = e + len(END)
    return last or b""


def extract_scaled_words(frame_raw):
    """Rebuild words from OSC 66 overlay runs (grouping contiguous runs)."""
    runs = []
    for m in OVERLAY.finditer(frame_raw):
        row, col, scale = int(m.group(1)), int(m.group(2)), int(m.group(3))
        text = m.group(4).decode()
        runs.append((row, col, scale, text))
    runs.sort(key=lambda r: (r[0], r[1]))
    words = []
    cur = ""
    last_end = None
    last_row = None
    for row, col, scale, text in runs:
        if row != last_row:
            if cur:
                words.append(cur)
            cur = ""
            last_end = None
            last_row = row
        if cur and col > last_end:
            words.append(cur)
            cur = ""
        cur += text
        last_end = col + len(text) * scale
    if cur:
        words.append(cur)
    return words


def screen_text(rows):
    if rows is None:
        return ""
    return "\n".join(rows.get(y, "") for y in range(max(rows) + 1)).rstrip()


def wait_for_frame(fd, timeout=2.0, acc=b"", stop=None):
    """Read until a NEW complete frame arrives (and optionally `stop` appears)."""
    data = acc
    fresh_from = len(acc)
    end = time.time() + timeout
    while time.time() < end:
        r, _, _ = select.select([fd], [], [], 0.05)
        if r:
            try:
                chunk = os.read(fd, 65536)
            except OSError:
                break
            if not chunk:
                break
            data += chunk
            rows = last_frame(data[fresh_from:])
            if rows is not None:
                txt = screen_text(rows)
                if stop is None or stop in txt:
                    return data
    return data


def extract_words(rows):
    words = []
    for y in sorted(rows):
        text = rows[y].strip()
        if re.fullmatch(r"[a-z]+(?: [a-z]+)*", text):
            words.extend(text.split())
    return words


def check(cond, msg):
    status = "PASS" if cond else "FAIL"
    print(f"[{status}] {msg}", flush=True)
    if not cond:
        raise SystemExit(1)


def quit_cleanly(pid, fd, key=b"\x1b"):
    os.write(fd, key)
    deadline = time.time() + 2.0
    exited = None
    out = b""
    while time.time() < deadline:
        out += drain(fd, 0.05)
        p, status = os.waitpid(pid, os.WNOHANG)
        if p:
            exited = status
            break
    out += drain(fd, 0.2)
    if exited is None:
        os.kill(pid, signal.SIGKILL)
        try:
            os.waitpid(pid, os.WNOHANG)
        except ChildProcessError:
            pass
    return exited, out


def main():
    # ---- in-game mode switching with the arrow keys ------------------------
    pid, fd = spawn([])
    try:
        data = wait_for_frame(fd)
        txt = screen_text(last_frame(data))
        check("time" in txt and "words" in txt and "15" in txt and "120" in txt,
              "config bar shows time/words presets")
        check("30s" in txt, "default mode is 30s")

        def press(seq, want):
            nonlocal data
            os.write(fd, seq)
            data = wait_for_frame(fd, timeout=2.0, acc=data, stop=want)
            return screen_text(last_frame(data))

        txt = press(b"\x1b[C", "60s")
        check("60s" in txt, "right arrow -> time 60s")
        txt = press(b"\x1b[C", "120s")
        check("120s" in txt, "right arrow -> time 120s")
        txt = press(b"\x1b[C", "0/10")
        check("0/10" in txt, "right arrow -> words 10")
        txt = press(b"\x1b[C", "0/25")
        check("0/25" in txt, "right arrow -> words 25")
        txt = press(b"\x1b[D", "0/10")
        check("0/10" in txt, "left arrow -> words 10")
        txt = press(b"\x1b[A", "120s")
        check("120s" in txt, "up arrow -> last time mode (120s)")
        txt = press(b"\x1b[B", "0/10")
        check("0/10" in txt, "down arrow -> last words mode (10)")

        status, _ = quit_cleanly(pid, fd)
        check(status is not None and os.WIFEXITED(status) and os.WEXITSTATUS(status) == 0,
              "clean exit after mode switching")
    finally:
        try:
            os.kill(pid, signal.SIGKILL)
        except ProcessLookupError:
            pass

    # ---- words mode: complete a 5-word test --------------------------------
    pid, fd = spawn(["--words", "5"])
    try:
        data = wait_for_frame(fd)
        rows = last_frame(data)
        check(rows is not None, "initial frame rendered")
        txt = screen_text(rows)
        print("---- initial screen ----")
        print(txt)
        print("------------------------")
        words = extract_words(rows)
        check(len(words) >= 5, f"found at least 5 words on screen (got {words})")
        words = words[:5]

        # Type a deliberate typo in word 1, then backspace and fix it.
        os.write(fd, b"x")
        data = wait_for_frame(fd, acc=data)
        os.write(fd, b"\x7f")
        data = wait_for_frame(fd, acc=data)
        # Type all words
        for i, w in enumerate(words):
            for ch in w:
                os.write(fd, ch.encode())
                time.sleep(0.01)
                data = wait_for_frame(fd, timeout=0.3, acc=data)
            if i + 1 < len(words):
                os.write(fd, b" ")
                time.sleep(0.01)
                data = wait_for_frame(fd, timeout=0.3, acc=data)

        data = wait_for_frame(fd, timeout=1.0, acc=data, stop="raw")
        rows = last_frame(data)
        txt = screen_text(rows)
        print("---- results screen ----")
        print(txt)
        print("------------------------")
        check("wpm" in txt and "acc" in txt and "raw" in txt and "time" in txt,
              "results screen shown")
        check("next test" in txt and "repeat test" in txt and "quit" in txt,
              "results buttons shown")
        check("test type" in txt and "characters" in txt and "consistency" in txt,
              "secondary stats shown")
        check(any(ch in txt for ch in "█"), "big WPM digits rendered")

        # "r" repeats the same word set.
        os.write(fd, b"r")
        data = wait_for_frame(fd, timeout=2.0, acc=data, stop="0/5")
        rows = last_frame(data)
        repeated = extract_words(rows)
        check(len(repeated) >= 5 and repeated[:5] == words, "r repeats the same words")

        # Tab restarts with fresh words, then Esc quits.
        os.write(fd, b"\t")
        data = wait_for_frame(fd, timeout=2.0, acc=data, stop="0/5")
        rows = last_frame(data)
        txt = screen_text(rows)
        check("wpm 0" in txt or "wpm  0" in txt, "tab restarts the test")
        check("acc 100%" in txt, "test screen reset after restart")

        status, out = quit_cleanly(pid, fd)
        check(status is not None, "Esc exits the process")
        check(os.WIFEXITED(status) and os.WEXITSTATUS(status) == 0, "clean exit code 0")
        check(b"\x1b[?25h" in out and b"\x1b[?1049l" in out,
              "cursor restored and alt screen left")
    finally:
        try:
            os.kill(pid, signal.SIGKILL)
        except ProcessLookupError:
            pass

    # ---- time mode: 2s test finishes by itself -----------------------------
    pid, fd = spawn(["--time", "2"])
    try:
        data = wait_for_frame(fd)
        rows = last_frame(data)
        txt = screen_text(rows)
        check("2s" in txt, "time mode header shows 2s")
        words = extract_words(rows)
        check(len(words) >= 1, "time mode shows words")
        for ch in words[0]:
            os.write(fd, ch.encode())
            time.sleep(0.01)
            data = wait_for_frame(fd, timeout=0.3, acc=data)
        # Wait for timer expiry -> results screen.
        data = wait_for_frame(fd, timeout=4.0, acc=data, stop="raw")
        rows = last_frame(data)
        txt = screen_text(rows)
        print("---- time results ----")
        print(txt)
        check("raw" in txt and "acc" in txt and "time" in txt,
              "time mode auto-finishes and shows results")
        check("2.0s" in txt or "2.1s" in txt, "results time is ~2s")

        status, _ = quit_cleanly(pid, fd, key=b"\x03")  # Ctrl+C quits
        check(status is not None and os.WIFEXITED(status) and os.WEXITSTATUS(status) == 0,
              "ctrl+c clean exit")
    finally:
        try:
            os.kill(pid, signal.SIGKILL)
        except ProcessLookupError:
            pass

    # ---- resize: shrink the pty and make sure it doesn't crash -------------
    pid, fd = spawn(["--words", "3"])
    try:
        data = wait_for_frame(fd)
        fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", 16, 50, 0, 0))
        os.kill(pid, signal.SIGWINCH)
        data = wait_for_frame(fd, timeout=1.0, acc=data)
        time.sleep(0.2)
        data += drain(fd, 0.2)
        rows = last_frame(data)
        check(rows is not None and max(rows) < 16, "survives resize to 50x16")
        status, _ = quit_cleanly(pid, fd)
        check(status is not None and os.WIFEXITED(status) and os.WEXITSTATUS(status) == 0,
              "clean exit after resize")
    finally:
        try:
            os.kill(pid, signal.SIGKILL)
        except ProcessLookupError:
            pass

    # ---- text size switching (built-in pixel font, sizes 1-3) --------------
    BLOCK_GLYPHS = set("▘▝▖▗▚▞▛▜▟▙")

    def words_area_chars(rows):
        chars = []
        for y in sorted(rows):
            if y < 4 or y > max(rows) - 4:
                continue
            t = rows[y]
            if "wpm" in t or "tab" in t or "esc" in t:
                continue
            chars.extend(t)
        return "".join(chars)

    pid, fd = spawn(["--words", "5"])
    try:
        data = wait_for_frame(fd)
        rows = last_frame(data)
        txt = screen_text(rows)
        check("text" in txt and "1" in txt and "3" in txt,
              "config bar shows text size presets (1-3)")
        check(len(extract_words(rows)) >= 5, "text size 1 uses normal terminal text")

        def press_size(seq):
            nonlocal data
            os.write(fd, seq)
            data = wait_for_frame(fd, timeout=2.0, acc=data)
            return last_frame(data)

        rows = press_size(b"\x1b[5~")  # PageUp
        area = words_area_chars(rows)
        check("█" in area, "PageUp -> text size 2 rendered with pixel-font blocks")
        rows = press_size(b"\x1b[5~")
        area = words_area_chars(rows)
        check("█" in area, "PageUp -> text size 3 rendered with pixel-font blocks")
        rows = press_size(b"\x1b[6~")  # PageDown
        area = words_area_chars(rows)
        check("█" in area, "PageDown -> text size 2")
        rows = press_size(b"\x1b[6~")
        check(len(extract_words(rows)) >= 5, "PageDown -> back to normal text size 1")
        rows = press_size(b"\x1b[1;3A")  # Option/Alt+Up
        area = words_area_chars(rows)
        check("█" in area, "Alt+Up -> text size 2 (MacBook friendly)")
        rows = press_size(b"\x1b[1;3B")  # Option/Alt+Down
        check(len(extract_words(rows)) >= 5, "Alt+Down -> back to normal text size 1")

        status, _ = quit_cleanly(pid, fd)
        check(status is not None and os.WIFEXITED(status) and os.WEXITSTATUS(status) == 0,
              "clean exit after text size changes")
    finally:
        try:
            os.kill(pid, signal.SIGKILL)
        except ProcessLookupError:
            pass

    # ---- input still works at big text sizes -------------------------------
    pid, fd = spawn(["--words", "5", "--text-size", "2"])
    try:
        data = wait_for_frame(fd)
        rows = last_frame(data)
        check("█" in words_area_chars(rows),
              "--text-size 2 renders pixel-font words")
        os.write(fd, b"~")
        time.sleep(0.01)
        data = wait_for_frame(fd, timeout=1.0, acc=data)
        txt = screen_text(last_frame(data))
        check("acc 0%" in txt, "typing works at text size 2 (wrong char -> acc 0%)")
        os.write(fd, b"\t")
        data = wait_for_frame(fd, timeout=2.0, acc=data, stop="acc 100%")
        rows = last_frame(data)
        check("█" in words_area_chars(rows),
              "Tab restarts with pixel-font words at text size 2")
        status, _ = quit_cleanly(pid, fd)
        check(status is not None and os.WIFEXITED(status) and os.WEXITSTATUS(status) == 0,
              "clean exit after big-text test")
    finally:
        try:
            os.kill(pid, signal.SIGKILL)
        except ProcessLookupError:
            pass

    # ---- punctuation and numbers toggles -----------------------------------
    pid, fd = spawn(["--words", "100"])
    try:
        data = wait_for_frame(fd)
        rows = last_frame(data)
        txt = screen_text(rows)
        check("punctuation" in txt and "numbers" in txt,
              "config bar shows punctuation/numbers toggles")

        def words_text(rows):
            lines = []
            for y in sorted(rows):
                if y < 4 or y > max(rows) - 4:
                    continue
                t = rows[y].strip()
                if t and "wpm" not in t and "tab" not in t:
                    lines.append(t)
            return " ".join(lines)

        wtxt = words_text(rows)
        check(re.fullmatch(r"[a-z ]+", wtxt) is not None,
              "default words are plain lowercase")

        # Ctrl+P enables punctuation (restarts; first word is capitalised).
        os.write(fd, b"\x10")
        data = wait_for_frame(fd, timeout=2.0, acc=data)
        rows = last_frame(data)
        wtxt = words_text(rows)
        check(re.search(r"[A-Z]", wtxt) is not None,
              "Ctrl+P enables punctuation (capitalised words)")
        found_punct = False
        for _ in range(6):
            if re.search(r"[.,;:?!\"'()\-]", words_text(last_frame(data))):
                found_punct = True
                break
            os.write(fd, b"\t")
            data = wait_for_frame(fd, timeout=2.0, acc=data)
        check(found_punct, "punctuation marks appear in generated words")

        # Ctrl+N enables numbers too; restart until digits are visible.
        os.write(fd, b"\x0e")
        data = wait_for_frame(fd, timeout=2.0, acc=data)
        found_digits = False
        for _ in range(10):
            if re.search(r"\d", words_text(last_frame(data))):
                found_digits = True
                break
            os.write(fd, b"\t")
            data = wait_for_frame(fd, timeout=2.0, acc=data)
        check(found_digits, "Ctrl+N enables numbers in generated words")

        status, _ = quit_cleanly(pid, fd)
        check(status is not None and os.WIFEXITED(status) and os.WEXITSTATUS(status) == 0,
              "clean exit after punctuation/numbers toggles")
    finally:
        try:
            os.kill(pid, signal.SIGKILL)
        except ProcessLookupError:
            pass

    # ---- theming, presets, custom theme file, dither toggle ----------------
    import subprocess
    out = subprocess.run([BIN, "--list-themes"], capture_output=True, text=True)
    check("cobalt" in out.stdout and "gruvbox" in out.stdout, "--list-themes lists presets")

    pid, fd = spawn(["--words", "10"])
    try:
        data = wait_for_frame(fd)
        txt = screen_text(last_frame(data))
        raw = last_frame_raw(data).decode("utf-8", "replace")
        check("dither" in txt and "theme cobalt" in txt, "config bar shows dither + theme")
        check("▀" in raw or "▄" in raw, "dither background is drawn by default")
        check("48;2;10;11;14" in raw, "default cobalt base background")

        os.write(fd, b"\x04")  # Ctrl+D toggles dither off
        data = wait_for_frame(fd, timeout=2.0, acc=data)
        raw = last_frame_raw(data).decode("utf-8", "replace")
        check("▀" not in raw and "▄" not in raw, "Ctrl+D turns the dither background off")
        os.write(fd, b"\x04")
        data = wait_for_frame(fd, timeout=2.0, acc=data)
        raw = last_frame_raw(data).decode("utf-8", "replace")
        check("▀" in raw or "▄" in raw, "Ctrl+D turns the dither background back on")

        os.write(fd, b"\x14")  # Ctrl+T cycles theme
        data = wait_for_frame(fd, timeout=2.0, acc=data)
        txt = screen_text(last_frame(data))
        raw = last_frame_raw(data).decode("utf-8", "replace")
        check("theme mono" in txt, "Ctrl+T cycles to the mono theme")
        check("48;2;11;11;13" in raw, "mono base background color applied")
        os.write(fd, b"\x14")
        data = wait_for_frame(fd, timeout=2.0, acc=data)
        txt = screen_text(last_frame(data))
        check("theme amber" in txt, "Ctrl+T cycles to the amber theme")

        status, _ = quit_cleanly(pid, fd)
        check(status is not None and os.WIFEXITED(status) and os.WEXITSTATUS(status) == 0,
              "clean exit after theme/dither keys")
    finally:
        try:
            os.kill(pid, signal.SIGKILL)
        except ProcessLookupError:
            pass

    pid, fd = spawn(["--words", "10", "--preset", "matrix"])
    try:
        data = wait_for_frame(fd)
        txt = screen_text(last_frame(data))
        raw = last_frame_raw(data).decode("utf-8", "replace")
        check("theme matrix" in txt, "--preset matrix selects the preset")
        check("48;2;5;8;7" in raw, "matrix base background applied")
        status, _ = quit_cleanly(pid, fd)
        check(status is not None and os.WIFEXITED(status) and os.WEXITSTATUS(status) == 0,
              "clean exit after --preset")
    finally:
        try:
            os.kill(pid, signal.SIGKILL)
        except ProcessLookupError:
            pass

    pid, fd = spawn(["--words", "10", "--no-dither"])
    try:
        data = wait_for_frame(fd)
        raw = last_frame_raw(data).decode("utf-8", "replace")
        check("▀" not in raw and "▄" not in raw, "--no-dither starts with dither off")
        status, _ = quit_cleanly(pid, fd)
        check(status is not None and os.WIFEXITED(status) and os.WEXITSTATUS(status) == 0,
              "clean exit after --no-dither")
    finally:
        try:
            os.kill(pid, signal.SIGKILL)
        except ProcessLookupError:
            pass

    theme_file = "/tmp/nerdtype_test_theme.conf"
    with open(theme_file, "w") as f:
        f.write("name = testtheme\nbg = #112233\nglow = #445566\nmain = #ff00ff\ntext = #aabbcc\ndither = false\n")
    pid, fd = spawn(["--words", "10", "--theme", theme_file])
    try:
        data = wait_for_frame(fd)
        txt = screen_text(last_frame(data))
        raw = last_frame_raw(data).decode("utf-8", "replace")
        check("theme testtheme" in txt, "--theme loads custom theme name")
        check("48;2;17;34;51" in raw, "custom theme background color applied")
        check("38;2;255;0;255" in raw, "custom theme main color applied")
        check("38;2;170;187;204" in raw, "custom theme text color applied")
        check("▀" not in raw and "▄" not in raw, "custom theme dither = false respected")
        status, _ = quit_cleanly(pid, fd)
        check(status is not None and os.WIFEXITED(status) and os.WEXITSTATUS(status) == 0,
              "clean exit after --theme")
    finally:
        try:
            os.kill(pid, signal.SIGKILL)
        except ProcessLookupError:
            pass

    print("\nALL PTY SMOKE TESTS PASSED")


if __name__ == "__main__":
    main()
