(() => {
  "use strict";
  if (!window.mermaid) return;
  const blocks = document.querySelectorAll("pre > code.language-mermaid");
  if (!blocks.length) return;
  for (const code of blocks) {
    const pre = code.parentElement;
    const div = document.createElement("div");
    div.className = "mermaid";
    div.textContent = code.textContent;
    pre.replaceWith(div);
  }
  const css = getComputedStyle(document.documentElement);
  const v = (name) => css.getPropertyValue(name).trim();
  const dark = matchMedia("(prefers-color-scheme: dark)").matches;
  window.mermaid.initialize({
    startOnLoad: false,
    securityLevel: "strict",
    theme: "base",
    fontFamily: v("--sans"),
    themeVariables: {
      darkMode: dark,
      fontFamily: v("--sans"),
      background: v("--bg"),
      primaryColor: v("--card"),
      primaryTextColor: v("--text"),
      primaryBorderColor: v("--rule"),
      secondaryColor: v("--card"),
      tertiaryColor: v("--bg"),
      lineColor: v("--muted"),
      textColor: v("--text"),
      clusterBkg: v("--bg"),
      clusterBorder: v("--rule"),
      noteBkgColor: v("--card"),
      noteTextColor: v("--text"),
      noteBorderColor: v("--accent"),
      actorBkg: v("--card"),
      actorBorder: v("--rule"),
      actorTextColor: v("--text"),
      signalColor: v("--text"),
      signalTextColor: v("--text"),
    },
  });
  window.mermaid.run({ querySelector: ".mermaid" });
})();
