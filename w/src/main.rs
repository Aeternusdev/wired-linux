use std::env;
use std::io::{self, IsTerminal};
use std::process::{Command, ExitCode};

unsafe extern "C" {
    fn geteuid() -> u32;
}

struct Out {
    color: bool,
}

impl Out {
    fn paint(&self, code: &str, s: &str) -> String {
        if self.color { format!("\x1b[{code}m{s}\x1b[0m") } else { s.to_string() }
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
                    _ => {}
                }
                if !long.contains('=') && takes_value(name) {
                    it.next();
                }
                continue;
            }
            if let Some(short) = a.strip_prefix('-') {
                for c in short.chars() {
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
                        _ => {}
                    }
                    p.short.push(c);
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

fn exit(status: io::Result<std::process::ExitStatus>, prog: &str, out: &Out) -> ExitCode {
    match status {
        Ok(st) => ExitCode::from(u8::try_from(st.code().unwrap_or(1)).unwrap_or(1)),
        Err(e) => {
            out.error(&format!("can't run {prog}: {e}"));
            ExitCode::from(127)
        }
    }
}

fn run_subcommand(name: &str, rest: &[String], out: &Out) -> Option<ExitCode> {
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
    Some(exit(cmd.status(), prog, out))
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
    if print_only {
        let mut line = String::new();
        if sudo {
            line.push_str("sudo ");
        }
        line.push_str("pacman");
        for a in &args {
            line.push(' ');
            line.push_str(a);
        }
        println!("{line}");
        return ExitCode::SUCCESS;
    }

    let mut cmd = if sudo {
        let mut c = Command::new("sudo");
        c.arg("pacman");
        c
    } else {
        Command::new("pacman")
    };
    cmd.args(&args);
    exit(cmd.status(), "pacman", &out)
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
        assert!(!p(&["-Sy", "--", ]).partial_upgrade());
    }
}
