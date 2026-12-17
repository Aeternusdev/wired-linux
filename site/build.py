#!/usr/bin/env python3
"""Build the Wired Linux website into a folder of static files.

Everything comes from this repository (README.md, CHANGELOG.md, ROADMAP.md, SUPPORT.md,
docs/, design/, site/content/, site/data/) plus three things fetched at build time:

  * iso/latest.json from the release server (the current ISO);
  * the Wired repository's database (wired.db);
  * Arch Linux's databases (core, extra and multilib), for the package search.

If a fetch fails, the site still builds: the download page falls back to what the source tree
says, and the package search only lists Wired's own packages (with a notice).

    python3 site/build.py                      # -> out/site/
    python3 site/build.py --offline            # don't fetch anything
    python3 site/build.py --wired-db out/arch/x86_64/wired.db
    python3 -m http.server -d out/site 8000    # look at it

Needs Python 3.12+ and markdown-it-py (Debian/Ubuntu: python3-markdown-it).
"""

from __future__ import annotations

import argparse
import base64
import datetime as dt
import hashlib
import html
import io
import json
import re
import shutil
import subprocess
import sys
import tarfile
import tomllib
import urllib.request
from dataclasses import dataclass, field
from pathlib import Path
from urllib.parse import urlparse

from markdown_it import MarkdownIt

ROOT = Path(__file__).resolve().parent.parent
SITE = ROOT / "site"
GITHUB = "https://github.com/Aeternusdev/wired-linux"
RELEASE_URL = "https://repo.lainiwakura.cc/iso"
ARCH_MIRROR = "https://geo.mirror.pkgbuild.com"

REPOS = {  # name -> (pacman database URL, label)
    "wired": ("https://repo.lainiwakura.cc/arch/x86_64/wired.db", "wired"),
    "core": (f"{ARCH_MIRROR}/core/os/x86_64/core.db", "core"),
    "extra": (f"{ARCH_MIRROR}/extra/os/x86_64/extra.db", "extra"),
    "multilib": (f"{ARCH_MIRROR}/multilib/os/x86_64/multilib.db", "multilib"),
}

CODENAMES = ["Weird", "Girls", "Psyche", "Religion", "Distortion", "Kids", "Society", "Rumors",
             "Protocol", "Love", "Infornography", "Landscape", "Ego", "Cyberia", "Accela", "Navi",
             "Knights", "Copland", "Schumann", "Tachibana"]


def warn(msg: str) -> None:
    print(f"site: warning: {msg}", file=sys.stderr)


def log(msg: str) -> None:
    print(f"site: {msg}", file=sys.stderr)


# ------------------------------------------------------------------------------ markdown ---

md = MarkdownIt("commonmark", {"html": True, "typographer": False}).enable(["table", "strikethrough"])

ALERT = re.compile(r"^> \[!(NOTE|TIP|IMPORTANT|WARNING|CAUTION)\]\s*\n((?:>.*(?:\n|$))*)", re.M)


def slugify(text: str) -> str:
    """GitHub's heading anchors, so links like README.md#snapshots-btrfs keep working."""
    text = re.sub(r"<[^>]+>", "", html.unescape(text)).strip().lower()
    text = re.sub(r"[^\w\- ]", "", text)
    return text.replace(" ", "-")


def render_md(text: str) -> str:
    def alert(m: re.Match) -> str:
        kind = m.group(1).lower()
        body = re.sub(r"^> ?", "", m.group(2), flags=re.M)
        return f'<div class="callout {kind}">\n<p class="callout-title">{m.group(1).title()}</p>\n\n{body}\n</div>\n'

    text = ALERT.sub(alert, text)
    out = md.render(text)
    # task lists: - [x] / - [ ]
    out = re.sub(r"<li>\s*(<p>)?\[x\]\s*", lambda m: '<li class="task done">' + (m.group(1) or ""), out)
    out = re.sub(r"<li>\s*(<p>)?\[ \]\s*", lambda m: '<li class="task">' + (m.group(1) or ""), out)
    # anchors on headings, like GitHub
    seen: dict[str, int] = {}

    def anchor(m: re.Match) -> str:
        level, inner = m.group(1), m.group(2)
        slug = slugify(inner)
        n = seen.get(slug, 0)
        seen[slug] = n + 1
        if n:
            slug = f"{slug}-{n}"
        return f'<h{level} id="{slug}"><a class="anchor" href="#{slug}" aria-hidden="true">#</a>{inner}</h{level}>'

    out = re.sub(r"<h([2-4])>(.*?)</h\1>", anchor, out)
    out = out.replace("<table>", '<div class="table-wrap"><table>').replace("</table>", "</table></div>")
    return out


def headings(rendered: str) -> list[tuple[int, str, str]]:
    return [(int(lv), sid, re.sub(r"<[^>]+>", "", inner).lstrip("#"))
            for lv, sid, inner in re.findall(r'<h([23]) id="([^"]+)">(.*?)</h\1>', rendered)]


@dataclass
class Section:
    level: int
    title: str
    start: int
    end: int = 0


def split_sections(text: str) -> tuple[list[str], list[Section]]:
    """Headings of a Markdown file, ignoring '#' lines inside code fences."""
    lines = text.split("\n")
    secs: list[Section] = []
    fence = None
    for i, line in enumerate(lines):
        f = re.match(r"^\s*(```+|~~~+)", line)
        if f:
            mark = f.group(1)[:3]
            fence = None if fence == mark else (fence or mark)
            continue
        if fence:
            continue
        m = re.match(r"^(#{1,6})\s+(.*?)\s*#*\s*$", line)
        if m:
            title = re.sub(r"^[^\w`*_\[<]+\s*", "", m.group(2)) or m.group(2)
            secs.append(Section(len(m.group(1)), title, i))
    for k, s in enumerate(secs):
        s.end = next((t.start for t in secs[k + 1:] if t.level <= s.level), len(lines))
    return lines, secs


def extract(path: Path, title: str | None, exclude: tuple[str, ...] = (), keep_heading: bool = False) -> str:
    """One section of a Markdown file (with its subsections), re-levelled so it starts at h2."""
    text = path.read_text()
    lines, secs = split_sections(text)
    if title is None:  # the whole file minus its h1
        s = next((s for s in secs if s.level == 1), None)
        body = lines[s.start + 1:] if s else lines
        return "\n".join(body)
    s = next((s for s in secs if s.title == title), None)
    if s is None:
        raise SystemExit(f"site: {path.name} has no section '{title}': update DOCS in site/build.py")
    drop = set()
    for t in secs:
        if t.title in exclude and s.start < t.start < s.end:
            drop.update(range(t.start, t.end))
    keep = [i for i in range(s.start if keep_heading else s.start + 1, s.end) if i not in drop]
    shift = s.level - (1 if keep_heading else 0) - 1  # top heading -> h2 (kept) / children -> h2
    out, fence = [], None
    for i in keep:
        line = lines[i]
        f = re.match(r"^\s*(```+|~~~+)", line)
        if f:
            mark = f.group(1)[:3]
            fence = None if fence == mark else (fence or mark)
        elif not fence:
            m = re.match(r"^(#{1,6})(\s.*)$", line)
            if m:
                line = "#" * max(2, len(m.group(1)) - shift) + m.group(2)
        out.append(line)
    return "\n".join(out).strip("\n")


# ----------------------------------------------------------------------------- the data ---

def os_release() -> dict[str, str]:
    out = {}
    for line in (ROOT / "overlay/etc/os-release").read_text().splitlines():
        if "=" in line:
            k, v = line.split("=", 1)
            out[k] = v.strip('"')
    return out


def revisions(path: Path) -> dict[str, int]:
    out = {}
    for line in path.read_text().splitlines():
        line = line.split("#")[0].strip()
        if "=" in line:
            k, v = line.split("=", 1)
            out[k.strip()] = int(v)
    return out


def codename(version: str) -> str:
    major = int(re.match(r"(\d+)", version).group(1))
    return CODENAMES[major - 1] if 0 < major <= len(CODENAMES) else ""


@dataclass
class Release:
    version: str
    codename: str
    notes: str
    date: str | None = None
    iso: bool = False
    tag: str = ""

    @property
    def name(self) -> str:
        return f"{self.version} ({self.codename})" if self.codename else self.version

    @property
    def slug(self) -> str:
        return self.version


def releases() -> list[Release]:
    lines, secs = split_sections((ROOT / "CHANGELOG.md").read_text())
    tags = {}
    try:
        out = subprocess.run(["git", "-C", str(ROOT), "for-each-ref",
                              "--format=%(refname:short) %(creatordate:short)", "refs/tags"],
                             capture_output=True, text=True, check=True).stdout
        tags = dict(line.split() for line in out.splitlines() if line.startswith("v"))
    except (subprocess.CalledProcessError, FileNotFoundError):
        warn("no git tags: release dates come from site/data/releases.toml only")
    extra = tomllib.loads((SITE / "data/releases.toml").read_text())
    out = []
    for s in secs:
        if s.level != 2:
            continue
        m = re.match(r"([\w.]+)(?:\s*\((\w+)\))?", s.title)
        v = m.group(1)
        info = extra.get(v, {})
        tag = f"v{v}" if f"v{v}" in tags else next((t for t in tags if t.startswith(f"v{v}.")), "")
        out.append(Release(
            version=v, codename=m.group(2) or codename(v),
            notes="\n".join(lines[s.start + 1:s.end]).strip(),
            date=str(info["date"]) if info.get("date") else tags.get(tag), iso=info.get("iso", False), tag=tag))
    return out


def fetch(url: str, timeout: int = 30) -> bytes:
    req = urllib.request.Request(url, headers={"User-Agent": "wired-site-builder"})
    with urllib.request.urlopen(req, timeout=timeout) as r:
        return r.read()


def zstd_decompress(data: bytes) -> bytes:
    if data[:4] != b"\x28\xb5\x2f\xfd":
        return data
    try:
        from compression import zstd  # Python 3.14
        return zstd.decompress(data)
    except ImportError:
        pass
    try:
        import zstandard
        return zstandard.ZstdDecompressor().decompressobj().decompress(data)
    except ImportError:
        pass
    return subprocess.run(["zstd", "-dc"], input=data, capture_output=True, check=True).stdout


def parse_db(data: bytes) -> dict[str, dict[str, list[str]]]:
    """A pacman sync database: a tar (gzip or zstd) with a <name>-<version>/desc per package,
    made of %FIELD% headers each followed by its values, one per line."""
    pkgs = {}
    with tarfile.open(fileobj=io.BytesIO(zstd_decompress(data)), mode="r:*") as t:
        for m in t:
            if not m.isfile() or not m.name.endswith("/desc"):
                continue
            d: dict[str, list[str]] = {}
            key = None
            for line in t.extractfile(m).read().decode("utf-8", "replace").splitlines():
                if line.startswith("%") and line.endswith("%") and len(line) > 2:
                    key = line[1:-1]
                    d[key] = []
                elif line and key:
                    d[key].append(line)
            if d.get("NAME"):
                pkgs[d["NAME"][0]] = d
    return pkgs


def size(n: int | None) -> str:
    if not n:
        return ""
    for unit in ("B", "KiB", "MiB", "GiB"):
        if n < 1024 or unit == "GiB":
            return f"{n:.0f} {unit}" if unit == "B" else f"{n:.1f} {unit}"
        n /= 1024
    return ""


@dataclass
class Packages:
    rows: list[dict] = field(default_factory=list)
    sources: dict[str, str] = field(default_factory=dict)  # repo -> "live" | "source tree" | "missing"


def load_packages(args, rel: dict) -> Packages:
    pk = Packages()
    for repo, (url, _) in REPOS.items():
        data = None
        if repo == "wired" and args.wired_db:
            data = Path(args.wired_db).expanduser().read_bytes()
        elif not args.offline:
            try:
                log(f"fetching {url}")
                data = fetch(url, timeout=120)
            except Exception as e:  # noqa: BLE001 - any failure means "build without it"
                warn(f"{repo} database: {e}")
        if data is None:
            pk.sources[repo] = "missing"
            continue
        index = parse_db(data)
        for name, d in index.items():
            one = lambda k: (d.get(k) or [""])[0]  # noqa: E731
            built = one("BUILDDATE")
            pk.rows.append({
                "n": name, "v": one("VERSION"), "r": repo, "d": one("DESC"),
                "base": one("BASE") if one("BASE") != name else "",
                "url": one("URL"), "lic": " ".join(d.get("LICENSE", [])),
                "mnt": one("PACKAGER"), "isz": int(one("ISIZE") or 0) or None,
                "dsz": int(one("CSIZE") or 0) or None,
                "bd": dt.datetime.fromtimestamp(int(built), dt.UTC).strftime("%Y-%m-%d %H:%M UTC") if built.isdigit() else "",
                "dep": d.get("DEPENDS", []), "prov": d.get("PROVIDES", []),
                "conf": d.get("CONFLICTS", []), "repl": d.get("REPLACES", []),
            })
        pk.sources[repo] = "live"
        log(f"{repo}: {len(index)} packages")

    if pk.sources["wired"] != "live":
        # what the source tree would build: the kernel and wired-base of this version
        krev = revisions(ROOT / "kernel/revisions")
        kver = rel.get("kernel") or max(krev, key=lambda v: tuple(map(int, v.split("."))), default="")
        brev = revisions(ROOT / "packages/wired-base/revisions")
        vid = os_release()["VERSION_ID"]
        if kver:
            pk.rows.append({"n": "linux-wired", "v": f"{kver}-{krev.get(kver, 1)}", "r": "wired",
                            "d": f"Wired Linux kernel ({kver}): Linux from Linus' tree with Wired's config",
                            "url": GITHUB, "lic": "GPL-2.0-only"})
        pk.rows.append({"n": "wired-base", "v": f"{vid}-{brev.get(vid, 1)}", "r": "wired",
                        "d": "Wired Linux base: boot menu, snapshots, Wi-Fi, console palette and system defaults",
                        "url": GITHUB, "lic": "MIT"})
        pk.sources["wired"] = "source tree"
    return pk


def latest(args, rels: list[Release]) -> dict:
    """The current ISO: latest.json from the release server, else what the tree says."""
    if not args.offline:
        try:
            log(f"fetching {RELEASE_URL}/latest.json")
            d = json.loads(fetch(f"{RELEASE_URL}/latest.json"))
            d["live"] = True
            return d
        except Exception as e:  # noqa: BLE001
            warn(f"latest.json: {e}")
    r = next((r for r in rels if r.iso), rels[0])
    v = r.version
    return {"version": v, "codename": r.codename, "date": r.date,
            "iso": f"{RELEASE_URL}/{v}/wired-linux-{v}.iso",
            "sums": f"{RELEASE_URL}/{v}/SHA256SUMS", "signature": f"{RELEASE_URL}/{v}/SHA256SUMS.sig",
            "key": f"{RELEASE_URL}/wired.pub.pem", "live": False}


def key_fingerprint() -> str:
    pem = (ROOT / "repo/wired-repo.pub.pem").read_text()
    der = base64.b64decode("".join(l for l in pem.splitlines() if l and not l.startswith("-----")))
    h = hashlib.sha256(der).hexdigest().upper()
    return " ".join(h[i:i + 4] for i in range(0, len(h), 4))


def news_posts(rels: list[Release]) -> list[dict]:
    posts = []
    for p in sorted((SITE / "content/news").glob("*.md")):
        text = p.read_text()
        meta, body = {}, text
        m = re.match(r"^---\n(.*?)\n---\n(.*)$", text, re.S)
        if m:
            meta = tomllib.loads(m.group(1))
            body = m.group(2)
        posts.append({"slug": p.stem, "title": meta["title"], "date": str(meta["date"]),
                      "author": meta.get("author", "Aeternus"), "body": body.strip(), "kind": "news"})
    for r in rels:
        if not r.date or not (r.tag or r.iso):
            continue
        first = r.notes.split("\n\n")[0] if not r.notes.lstrip().startswith("-") else ""
        if not first:  # notes that are only a list: name the first few changes
            items = re.findall(r"^- \*\*(.+?)\*\*", r.notes, re.M)
            items = list(dict.fromkeys(i.rstrip(":") for i in items))
            if items:
                first = "Changes in " + ", ".join(items[:4]) + (" and more." if len(items) > 4 else ".")
        body = (first + "\n\n" if first else "") + (
            f"Read the [full release notes](@@/releases/{r.slug}/)"
            + (" or [download the ISO](@@/download/)." if r.iso else "."))
        posts.append({"slug": f"wired-{r.slug.replace('.', '-')}", "title": f"Wired Linux {r.name} released",
                      "date": r.date, "author": "Aeternus", "body": body, "kind": "release"})
    posts.sort(key=lambda p: (p["date"], p["kind"] == "news"), reverse=True)
    return posts


# ---------------------------------------------------------------------------- templates ---

def esc(s) -> str:
    return html.escape(str(s), quote=True)


def fmt_date(d: str | None, long: bool = False) -> str:
    if not d:
        return ""
    try:
        x = dt.date.fromisoformat(str(d)[:10])
    except ValueError:
        return esc(d)
    return x.strftime("%B %-d, %Y") if long else x.isoformat()


MARK = ('<svg class="mark" viewBox="0 0 175 100" aria-hidden="true"><path d="M0 0 L52.93 100 L87.5 57.05 '
        'L122.07 100 L175 0 L134.84 38.16 L120.21 65.03 L87.5 25.4 L54.79 65.03 L40.16 38.16 Z" '
        'fill="currentColor"/></svg>')

NAV = [("home", "Home", ""), ("news", "News", "news/"), ("packages", "Packages", "packages/"),
       ("docs", "Docs", "docs/"), ("download", "Download", "download/"), ("hardware", "Hardware", "hardware/")]


@dataclass
class Ctx:
    url: str
    rel: dict
    rels: list[Release]
    posts: list[dict]
    pk: Packages
    os: dict
    built: str
    anchors: dict = field(default_factory=dict)


MERMAID_URL = "https://cdn.jsdelivr.net/npm/mermaid@11.12.2/dist/mermaid.min.js"
MERMAID_TAGS = ('\n<script src="@@/static/mermaid.min.js" defer></script>'
                '\n<script src="@@/static/diagrams.js" defer></script>')


def mermaid_js(args, static: Path) -> None:
    if args.offline:
        return
    try:
        log(f"fetching {MERMAID_URL}")
        (static / "mermaid.min.js").write_bytes(fetch(MERMAID_URL, timeout=60))
    except Exception as e:  # noqa: BLE001
        warn(f"mermaid.js: {e} (diagrams stay as code)")


def page(ctx: Ctx, path: str, title: str, body: str, section: str = "", desc: str = "",
         wide: bool = False) -> tuple[str, str]:
    nav = "".join(
        f'<a href="@@/{href}"{" aria-current=page" if key == section else ""}>{label}</a>'
        for key, label, href in NAV)
    full = f"{title} · Wired Linux" if title != "Wired Linux" else "Wired Linux"
    desc = desc or "A small, independent Linux distribution on an Arch Linux base."
    canon = ctx.url.rstrip("/") + "/" + path
    doc = f"""<!doctype html>
<html lang="en" data-root="@@/">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{esc(full)}</title>
<meta name="description" content="{esc(desc)}">
<link rel="canonical" href="{esc(canon)}">
<meta property="og:title" content="{esc(full)}">
<meta property="og:description" content="{esc(desc)}">
<meta property="og:type" content="website">
<meta property="og:url" content="{esc(canon)}">
<meta name="theme-color" content="#141210">
<link rel="icon" href="@@/static/favicon.svg" type="image/svg+xml">
<link rel="alternate" type="application/atom+xml" title="Wired Linux news" href="@@/news/feed.xml">
<link rel="preload" href="@@/static/fonts/overpass-latin-400-normal.woff2" as="font" type="font/woff2" crossorigin>
<link rel="stylesheet" href="@@/static/site.css">{MERMAID_TAGS if 'class="language-mermaid"' in body else ""}
</head>
<body>
<a class="skip" href="#main">Skip to content</a>
<header class="top">
  <div class="top-in">
    <a class="brand" href="@@/" aria-label="Wired Linux home">{MARK}<span>wired</span></a>
    <nav class="nav" aria-label="Main">{nav}<a href="{GITHUB}/issues">Bugs</a></nav>
  </div>
</header>
<main id="main" class="wrap{' wide' if wide else ''}">
{body}
</main>
<footer class="foot">
  <div class="foot-in">
    <div class="foot-brand">{MARK}<p>Wired Linux {esc(ctx.os['VERSION'])}<br>present day, present time.</p></div>
    <nav aria-label="Project"><h2>Project</h2>
      <a href="@@/about/">About</a><a href="@@/screenshots/">Screenshots</a><a href="@@/releases/">Releases</a><a href="@@/roadmap/">Roadmap</a></nav>
    <nav aria-label="Help"><h2>Help</h2>
      <a href="@@/docs/">Documentation</a><a href="@@/known-issues/">Known issues</a><a href="@@/docs/support/">Support policy</a><a href="@@/security/">Security</a></nav>
    <nav aria-label="Development"><h2>Development</h2>
      <a href="{GITHUB}">Source</a><a href="{GITHUB}/issues">Bug tracker</a><a href="{GITHUB}/actions/workflows/test.yml">Test runs</a><a href="@@/news/feed.xml">News feed</a></nav>
  </div>
  <p class="legal">Wired Linux's own code is <a href="{GITHUB}/blob/main/LICENSE">MIT</a>-licensed. Linux is a registered trademark of Linus Torvalds. Wired is not affiliated with Arch Linux. Built {esc(ctx.built)}.</p>
</footer>
</body>
</html>
"""
    return path, doc


def pkg_link(name: str) -> str:
    return f'<a href="@@/packages/view/?name={esc(name)}">{esc(name)}</a>'


def repo_badge(r: str) -> str:
    return f'<span class="repo repo-{esc(r)}">{esc(REPOS.get(r, (None, r))[1])}</span>'


def p_home(ctx: Ctx):
    L = ctx.rel
    news = ctx.posts[:4]
    older = ctx.posts[4:12]
    items = "".join(f"""
    <article class="post">
      <h3><a href="@@/news/{p['slug']}/">{esc(p['title'])}</a></h3>
      <p class="meta"><time datetime="{p['date']}">{fmt_date(p['date'])}</time>{' · release' if p['kind'] == 'release' else ''}</p>
      <div class="prose">{render_md(p['body'].split(chr(10) + chr(10))[0])}</div>
    </article>""" for p in news)
    older_list = "".join(
        f'<li><time datetime="{p["date"]}">{fmt_date(p["date"])}</time> <a href="@@/news/{p["slug"]}/">{esc(p["title"])}</a></li>'
        for p in older)
    recent = sorted((r for r in ctx.pk.rows if r.get("bd")), key=lambda r: r["bd"], reverse=True)
    wired_rows = [r for r in recent if r["r"] == "wired"][:4]
    others = [r for r in recent if r["r"] != "wired"][:12 - len(wired_rows)]
    upd = sorted(wired_rows + others, key=lambda r: r["bd"], reverse=True)
    if not upd:
        upd = [r for r in ctx.pk.rows if r["r"] == "wired"]
    upd_rows = "".join(
        f'<tr><td>{pkg_link(r["n"])} <span class="ver">{esc(r["v"])}</span></td><td>{repo_badge(r["r"])}</td></tr>'
        for r in upd)
    kernel = next((r["v"] for r in ctx.pk.rows if r["n"] == "linux-wired"), L.get("kernel", ""))
    shots = [("installer-welcome", "The graphical installer"), ("gnome-fetch", "GNOME, with fetch")]
    body = f"""
<div class="home">
  <section class="intro">
    <div class="intro-text">
      <p class="eyebrow">Wired Linux {esc(L['version'])} <span>({esc(L.get('codename') or '')})</span></p>
      <h1>A small, independent Linux distribution.</h1>
      <p class="lede">Wired pairs a kernel built from Linus' tree with its own configuration with Arch
      Linux's systemd, glibc and pacman. A graphical installer, five desktops to choose from, Btrfs snapshots before
      every upgrade and full-disk encryption: set up in about five minutes, then kept current with
      <code>w&nbsp;-Syu</code>.</p>
      <p class="actions"><a class="btn" href="@@/download/">Download {esc(L['version'])}</a>
        <a class="btn ghost" href="@@/docs/installation/">Installation guide</a></p>
    </div>
    <figure class="intro-shot"><img src="@@/static/screenshots/{shots[1][0]}.png" alt="{shots[1][1]}" width="1280" height="800" loading="eager"></figure>
  </section>

  <div class="cols">
    <div class="col-main">
      <section class="facts" aria-label="At a glance">
        <div><h2>Base</h2><p>Arch Linux: systemd, pacman, and all of Arch's packages.</p></div>
        <div><h2>Kernel</h2><p><code>linux-wired</code>, built from Linus' tree. The previous kernel stays in the boot menu.</p></div>
        <div><h2>Recovery</h2><p>On Btrfs, every upgrade is snapshotted first; rollback is one command.</p></div>
        <div><h2>Desktops</h2><p>GNOME, KDE Plasma, Xfce, Sway, labwc, or a console-only system.</p></div>
      </section>

      <section class="news">
        <div class="section-head"><h2>Latest news</h2><a href="@@/news/feed.xml" class="feed">Atom feed</a></div>
        {items}
        {f'<h3 class="older-title">Older news</h3><ul class="older">{older_list}</ul>' if older_list else ''}
        <p><a href="@@/news/">All news →</a></p>
      </section>
    </div>

    <aside class="col-side">
      <form class="box search" action="@@/packages/" method="get" role="search">
        <label for="q"><h2>Package search</h2></label>
        <div class="search-row"><input id="q" name="q" type="search" placeholder="e.g. neovim" autocomplete="off"><button type="submit">Search</button></div>
        <p class="hint">Wired's own packages and all of Arch's.</p>
      </form>

      <section class="box">
        <h2>Current release</h2>
        <dl class="kv">
          <dt>Version</dt><dd>{esc(L['version'])} ({esc(L.get('codename') or '')})</dd>
          {f"<dt>Released</dt><dd>{fmt_date(L.get('date'))}</dd>" if L.get('date') else ''}
          {f"<dt>Kernel</dt><dd>{esc(kernel.split('_')[0])}</dd>" if kernel else ''}
          {f"<dt>ISO size</dt><dd>{size(L.get('size'))}</dd>" if L.get('size') else ''}
        </dl>
        <p><a href="@@/releases/{esc(L['version'])}/">Release notes</a> · <a href="@@/known-issues/">Known issues</a></p>
      </section>

      <section class="box">
        <h2>Recent updates</h2>
        <table class="mini">{upd_rows}</table>
        <p><a href="@@/packages/">Browse packages →</a></p>
      </section>

      <section class="box">
        <h2>Documentation</h2>
        <ul class="links">
          <li><a href="@@/docs/installation/">Installation guide</a></li>
          <li><a href="@@/docs/w/">Package management with w</a></li>
          <li><a href="@@/docs/snapshots/">Snapshots and rollback</a></li>
          <li><a href="@@/docs/kernel/">Kernel and boot</a></li>
          <li><a href="@@/docs/manual-install/">Installing by hand</a></li>
        </ul>
      </section>

      <section class="box">
        <h2>Development</h2>
        <ul class="links">
          <li><a href="{GITHUB}">Source code</a></li>
          <li><a href="{GITHUB}/issues">Bug tracker</a></li>
          <li><a href="@@/roadmap/">Roadmap</a></li>
          <li><a href="@@/security/">Security</a></li>
        </ul>
        <a href="{GITHUB}/actions/workflows/test.yml"><img class="badge" src="{GITHUB}/actions/workflows/test.yml/badge.svg" alt="Test status" height="20"></a>
      </section>
    </aside>
  </div>
</div>"""
    return page(ctx, "", "Wired Linux", body, "home")


def p_news(ctx: Ctx):
    out = []
    rows = "".join(
        f'<li><time datetime="{p["date"]}">{fmt_date(p["date"])}</time><a href="@@/news/{p["slug"]}/">{esc(p["title"])}</a>'
        f'{" <span class=tag>release</span>" if p["kind"] == "release" else ""}</li>' for p in ctx.posts)
    out.append(page(ctx, "news/", "News", f"""
<header class="page-head"><h1>News</h1><p>Announcements, releases and anything that needs your attention before
an upgrade. Follow the <a href="@@/news/feed.xml">Atom feed</a> to get them in your reader.</p></header>
<ul class="news-list">{rows}</ul>""", "news"))
    for i, p in enumerate(ctx.posts):
        prev = ctx.posts[i + 1] if i + 1 < len(ctx.posts) else None
        nxt = ctx.posts[i - 1] if i > 0 else None
        pager = '<nav class="pager">' + (
            f'<a href="@@/news/{prev["slug"]}/">← {esc(prev["title"])}</a>' if prev else "<span></span>") + (
            f'<a href="@@/news/{nxt["slug"]}/">{esc(nxt["title"])} →</a>' if nxt else "") + "</nav>"
        out.append(page(ctx, f"news/{p['slug']}/", p["title"], f"""
<article class="article">
<p class="crumbs"><a href="@@/news/">News</a></p>
<h1>{esc(p['title'])}</h1>
<p class="meta"><time datetime="{p['date']}">{fmt_date(p['date'], True)}</time> · {esc(p['author'])}</p>
<div class="prose">{render_md(p['body'])}</div>
{pager}
</article>""", "news", desc=p["body"][:150]))
    return out


def feed(ctx: Ctx) -> tuple[str, str]:
    base = ctx.url.rstrip("/")
    entries = []
    for p in ctx.posts[:20]:
        link = f"{base}/news/{p['slug']}/"
        content = render_md(p["body"]).replace("@@/", base + "/")
        entries.append(f"""<entry><title>{esc(p['title'])}</title><link href="{link}"/><id>{link}</id>
<updated>{p['date']}T00:00:00Z</updated><author><name>{esc(p['author'])}</name></author>
<content type="html">{esc(content)}</content></entry>""")
    updated = ctx.posts[0]["date"] if ctx.posts else ctx.built
    return "news/feed.xml", f"""<?xml version="1.0" encoding="utf-8"?>
<feed xmlns="http://www.w3.org/2005/Atom"><title>Wired Linux news</title>
<link href="{base}/news/"/><link rel="self" href="{base}/news/feed.xml"/><id>{base}/news/</id>
<updated>{updated}T00:00:00Z</updated>
{''.join(entries)}
</feed>
"""


def p_download(ctx: Ctx):
    L = ctx.rel
    v = L["version"]
    name = L["iso"].rsplit("/", 1)[-1]
    prev = [r for r in ctx.rels if r.iso and r.version != v]
    prev_rows = "".join(
        f'<tr><td><a href="@@/releases/{r.slug}/">{esc(r.name)}</a></td><td>{fmt_date(r.date)}</td>'
        f'<td><a href="{RELEASE_URL}/{r.version}/wired-linux-{r.version}.iso">ISO</a> · '
        f'<a href="{RELEASE_URL}/{r.version}/SHA256SUMS">SHA256SUMS</a> · <a href="{RELEASE_URL}/{r.version}/SHA256SUMS.sig">sig</a></td></tr>'
        for r in prev)
    fx = lambda t: fix_links(render_md(extract(ROOT / "README.md", t)), ctx.anchors, "download/")
    verify, reqs, write = fx("Verify the download"), fx("System requirements"), fx("1. Write the ISO to a USB stick")
    stale = "" if L.get("live") else (
        '<p class="notice">This build of the site couldn\'t reach the release server, so the size and checksum '
        'are missing here. The links still point at the release.</p>')
    body = f"""
<header class="page-head"><h1>Download</h1>
<p>Wired ships as one hybrid ISO for x86_64 that boots on BIOS and UEFI, from a USB stick or a CD. It's a live
system with a graphical installer, a text installer and the tools to install by hand. Installing needs an
internet connection (cable or Wi-Fi), because the base system comes from Arch's mirrors.</p></header>

<div class="dl">
  <section class="dl-card">
    <p class="eyebrow">Current release</p>
    <h2>Wired Linux {esc(v)} <span>({esc(L.get('codename') or '')})</span></h2>
    <dl class="kv">
      {f"<dt>Released</dt><dd>{fmt_date(L.get('date'), True)}</dd>" if L.get('date') else ''}
      {f"<dt>Kernel</dt><dd>{esc(L['kernel'])}</dd>" if L.get('kernel') else ''}
      <dt>Architecture</dt><dd>x86_64</dd>
      {f"<dt>Size</dt><dd>{size(L['size'])}</dd>" if L.get('size') else ''}
      {f"<dt>SHA-256</dt><dd><code class='hash'>{esc(L['sha256'])}</code></dd>" if L.get('sha256') else ''}
    </dl>
    <p class="actions"><a class="btn" href="{esc(L['iso'])}">Download {esc(name)}</a></p>
    <p class="files"><a href="{esc(L['sums'])}">SHA256SUMS</a> · <a href="{esc(L['signature'])}">SHA256SUMS.sig</a> ·
      <a href="{esc(L['key'])}">wired.pub.pem</a> · <a href="@@/releases/{esc(v)}/">Release notes</a></p>
    {stale}
  </section>
  <aside class="dl-side">
    <div class="box warn"><h2>Before you install</h2>
      <p>Wired is young and maintained by one person. Keep backups, and keep another system around for a while.
      So far only an AMD desktop has been tested on real hardware.</p>
      <p><a href="@@/known-issues/">Known issues</a> · <a href="@@/hardware/">Hardware support</a></p></div>
    <div class="box" id="system-requirements"><h2>Requirements</h2>{reqs}</div>
  </aside>
</div>

<div class="steps">
  <section><h2><span>1</span> Write it to a USB stick</h2>{write}</section>
  <section id="verify-the-download"><h2><span>2</span> Verify the download</h2>{verify}
    <p>The repository key's SHA-256 fingerprint is <code class="hash">{key_fingerprint()}</code>.
    See <a href="@@/security/#signing-keys">Security</a>.</p></section>
  <section><h2><span>3</span> Boot and install</h2>
    <p>Boot from the stick. The graphical installer opens on its own; if it can't start, the text installer opens
    instead. Nothing is written to the disk until the review step. The <a href="@@/docs/installation/">installation
    guide</a> walks through it, and <a href="@@/docs/manual-install/">installing by hand</a> is there if you
    want full control.</p></section>
</div>

{f'<section class="prev"><h2>Previous release</h2><div class="table-wrap"><table><thead><tr><th>Version</th><th>Date</th><th>Files</th></tr></thead><tbody>{prev_rows}</tbody></table></div></section>' if prev_rows else ''}
<p>Wired is a rolling release: an installed system follows the newest version of its major with <code>w -Syu</code>,
so older ISOs are only useful for testing. 1.x (Void) can't upgrade to 2.0 (Arch): that one needs a reinstall. All versions are listed under <a href="@@/releases/">Releases</a>. You can also
<a href="@@/docs/building/">build the ISO yourself</a>.</p>
"""
    return page(ctx, "download/", "Download", body, "download",
                desc=f"Download Wired Linux {v}: a hybrid ISO for x86_64, BIOS and UEFI.")


DOCS = [
    # slug, title, group, summary, [(file, section, exclude...)]
    ("installation", "Installation", "Getting started", "Write the ISO, boot it and pick an install method.",
     [("README.md", "Installation")]),
    ("installer", "The installers", "Getting started", "What the graphical and text installers do, and their settings.",
     [("README.md", "Graphical installer"), ("README.md", "Text installer"), ("README.md", "Install modes")]),
    ("desktops", "Desktops", "Getting started", "GNOME, KDE Plasma, Xfce, Sway, labwc, or none.",
     [("README.md", "Desktops")]),
    ("storage", "Filesystems, encryption and swap", "Getting started", "ext4 or Btrfs, LUKS2, zram and swap files.",
     [("README.md", "Filesystem, encryption, swap")]),
    ("unattended", "Unattended installs", "Getting started", "Install from a config file, with nobody at the keyboard.",
     [("README.md", "Unattended install")]),
    ("manual-install", "Installing by hand", "Getting started", "wired-strap, wired-fstab, wired-chroot and wired-boot.",
     [("docs/manual-install.md", None)]),
    ("w", "Package management with w", "Using Wired", "pacman, with Wired's safety checks and snapshots.",
     [("README.md", "Package management: `w`")]),
    ("wifi", "Wi-Fi", "Using Wired", "The wifi command, NetworkManager and wpa_supplicant.",
     [("README.md", "Wi-Fi")]),
    ("snapshots", "Snapshots and rollback", "Using Wired", "Automatic Btrfs snapshots and wired-snapshot.",
     [("README.md", "Snapshots (Btrfs)")]),
    ("kernel", "Kernel and boot", "Using Wired", "linux-wired, wired-kernel and the Limine menu.",
     [("README.md", "Kernel updates")]),
    ("system", "System overview", "Under the hood", "Modules and initramfs, wired-base, upgrading from 1.x.",
     [("README.md", "System overview")]),
    ("support", "Support policy", "Under the hood", "Which versions get updates, and what you can count on.",
     [("SUPPORT.md", None)]),
    ("building", "Building from source", "Contributing", "Build the ISO, customize it, try it in QEMU.",
     [("README.md", "Building from source", "Automated tests")]),
    ("testing", "Automated tests", "Contributing", "test/run.sh: installs and boots Wired in QEMU.",
     [("README.md", "Automated tests")]),
    ("maintainers", "Maintainers", "Contributing", "The package repository, signing, releasing; repository layout.",
     [("README.md", "Maintainers"), ("README.md", "Repository layout")]),
]

FILE_LINKS = {
    "CHANGELOG.md": "@@/releases/", "ROADMAP.md": "@@/roadmap/", "SUPPORT.md": "@@/docs/support/",
    "docs/manual-install.md": "@@/docs/manual-install/", "CREDITS.md": "@@/about/#credits",
}


def fix_links(doc: str, anchors: dict[str, str], here: str) -> str:
    """README-relative links -> site pages, GitHub, or the page that holds an anchor."""
    own = set(re.findall(r'id="([^"]+)"', doc))

    def href(m: re.Match) -> str:
        attr, url = m.group(1), m.group(2)
        if re.match(r"^(https?:|mailto:|@@/|//)", url):
            return m.group(0)
        path, _, frag = url.partition("#")
        if not path:
            target = anchors.get(frag)
            if frag not in own and target and target != here:
                return f'{attr}="@@/{target}#{frag}"'
            return m.group(0)
        path = path.removeprefix("./").removeprefix("../")
        if path in FILE_LINKS:
            return f'{attr}="{FILE_LINKS[path]}{("#" + frag) if frag and "#" not in FILE_LINKS[path] else ""}"'
        if path == "README.md":
            target = anchors.get(frag, "")
            return f'{attr}="@@/{target}#{frag}"' if frag else f'{attr}="@@/docs/"'
        if path.startswith("docs/screenshots/"):
            return f'{attr}="@@/static/screenshots/{path.rsplit("/", 1)[1]}"'
        kind = "tree" if path.endswith("/") or "." not in path.rsplit("/", 1)[-1] else "blob"
        return f'{attr}="{GITHUB}/{kind}/main/{path}{("#" + frag) if frag else ""}"'

    return re.sub(r'(href|src)="([^"]*)"', href, doc)


def docs_nav(current: str) -> str:
    groups: dict[str, list] = {}
    for slug, title, group, *_ in DOCS:
        groups.setdefault(group, []).append((slug, title))
    out = []
    for g, items in groups.items():
        lis = "".join(f'<li><a href="@@/docs/{s}/"{" aria-current=page" if s == current else ""}>{esc(t)}</a></li>'
                      for s, t in items)
        out.append(f"<h2>{esc(g)}</h2><ul>{lis}</ul>")
    return '<nav class="docnav" aria-label="Documentation">' + "".join(out) + "</nav>"


def render_docs(ctx: Ctx) -> tuple[list, dict[str, str]]:
    rendered = {}
    anchors: dict[str, str] = {}
    for slug, title, group, summary, parts in DOCS:
        chunks = []
        for f, sec, *excl in parts:
            chunks.append(extract(ROOT / f, sec, tuple(excl), keep_heading=len(parts) > 1))
        html_ = render_md("\n\n".join(chunks))
        rendered[slug] = html_
        for _, sid, _ in headings(html_):
            anchors.setdefault(sid, f"docs/{slug}/")
        for _, sec, *_ in parts:  # the section's own heading is dropped: point its anchor at the page
            if sec:
                anchors.setdefault(slugify(sec), f"docs/{slug}/")
        src = parts[0][0]
        rendered[slug + ":src"] = src
    # anchors in pages outside docs/
    for k, v in ({"hardware-support": "hardware/", "download": "download/", "versions-and-codenames": "about/",
                    "verify-the-download": "download/", "screenshots": "screenshots/", "highlights": "",
                    "license": "about/", "system-requirements": "download/"}).items():
        anchors.setdefault(k, v)
    ctx.anchors = anchors
    out = []
    for slug, title, group, summary, parts in DOCS:
        doc = fix_links(rendered[slug], anchors, f"docs/{slug}/")
        toc = "".join(f'<li class="l{lv}"><a href="#{sid}">{esc(t)}</a></li>' for lv, sid, t in headings(doc))
        src = rendered[slug + ":src"]
        body = f"""
<div class="docs">
  {docs_nav(slug)}
  <article class="doc">
    <p class="crumbs"><a href="@@/docs/">Docs</a> / {esc(group)}</p>
    <h1 id="{slugify(parts[0][1]) if parts[0][1] and len(parts) == 1 else slug}">{esc(title)}</h1>
    <div class="prose">{doc}</div>
    <p class="edit">Source: <a href="{GITHUB}/blob/main/{src}">{esc(src)}</a>. Something wrong or missing? <a href="{GITHUB}/issues/new">Open an issue</a>.</p>
  </article>
  {f'<nav class="toc" aria-label="On this page"><h2>On this page</h2><ul>{toc}</ul></nav>' if toc else '<span></span>'}
</div>"""
        out.append(page(ctx, f"docs/{slug}/", title, body, "docs", desc=summary, wide=True))
    groups: dict[str, list] = {}
    for slug, title, group, summary, _ in DOCS:
        groups.setdefault(group, []).append((slug, title, summary))
    cards = "".join(
        f'<section class="doc-group"><h2>{esc(g)}</h2><ul>' + "".join(
            f'<li><a href="@@/docs/{s}/">{esc(t)}</a><p>{esc(d)}</p></li>' for s, t, d in items) + "</ul></section>"
        for g, items in groups.items())
    out.append(page(ctx, "docs/", "Documentation", f"""
<header class="page-head"><h1>Documentation</h1>
<p>Everything about installing, using and building Wired. Wired runs on Arch Linux's base, so for anything that isn't
Wired's own (systemd services, pacman, Arch's packages) the <a href="https://wiki.archlinux.org">ArchWiki</a>
applies too.</p></header>
<div class="doc-groups">{cards}</div>
<section class="box"><h2>Elsewhere</h2><ul class="links">
<li><a href="@@/hardware/">Hardware support</a> and <a href="@@/known-issues/">known issues</a></li>
<li><a href="@@/releases/">Release notes</a> for every version</li>
<li><a href="https://wiki.archlinux.org">ArchWiki</a> (systemd, pacman, Arch's packages)</li></ul></section>
""", "docs"))
    return out, anchors


def p_packages(ctx: Ctx):
    status = []
    for repo, (url, label) in REPOS.items():
        s = ctx.pk.sources.get(repo, "missing")
        n = sum(1 for r in ctx.pk.rows if r["r"] == repo)
        status.append(f'<li>{repo_badge(repo)} {n:,} packages'
                      + ("" if s == "live" else f' <span class="stale">({esc("from the source tree" if s == "source tree" else "not loaded in this build")})</span>')
                      + "</li>")
    body = f"""
<header class="page-head"><h1>Packages</h1>
<p>Wired installs packages from Arch Linux's repositories and from its own. Install any of them with
<code>w -S name</code>. Wired's repository only holds what Wired adds; it's listed after Arch's, so it never
shadows Arch's packages.</p></header>
<div class="pkg" id="pkg-app">
  <form class="pkg-form" role="search" onsubmit="return false">
    <input id="pkg-q" type="search" placeholder="Search names and descriptions" autocomplete="off" aria-label="Search packages">
    <select id="pkg-repo" aria-label="Repository"><option value="">All repositories</option>
      <option value="wired">wired</option><option value="core">core</option><option value="extra">extra</option><option value="multilib">multilib</option></select>
  </form>
  <p class="pkg-count" id="pkg-count" aria-live="polite">Loading the package index…</p>
  <div class="table-wrap"><table class="pkg-table"><thead><tr><th>Name</th><th>Version</th><th>Repository</th><th>Description</th></tr></thead>
  <tbody id="pkg-rows"></tbody></table></div>
  <nav class="pager" id="pkg-pager"></nav>
</div>
<section class="box"><h2>Repositories</h2><ul class="links">{''.join(status)}</ul>
<p class="hint">Index built {esc(ctx.built)}. <code>multilib</code> (32-bit libraries, for Steam) is only enabled when
Steam is installed. Packaging bugs in Arch's packages go to <a href="https://gitlab.archlinux.org/archlinux/packaging/packages">Arch's packaging GitLab</a>.</p></section>
<script src="@@/static/packages.js" defer></script>
"""
    view = """
<div class="pkg-view" id="pkg-view"><p class="crumbs"><a href="@@/packages/">Packages</a></p>
<h1 id="pv-name">Package</h1><p id="pv-desc" class="lede"></p>
<div id="pv-body"><p>Loading…</p></div></div>
<script src="@@/static/packages.js" defer></script>
"""
    return [page(ctx, "packages/", "Packages", body, "packages", wide=True),
            page(ctx, "packages/view/", "Package", view, "packages")]


def write_index(ctx: Ctx, out: Path) -> None:
    d = out / "packages/data"
    d.mkdir(parents=True, exist_ok=True)
    rows = sorted(ctx.pk.rows, key=lambda r: (r["n"], r["r"] != "wired"))
    index = {"built": ctx.built, "sources": ctx.pk.sources,
             "rows": [[r["n"], r["v"], r["r"], r["d"]] for r in rows]}
    (d / "index.json").write_text(json.dumps(index, separators=(",", ":")))
    shards: dict[str, dict] = {}
    for r in rows:
        k = r["n"][0].lower() if r["n"][0].isalnum() else "_"
        shards.setdefault(k, {}).setdefault(r["n"], []).append({k2: v for k2, v in r.items() if v not in (None, "", [])})
    for k, v in shards.items():
        (d / f"{k}.json").write_text(json.dumps(v, separators=(",", ":")))


def p_hardware(ctx: Ctx):
    hw = tomllib.loads((SITE / "data/hardware.toml").read_text())
    rows = "".join(
        f"<tr><td>{esc(m['name'])}</td><td>{esc(m['kind'])}</td><td>{esc(m['parts'])}</td><td>{esc(m['version'])}</td>"
        f"<td>{esc(m['setup'])}</td><td class='st st-{esc(m['status'])}'>{esc(m['status'])}</td></tr>"
        for m in hw["machine"])
    cover = render_md(extract(ROOT / "README.md", "Hardware support"))
    body = f"""
<header class="page-head"><h1>Hardware support</h1>
<p>What Wired's kernel has drivers for, and what has actually been tested. Every change is installed and booted in
virtual machines; real hardware depends on people trying it, so reports help a lot.</p></header>
<section><h2 id="tested">Tested machines</h2>
<div class="table-wrap"><table><thead><tr><th>Machine</th><th>Type</th><th>Hardware</th><th>Wired</th><th>Setup</th><th>Result</th></tr></thead>
<tbody>{rows}</tbody></table></div></section>
<section class="box report"><h2 id="report">Report your hardware</h2>
<p>Installed Wired on something not listed here, or something broke? Open a hardware report with the output of these
commands, run on the installed system (or on the live ISO if installing failed):</p>
<pre><code>fetch
lspci -nnk
lsusb
dmesg --level=err,warn
cat /var/log/wired-install.log   # if the installer failed: /tmp/wired-install.log on the live system</code></pre>
<p class="actions"><a class="btn" href="{GITHUB}/issues/new?template=hardware.yml">Open a hardware report</a></p></section>
<section><h2 id="drivers">Drivers in the kernel</h2><div class="prose">{fix_links(cover, ctx.anchors, "hardware/")}</div></section>
"""
    return page(ctx, "hardware/", "Hardware support", body, "hardware")


def p_known_issues(ctx: Ctx):
    data = tomllib.loads((SITE / "data/known-issues.toml").read_text())
    items = []
    for i in data["issue"]:
        link = f' · <a href="{esc(i["link"])}">details</a>' if i.get("link") else ""
        items.append(f"""<article class="issue" id="{slugify(i['title'])}">
<h2>{esc(i['title'])}</h2>
<p class="meta"><span class="tag">{esc(i['area'])}</span> since {esc(i['since'])}{link}</p>
<div class="prose">{render_md(i['body'])}</div>
{('<div class="prose workaround"><p class="callout-title">Workaround</p>' + render_md(i['workaround']) + '</div>') if i.get('workaround') else ''}
</article>""")
    body = f"""
<header class="page-head"><h1>Known issues</h1>
<p>Problems in the current release that are known and not fixed yet. Read this before installing. Fixed issues move to
the <a href="@@/releases/">release notes</a>; anything not listed here can go to the
<a href="{GITHUB}/issues">bug tracker</a>.</p></header>
<div class="issues">{''.join(items)}</div>"""
    return page(ctx, "known-issues/", "Known issues", body)


def p_releases(ctx: Ctx):
    out = []
    rows = "".join(
        f'<tr><td><a href="@@/releases/{r.slug}/">{esc(r.version)}</a></td><td>{esc(r.codename)}</td><td>{fmt_date(r.date)}</td>'
        f'<td>{"<a href=" + chr(34) + RELEASE_URL + "/" + r.version + "/wired-linux-" + r.version + ".iso" + chr(34) + ">ISO</a>" if r.iso else ""}</td></tr>'
        for r in ctx.rels)
    out.append(page(ctx, "releases/", "Releases", f"""
<header class="page-head"><h1>Releases</h1>
<p>Every version of Wired, newest first. Wired is a rolling release: an installed system always follows the newest
version with <code>w -Syu</code>, and a new major version never needs a reinstall (see the
<a href="@@/docs/support/">support policy</a>).</p></header>
<div class="table-wrap"><table><thead><tr><th>Version</th><th>Codename</th><th>Date</th><th>Download</th></tr></thead><tbody>{rows}</tbody></table></div>
<section class="box"><h2 id="codenames">Codenames</h2><div class="prose">{render_md(extract(ROOT / 'README.md', 'Versions and codenames'))}</div></section>
"""))
    for i, r in enumerate(ctx.rels):
        older = ctx.rels[i + 1] if i + 1 < len(ctx.rels) else None
        newer = ctx.rels[i - 1] if i > 0 else None
        pager = '<nav class="pager">' + (f'<a href="@@/releases/{older.slug}/">← {esc(older.name)}</a>' if older else "<span></span>") + (
            f'<a href="@@/releases/{newer.slug}/">{esc(newer.name)} →</a>' if newer else "") + "</nav>"
        notes = fix_links(render_md(r.notes), ctx.anchors, f"releases/{r.slug}/")
        out.append(page(ctx, f"releases/{r.slug}/", f"Wired Linux {r.name}", f"""
<article class="article">
<p class="crumbs"><a href="@@/releases/">Releases</a></p>
<h1>Wired Linux {esc(r.name)}</h1>
<p class="meta">{('Released ' + fmt_date(r.date, True)) if r.date else 'Release date not recorded'}
{(' · <a href="' + RELEASE_URL + '/' + r.version + '/wired-linux-' + r.version + '.iso">ISO</a>') if r.iso else ''}
{(' · <a href="' + GITHUB + '/releases/tag/' + r.tag + '">tag ' + r.tag + '</a>') if r.tag else ''}</p>
<div class="prose">{notes}</div>
{pager}
</article>""", desc=f"Release notes for Wired Linux {r.name}."))
    return out


def p_roadmap(ctx: Ctx):
    lines, secs = split_sections((ROOT / "ROADMAP.md").read_text())
    intro = "\n".join(lines[secs[0].start + 1:secs[1].start]).strip() if len(secs) > 1 else ""
    blocks = []
    for s in secs:
        if s.level != 2:
            continue
        text = "\n".join(lines[s.start + 1:s.end])
        done = len(re.findall(r"^\s*- \[x\]", text, re.M))
        total = done + len(re.findall(r"^\s*- \[ \]", text, re.M))
        bar = (f'<div class="progress" role="img" aria-label="{done} of {total} done"><span style="width:{100 * done // total}%"></span></div>'
               f'<p class="progress-label">{done} / {total}</p>') if total else ""
        state = "done" if total and done == total else ("open" if total else "")
        blocks.append(f'<section class="milestone {state}" id="{slugify(s.title)}"><div class="ms-head"><h2>{esc(s.title)}</h2>{bar}</div>'
                      f'<div class="prose">{fix_links(render_md(text), ctx.anchors, "roadmap/")}</div></section>')
    body = f"""<header class="page-head"><h1>Roadmap</h1><div class="prose">{render_md(intro)}</div>
<p class="hint">From <a href="{GITHUB}/blob/main/ROADMAP.md">ROADMAP.md</a>, rebuilt with every change.</p></header>
<div class="milestones">{''.join(blocks)}</div>"""
    return page(ctx, "roadmap/", "Roadmap", body)


def p_security(ctx: Ctx):
    kernel = next((r["v"] for r in ctx.pk.rows if r["n"] == "linux-wired"), "")
    base = next((r["v"] for r in ctx.pk.rows if r["n"] == "wired-base"), "")
    sec = render_md(extract(ROOT / "SUPPORT.md", "Security"))
    kpol = render_md(extract(ROOT / "SUPPORT.md", "The kernel"))
    body = f"""
<header class="page-head"><h1>Security</h1>
<p>How Wired handles security fixes, how to report a problem, and how to check that what you downloaded is Wired's.</p></header>
<div class="cols">
<div class="col-main prose">
<h2 id="policy">Policy</h2>{sec}
<h2 id="kernel">Kernel updates</h2>{kpol}
<h2 id="signing-keys">Signing keys</h2>
<p>One RSA key signs both the Wired package repository and every ISO's <code>SHA256SUMS</code>. Its public half is in
the repository (<a href="{GITHUB}/blob/main/repo/wired-repo.pub.pem">repo/wired-repo.pub.pem</a>), on the release server
(<a href="{RELEASE_URL}/wired.pub.pem">wired.pub.pem</a>) and in <code>wired-base</code> on every installed system.</p>
<div class="table-wrap"><table><tbody>
<tr><th>Owner</th><td>Wired Linux &lt;repo@lainiwakura.cc&gt;</td></tr>
<tr><th>SHA-256 (DER)</th><td><code class="hash">{key_fingerprint()}</code></td></tr></tbody></table></div>
<p>Compare it with <code>openssl pkey -pubin -in wired.pub.pem -outform DER | sha256sum</code>.</p>
</div>
<aside class="col-side">
<section class="box"><h2>Report a vulnerability</h2><p>For problems in Wired itself (<code>w</code>, the installers,
<code>wired-base</code>, the build or the repository signing), report privately rather than in a public issue.</p>
<p class="actions"><a class="btn" href="{GITHUB}/security/advisories/new">Report privately</a></p>
<p>Problems in Arch's packages go to <a href="https://security.archlinux.org">Arch Linux's security team</a>.</p></section>
<section class="box"><h2>Current versions</h2><dl class="kv">
{f'<dt>linux-wired</dt><dd>{esc(kernel)}</dd>' if kernel else ''}{f'<dt>wired-base</dt><dd>{esc(base)}</dd>' if base else ''}</dl>
<p><a href="{GITHUB}/security/advisories">Published advisories</a></p></section>
</aside></div>"""
    return page(ctx, "security/", "Security", body)


def p_about(ctx: Ctx):
    credits_md = re.sub(r"^## ", "### ", extract(ROOT / "CREDITS.md", None), flags=re.M)
    credits_ = fix_links(render_md(credits_md), {}, "about/")
    body = f"""
<header class="page-head"><h1>About Wired</h1></header>
<div class="prose about">
<p class="lede">Wired Linux is a small, independent distribution made by one person, <a href="https://github.com/Aeternusdev">Aeternus</a>.
It started in December 2026 as an experiment with a kernel built from mainline sources and grew into a distro,
first on Void Linux's base and, since 2.0, on Arch Linux's: Wired adds its own kernel, installers, package
manager front-end and recovery tools, and takes everything else from Arch without changes.</p>
<h2 id="goals">What it's for</h2>
<ul>
<li><strong>Keeping itself alive.</strong> An installed system updates in place, keeps the previous kernel
bootable and, on Btrfs, snapshots itself before every upgrade. 2.0, the move from Void to Arch, is the one
major version that needs a reinstall.</li>
<li><strong>Feeling at home.</strong> Pick your desktop in the installer, or none at all; nothing is forced on you.</li>
<li><strong>Being tested without anyone at the keyboard.</strong> <code>test/run.sh</code> installs and boots Wired in
a VM, for any desktop, firmware and disk layout. It runs by hand for now, not on every push.</li>
</ul>
<h2 id="name">The name</h2>
<p>The Wired is the network in <em>Serial Experiments Lain</em>. Every major version takes its codename from one of the
series' thirteen layers: 1.x is <em>Weird</em>, 2.x is <em>Girls</em>. See the <a href="@@/releases/#codenames">full list</a>.</p>
<h2 id="logo">The mark</h2>
<p class="marks"><span class="mark-tile dark">{MARK}</span><span class="mark-tile light">{MARK}</span></p>
<p>The W mark and the wordmark are in <a href="{GITHUB}/tree/main/design/logo">design/logo</a>, generated with the
palette from <code>design/tokens.toml</code> that also colours the installers, the console and the boot menus.</p>
<h2 id="credits">Credits</h2>
{credits_}
<h2 id="license">License</h2>
<p>Wired Linux's own code is under the <a href="{GITHUB}/blob/main/LICENSE">MIT license</a>. The packages it builds and
installs keep their own licenses: Linux is GPL-2.0, and Arch's packages keep theirs.</p>
</div>"""
    return page(ctx, "about/", "About", body)


SHOTS = [("installer-welcome", "The graphical installer's welcome screen"),
         ("installer-disk", "Disk: a picture of the partitions before anything is written"),
         ("installer-desktop", "Desktop: five to pick from, plus Steam"),
         ("installer-security", "Security: LUKS2 encryption and Btrfs snapshots"),
         ("installer-done", "Done in about five minutes"),
         ("gnome-fetch", "GNOME on Wired Linux, with fetch in a terminal")]


def p_screenshots(ctx: Ctx):
    figs = "".join(f'<figure><a href="@@/static/screenshots/{n}.png"><img src="@@/static/screenshots/{n}.png" alt="{esc(c)}" loading="lazy"></a>'
                   f'<figcaption>{esc(c)}</figcaption></figure>' for n, c in SHOTS)
    return page(ctx, "screenshots/", "Screenshots", f"""
<header class="page-head"><h1>Screenshots</h1><p>Wired Linux {esc(ctx.os['VERSION'])} in QEMU, installed with the graphical installer.</p></header>
<div class="gallery">{figs}</div>""", wide=True)


def p_404(ctx: Ctx):
    return page(ctx, "404.html", "Not found", """
<div class="notfound"><p class="eyebrow">404</p><h1>No such page in the Wired.</h1>
<p>It may have moved. Try the <a href="@@/docs/">documentation</a>, the <a href="@@/packages/">package search</a>
or the <a href="@@/">home page</a>.</p></div>""")


# --------------------------------------------------------------------------------- main ---

def relativize(path: str, doc: str, base: str) -> str:
    if path == "404.html":  # served at any URL: links have to be absolute
        return doc.replace("@@/", base)
    depth = 0 if path.endswith(".html") and "/" not in path else path.rstrip("/").count("/") + (1 if path.endswith("/") else 0)
    prefix = "../" * depth if depth else "./"
    return doc.replace("@@/", prefix)


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--out", default=str(ROOT / "out/site"))
    ap.add_argument("--url", default=None, help="the site's public URL, for the feed and links (default: HOME_URL)")
    ap.add_argument("--offline", action="store_true", help="fetch nothing")
    ap.add_argument("--wired-db", help="a local wired.db for Wired's repository (e.g. out/arch/x86_64/wired.db)")
    args = ap.parse_args()

    osr = os_release()
    url = args.url or osr.get("HOME_URL", "https://lainiwakura.cc/wired")
    rels = releases()
    rel = latest(args, rels)
    if rel.get("version") and not rel.get("codename"):
        rel["codename"] = codename(rel["version"])
    for r in rels:  # the release server knows which ISOs exist
        if r.version == rel["version"] and rel.get("live"):
            r.iso = True
            r.date = r.date or rel.get("date")
    pk = load_packages(args, rel)
    built = dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%d %H:%M UTC")
    ctx = Ctx(url=url, rel=rel, rels=rels, posts=news_posts(rels), pk=pk, os=osr, built=built)

    out = Path(args.out)
    if out.exists():
        shutil.rmtree(out)
    out.mkdir(parents=True)

    docs, _ = render_docs(ctx)  # first: it collects the anchors other pages link to
    pages = [p_home(ctx), *p_news(ctx), p_download(ctx), *p_packages(ctx), p_hardware(ctx),
             p_known_issues(ctx), *p_releases(ctx), p_roadmap(ctx), p_security(ctx), p_about(ctx),
             p_screenshots(ctx), p_404(ctx)]
    pages += docs
    for path, doc in pages:
        dest = out / path if path.endswith(".html") else out / path / "index.html"
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_text(relativize(path, doc, urlparse(url).path.rstrip("/") + "/"))
    p, x = feed(ctx)
    (out / p).write_text(x)

    static = out / "static"
    shutil.copytree(SITE / "static", static)
    shutil.copytree(ROOT / "docs/screenshots", static / "screenshots")
    tokens = (ROOT / "design/tokens.css").read_text()
    (static / "site.css").write_text(f"/* design/tokens.css */\n{tokens}\n" + (SITE / "static/site.css").read_text())
    mermaid_js(args, static)
    write_index(ctx, out)

    base = url.rstrip("/")
    urls = [p for p, _ in pages if not p.endswith(".html")]
    (out / "sitemap.xml").write_text(
        '<?xml version="1.0" encoding="utf-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n'
        + "".join(f"<url><loc>{esc(base + '/' + u)}</loc></url>\n" for u in urls) + "</urlset>\n")
    (out / "robots.txt").write_text(f"User-agent: *\nAllow: /\nSitemap: {base}/sitemap.xml\n")
    log(f"{len(pages)} pages, {len(pk.rows):,} packages -> {out}")


if __name__ == "__main__":
    main()
