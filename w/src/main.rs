use std::env;
use std::fs;
use std::io::{self, IsTerminal, Write};
use std::process::{Command, ExitCode, Stdio};
use std::time::SystemTime;

unsafe extern "C" {
    fn geteuid() -> u32;
}

const WATCH: &[&str] =
    &["linux-wired", "systemd", "glibc", "mesa", "vulkan-radeon", "vulkan-intel", "nvidia-utils"];
const ARCH_NEWS: &str = "https://archlinux.org/feeds/news/";
const WIRED_NEWS: &str = "https://wired.lainiwakura.cc/news/feed.xml";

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
}

#[derive(Default)]
struct Pacman {
    sync: bool,
    remove: bool,
    query: bool,
    upgrade: bool,
    database: bool,
    deptest: bool,
    files: bool,
    refresh: bool,
    sysupgrade: bool,
    root: bool,
    noconfirm: bool,
    short: Vec<char>,
    targets: Vec<String>,
}

impl Pacman {
    fn parse(args: &[String]) -> Self {
        let mut p = Self::default();
        let mut only_targets = false;
        let mut it = args.iter();
        while let Some(a) = it.next() {
            if only_targets {
                p.targets.push(a.clone());
                continue;
            }
            if a == "--" {
                only_targets = true;
                continue;
            }
            if let Some(long) = a.strip_prefix("--") {
                let name = long.split_once('=').map_or(long, |(n, _)| n);
                match name {
                    "sync" => p.sync = true,
                    "remove" => p.remove = true,
                    "query" => p.query = true,
                    "upgrade" => p.upgrade = true,
                    "database" => p.database = true,
                    "deptest" => p.deptest = true,
                    "files" => p.files = true,
                    "refresh" => p.refresh = true,
                    "sysupgrade" => p.sysupgrade = true,
                    "root" | "sysroot" => p.root = true,
                    "noconfirm" => p.noconfirm = true,
                    "confirm" => p.noconfirm = false,
                    _ => {}
                }
                if !long.contains('=') && takes_value(name) {
                    it.next();
                }
                continue;
            }
            if let Some(short) = a.strip_prefix('-') {
                let mut chars = short.chars().peekable();
                while let Some(c) = chars.next() {
                    match c {
                        'S' => p.sync = true,
                        'R' => p.remove = true,
                        'Q' => p.query = true,
                        'U' => p.upgrade = true,
                        'D' => p.database = true,
                        'T' => p.deptest = true,
                        'F' => p.files = true,
                        'y' => p.refresh = true,
                        'u' => p.sysupgrade = true,
                        'r' => p.root = true,
                        _ => {}
                    }
                    p.short.push(c);
                    if matches!(c, 'b' | 'r') && chars.peek().is_none() {
                        it.next();
                    }
                }
                continue;
            }
            p.targets.push(a.clone());
        }
        p
    }

    fn has(&self, c: char) -> bool {
        self.short.contains(&c)
    }

    fn count(&self, c: char) -> usize {
        self.short.iter().filter(|&&x| x == c).count()
    }

    fn needs_root(&self) -> bool {
        if self.query || self.deptest {
            return false;
        }
        if self.remove || self.upgrade || self.database {
            return true;
        }
        if self.sync {
            return !(self.has('s') || self.has('i') || self.has('g') || self.has('l') || self.has('p'));
        }
        if self.files {
            return self.refresh;
        }
        false
    }

    fn partial_upgrade(&self) -> bool {
        self.sync && self.refresh && !self.sysupgrade && !self.targets.is_empty()
    }

    fn keyrings_first(&self) -> bool {
        self.sync && self.sysupgrade && self.refresh && !self.root
    }

    fn cache_clean(&self) -> bool {
        self.sync && self.count('c') == 1 && self.targets.is_empty()
    }

    fn reboot_notice(&self) -> bool {
        !self.root && !self.query && (self.sync || self.upgrade)
    }

    fn snapshot_hint(&self) -> bool {
        !self.root && !self.query && !self.deptest
    }

    fn upgrade_check(&self) -> bool {
        self.sync && self.sysupgrade && !self.root
    }
}

fn takes_value(long: &str) -> bool {
    matches!(
        long,
        "arch"
            | "ask"
            | "assume-installed"
            | "cachedir"
            | "color"
            | "config"
            | "dbpath"
            | "gpgdir"
            | "hookdir"
            | "ignore"
            | "ignoregroup"
            | "input"
            | "logfile"
            | "overwrite"
            | "print-format"
            | "root"
            | "sandboxuser"
            | "sysroot"
    )
}

fn pacman_cmd(sudo: bool) -> Command {
    if sudo {
        let mut c = Command::new("sudo");
        c.arg("pacman");
        c
    } else {
        Command::new("pacman")
    }
}

fn prefix(sudo: bool) -> &'static str {
    if sudo { "sudo " } else { "" }
}

fn run(mut cmd: Command, prog: &str, out: &Out) -> (ExitCode, bool) {
    match cmd.status() {
        Ok(st) => {
            let ok = st.success();
            (ExitCode::from(u8::try_from(st.code().unwrap_or(1)).unwrap_or(1)), ok)
        }
        Err(e) => {
            out.error(&format!("can't run {prog}: {e}"));
            (ExitCode::from(127), false)
        }
    }
}

fn keyrings(sudo: bool, out: &Out) -> Result<(), ExitCode> {
    out.step("Refreshing the package databases...");
    let mut refresh = pacman_cmd(sudo);
    refresh.arg("-Sy");
    let (code, ok) = run(refresh, "pacman", out);
    if !ok {
        return Err(code);
    }

    let mut query = pacman_cmd(sudo);
    query.args(["-Qu", "archlinux-keyring", "wired-keyring"]).stderr(Stdio::null());
    let names: Vec<String> = match query.output() {
        Ok(o) => String::from_utf8_lossy(&o.stdout)
            .lines()
            .filter_map(|l| l.split_whitespace().next())
            .filter(|n| matches!(*n, "archlinux-keyring" | "wired-keyring"))
            .map(str::to_string)
            .collect(),
        Err(_) => return Ok(()),
    };
    if names.is_empty() {
        return Ok(());
    }

    out.step(&format!("Updating the keyrings first: {}", names.join(" ")));
    let mut cmd = pacman_cmd(sudo);
    cmd.args(["-S", "--needed"]).args(&names);
    let (code, ok) = run(cmd, "pacman", out);
    if ok { Ok(()) } else { Err(code) }
}

fn cache_clean(sudo: bool, print_only: bool, out: &Out) -> ExitCode {
    if print_only {
        println!("{}paccache -rk2", prefix(sudo));
        return ExitCode::SUCCESS;
    }
    let mut cmd = if sudo {
        let mut c = Command::new("sudo");
        c.arg("paccache");
        c
    } else {
        Command::new("paccache")
    };
    cmd.arg("-rk2");
    match cmd.status() {
        Ok(st) => ExitCode::from(u8::try_from(st.code().unwrap_or(1)).unwrap_or(1)),
        Err(e) => {
            out.error(&format!("can't run paccache: {e} (install pacman-contrib)"));
            ExitCode::from(127)
        }
    }
}

fn pacnew_files() -> Vec<String> {
    let Ok(o) = Command::new("find").args(["/etc", "-name", "*.pacnew"]).output() else {
        return Vec::new();
    };
    String::from_utf8_lossy(&o.stdout).lines().map(str::to_string).collect()
}

fn have(prog: &str) -> bool {
    Command::new("sh")
        .args(["-c", &format!("command -v {prog}")])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn pacnew(out: &Out) -> ExitCode {
    let files = pacnew_files();
    if files.is_empty() {
        println!("no .pacnew files");
        return ExitCode::SUCCESS;
    }
    if have("pacdiff") {
        let sudo = unsafe { geteuid() } != 0;
        let cmd = if sudo {
            let mut c = Command::new("sudo");
            c.arg("pacdiff");
            c
        } else {
            Command::new("pacdiff")
        };
        return run(cmd, "pacdiff", out).0;
    }
    for f in &files {
        println!("{f}");
    }
    out.error("pacdiff isn't installed (pacman-contrib)");
    ExitCode::from(127)
}

fn versions() -> Vec<(String, String)> {
    let mut cmd = Command::new("pacman");
    cmd.arg("-Q").args(WATCH);
    let Ok(o) = cmd.output() else {
        return Vec::new();
    };
    String::from_utf8_lossy(&o.stdout)
        .lines()
        .filter_map(|l| {
            let mut it = l.split_whitespace();
            Some((it.next()?.to_string(), it.next()?.to_string()))
        })
        .collect()
}

fn changed(before: &[(String, String)], after: &[(String, String)]) -> Vec<String> {
    after
        .iter()
        .filter(|(n, v)| before.iter().any(|(bn, bv)| bn == n && bv != v))
        .map(|(n, _)| n.clone())
        .collect()
}

fn reboot_notice(before: &[(String, String)], out: &Out) {
    let list = changed(before, &versions());
    if !list.is_empty() {
        out.step(&format!("Reboot to use the new {}", list.join(", ")));
    }
}

fn latest_auto() -> Option<String> {
    fn list(sudo: bool) -> Option<String> {
        let mut cmd = if sudo {
            let mut c = Command::new("sudo");
            c.args(["-n", "wired-snapshot", "list"]);
            c
        } else {
            let mut c = Command::new("wired-snapshot");
            c.arg("list");
            c
        };
        let o = cmd.stderr(Stdio::null()).output().ok()?;
        if !o.status.success() {
            return None;
        }
        String::from_utf8_lossy(&o.stdout)
            .lines()
            .filter(|l| l.contains("(auto)"))
            .last()
            .and_then(|l| l.split_whitespace().next())
            .map(str::to_string)
    }
    list(false).or_else(|| if unsafe { geteuid() } != 0 { list(true) } else { None })
}

fn snapshot_report(before: Option<String>, ok: bool, out: &Out) {
    let Some(now) = latest_auto() else {
        return;
    };
    if ok {
        if before.is_some() && before.as_deref() != Some(now.as_str()) {
            out.step(&format!("Snapshot before the transaction: {now}"));
        }
        return;
    }
    if before.as_deref() == Some(now.as_str()) {
        return;
    }
    out.step(&format!("The transaction failed; the newest snapshot is {now}"));
    println!("  roll back with: w rollback {now}");
}

fn stdout(cmd: &mut Command) -> Option<String> {
    let o = cmd.stderr(Stdio::null()).output().ok()?;
    Some(String::from_utf8_lossy(&o.stdout).to_string())
}

fn short(list: &[String]) -> String {
    let mut s = list.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
    if list.len() > 3 {
        s.push_str(", ...");
    }
    s
}

fn installed_version(name: &str) -> Option<String> {
    let o = Command::new("pacman").args(["-Q", name]).stderr(Stdio::null()).output().ok()?;
    if !o.status.success() {
        return None;
    }
    String::from_utf8_lossy(&o.stdout).split_whitespace().nth(1).map(str::to_string)
}

fn days_old(path: &str) -> Option<u64> {
    let m = fs::metadata(path).ok()?.modified().ok()?;
    SystemTime::now().duration_since(m).ok().map(|d| d.as_secs() / 86400)
}

fn esp_mount() -> String {
    fs::read_to_string("/etc/wired-boot.conf")
        .ok()
        .and_then(|t| {
            t.lines()
                .find_map(|l| l.strip_prefix("ESP=").map(|v| v.trim().to_string()))
        })
        .unwrap_or("/boot".to_string())
}

fn repo_servers() -> Vec<String> {
    let Ok(t) = fs::read_to_string("/etc/pacman.d/wired-mirrorlist") else {
        return Vec::new();
    };
    t.lines()
        .filter_map(|l| l.trim().strip_prefix("Server"))
        .filter_map(|l| l.trim().strip_prefix('='))
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect()
}

fn expand(url: &str) -> String {
    url.replace("$arch", env::consts::ARCH).replace("$repo", "wired")
}

fn fetch_ok(url: &str) -> Option<bool> {
    let status = if have("curl") {
        Command::new("curl")
            .args(["-fsS", "--max-time", "5", "-o", "/dev/null", url])
            .status()
    } else if have("wget") {
        Command::new("wget").args(["-q", "--spider", "--timeout=5", url]).status()
    } else {
        return None;
    };
    Some(status.is_ok_and(|s| s.success()))
}

struct Report {
    fails: usize,
}

impl Report {
    fn add(&mut self, out: &Out, label: &str, state: &str, detail: &str) {
        if state == "fail" {
            self.fails += 1;
        }
        let color = match state {
            "ok" => "1;32",
            "warn" => "1;33",
            "fail" => "1;31",
            _ => "0",
        };
        println!(
            "{:<12} {} {}",
            label,
            out.paint(color, &format!("{state:<6}")),
            detail
        );
    }
}

fn doctor(out: &Out) -> ExitCode {
    let mut r = Report { fails: 0 };
    out.step("w doctor");

    match Command::new("systemctl")
        .args(["--failed", "--no-legend", "--plain"])
        .stderr(Stdio::null())
        .output()
    {
        Ok(o) if o.status.success() => {
            let text = String::from_utf8_lossy(&o.stdout);
            let list: Vec<String> = text
                .lines()
                .filter(|l| !l.trim().is_empty())
                .filter_map(|l| l.split_whitespace().next().map(str::to_string))
                .collect();
            if list.is_empty() {
                r.add(out, "systemd", "ok", "no failed units");
            } else {
                r.add(out, "systemd", "fail", &format!("{} failed: {}", list.len(), short(&list)));
            }
        }
        _ => r.add(out, "systemd", "skip", "systemctl isn't available"),
    }

    let pacnew = pacnew_files();
    if pacnew.is_empty() {
        r.add(out, "pacnew", "ok", "none");
    } else {
        r.add(out, "pacnew", "warn", &format!("{}: {}", pacnew.len(), short(&pacnew)));
    }

    let orphans: Vec<String> = stdout(Command::new("pacman").args(["-Qdtq"]))
        .map(|s| s.lines().map(str::to_string).collect())
        .unwrap_or_default();
    if orphans.is_empty() {
        r.add(out, "orphans", "ok", "none");
    } else {
        r.add(out, "orphans", "warn", &format!("{}: {}", orphans.len(), short(&orphans)));
    }

    let esp = esp_mount();
    match stdout(Command::new("findmnt").args(["-no", "TARGET", esp.as_str()])) {
        Some(t) if !t.trim().is_empty() => {
            match stdout(Command::new("df").args(["-h", "--output=avail,pcent", esp.as_str()])) {
                Some(d) => {
                    let last: Vec<&str> =
                        d.lines().last().unwrap_or("").split_whitespace().collect();
                    let avail = last.first().copied().unwrap_or("?");
                    let pcent = last
                        .get(1)
                        .and_then(|p| p.trim_end_matches('%').parse::<u32>().ok())
                        .unwrap_or(0);
                    let state = if pcent >= 90 { "warn" } else { "ok" };
                    r.add(out, "ESP", state, &format!("{esp}: {avail} free ({pcent}% used)"));
                }
                None => r.add(out, "ESP", "skip", &format!("{esp}: can't read its space")),
            }
        }
        _ => r.add(out, "ESP", "warn", &format!("{esp} isn't a mounted partition")),
    }

    let cache = "/var/cache/pacman/pkg";
    let size = stdout(Command::new("du").args(["-sh", cache]))
        .and_then(|s| s.split_whitespace().next().map(str::to_string));
    let count = fs::read_dir(cache).ok().map(|d| {
        d.filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().contains(".pkg.tar"))
            .count()
    });
    match (size, count) {
        (Some(s), Some(n)) => r.add(out, "cache", "ok", &format!("{s} in {n} packages")),
        (Some(s), None) => r.add(out, "cache", "ok", &s),
        _ => r.add(out, "cache", "skip", &format!("can't read {cache}")),
    }

    let mut keyrings = Vec::new();
    let mut keyring_state = "ok";
    for (name, file) in [
        ("archlinux-keyring", "/usr/share/pacman/keyrings/archlinux.gpg"),
        ("wired-keyring", "/usr/share/pacman/keyrings/wired.gpg"),
    ] {
        match installed_version(name) {
            None => keyrings.push(format!("{name}: not installed")),
            Some(ver) => match days_old(file) {
                Some(d) => {
                    if d > 90 {
                        keyring_state = "warn";
                    }
                    keyrings.push(format!("{name} {ver} ({d} days old)"));
                }
                None => keyrings.push(format!("{name} {ver}")),
            },
        }
    }
    r.add(out, "keyrings", keyring_state, &keyrings.join(", "));

    let servers = repo_servers();
    if servers.is_empty() {
        r.add(out, "repo [wired]", "warn", "no /etc/pacman.d/wired-mirrorlist");
    } else {
        let mut result: Option<Result<String, String>> = None;
        for s in servers.iter().take(2) {
            let url = expand(s);
            match fetch_ok(&format!("{}/wired.db", url.trim_end_matches('/'))) {
                Some(true) => {
                    result = Some(Ok(url));
                    break;
                }
                Some(false) => result = Some(Err(url)),
                None => {
                    result = None;
                    break;
                }
            }
        }
        match result {
            Some(Ok(u)) => r.add(out, "repo [wired]", "ok", &u),
            Some(Err(u)) => r.add(out, "repo [wired]", "fail", &format!("{u} isn't reachable")),
            None => r.add(out, "repo [wired]", "skip", "curl or wget isn't available"),
        }
    }

    if r.fails == 0 { ExitCode::SUCCESS } else { ExitCode::from(1) }
}

struct News {
    date: String,
    source: &'static str,
    title: String,
    link: String,
}

fn fetch(url: &str) -> Option<String> {
    let o = if have("curl") {
        Command::new("curl").args(["-fsSL", "--max-time", "10", url]).output()
    } else if have("wget") {
        Command::new("wget").args(["-qO-", "--timeout=10", url]).output()
    } else {
        return None;
    };
    let o = o.ok()?;
    if !o.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&o.stdout).to_string())
}

fn tag<'a>(s: &'a str, name: &str) -> Option<&'a str> {
    let open = format!("<{name}>");
    let close = format!("</{name}>");
    let start = s.find(&open)? + open.len();
    let end = s[start..].find(&close)? + start;
    Some(&s[start..end])
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}

fn rfc3339_date(s: &str) -> Option<String> {
    let d = s.get(0..10)?;
    let b = d.as_bytes();
    if b[4] == b'-' && b[7] == b'-' && d.bytes().filter(u8::is_ascii_digit).count() == 8 {
        Some(d.to_string())
    } else {
        None
    }
}

fn rfc2822_date(s: &str) -> Option<String> {
    let mut it = s.split_whitespace();
    let first = it.next()?;
    let (day, mon, year) = if first.ends_with(',') {
        (it.next()?, it.next()?, it.next()?)
    } else {
        (first, it.next()?, it.next()?)
    };
    let m = match mon {
        "Jan" => "01",
        "Feb" => "02",
        "Mar" => "03",
        "Apr" => "04",
        "May" => "05",
        "Jun" => "06",
        "Jul" => "07",
        "Aug" => "08",
        "Sep" => "09",
        "Oct" => "10",
        "Nov" => "11",
        "Dec" => "12",
        _ => return None,
    };
    Some(format!("{year}-{m}-{:0>2}", day.trim_end_matches(',')))
}

fn parse_feed(xml: &str, source: &'static str) -> Vec<News> {
    let atom = xml.contains("<entry");
    let (open, close) = if atom { ("<entry", "</entry>") } else { ("<item", "</item>") };
    let mut out = Vec::new();
    for chunk in xml.split(open).skip(1) {
        let chunk = chunk.split(close).next().unwrap_or(chunk);
        let Some(title) = tag(chunk, "title") else {
            continue;
        };
        let date = ["published", "updated", "pubDate"]
            .iter()
            .find_map(|t| tag(chunk, t))
            .and_then(|d| rfc3339_date(d.trim()).or_else(|| rfc2822_date(d.trim())));
        let Some(date) = date else {
            continue;
        };
        let link = tag(chunk, "link")
            .map(str::to_string)
            .or_else(|| {
                chunk
                    .split("<link")
                    .nth(1)?
                    .split_once("href=\"")?
                    .1
                    .split_once('"')
                    .map(|(h, _)| h.to_string())
            })
            .unwrap_or_default();
        out.push(News { date, source, title: unescape(title.trim()), link });
    }
    out
}

fn last_upgrade() -> Option<String> {
    let log = fs::read_to_string("/var/log/pacman.log").ok()?;
    log.lines()
        .filter(|l| l.contains("starting full system upgrade"))
        .last()
        .and_then(|l| l.strip_prefix('['))
        .and_then(|l| l.split(']').next())
        .and_then(rfc3339_date)
}

fn news(since: Option<&str>) -> Vec<News> {
    let mut all = Vec::new();
    for (url, source) in [(ARCH_NEWS, "Arch"), (WIRED_NEWS, "Wired")] {
        if let Some(xml) = fetch(url) {
            all.extend(
                parse_feed(&xml, source)
                    .into_iter()
                    .filter(|n| since.map_or(true, |s| n.date.as_str() > s)),
            );
        }
    }
    all.sort_by(|a, b| b.date.cmp(&a.date));
    all.truncate(10);
    all
}

fn print_news(list: &[News]) {
    for n in list {
        println!("  {}  [{}] {}", n.date, n.source, n.title);
        if !n.link.is_empty() {
            println!("                {}", n.link);
        }
    }
}

fn confirm() -> bool {
    if !io::stdin().is_terminal() {
        return true;
    }
    print!("Continue? [Y/n] ");
    let _ = io::stdout().flush();
    let mut s = String::new();
    if io::stdin().read_line(&mut s).is_err() {
        return true;
    }
    !matches!(s.trim().to_ascii_lowercase().as_str(), "n" | "no")
}

fn news_command(out: &Out) -> ExitCode {
    let list = news(None);
    if list.is_empty() {
        out.error("no news (offline?)");
        return ExitCode::from(1);
    }
    out.step("Wired and Arch news");
    print_news(&list);
    ExitCode::SUCCESS
}

fn after_transaction(p: &Pacman, out: &Out) {
    if p.query || p.deptest {
        return;
    }
    let files = pacnew_files();
    if files.is_empty() {
        return;
    }
    out.step("New configuration files (.pacnew)");
    for f in &files {
        println!("  {f}");
    }
    println!("  review them with: w pacnew");
}

fn run_subcommand(name: &str, rest: &[String], out: &Out) -> Option<ExitCode> {
    if name == "pacnew" {
        return Some(pacnew(out));
    }
    if name == "doctor" {
        return Some(doctor(out));
    }
    if name == "news" {
        return Some(news_command(out));
    }
    let (prog, argv) = match name {
        "kernel" => (
            "wired-kernel",
            if rest.is_empty() { vec!["list".to_string()] } else { rest.to_vec() },
        ),
        "rollback" => {
            let mut v = vec!["rollback".to_string()];
            v.extend_from_slice(rest);
            ("wired-snapshot", v)
        }
        _ => return None,
    };
    let elevate = name == "rollback" && unsafe { geteuid() } != 0;
    let mut cmd = if elevate {
        let mut c = Command::new("sudo");
        c.arg(prog);
        c
    } else {
        Command::new(prog)
    };
    cmd.args(&argv);
    Some(run(cmd, prog, out).0)
}

fn main() -> ExitCode {
    let out = Out { color: io::stderr().is_terminal() };
    let mut args: Vec<String> = env::args().skip(1).collect();

    if let Some(first) = args.first() {
        if let Some(code) = run_subcommand(first, &args[1..], &out) {
            return code;
        }
    }

    let mut print_only = false;
    let mut force_partial = false;
    args.retain(|a| match a.as_str() {
        "--print" => {
            print_only = true;
            false
        }
        "--force-partial" => {
            force_partial = true;
            false
        }
        _ => true,
    });

    let p = Pacman::parse(&args);
    if p.partial_upgrade() && !force_partial {
        out.error(
            "refusing a partial upgrade (-Sy without -Su): use `w -Syu` or `w -Syu <targets>` (--force-partial to override)",
        );
        return ExitCode::from(1);
    }

    let sudo = p.needs_root() && unsafe { geteuid() } != 0;

    if p.cache_clean() {
        return cache_clean(sudo, print_only, &out);
    }

    if print_only {
        let mut line = String::new();
        line.push_str(prefix(sudo));
        line.push_str("pacman");
        for a in &args {
            line.push(' ');
            line.push_str(a);
        }
        println!("{line}");
        if p.keyrings_first() {
            println!("# if newer: {}pacman -S --needed archlinux-keyring wired-keyring", prefix(sudo));
        }
        return ExitCode::SUCCESS;
    }

    if p.upgrade_check() {
        let list = news(last_upgrade().as_deref());
        if !list.is_empty() {
            out.step("News since the last full upgrade");
            print_news(&list);
            if !p.noconfirm && !confirm() {
                return ExitCode::from(1);
            }
        }
    }

    if p.keyrings_first() {
        if let Err(code) = keyrings(sudo, &out) {
            return code;
        }
    }

    let watch = p.reboot_notice();
    let before = if watch { versions() } else { Vec::new() };
    let watch_snap = p.snapshot_hint() && have("wired-snapshot");
    let snap = if watch_snap { latest_auto() } else { None };
    let mut cmd = pacman_cmd(sudo);
    cmd.args(&args);
    let (code, ok) = run(cmd, "pacman", &out);
    if ok {
        after_transaction(&p, &out);
        if watch {
            reboot_notice(&before, &out);
        }
    }
    if watch_snap {
        snapshot_report(snap, ok, &out);
    }
    code
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(args: &[&str]) -> Pacman {
        Pacman::parse(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn transactions_need_root() {
        assert!(p(&["-S", "nvim"]).needs_root());
        assert!(p(&["-Syu"]).needs_root());
        assert!(p(&["-Sy"]).needs_root());
        assert!(p(&["-Sw", "nvim"]).needs_root());
        assert!(p(&["-Rns", "nvim"]).needs_root());
        assert!(p(&["-U", "pkg.tar.zst"]).needs_root());
        assert!(p(&["-D", "--asdeps", "nvim"]).needs_root());
        assert!(p(&["-Fy"]).needs_root());
    }

    #[test]
    fn reads_need_no_root() {
        assert!(!p(&["-Ss", "editor"]).needs_root());
        assert!(!p(&["-Si", "nvim"]).needs_root());
        assert!(!p(&["-Qdtq"]).needs_root());
        assert!(!p(&["-Qo", "/usr/bin/nvim"]).needs_root());
        assert!(!p(&["-T", "nvim"]).needs_root());
        assert!(!p(&["-F", "nvim"]).needs_root());
    }

    #[test]
    fn partial_upgrades() {
        assert!(p(&["-Sy", "nvim"]).partial_upgrade());
        assert!(!p(&["-Syu", "nvim"]).partial_upgrade());
        assert!(!p(&["-Sy"]).partial_upgrade());
        assert!(!p(&["-S", "nvim"]).partial_upgrade());
    }

    #[test]
    fn option_values_are_not_targets() {
        assert!(!p(&["-Sy", "--ignore", "nvim"]).partial_upgrade());
        assert!(!p(&["-Sy", "--ignore=nvim"]).partial_upgrade());
        assert_eq!(p(&["-Sy", "-r", "/mnt", "nvim"]).targets, ["nvim"]);
        assert_eq!(p(&["-Sy", "-r/mnt", "nvim"]).targets, ["nvim"]);
    }

    #[test]
    fn keyrings_only_on_full_upgrades() {
        assert!(p(&["-Syu"]).keyrings_first());
        assert!(p(&["-Syyu", "nvim"]).keyrings_first());
        assert!(!p(&["-Su"]).keyrings_first());
        assert!(!p(&["-S", "nvim"]).keyrings_first());
        assert!(!p(&["-Syu", "--root", "/mnt"]).keyrings_first());
    }

    #[test]
    fn cache_clean_is_only_sc() {
        assert!(p(&["-Sc"]).cache_clean());
        assert!(!p(&["-Scc"]).cache_clean());
        assert!(!p(&["-Sc", "nvim"]).cache_clean());
    }

    #[test]
    fn reboot_notice_when_upgrading() {
        assert!(p(&["-Syu"]).reboot_notice());
        assert!(p(&["-U", "pkg.tar.zst"]).reboot_notice());
        assert!(!p(&["-Q"]).reboot_notice());
        assert!(!p(&["-Syu", "--root", "/mnt"]).reboot_notice());
    }

    #[test]
    fn snapshot_hint_outside_queries() {
        assert!(p(&["-S", "nvim"]).snapshot_hint());
        assert!(p(&["-Rns", "nvim"]).snapshot_hint());
        assert!(!p(&["-Q"]).snapshot_hint());
        assert!(!p(&["-S", "nvim", "--root", "/mnt"]).snapshot_hint());
    }

    #[test]
    fn news_dates() {
        assert_eq!(rfc3339_date("2026-12-14T00:01:50-0300").as_deref(), Some("2026-12-14"));
        assert_eq!(rfc2822_date("Tue, 08 Dec 2026 15:42:33 +0000").as_deref(), Some("2026-12-08"));
        assert_eq!(rfc2822_date("8 Dec 2026 15:42:33 +0000").as_deref(), Some("2026-12-08"));
        assert_eq!(rfc2822_date("garbage"), None);
    }

    #[test]
    fn parses_rss_and_atom() {
        let rss = r#"<rss><channel><item><title>A &amp; B</title><link>https://a/</link><pubDate>Tue, 08 Dec 2026 15:42:33 +0000</pubDate></item></channel></rss>"#;
        let a = parse_feed(rss, "Arch");
        assert_eq!(a.len(), 1);
        assert_eq!(a[0].title, "A & B");
        assert_eq!(a[0].date, "2026-12-08");
        assert_eq!(a[0].link, "https://a/");

        let atom = r#"<feed><entry><title>C</title><link href="https://c/"/><updated>2026-12-12T00:00:00Z</updated></entry></feed>"#;
        let b = parse_feed(atom, "Wired");
        assert_eq!(b.len(), 1);
        assert_eq!(b[0].date, "2026-12-12");
        assert_eq!(b[0].link, "https://c/");
    }

    #[test]
    fn news_only_on_upgrades() {
        assert!(p(&["-Syu"]).upgrade_check());
        assert!(p(&["-Su"]).upgrade_check());
        assert!(!p(&["-Q"]).upgrade_check());
        assert!(!p(&["-Syu", "--root", "/mnt"]).upgrade_check());
    }

    #[test]
    fn mirror_variables() {
        assert_eq!(
            expand("https://example.test/arch/$arch"),
            format!("https://example.test/arch/{}", env::consts::ARCH)
        );
        assert_eq!(expand("https://example.test/$repo/x"), "https://example.test/wired/x");
    }

    #[test]
    fn changed_versions() {
        let before = vec![
            ("linux-wired".to_string(), "7.3-1".to_string()),
            ("glibc".to_string(), "2.42-1".to_string()),
        ];
        let after = vec![
            ("linux-wired".to_string(), "7.3-2".to_string()),
            ("glibc".to_string(), "2.42-1".to_string()),
            ("mesa".to_string(), "1-1".to_string()),
        ];
        assert_eq!(changed(&before, &after), vec!["linux-wired".to_string()]);
        assert!(changed(&before, &before).is_empty());
    }
}
