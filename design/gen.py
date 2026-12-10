#!/usr/bin/env python3
import pathlib
import tomllib

ROOT = pathlib.Path(__file__).resolve().parent.parent
T = tomllib.loads((ROOT / "design/tokens.toml").read_text())
CORE, DATA, ANSI = T["core"], T["data"], T["ansi"]


def hx(c):
    return c.lstrip("#").upper()


def snake(name):
    return name.replace("-", "_")


def palette():
    out = []
    for k, v in CORE.items():
        out.append(f"WIRED_{snake(k).upper()}={hx(v)}")
    for k, v in DATA.items():
        out.append(f"WIRED_DATA_{k.upper()}={hx(v)}")
    for i, v in enumerate(ANSI["normal"] + ANSI["bright"]):
        out.append(f"WIRED_ANSI_{i}={hx(v)}")
    out.append(f"WIRED_FG={hx(ANSI['foreground'])}")
    out.append(f"WIRED_BG={hx(ANSI['background'])}")
    out.append(f"WIRED_CURSOR={hx(ANSI['cursor'])}")
    out.append('WIRED_LIMINE_PALETTE="' + ";".join(hx(v) for v in ANSI["normal"]) + '"')
    out.append('WIRED_LIMINE_PALETTE_BRIGHT="' + ";".join(hx(v) for v in ANSI["bright"]) + '"')
    return "\n".join(out) + "\n"


def rust():
    def rgb(v):
        v = hx(v)
        return f"Color::Rgb(0x{v[0:2]}, 0x{v[2:4]}, 0x{v[4:6]})"

    out = ["#![allow(dead_code)]", "", "use ratatui::style::Color;", ""]
    for k, v in CORE.items():
        out.append(f"pub const {snake(k).upper()}: Color = {rgb(v)};")
    for k, v in DATA.items():
        out.append(f"pub const DATA_{k.upper()}: Color = {rgb(v)};")
    return "\n".join(out) + "\n"


def slint():
    out = ["export global Tokens {"]
    for k, v in CORE.items():
        out.append(f"    out property <color> {k}: #{hx(v).lower()};")
    for k, v in DATA.items():
        out.append(f"    out property <color> data-{k}: #{hx(v).lower()};")
    out.append("}")
    return "\n".join(out) + "\n"


def css():
    out = [":root {"]
    for k, v in CORE.items():
        out.append(f"  --{k}: {v};")
    for k, v in DATA.items():
        out.append(f"  --data-{k}: {v};")
    out.append("}")
    return "\n".join(out) + "\n"


def main():
    (ROOT / "packages/wired-base/palette").write_text(palette())
    (ROOT / "installer/src/theme.rs").write_text(rust())
    (ROOT / "installer/ui/tokens.slint").write_text(slint())
    (ROOT / "design/tokens.css").write_text(css())


if __name__ == "__main__":
    main()
