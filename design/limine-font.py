#!/usr/bin/env python3
import gzip
import pathlib
import struct
import sys

SRCS = [pathlib.Path(a) for a in sys.argv[1:]] or [pathlib.Path(f"/usr/share/consolefonts/{n}-Terminus16.psf.gz") for n in ("Uni2", "Uni3", "Lat15")]
OUT = pathlib.Path(__file__).resolve().parent.parent / "packages/wired-base/terminus-8x16.bin"

CONTROL = "\u0000☺☻♥♦♣♠•◘○◙♂♀♪♫☼►◄↕‼¶§▬↨↑↓→←∟↔▲▼"


def cp437():
    chars = list(CONTROL)
    chars += [bytes([i]).decode("cp437") for i in range(32, 256)]
    chars[127] = "⌂"
    return chars


def load(src):
    data = gzip.open(src).read()
    magic, mode, height = struct.unpack_from("<HBB", data, 0)
    if magic != 0x0436 or height != 16:
        sys.exit(f"{src}: not an 8x16 PSF1 font")
    count = 512 if mode & 1 else 256
    glyphs = [data[4 + i * 16: 4 + (i + 1) * 16] for i in range(count)]
    table = {}
    pos = 4 + count * 16
    for g in range(count):
        seq = False
        while True:
            (u,) = struct.unpack_from("<H", data, pos)
            pos += 2
            if u == 0xFFFF:
                break
            if u == 0xFFFE:
                seq = True
            elif not seq:
                table.setdefault(chr(u), glyphs[g])
    return table


def main():
    table = {}
    for src in SRCS:
        for c, g in load(src).items():
            table.setdefault(c, g)
    blank = bytes(16)
    out = b"".join(table.get(c, blank) for c in cp437())
    OUT.write_bytes(out)
    print(f"{OUT}: {len(out)} bytes, {sum(c in table for c in cp437())}/256 glyphs")


if __name__ == "__main__":
    main()
