# The Wired Linux website

`site/build.py` turns this repository into a static website: no server, no database, no
JavaScript framework. Everything a page says comes from a file that already exists, so the
site can't drift from the project.

```sh
sudo apt install python3-markdown-it zstd     # or: pip install markdown-it-py
python3 site/build.py                         # -> out/site/
python3 -m http.server -d out/site 8000       # http://localhost:8000
```

`--offline` builds without fetching anything; `--repodata FILE` indexes a local
`x86_64-repodata` for Wired's repository (e.g. `~/wired/repo/x86_64/x86_64-repodata`) instead
of downloading it; `--url` sets the public URL used by the feed, the sitemap and canonical links
(default: `HOME_URL` from `overlay/etc/os-release`). Every link inside the site is relative, so
the output works at a domain's root, under a path like `/wired/`, or opened from disk.

The README's ```` ```mermaid ```` diagrams are drawn in the browser by mermaid.js, which the build
downloads (a pinned version, `MERMAID_URL` in `build.py`) into `static/` and loads only on the
pages that have one. With `--offline` they stay as code blocks.

## Where each page comes from

| Page | Source |
|---|---|
| Home | the latest news, the current release, recent package updates |
| News, `news/feed.xml` | `site/content/news/*.md`, plus one post per tagged release |
| Download | `iso/latest.json` on the release server, README sections, the repository key |
| Docs | sections of `README.md`, `SUPPORT.md` and `docs/manual-install.md` (the `DOCS` list in `build.py`) |
| Packages | the pacman databases of Wired's repository and Arch's `core`, `extra` and `multilib`, searched in the browser |
| Hardware | `site/data/hardware.toml` and README's *Hardware support* |
| Known issues | `site/data/known-issues.toml` |
| Releases | `CHANGELOG.md`, dates from the git tags and `site/data/releases.toml` |
| Roadmap | `ROADMAP.md` |
| Security | `SUPPORT.md` and `repo/wired-repo.pub.pem` |
| About | `CREDITS.md`, the codenames, the mark |

Colours come from `design/tokens.css`; fonts are Overpass and Iosevka (SIL OFL), self-hosted in
`site/static/fonts/`.

## Day to day

- **A release:** nothing to do. The tag triggers a rebuild, and the download page picks up the
  new `latest.json`. Write the release notes in `CHANGELOG.md` as usual.
- **News:** add `site/content/news/YYYY-MM-DD-slug.md` with a TOML header:

  ```md
  ---
  title = "Manual step needed for KDE Plasma"
  date = 2026-12-20
  ---
  Text in Markdown. Link to other pages with @@/, e.g. [the docs](@@/docs/).
  ```

  Anything that needs a manual step during an upgrade goes here (and in the feed) before the
  update is published.
- **A known issue:** add an `[[issue]]` to `site/data/known-issues.toml`; delete it when the fix
  ships.
- **A hardware report:** add a `[[machine]]` to `site/data/hardware.toml`.
- **A README heading renamed:** the build stops and says which entry of `DOCS` in `build.py`
  to update.

## Publishing

`.github/workflows/site.yml` builds the site on changes, on release tags and every day (so the
package index follows Arch), and publishes it to Cloudflare Pages when the
`CLOUDFLARE_API_TOKEN` and `CLOUDFLARE_ACCOUNT_ID` secrets are set. The workflow's header lists
the settings.
