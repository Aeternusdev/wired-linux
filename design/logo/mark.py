#!/usr/bin/env python3
import pathlib

HERE = pathlib.Path(__file__).resolve().parent

CENTER = 767
HALF = [(109, 120), (411, 407), (521, 609), (767, 311), (507, 872), (767, 549)]
ORIGIN = (109, 120)
SCALE = 100 / 752


def points():
    tip, kink, inner, peak, outer, notch = HALF
    mirror = lambda p: (2 * CENTER - p[0], p[1])
    poly = [tip, outer, notch, mirror(outer), mirror(tip), mirror(kink), mirror(inner), peak, inner, kink]
    return [((x - ORIGIN[0]) * SCALE, (y - ORIGIN[1]) * SCALE) for x, y in poly]


POINTS = points()
W = max(x for x, _ in POINTS)
H = max(y for _, y in POINTS)


def path_d():
    head, *rest = POINTS
    return f"M{head[0]:.2f} {head[1]:.2f} " + " ".join(f"L{x:.2f} {y:.2f}" for x, y in rest) + " Z"


def shape(fill):
    return f'  <path d="{path_d()}" fill="{fill}"/>\n'


def mark(fill, size=None, pad=0.0):
    dims = f' width="{size}" height="{size}"' if size else ""
    x, y, w, h = -pad, -pad, W + 2 * pad, H + 2 * pad
    if size:
        y -= (w - h) / 2
        h = w
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{x:.2f} {y:.2f} {w:.2f} {h:.2f}"{dims}>\n{shape(fill)}</svg>\n'


def lockup(fill):
    gap = H * 0.5
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W + gap + 330:.2f} {H:.2f}">\n'
        f"{shape(fill)}"
        f'  <text x="{W + gap:.2f}" y="{H * 0.92:.2f}" font-family="Iosevka Wired, Iosevka, monospace" font-weight="700" font-size="{H * 1.1:.1f}" fill="{fill}">wired</text>\n'
        "</svg>\n"
    )


def ascii_art(rows, stroke, peak):
    half = 2 * rows - 1 + stroke - peak
    lines = []
    for r in range(rows):
        line = [" "] * (2 * half)
        inner = 2 * rows - 2 + stroke - r
        for i in range(stroke):
            line[r + i] = "\\"
            line[2 * half - 1 - r - i] = "/"
            if r + stroke <= inner + i < half:
                line[inner + i] = "/"
                line[2 * half - 1 - inner - i] = "\\"
        lines.append("".join(line).rstrip() + "\n")
    return "".join(lines)
def main():
    ink, paper = "#141210", "#E9E4D8"
    (HERE / "wired-mark.svg").write_text(mark(ink))
    (HERE / "wired-mark-paper.svg").write_text(mark(paper))
    (HERE / "wired-mark-mono.svg").write_text(mark(ink))
    (HERE / "wired-mark-16.svg").write_text(mark(ink, size=16, pad=4))
    (HERE / "wired-lockup.svg").write_text(lockup(ink))
    (HERE / "wired-lockup-paper.svg").write_text(lockup(paper))
    (HERE / "wired-mark.txt").write_text(ascii_art(6, 3, 1))
    (HERE / "wired-mark-large.txt").write_text(ascii_art(10, 4, 2))


if __name__ == "__main__":
    main()
