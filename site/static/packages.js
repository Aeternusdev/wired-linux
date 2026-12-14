// Package search and package pages. Data: packages/data/index.json (name, version, repo,
// description for every package) and packages/data/<first letter>.json (the details).
(() => {
  "use strict";
  const ROOT = document.documentElement.dataset.root || "./";
  const DATA = ROOT + "packages/data/";
  const LABEL = { wired: "wired", core: "core", extra: "extra", multilib: "multilib" };
  const PER_PAGE = 50;
  const $ = (id) => document.getElementById(id);
  const esc = (s) => String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
  const badge = (r) => `<span class="repo repo-${esc(r)}">${esc(LABEL[r] || r)}</span>`;
  const link = (n) => `<a href="${ROOT}packages/view/?name=${encodeURIComponent(n)}">${esc(n)}</a>`;
  const getJSON = (u) => fetch(u).then((r) => { if (!r.ok) throw new Error(r.status); return r.json(); });

  function size(n) {
    if (!n) return "";
    const u = ["B", "KiB", "MiB", "GiB"];
    let i = 0;
    while (n >= 1024 && i < u.length - 1) { n /= 1024; i++; }
    return i ? `${n.toFixed(1)} ${u[i]}` : `${n} B`;
  }

  // -------------------------------------------------------------------- search page
  async function search() {
    const q = $("pkg-q"), repo = $("pkg-repo"), rows = $("pkg-rows"), count = $("pkg-count"), pager = $("pkg-pager");
    const params = new URLSearchParams(location.search);
    q.value = params.get("q") || "";
    repo.value = params.get("repo") || "";
    let page = Math.max(1, parseInt(params.get("page") || "1", 10));
    let index;
    try {
      index = await getJSON(DATA + "index.json");
    } catch (e) {
      count.textContent = "The package index couldn't be loaded.";
      return;
    }
    const all = index.rows.map(([n, v, r, d]) => ({ n, v, r, d, ln: n.toLowerCase(), ld: d.toLowerCase() }));
    const missing = Object.entries(index.sources).filter(([, s]) => s !== "live").map(([r]) => LABEL[r] || r);

    function rank(p, terms) {
      let score = 0;
      for (const t of terms) {
        if (p.ln === t) score += 100;
        else if (p.ln.startsWith(t)) score += 40;
        else if (p.ln.includes(t)) score += 20;
        else if (p.ld.includes(t)) score += 5;
        else return -1;
      }
      return score + (p.r === "wired" ? 3 : 0);
    }

    function run(push) {
      const terms = q.value.trim().toLowerCase().split(/\s+/).filter(Boolean);
      let res = all.filter((p) => !repo.value || p.r === repo.value);
      if (terms.length) {
        res = res.map((p) => [rank(p, terms), p]).filter(([s]) => s >= 0)
          .sort((a, b) => b[0] - a[0] || a[1].n.localeCompare(b[1].n)).map(([, p]) => p);
      }
      const pages = Math.max(1, Math.ceil(res.length / PER_PAGE));
      page = Math.min(page, pages);
      const shown = res.slice((page - 1) * PER_PAGE, page * PER_PAGE);
      rows.innerHTML = shown.map((p) =>
        `<tr><td>${link(p.n)}</td><td>${esc(p.v)}</td><td>${badge(p.r)}</td><td>${esc(p.d)}</td></tr>`).join("") ||
        `<tr><td colspan="4">No packages match. Try fewer words, or another repository.</td></tr>`;
      count.textContent = `${res.length.toLocaleString("en")} package${res.length === 1 ? "" : "s"}` +
        (terms.length ? ` matching “${q.value.trim()}”` : "") +
        (pages > 1 ? `, page ${page} of ${pages}` : "") +
        (missing.length ? `. Not loaded in this build: ${missing.join(", ")}.` : ".");
      pager.innerHTML = pages > 1
        ? `<button type="button" data-p="${page - 1}" ${page === 1 ? "disabled" : ""}>← Previous</button>` +
          `<button type="button" data-p="${page + 1}" ${page === pages ? "disabled" : ""}>Next →</button>`
        : "";
      const u = new URLSearchParams();
      if (q.value.trim()) u.set("q", q.value.trim());
      if (repo.value) u.set("repo", repo.value);
      if (page > 1) u.set("page", page);
      const url = location.pathname + (u.toString() ? "?" + u : "");
      history[push ? "pushState" : "replaceState"](null, "", url);
    }

    let timer;
    q.addEventListener("input", () => { clearTimeout(timer); timer = setTimeout(() => { page = 1; run(false); }, 120); });
    repo.addEventListener("change", () => { page = 1; run(false); });
    pager.addEventListener("click", (e) => {
      const b = e.target.closest("button[data-p]");
      if (!b || b.disabled) return;
      page = +b.dataset.p;
      run(true);
      window.scrollTo({ top: $("pkg-app").offsetTop - 10 });
    });
    window.addEventListener("popstate", () => location.reload());
    run(false);
  }

  // -------------------------------------------------------------------- package page
  async function view() {
    const name = new URLSearchParams(location.search).get("name") || "";
    const body = $("pv-body");
    $("pv-name").textContent = name || "Package";
    document.title = `${name} · Packages · Wired Linux`;
    if (!name) { body.innerHTML = `<p>No package given. <a href="${ROOT}packages/">Search packages</a>.</p>`; return; }
    const shard = /^[a-z0-9]/i.test(name) ? name[0].toLowerCase() : "_";
    let entries;
    try {
      entries = (await getJSON(`${DATA}${shard}.json`))[name];
    } catch (e) { entries = null; }
    if (!entries) {
      body.innerHTML = `<p>No package called <code>${esc(name)}</code> in the index. ` +
        `<a href="${ROOT}packages/?q=${encodeURIComponent(name)}">Search for it</a>.</p>`;
      return;
    }
    const p = entries[0];
    $("pv-desc").textContent = p.d || "";
    const depName = (d) => d.replace(/[<>=].*$/, "");
    const list = (arr, linked) => `<ul class="deps">${arr.map((d) => `<li>${linked ? link(depName(d)) + `<span class="ver">${esc(d.slice(depName(d).length))}</span>` : esc(d)}</li>`).join("")}</ul>`;
    // split packages (linux-firmware-intel...) live in their base's packaging repo
    const base = p.base || p.n;
    const source = p.r === "wired"
      ? `https://github.com/Aeternusdev/wired-linux/tree/main/packages/${encodeURIComponent(base)}`
      : `https://gitlab.archlinux.org/archlinux/packaging/packages/${encodeURIComponent(base)}`;
    const arch = p.r === "wired" ? "" : `https://archlinux.org/packages/${encodeURIComponent(p.r)}/x86_64/${encodeURIComponent(p.n)}/`;
    const rows = [
      ["Version", `<code>${esc(p.v)}</code>`],
      ["Repository", badge(p.r)],
      ["Homepage", p.url ? `<a href="${esc(p.url)}">${esc(p.url)}</a>` : ""],
      ["License", esc(p.lic)],
      ["Maintainer", esc((p.mnt || "").replace(/<.*>/, "").trim())],
      ["Installed size", size(p.isz)],
      ["Download size", size(p.dsz)],
      ["Built", esc(p.bd)],
      ["Source", `<a href="${source}">${p.r === "wired" ? "wired-linux" : "Arch packaging"}</a>`],
      ["Arch Linux", arch ? `<a href="${arch}">archlinux.org</a>` : ""],
      ["Depends on", p.dep && p.dep.length ? list(p.dep, true) : "nothing"],
      ["Provides", p.prov ? list(p.prov) : ""],
      ["Conflicts with", p.conf ? list(p.conf) : ""],
      ["Replaces", p.repl ? list(p.repl) : ""],
    ].filter(([, v]) => v);
    const also = entries.slice(1).map((e) => `${badge(e.r)} ${esc(e.v)}`).join(" ");
    body.innerHTML =
      `<pre class="install-cmd"><code>w -S ${esc(p.n)}</code></pre>` +
      `<dl class="kv">${rows.map(([k, v]) => `<dt>${k}</dt><dd>${v}</dd>`).join("")}</dl>` +
      (also ? `<p class="hint">Also in: ${also}</p>` : "") +
      (p.r !== "wired" ? `<p class="hint">This package comes unchanged from Arch Linux. Report problems with it to <a href="${source}/-/issues">Arch's packaging</a>.</p>` : "");
  }

  if ($("pkg-app")) search();
  if ($("pkg-view")) view();
})();
