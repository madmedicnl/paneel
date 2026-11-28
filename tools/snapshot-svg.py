#!/usr/bin/env python3
"""Turn a paneel `--snapshot --ansi` frame into an SVG for the README.

The binary draws one frame into a test buffer and prints it with SGR colour
codes; this script reads those back and writes a picture. No terminal, no
screenshot tool, and the demo data keeps private mail and queue items out.

    tools/snapshot-svg.py --demo --mode dashboard --size 120x40 \
        --notes docs/demo --out docs/dashboard.svg
"""

import argparse
import html
import re
import subprocess
import sys
from collections import Counter
from pathlib import Path

SGR = re.compile(r"\x1b\[([0-9;]*)m")

BASIC = {
    30: "#000000", 31: "#cc0000", 32: "#4e9a06", 33: "#c4a000",
    34: "#3465a4", 35: "#75507b", 36: "#06989a", 37: "#d3d7cf",
    90: "#555753", 91: "#ef2929", 92: "#8ae234", 93: "#fce94f",
    94: "#729fcf", 95: "#ad7fa8", 96: "#34e2e2", 97: "#eeeeec",
}
BASIC_BG = {
    40: "#000000", 41: "#cc0000", 42: "#4e9a06", 43: "#c4a000",
    44: "#3465a4", 45: "#75507b", 46: "#06989a", 47: "#d3d7cf",
    100: "#555753", 101: "#ef2929", 102: "#8ae234", 103: "#fce94f",
    104: "#729fcf", 105: "#ad7fa8", 106: "#34e2e2", 107: "#eeeeec",
}


def xterm256(n):
    if n < 8:
        return BASIC.get(30 + n, "#888888")
    if n < 16:
        return BASIC.get(90 + n - 8, "#888888")
    if n < 232:
        n -= 16
        r, g, b = n // 36, (n % 36) // 6, n % 6
        step = [0, 95, 135, 175, 215, 255]
        return "#%02x%02x%02x" % (step[r], step[g], step[b])
    value = 8 + (n - 232) * 10
    return "#%02x%02x%02x" % (value, value, value)


def parse(data):
    rows, row = [], []
    fg = bg = None
    bold = italic = underline = strike = reverse = False
    i = 0
    while i < len(data):
        if data[i] == "\x1b":
            match = SGR.match(data, i)
            if not match:
                i += 1
                continue
            params = [int(x) for x in match.group(1).split(";") if x != ""] or [0]
            j = 0
            while j < len(params):
                p = params[j]
                if p == 0:
                    fg = bg = None
                    bold = italic = underline = strike = reverse = False
                elif p == 1:
                    bold = True
                elif p == 3:
                    italic = True
                elif p == 4:
                    underline = True
                elif p == 9:
                    strike = True
                elif p == 7:
                    reverse = True
                elif p == 27:
                    reverse = False
                elif p == 22:
                    bold = False
                elif p == 23:
                    italic = False
                elif p == 24:
                    underline = False
                elif p == 29:
                    strike = False
                elif p == 39:
                    fg = None
                elif p == 49:
                    bg = None
                elif p in (38, 48):
                    color = None
                    if j + 1 < len(params) and params[j + 1] == 2 and j + 4 < len(params):
                        color = "#%02x%02x%02x" % tuple(params[j + 2:j + 5])
                        j += 4
                    elif j + 1 < len(params) and params[j + 1] == 5 and j + 2 < len(params):
                        color = xterm256(params[j + 2])
                        j += 2
                    if p == 38:
                        fg = color
                    else:
                        bg = color
                elif p in BASIC:
                    fg = BASIC[p]
                elif p in BASIC_BG:
                    bg = BASIC_BG[p]
                j += 1
            i = match.end()
            continue
        ch = data[i]
        if ch == "\n":
            rows.append(row)
            row = []
        elif ch != "\r":
            row.append((ch, fg, bg, bold, italic, underline, strike, reverse))
        i += 1
    if row:
        rows.append(row)
    return rows


def run(binary, args):
    command = [
        binary, "--snapshot", "--ansi",
        "--notes", args.notes,
        "--size", args.size,
        "--mode", args.mode,
        "--theme", args.theme,
    ]
    if args.demo:
        command.append("--demo")
    if args.select:
        command += ["--select", args.select]
    result = subprocess.run(command, capture_output=True)
    if result.returncode != 0:
        sys.stderr.write(result.stderr.decode("utf-8", "replace"))
        raise SystemExit(f"{binary} stopte met {result.returncode}")
    return result.stdout.decode("utf-8", "replace")


def most_common(values, fallback):
    counts = Counter(value for value in values if value)
    return counts.most_common(1)[0][0] if counts else fallback


def svg(rows, base, default_fg, cell_w=8.13, cell_h=17.0, font=13.5, pad=16):
    columns = max(len(row) for row in rows) if rows else 0
    width = columns * cell_w + 2 * pad
    height = len(rows) * cell_h + 2 * pad
    out = []
    out.append(
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{width:.0f}" '
        f'height="{height:.0f}" viewBox="0 0 {width:.0f} {height:.0f}" '
        f'font-family="DejaVu Sans Mono, Liberation Mono, JetBrains Mono, monospace" '
        f'font-size="{font}">'
    )
    out.append(f'<rect width="{width:.0f}" height="{height:.0f}" rx="10" fill="{base}"/>')

    def colours(cell):
        _, fg, bg, _b, _i, _u, _s, reverse = cell
        if reverse:
            return (bg or base), (fg or default_fg)
        return (fg or default_fg), (bg or base)

    # Backgrounds: one rectangle per run of the same colour.
    for y, row in enumerate(rows):
        x = 0
        while x < len(row):
            _, bg = colours(row[x])
            if not bg or bg == base:
                x += 1
                continue
            end = x + 1
            while end < len(row) and colours(row[end])[1] == bg:
                end += 1
            out.append(
                f'<rect x="{pad + x * cell_w:.1f}" y="{pad + y * cell_h:.1f}" '
                f'width="{(end - x) * cell_w:.1f}" height="{cell_h:.1f}" fill="{bg}"/>'
            )
            x = end

    box = "─│╭╮╰╯├┤┬┴┼"
    blocks = "█░▌▏"
    baseline = cell_h * 0.76

    def line(x1, y1, x2, y2, colour):
        out.append(
            f'<line x1="{x1:.1f}" y1="{y1:.1f}" x2="{x2:.1f}" y2="{y2:.1f}" '
            f'stroke="{colour}" stroke-width="1.4" stroke-linecap="round"/>'
        )

    for y, row in enumerate(rows):
        top = pad + y * cell_h
        middle = top + cell_h / 2
        x = 0
        while x < len(row):
            ch, _, _, bold, italic, underline, strike, _ = row[x]
            left = pad + x * cell_w
            colour, _ = colours(row[x])
            if ch in blocks:
                if ch == "█":
                    out.append(
                        f'<rect x="{left:.1f}" y="{top:.1f}" width="{cell_w:.1f}" '
                        f'height="{cell_h:.1f}" fill="{colour}"/>'
                    )
                elif ch == "░":
                    out.append(
                        f'<rect x="{left:.1f}" y="{top + 2:.1f}" width="{cell_w:.1f}" '
                        f'height="{cell_h - 4:.1f}" fill="{colour}" opacity="0.35"/>'
                    )
                elif ch == "▌":
                    out.append(
                        f'<rect x="{left:.1f}" y="{top:.1f}" width="{cell_w / 2:.1f}" '
                        f'height="{cell_h:.1f}" fill="{colour}"/>'
                    )
                else:  # ▏ the cursor
                    out.append(
                        f'<rect x="{left:.1f}" y="{top:.1f}" width="{cell_w / 5:.1f}" '
                        f'height="{cell_h:.1f}" fill="{colour}"/>'
                    )
                x += 1
                continue
            if ch in box:
                right = left + cell_w
                bottom = top + cell_h
                midx = left + cell_w / 2
                radius = cell_w / 2
                if ch == "─":
                    line(left, middle, right, middle, colour)
                elif ch == "│":
                    line(midx, top, midx, bottom, colour)
                elif ch == "╭":
                    line(midx, middle, right, middle, colour)
                    line(midx, middle, midx, top, colour)
                    out.append(
                        f'<path d="M {midx:.1f} {middle:.1f} Q {left:.1f} {middle:.1f} '
                        f'{left:.1f} {top + radius:.1f} L {left:.1f} {top:.1f}" '
                        f'fill="none" stroke="{colour}" stroke-width="1.4"/>'
                    )
                elif ch == "╮":
                    line(left, middle, midx, middle, colour)
                    line(midx, middle, midx, top, colour)
                    out.append(
                        f'<path d="M {midx:.1f} {middle:.1f} Q {right:.1f} {middle:.1f} '
                        f'{right:.1f} {top + radius:.1f} L {right:.1f} {top:.1f}" '
                        f'fill="none" stroke="{colour}" stroke-width="1.4"/>'
                    )
                elif ch == "╰":
                    line(midx, middle, right, middle, colour)
                    line(midx, middle, midx, bottom, colour)
                    out.append(
                        f'<path d="M {midx:.1f} {middle:.1f} Q {left:.1f} {middle:.1f} '
                        f'{left:.1f} {bottom - radius:.1f} L {left:.1f} {bottom:.1f}" '
                        f'fill="none" stroke="{colour}" stroke-width="1.4"/>'
                    )
                elif ch == "╯":
                    line(left, middle, midx, middle, colour)
                    line(midx, middle, midx, bottom, colour)
                    out.append(
                        f'<path d="M {midx:.1f} {middle:.1f} Q {right:.1f} {middle:.1f} '
                        f'{right:.1f} {bottom - radius:.1f} L {right:.1f} {bottom:.1f}" '
                        f'fill="none" stroke="{colour}" stroke-width="1.4"/>'
                    )
                elif ch == "├":
                    line(midx, top, midx, bottom, colour)
                    line(midx, middle, right, middle, colour)
                elif ch == "┤":
                    line(midx, top, midx, bottom, colour)
                    line(left, middle, midx, middle, colour)
                elif ch == "┬":
                    line(left, middle, right, middle, colour)
                    line(midx, middle, midx, bottom, colour)
                elif ch == "┴":
                    line(left, middle, right, middle, colour)
                    line(midx, top, midx, middle, colour)
                elif ch == "┼":
                    line(left, middle, right, middle, colour)
                    line(midx, top, midx, bottom, colour)
                x += 1
                continue

            end = x + 1
            while end < len(row):
                nxt = row[end]
                if nxt[0] in box or nxt[0] in blocks:
                    break
                if (nxt[1], nxt[3], nxt[4], nxt[5], nxt[6], nxt[7]) != (
                    row[x][1], bold, italic, underline, strike, row[x][7]
                ):
                    break
                end += 1
            text = "".join(cell[0] for cell in row[x:end])
            if text.strip():
                attrs = [f'fill="{colour}"']
                if bold:
                    attrs.append('font-weight="700"')
                if italic:
                    attrs.append('font-style="italic"')
                decorations = []
                if underline:
                    decorations.append("underline")
                if strike:
                    decorations.append("line-through")
                if decorations:
                    attrs.append(f'text-decoration="{" ".join(decorations)}"')
                out.append(
                    f'<text x="{left:.1f}" y="{top + baseline:.1f}" '
                    f'{" ".join(attrs)} xml:space="preserve">{html.escape(text)}</text>'
                )
            x = end
    out.append("</svg>")
    return "\n".join(out) + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", default="target/release/paneel")
    parser.add_argument("--notes", default="docs/demo")
    parser.add_argument("--size", default="120x40")
    parser.add_argument("--mode", default="dashboard", choices=["dashboard", "notes", "kanban"])
    parser.add_argument("--theme", default="catppuccin-mocha")
    parser.add_argument("--select", default=None)
    parser.add_argument("--demo", action="store_true")
    parser.add_argument("--base", default=None)
    parser.add_argument("--fg", default=None)
    parser.add_argument("--out", required=True)
    args = parser.parse_args()

    rows = parse(run(args.binary, args))
    if not rows:
        raise SystemExit("geen scherm ontvangen")
    base = args.base or most_common((cell[2] for row in rows for cell in row), "#1e1e2e")
    default_fg = args.fg or most_common((cell[1] for row in rows for cell in row), "#cdd6f4")
    picture = svg(rows, base, default_fg)
    Path(args.out).parent.mkdir(parents=True, exist_ok=True)
    Path(args.out).write_text(picture)
    print(f"{args.out}: {len(rows)} regels")


if __name__ == "__main__":
    main()
