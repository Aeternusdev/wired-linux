//! w — pacman-style front-end for xbps (Wired Linux).
//!
//! `w -Syu` reads like pacman but runs xbps underneath, so packages and
//! updates come from the Void Linux repositories (plus the Wired repo).
//! `w --print <op>` shows the xbps commands instead of running them.

use std::env;
use std::io::{self, BufRead, IsTerminal};
use std::process::{Command, ExitCode, Stdio};

const VERSION: &str = env!("CARGO_PKG_VERSION");

unsafe extern "C" {
    fn geteuid() -> u32;
}

// ----------------------------------------------------------------- output ---

struct Out {
    color: bool,
}

impl Out {
    fn paint(&self, code: &str, s: &str) -> String {
        if self.color { format!("\x1b[{code}m{s}\x1b[0m") } else { s.to_string() }
    }
    fn step(&self, s: &str) {
        println!("{} {}", self.paint("1;35", "::"), self.paint("1", s));
    }
    fn error(&self, s: &str) {
        eprintln!("{} {s}", self.paint("1;31", "error:"));
    }
    fn dim(&self, s: &str) -> String {
        self.paint("2", s)
    }
}

// ------------------------------------------------------------------- args ---

#[derive(Default)]
struct Opts {
    op: Option<char>,
    flags: Vec<char>,
    targets: Vec<String>,
    noconfirm: bool,
    print_only: bool,
    root: Option<String>,
    repos: Vec<String>,
    help: bool,
    version: bool,
    color: Option<bool>,
}

impl Opts {
    fn has(&self, c: char) -> bool {
        self.flags.contains(&c)
    }
    fn count(&self, c: char) -> usize {
        self.flags.iter().filter(|&&f| f == c).count()
    }
}

fn parse(args: Vec<String>) -> Result<Opts, String> {
    let mut o = Opts::default();
    let mut it = args.into_iter();
    let mut only_targets = false;
    while let Some(a) = it.next() {
        if only_targets || a == "-" || !a.starts_with('-') {
            o.targets.push(a);
            continue;
        }
        if a == "--" {
            only_targets = true;
            continue;
        }
        if let Some(long) = a.strip_prefix("--") {
            let (name, val) = match long.split_once('=') {
                Some((n, v)) => (n, Some(v.to_string())),
                None => (long, None),
            };
            let mut value = |what: &str| -> Result<String, String> {
                val.clone().or_else(|| it.next()).ok_or(format!("option '--{what}' requires an argument"))
            };
            match name {
                "noconfirm" | "yes" => o.noconfirm = true,
                "needed" => {} // xbps never reinstalls unless forced
                "print" => o.print_only = true,
                "help" => o.help = true,
                "version" => o.version = true,
                "root" => o.root = Some(value("root")?),
                "repository" => o.repos.push(value("repository")?),
                "color" => {
                    o.color = match value("color")?.as_str() {
                        "always" => Some(true),
                        "never" => Some(false),
                        _ => None,
                    }
                }
                "sync" => set_op(&mut o, 'S')?,
                "remove" => set_op(&mut o, 'R')?,
                "query" => set_op(&mut o, 'Q')?,
                _ => return Err(format!("unrecognized option '--{name}'")),
            }
            continue;
        }
        for c in a.chars().skip(1) {
            match c {
                'S' | 'R' | 'Q' => set_op(&mut o, c)?,
                'h' => o.help = true,
                'V' => o.version = true,
                c if c.is_ascii_lowercase() => o.flags.push(c),
                c => return Err(format!("invalid option -- '{c}'")),
            }
        }
    }
    Ok(o)
}

fn set_op(o: &mut Opts, c: char) -> Result<(), String> {
    match o.op {
        Some(prev) if prev != c => Err("only one operation may be used at a time".into()),
        _ => {
            o.op = Some(c);
            Ok(())
        }
    }
}

// ------------------------------------------------------------------- xbps ---

/// One xbps invocation.
struct Step {
    title: String,
    prog: &'static str,
    args: Vec<String>,
    /// Q operations reformat xbps output into pacman's "name version".
    reformat: Option<Format>,
}

#[derive(Clone, Copy)]
enum Format {
    /// "ii nvim-0.10.4_1   Vim-fork..." -> "nvim 0.10.4_1"
    List,
    /// one pkgver per line
    Pkgver,
}

struct Ctx<'a> {
    o: &'a Opts,
}

impl Ctx<'_> {
    fn base(&self, prog: &str) -> Vec<String> {
        let mut v = Vec::new();
        if let Some(r) = &self.o.root {
            v.push("-r".into());
            v.push(r.clone());
        }
        if prog != "xbps-remove" {
            for repo in &self.o.repos {
                v.push(format!("--repository={repo}"));
            }
        }
        if self.o.noconfirm && (prog == "xbps-install" || prog == "xbps-remove") {
            v.push("-y".into());
        }
        v
    }

    fn step(&self, title: &str, prog: &'static str, extra: &[&str], targets: &[String]) -> Step {
        let mut args = self.base(prog);
        args.extend(extra.iter().map(|s| s.to_string()));
        args.extend(targets.iter().cloned());
        Step { title: title.into(), prog, args, reformat: None }
    }

    fn fmt(mut s: Step, f: Format) -> Step {
        s.reformat = Some(f);
        s
    }
}

/// Turns a pacman-style operation into xbps steps.
fn plan(o: &Opts) -> Result<(Vec<Step>, bool), String> {
    let c = Ctx { o };
    let t = &o.targets;
    let mut steps = Vec::new();
    let needs_root;

    match o.op {
        Some('S') => {
            if o.has('s') {
                needs_root = false;
                if o.has('y') {
                    steps.push(c.step("Synchronizing package databases...", "xbps-install", &["-S"], &[]));
                }
                let pattern = if t.is_empty() { vec![String::new()] } else { t.clone() };
                for p in pattern {
                    steps.push(c.step("", "xbps-query", &["-Rs"], &[p]));
                }
            } else if o.has('i') {
                needs_root = false;
                need_targets(t)?;
                for p in t {
                    steps.push(c.step(&format!("Package {p}"), "xbps-query", &["-R"], &[p.clone()]));
                }
            } else if o.has('c') {
                needs_root = true;
                steps.push(c.step("Removing old packages from cache...", "xbps-remove", &["-O"], &[]));
            } else {
                needs_root = true;
                if o.has('y') {
                    let extra: &[&str] = if o.count('y') > 1 { &["-S", "-M"] } else { &["-S"] };
                    steps.push(c.step("Synchronizing package databases...", "xbps-install", extra, &[]));
                }
                if o.has('u') {
                    // xbps must update itself before anything else; w handles it like pacman would
                    steps.push(c.step("Checking for xbps updates...", "@xbps-self", &[], &[]));
                    // Btrfs systems: a snapshot of / first, if there's anything to upgrade
                    steps.push(c.step("", "@snapshot", &[], &[]));
                    steps.push(c.step("Starting full system upgrade...", "xbps-install", &["-u"], &[]));
                }
                if !t.is_empty() {
                    let extra: &[&str] = if o.has('w') { &["-D"] } else { &[] };
                    let title = if o.has('w') { "Downloading packages..." } else { "Installing packages..." };
                    steps.push(c.step(title, "xbps-install", extra, t));
                }
                if steps.is_empty() {
                    return Err("no targets specified (use -h for help)".into());
                }
            }
        }
        Some('R') => {
            needs_root = true;
            need_targets(t)?;
            if o.has('c') {
                return Err("-Rc (cascade) isn't supported by xbps".into());
            }
            // -n: xbps already deletes unmodified config files; nothing extra to do
            let extra: &[&str] = if o.has('s') { &["-R"] } else { &[] };
            steps.push(c.step("Removing packages...", "xbps-remove", extra, t));
        }
        Some('Q') => {
            needs_root = false;
            if o.has('i') {
                need_targets(t)?;
                for p in t {
                    steps.push(c.step(&format!("Package {p}"), "xbps-query", &[], &[p.clone()]));
                }
            } else if o.has('l') {
                need_targets(t)?;
                for p in t {
                    steps.push(c.step("", "xbps-query", &["-f"], &[p.clone()]));
                }
            } else if o.has('o') {
                need_targets(t)?;
                for p in t {
                    steps.push(c.step("", "xbps-query", &["-o"], &[p.clone()]));
                }
            } else if o.has('s') {
                let pattern = if t.is_empty() { vec![String::new()] } else { t.clone() };
                for p in pattern {
                    steps.push(c.step("", "xbps-query", &["-s"], &[p]));
                }
            } else if o.has('d') && o.has('t') {
                steps.push(Ctx::fmt(c.step("", "xbps-query", &["-O"], &[]), Format::Pkgver));
            } else if o.has('e') {
                steps.push(Ctx::fmt(c.step("", "xbps-query", &["-m"], &[]), Format::Pkgver));
            } else if !t.is_empty() {
                for p in t {
                    steps.push(Ctx::fmt(c.step("", "xbps-query", &["-p", "pkgver"], &[p.clone()]), Format::Pkgver));
                }
            } else {
                steps.push(Ctx::fmt(c.step("", "xbps-query", &["-l"], &[]), Format::List));
            }
        }
        _ => return Err("no operation specified (use -h for help)".into()),
    }
    Ok((steps, needs_root))
}

fn need_targets(t: &[String]) -> Result<(), String> {
    if t.is_empty() { Err("no targets specified (use -h for help)".into()) } else { Ok(()) }
}

/// "nvim-0.10.4_1" -> ("nvim", "0.10.4_1")
fn split_pkgver(pv: &str) -> (&str, &str) {
    match pv.rfind('-') {
        Some(i) => (&pv[..i], &pv[i + 1..]),
        None => (pv, ""),
    }
}

// -------------------------------------------------------------------- run ---

fn run_step(s: &Step, o: &Opts, out: &Out) -> Result<(), i32> {
    if s.prog == "@xbps-self" {
        return update_xbps_first(o, out);
    }
    if s.prog == "@snapshot" {
        snapshot_first(o, out);
        return Ok(());
    }
    if !s.title.is_empty() {
        out.step(&s.title);
    }
    let mut cmd = Command::new(s.prog);
    cmd.args(&s.args);

    let Some(fmt) = s.reformat else {
        return match cmd.status() {
            Ok(st) if st.success() => Ok(()),
            Ok(st) => Err(st.code().unwrap_or(1)),
            Err(e) => {
                out.error(&format!("can't run {}: {e} (is xbps installed?)", s.prog));
                Err(127)
            }
        };
    };

    let output = cmd.stderr(Stdio::inherit()).output().map_err(|e| {
        out.error(&format!("can't run {}: {e} (is xbps installed?)", s.prog));
        127
    })?;
    let quiet = o.has('q');
    let text = String::from_utf8_lossy(&output.stdout);
    for line in text.lines() {
        let pv = match fmt {
            Format::List => line.split_whitespace().nth(1),
            Format::Pkgver => line.split_whitespace().next(),
        };
        let Some(pv) = pv else { continue };
        let (name, ver) = split_pkgver(pv);
        if quiet {
            println!("{name}");
        } else {
            println!("{} {}", out.paint("1", name), out.paint("1;32", ver));
        }
    }
    if output.status.success() {
        Ok(())
    } else {
        if fmt_is_single_query(s) {
            out.error(&format!("package '{}' was not found", s.args.last().cloned().unwrap_or_default()));
        }
        Err(output.status.code().unwrap_or(1))
    }
}

fn fmt_is_single_query(s: &Step) -> bool {
    s.args.iter().any(|a| a == "pkgver")
}

/// If the repo has a newer xbps, install it first (xbps refuses to update otherwise).
fn update_xbps_first(o: &Opts, out: &Out) -> Result<(), i32> {
    let mut args = Ctx { o }.base("xbps-install");
    args.retain(|a| a != "-y");
    args.extend(["-un".to_string()]);
    let Ok(dry) = Command::new("xbps-install").args(&args).stderr(Stdio::null()).output() else {
        return Ok(());
    };
    let text = String::from_utf8_lossy(&dry.stdout);
    let xbps_outdated =
        text.lines().filter_map(|l| l.split_whitespace().next()).any(|pv| split_pkgver(pv).0 == "xbps");
    if xbps_outdated {
        out.step("Updating xbps itself first...");
        let mut a = Ctx { o }.base("xbps-install");
        a.extend(["-u".to_string(), "xbps".to_string()]);
        let st = Command::new("xbps-install").args(&a).status().map_err(|_| 127)?;
        if !st.success() {
            return Err(st.code().unwrap_or(1));
        }
    }
    Ok(())
}

/// On Btrfs with Wired's layout: `wired-snapshot create --auto` before a system upgrade, only
/// when there is something to upgrade. A failed snapshot doesn't stop the upgrade.
fn snapshot_first(o: &Opts, out: &Out) {
    let tool = "/usr/bin/wired-snapshot";
    if o.root.is_some() || !std::path::Path::new(tool).exists() {
        return;
    }
    if !Command::new(tool).arg("check").status().is_ok_and(|s| s.success()) {
        return;
    }
    let mut args = Ctx { o }.base("xbps-install");
    args.retain(|a| a != "-y");
    args.extend(["-un".to_string()]);
    let pending = Command::new("xbps-install")
        .args(&args)
        .stderr(Stdio::null())
        .output()
        .map(|r| r.stdout.iter().any(|b| !b.is_ascii_whitespace()))
        .unwrap_or(false);
    if !pending {
        return;
    }
    out.step("Taking a snapshot of / (wired-snapshot)...");
    let ok = Command::new(tool).args(["create", "--auto", "before w -Syu"]).status().is_ok_and(|s| s.success());
    if !ok {
        out.error("the snapshot failed; upgrading anyway");
    }
}

fn help() {
    println!(
        "w {VERSION} — pacman-style package manager for Wired Linux (runs xbps underneath)

usage:  w <operation> [options] [targets]

sync (repositories)
  w -S  <pkg...>      install packages
  w -Sy               refresh the package databases
  w -Syu [pkg...]     refresh + upgrade the whole system (+ install pkgs)
  w -Su               upgrade without refreshing
  w -Ss [pattern]     search the repositories
  w -Si <pkg...>      show package info from the repositories
  w -Sw <pkg...>      download only
  w -Sc               remove old packages from the cache

remove
  w -R   <pkg...>     remove packages
  w -Rs  <pkg...>     ...and the dependencies nothing else needs
  w -Rns <pkg...>     same as -Rs (xbps already drops unmodified configs)
  w -Rns -            read targets from stdin, e.g.  w -Qdtq | w -Rns -

query (installed)
  w -Q  [pkg...]      list installed packages (or show their versions)
  w -Qe               explicitly installed packages
  w -Qdt              orphans (installed as deps, no longer needed)
  w -Qs [pattern]     search installed packages
  w -Qi <pkg...>      package info
  w -Ql <pkg...>      files owned by a package
  w -Qo <file...>     which package owns a file
  add q (e.g. -Qq, -Qdtq) to print names only

options
  --noconfirm         don't ask for confirmation
  --root <dir>        operate on another root (e.g. /mnt while installing)
  --repository <url>  add a repository for this run
  --print             show the xbps commands instead of running them
  --color <when>      always | never | auto"
    );
}

fn main() -> ExitCode {
    let mut o = match parse(env::args().skip(1).collect()) {
        Ok(o) => o,
        Err(e) => {
            Out { color: io::stderr().is_terminal() }.error(&e);
            return ExitCode::from(1);
        }
    };
    let out = Out { color: o.color.unwrap_or_else(|| io::stdout().is_terminal()) };

    if o.version {
        println!("w {VERSION}");
        return ExitCode::SUCCESS;
    }
    if o.help || (o.op.is_none() && o.targets.is_empty()) {
        help();
        return ExitCode::SUCCESS;
    }

    // "-" as a target: read more targets from stdin (w -Qdtq | w -Rns -)
    if o.targets.iter().any(|t| t == "-") {
        o.targets.retain(|t| t != "-");
        for line in io::stdin().lock().lines().map_while(Result::ok) {
            o.targets.extend(line.split_whitespace().map(String::from));
        }
        // stdin was a pipe, so xbps can't ask anything
        o.noconfirm = true;
    }

    let (steps, needs_root) = match plan(&o) {
        Ok(p) => p,
        Err(e) => {
            out.error(&e);
            return ExitCode::from(1);
        }
    };

    if o.print_only {
        for s in &steps {
            if s.prog == "@snapshot" {
                println!("{}", out.dim("# on Btrfs, if there are updates: wired-snapshot create --auto"));
            } else if s.prog == "@xbps-self" {
                println!("{}", out.dim("# if a newer xbps exists: xbps-install -u xbps"));
            } else {
                println!("{} {}", s.prog, s.args.join(" "));
            }
        }
        return ExitCode::SUCCESS;
    }

    if needs_root && unsafe { geteuid() } != 0 {
        out.error("you cannot perform this operation unless you are root.");
        return ExitCode::from(1);
    }

    for s in &steps {
        if let Err(code) = run_step(s, &o, &out) {
            return ExitCode::from(code.clamp(1, 255) as u8);
        }
    }
    ExitCode::SUCCESS
}
