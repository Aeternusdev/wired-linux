//! wired-install — TUI installer for Wired Linux.

mod auto;
mod efi;
mod guided;
mod hw;
mod install;
mod system;
mod theme;

use std::io;
use std::process::Command;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Clear, List, ListItem, ListState, Paragraph, Wrap};
use ratatui::{DefaultTerminal, Frame};

use install::{BootMode, Config, Desktop, Fs, LOCALES, MIRRORS, Mode, Msg, STEPS, Swap, User};
use system::{Disk, DiskLayout, FreeRegion, PartInfo, fmt_mib, human};

const ACCENT: Color = theme::ACCENT;
const ACCENT2: Color = theme::PAPER;
const DIM: Color = theme::MUTED;

// ------------------------------------------------------------------ model ---

#[derive(Clone, Copy, PartialEq)]
enum Item {
    Keymap,
    Disk,
    Mode,
    Space,
    EspPart,
    DefaultBoot,
    Boot,
    Esp,
    Filesystem,
    Encrypt,
    Swap,
    Mirror,
    Desktop,
    Steam,
    Packages,
    Hostname,
    Timezone,
    Locale,
    RootPw,
    User,
    Kernel,
    Install,
    Abort,
}

/// The settings shown depend on the install mode.
fn items(cfg: &Config) -> Vec<Item> {
    let mut v = vec![Item::Keymap, Item::Disk, Item::Mode];
    if cfg.mode.shared() {
        v.extend([Item::Space, Item::EspPart, Item::DefaultBoot]);
    } else {
        v.extend([Item::Boot, Item::Esp]);
    }
    v.extend([
        Item::Filesystem,
        Item::Encrypt,
        Item::Swap,
        Item::Mirror,
        Item::Desktop,
        Item::Steam,
        Item::Packages,
        Item::Hostname,
        Item::Timezone,
        Item::Locale,
        Item::RootPw,
        Item::User,
        Item::Kernel,
        Item::Install,
        Item::Abort,
    ]);
    v
}

impl Item {
    fn title(self) -> &'static str {
        match self {
            Item::Keymap => "Keyboard layout",
            Item::Disk => "Disk",
            Item::Mode => "Install mode",
            Item::Space => "Install to",
            Item::EspPart => "EFI partition",
            Item::DefaultBoot => "Boot Wired first",
            Item::Boot => "Boot mode",
            Item::Esp => "EFI partition size",
            Item::Filesystem => "Filesystem",
            Item::Encrypt => "Encryption",
            Item::Swap => "Swap",
            Item::Mirror => "Mirror",
            Item::Desktop => "Desktop",
            Item::Steam => "Steam",
            Item::Packages => "Extra packages",
            Item::Hostname => "Hostname",
            Item::Timezone => "Timezone",
            Item::Locale => "Locale",
            Item::RootPw => "Root password",
            Item::User => "User account",
            Item::Kernel => "Kernel parameters",
            Item::Install => "Install",
            Item::Abort => "Abort",
        }
    }

    fn help(self) -> &'static str {
        match self {
            Item::Keymap => "Console keyboard layout. It's applied right away, so you can type the passwords below with it.",
            Item::Disk => "The disk Wired Linux will be installed on. What happens to what's already on it depends on the install mode.",
            Item::Mode => "Erase the disk, or share it with another system: install into free space (a new partition) or into an existing partition (formatted). Other partitions are left alone.",
            Item::Space => "Where Wired's root (/) goes. Free space: a new partition fills the region. Existing partition: it gets FORMATTED (with the filesystem chosen below).",
            Item::EspPart => "The existing EFI system partition to share. It is NOT formatted: Wired only adds EFI/wired/ (Limine + kernel). Other systems' bootloaders stay as they are.",
            Item::DefaultBoot => "Yes: the PC boots into Limine, whose menu lists Wired and the other systems it found. No: keep the current default; pick 'Wired Linux' in the firmware's boot menu (F8/F11/F12).",
            Item::Boot => "Which firmware the disk should boot on. UEFI + BIOS adds a 1 MiB BIOS boot partition and works on any PC.",
            Item::Esp => "FAT32 partition mounted at /boot. Holds the kernel and the Limine bootloader. Accepts 512, 512M, 1G...",
            Item::Filesystem => "The root filesystem. ext4: simple and proven. Btrfs: subvolumes @, @home and @snapshots, zstd compression, and a snapshot of / before every w -Syu (wired-snapshot rollback undoes an update).",
            Item::Encrypt => "LUKS2 encryption of the root partition: the passphrase is asked at every boot, before anything else. Keep it safe: without it the data can't be recovered. The EFI partition (kernel, bootloader) stays unencrypted.",
            Item::Swap => "zram: compressed swap in RAM, nothing on disk (default). Swap file: on the root filesystem (encrypted with it). Partition: its own partition (erase mode only, never encrypted). Sizes accept 2G, 4096M...",
            Item::Steam => "Steam with the 32-bit graphics libraries games need, from Void's nonfree and multilib repositories (enabled for you). Needs a desktop.",
            Item::Mirror => "Where packages are downloaded from. Wired's base system comes from the Void Linux (glibc) repositories. Pick 'Custom URL' for anything else.",
            Item::Desktop => "The graphical environment, with its login screen, PipeWire audio and Mesa graphics (GNOME, KDE and Xfce also get NetworkManager). Make yourself at home. 'None' keeps a console-only system.",
            Item::Packages => "Installed together with base-system, separated by spaces. Example: nvim git htop. Add more later with: w -S <pkg>",
            Item::Hostname => "The machine's name on the network.",
            Item::Timezone => "Sets /etc/localtime. The hardware clock is assumed to be in UTC.",
            Item::Locale => "System language and formats (LANG in /etc/locale.conf).",
            Item::RootPw => "Password for the root account. Required.",
            Item::User => "Optional regular user, member of 'wheel' (can use sudo).",
            Item::Kernel => "Extra kernel command line options, appended after root=... in limine.conf.",
            Item::Install => "Review and start the installation.",
            Item::Abort => "Exit without changing anything.",
        }
    }
}

#[derive(Clone)]
enum Target {
    Keymap,
    Disk(Vec<Disk>),
    Mode,
    FreeRegion(Vec<FreeRegion>),
    Partition(Vec<PartInfo>),
    EspPart(Vec<PartInfo>),
    DefaultBoot,
    Boot,
    Esp,
    Fs,
    Encrypt,
    EncryptPw,
    EncryptPwConfirm(String),
    SwapKind,
    SwapSize,
    Steam,
    Mirror,
    MirrorCustom,
    Desktop,
    Packages,
    Locale,
    Hostname,
    TzRegion,
    TzCity(String),
    RootPw,
    RootPwConfirm(String),
    UserMenu,
    UserName,
    UserPw(String),
    UserPwConfirm(String, String),
    Kernel,
    ConfirmErase,
}

enum Popup {
    Select { title: String, items: Vec<String>, state: ListState, filter: String, target: Target },
    Input { title: String, prompt: String, value: String, masked: bool, error: Option<String>, target: Target },
    Message { title: String, lines: Vec<String> },
}

enum Phase {
    Menu,
    Installing { step: usize, sub: Option<(f64, String)>, log: Vec<String>, scroll: usize, rx: Receiver<Msg>, started: Instant },
    Finished { ok: bool, error: Option<String>, log: Vec<String>, scroll: usize, step: usize, took: Duration },
}

#[derive(Clone, Copy, PartialEq)]
enum Ui {
    Guided,
    Advanced,
}

struct App {
    cfg: Config,
    /// partitions + free space of the selected disk
    layout: DiskLayout,
    menu: ListState,
    popup: Option<Popup>,
    phase: Phase,
    quit: Option<Exit>,
    netcheck: Option<Receiver<Result<(), String>>>,
    online: (bool, std::time::Instant),
    locale_touched: bool,
    tz_touched: bool,
    ui: Ui,
    guided: guided::Guided,
    gauge: f64,
    born: Instant,
}

#[derive(Clone, Copy)]
enum Exit {
    Shell,
    Reboot,
}

// ------------------------------------------------------------------- main ---

fn main() -> io::Result<()> {
    if !matches!(std::env::var("USER").as_deref(), Ok("root")) && unsafe_getuid() != 0 {
        eprintln!("wired-install must be run as root");
        std::process::exit(1);
    }
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("--config") => {
            let Some(path) = args.get(2) else {
                eprintln!("usage: wired-install [--config FILE]");
                std::process::exit(2);
            };
            std::process::exit(auto::main(path));
        }
        Some("-h" | "--help") => {
            println!("usage: wired-install               interactive installer");
            println!("       wired-install --config FILE  unattended install (see the README)");
            return Ok(());
        }
        Some(a) => {
            eprintln!("wired-install: unknown argument {a} (try --help)");
            std::process::exit(2);
        }
        None => {}
    }
    // serial consoles report 0x0; give ratatui something sane
    if ratatui::crossterm::terminal::size().map(|(c, r)| c == 0 || r == 0).unwrap_or(true) {
        let _ = Command::new("stty").args(["rows", "24", "cols", "80"]).status();
    }

    let mut app = App {
        cfg: Config::default(),
        layout: DiskLayout::default(),
        menu: ListState::default().with_selected(Some(0)),
        popup: None,
        phase: Phase::Menu,
        quit: None,
        netcheck: None,
        online: (install::has_default_route(), Instant::now()),
        locale_touched: false,
        tz_touched: false,
        ui: Ui::Guided,
        guided: guided::Guided::new(),
        gauge: 0.0,
        born: Instant::now(),
    };
    // preselect the only disk if there's exactly one
    if let [d] = system::disks().as_slice() {
        set_disk(&mut app, Some(d.clone()));
    }

    let mut terminal = ratatui::init();
    let res = run(&mut terminal, &mut app);
    ratatui::restore();
    res?;

    match app.quit {
        Some(Exit::Reboot) => {
            println!("Rebooting...");
            let _ = Command::new("reboot").status();
        }
        _ => {
            if let Phase::Finished { ok: true, .. } = app.phase {
                println!("Wired Linux is installed. Type 'reboot' when you're ready (remove the install media).");
            }
        }
    }
    Ok(())
}

fn unsafe_getuid() -> u32 {
    // no libc crate needed: /proc/self/status has it
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("Uid:"))
                .and_then(|l| l.split_whitespace().nth(1).and_then(|n| n.parse().ok()))
        })
        .unwrap_or(u32::MAX)
}

fn run(terminal: &mut DefaultTerminal, app: &mut App) -> io::Result<()> {
    while app.quit.is_none() {
        pump_install(app);
        pump_netcheck(app);
        if app.online.1.elapsed() >= Duration::from_secs(2) {
            app.online = (install::has_default_route(), Instant::now());
        }
        if matches!(app.phase, Phase::Menu) {
            guided::tick(app);
        }
        terminal.draw(|f| draw(f, app))?;
        if event::poll(Duration::from_millis(40))? {
            if let Event::Key(k) = event::read()? {
                if k.kind == KeyEventKind::Press {
                    on_key(app, k);
                }
            }
        }
    }
    Ok(())
}

fn pump_install(app: &mut App) {
    let mut finished = None;
    if let Phase::Installing { step, sub, log, scroll, rx, started } = &mut app.phase {
        while let Ok(m) = rx.try_recv() {
            match m {
                Msg::Step(i) => {
                    *step = i;
                    *sub = None;
                }
                Msg::Progress(r, label) => *sub = Some((r, label)),
                Msg::Log(l) => {
                    log.push(l);
                    if *scroll > 0 {
                        *scroll += 1;
                    }
                }
                Msg::Done(r) => {
                    finished = Some((r, std::mem::take(log), *step, started.elapsed()));
                    break;
                }
            }
        }
    }
    if let Some((r, log, step, took)) = finished {
        app.phase = Phase::Finished { ok: r.is_ok(), error: r.err(), log, scroll: 0, step, took };
    }
}

fn pump_netcheck(app: &mut App) {
    let Some(rx) = &app.netcheck else { return };
    let Ok(r) = rx.try_recv() else { return };
    app.netcheck = None;
    app.popup = Some(match r {
        Ok(()) => confirm_popup(app),
        Err(e) => Popup::Message {
            title: "No connection".into(),
            lines: vec![
                e,
                String::new(),
                "The installer downloads the system from the internet, and nothing".into(),
                "on the disk has been touched yet.".into(),
                String::new(),
                "  - plug in a network cable and wait a few seconds, or".into(),
                "  - quit (q), connect with: wifi, then run wired-install again, or".into(),
                "  - pick another Mirror".into(),
            ],
        },
    });
}

fn start_netcheck(app: &mut App) {
    let (tx, rx) = mpsc::channel();
    let mirror = app.cfg.mirror.clone();
    std::thread::spawn(move || {
        let _ = tx.send(install::check_mirror(&mirror));
    });
    app.netcheck = Some(rx);
    app.popup = Some(Popup::Message {
        title: "Checking the network".into(),
        lines: vec![
            format!("Reaching {}...", value_of(&app.cfg, Item::Mirror).0),
            String::new(),
            "Esc cancels.".into(),
        ],
    });
}

fn scroll_log(scroll: &mut usize, len: usize, k: KeyCode) -> bool {
    let max = len.saturating_sub(1);
    *scroll = match k {
        KeyCode::Up | KeyCode::Char('k') => (*scroll + 1).min(max),
        KeyCode::Down | KeyCode::Char('j') => scroll.saturating_sub(1),
        KeyCode::PageUp => (*scroll + 10).min(max),
        KeyCode::PageDown => scroll.saturating_sub(10),
        KeyCode::Home => max,
        KeyCode::End => 0,
        _ => return false,
    };
    true
}

fn back_to_menu(app: &mut App) {
    let disk = app.cfg.disk.clone();
    let mode = app.cfg.mode;
    set_disk(app, disk);
    if mode.shared() && app.layout.gpt {
        app.cfg.mode = mode;
        autopick(app);
    }
    app.phase = Phase::Menu;
    app.popup = None;
}

// ------------------------------------------------------------------- keys ---

fn on_key(app: &mut App, k: KeyEvent) {
    if k.modifiers.contains(KeyModifiers::CONTROL) && k.code == KeyCode::Char('c') {
        if !matches!(app.phase, Phase::Installing { .. }) {
            app.quit = Some(Exit::Shell);
        }
        return;
    }
    match &mut app.phase {
        Phase::Installing { log, scroll, .. } => {
            scroll_log(scroll, log.len(), k.code);
        }
        Phase::Finished { ok, log, scroll, .. } => {
            if scroll_log(scroll, log.len(), k.code) {
                return;
            }
            match k.code {
                KeyCode::Char('r') | KeyCode::Char('R') if *ok => app.quit = Some(Exit::Reboot),
                KeyCode::Char('b') | KeyCode::Char('B') if !*ok => back_to_menu(app),
                KeyCode::Char('q') | KeyCode::Char('Q') | KeyCode::Esc | KeyCode::Enter => app.quit = Some(Exit::Shell),
                _ => {}
            }
        }
        Phase::Menu => {
            if app.popup.is_some() {
                on_popup_key(app, k);
            } else if app.ui == Ui::Guided {
                guided::on_key(app, k);
            } else {
                on_menu_key(app, k);
            }
        }
    }
}

fn on_menu_key(app: &mut App, k: KeyEvent) {
    let items = items(&app.cfg);
    let n = items.len();
    let i = app.menu.selected().unwrap_or(0);
    match k.code {
        KeyCode::Up | KeyCode::Char('k') => app.menu.select(Some((i + n - 1) % n)),
        KeyCode::Down | KeyCode::Char('j') | KeyCode::Tab => app.menu.select(Some((i + 1) % n)),
        KeyCode::Home => app.menu.select(Some(0)),
        KeyCode::End => app.menu.select(Some(n - 1)),
        KeyCode::Char('i') => open_item(app, Item::Install),
        KeyCode::Char('g') => app.ui = Ui::Guided,
        KeyCode::Char('q') | KeyCode::Esc => app.quit = Some(Exit::Shell),
        KeyCode::Enter | KeyCode::Char(' ') => open_item(app, items[i.min(n - 1)]),
        _ => {}
    }
}

fn select(title: &str, items: Vec<String>, current: Option<&str>, target: Target) -> Popup {
    let idx = current.and_then(|c| items.iter().position(|i| i == c)).unwrap_or(0);
    Popup::Select {
        title: title.into(),
        items,
        state: ListState::default().with_selected(Some(idx)),
        filter: String::new(),
        target,
    }
}

fn input(title: &str, prompt: &str, value: &str, masked: bool, target: Target) -> Popup {
    Popup::Input { title: title.into(), prompt: prompt.into(), value: value.into(), masked, error: None, target }
}

fn open_item(app: &mut App, item: Item) {
    let cfg = &app.cfg;
    app.popup = Some(match item {
        Item::Keymap => select("Keyboard layout", system::keymaps(), Some(&cfg.keymap), Target::Keymap),
        Item::Disk => {
            let disks = system::disks();
            if disks.is_empty() {
                Popup::Message { title: "No disks".into(), lines: vec!["No disk was detected.".into()] }
            } else {
                let labels = disks.iter().map(|d| d.describe()).collect();
                let cur = cfg.disk.as_ref().map(|d| d.describe());
                select("Install to which disk?", labels, cur.as_deref(), Target::Disk(disks))
            }
        }
        Item::Mode => {
            let labels = Mode::ALL.iter().map(|m| m.long_label().to_string()).collect();
            select("Install mode", labels, Some(cfg.mode.long_label()), Target::Mode)
        }
        Item::Space => {
            if cfg.mode == Mode::FreeSpace {
                let regions = app.layout.free.clone();
                if regions.is_empty() {
                    Popup::Message {
                        title: "No free space".into(),
                        lines: vec![
                            "This disk has no unallocated region of 1 GiB or more.".into(),
                            String::new(),
                            "Shrink a partition first (e.g. GParted from another live USB),".into(),
                            "or choose 'Use an existing partition'.".into(),
                        ],
                    }
                } else {
                    let labels = regions.iter().map(|r| r.describe()).collect();
                    let cur = cfg.free.as_ref().map(|r| r.describe());
                    select("Install into which free space?", labels, cur.as_deref(), Target::FreeRegion(regions))
                }
            } else {
                let parts: Vec<PartInfo> = app.layout.parts.iter().filter(|p| !p.is_esp()).cloned().collect();
                if parts.is_empty() {
                    Popup::Message { title: "No partitions".into(), lines: vec!["No usable partition on this disk.".into()] }
                } else {
                    let labels = parts
                        .iter()
                        .map(|p| if p.looks_like_os_root() { format!("{}  << another system!", p.describe()) } else { p.describe() })
                        .collect();
                    let cur = cfg.root_part.as_ref().map(|p| p.describe());
                    select("FORMAT which partition for Wired?", labels, cur.as_deref(), Target::Partition(parts))
                }
            }
        }
        Item::EspPart => {
            let esps: Vec<PartInfo> = app.layout.esps().into_iter().cloned().collect();
            if esps.is_empty() {
                Popup::Message {
                    title: "No EFI partition".into(),
                    lines: vec!["This disk has no EFI system partition to share.".into()],
                }
            } else {
                let labels = esps.iter().map(|p| p.describe()).collect();
                let cur = cfg.esp_part.as_ref().map(|p| p.describe());
                select("Share which EFI partition?", labels, cur.as_deref(), Target::EspPart(esps))
            }
        }
        Item::DefaultBoot => select(
            "Boot Wired first?",
            vec!["Yes, Limine's menu comes first".into(), "No, keep the current default".into()],
            None,
            Target::DefaultBoot,
        ),
        Item::Boot => {
            let labels = BootMode::ALL.iter().map(|b| b.long_label().to_string()).collect();
            select("Boot mode", labels, Some(cfg.boot.long_label()), Target::Boot)
        }
        Item::Esp => input("EFI partition size", "Size (min 64M):", &fmt_input(cfg.esp_mib), false, Target::Esp),
        Item::Filesystem => {
            let labels = Fs::ALL.iter().map(|f| f.long_label().to_string()).collect();
            select("Root filesystem", labels, Some(cfg.fs.long_label()), Target::Fs)
        }
        Item::Encrypt => select(
            "Encrypt the root partition?",
            vec!["No".into(), "Yes, LUKS2 with a passphrase...".into()],
            Some(if cfg.encrypt.is_some() { "Yes, LUKS2 with a passphrase..." } else { "No" }),
            Target::Encrypt,
        ),
        Item::Swap => {
            let labels = Swap::ALL.iter().map(|w| w.long_label().to_string()).collect();
            select("Swap", labels, Some(cfg.swap.long_label()), Target::SwapKind)
        }
        Item::Steam => select(
            "Install Steam?",
            vec!["No".into(), "Yes (enables Void's nonfree + multilib repositories)".into()],
            Some(if cfg.steam { "Yes (enables Void's nonfree + multilib repositories)" } else { "No" }),
            Target::Steam,
        ),
        Item::Mirror => {
            let mut labels: Vec<String> = MIRRORS.iter().map(|(url, desc)| format!("{url}  ({desc})")).collect();
            labels.push("Custom URL...".into());
            let cur = MIRRORS.iter().position(|(u, _)| *u == cfg.mirror).map(|i| labels[i].clone());
            select("Package mirror", labels, cur.as_deref(), Target::Mirror)
        }
        Item::Desktop => {
            let labels = Desktop::ALL.iter().map(|d| d.long_label().to_string()).collect();
            select("Desktop", labels, Some(cfg.desktop.long_label()), Target::Desktop)
        }
        Item::Packages => input("Extra packages", "Package names, separated by spaces:", &cfg.packages, false, Target::Packages),
        Item::Locale => {
            let labels = LOCALES.iter().map(|s| s.to_string()).collect();
            select("Locale", labels, Some(&cfg.locale), Target::Locale)
        }
        Item::Hostname => input("Hostname", "Hostname:", &cfg.hostname, false, Target::Hostname),
        Item::Timezone => {
            let region = cfg.timezone.split('/').next().unwrap_or("UTC").to_string();
            select("Timezone: region", system::tz_regions(), Some(&region), Target::TzRegion)
        }
        Item::RootPw => input("Root password", "Password:", "", true, Target::RootPw),
        Item::User => {
            if cfg.user.is_some() {
                select(
                    "User account",
                    vec!["Change user".into(), "Remove user".into()],
                    None,
                    Target::UserMenu,
                )
            } else {
                input("New user", "Username:", "", false, Target::UserName)
            }
        }
        Item::Kernel => input("Kernel parameters", "Parameters:", &cfg.kernel_params, false, Target::Kernel),
        Item::Install => {
            let problems = cfg.problems();
            if !problems.is_empty() {
                let mut lines = vec!["Fix these first:".to_string(), String::new()];
                lines.extend(problems.into_iter().map(|p| format!("  - {p}")));
                Popup::Message { title: "Not ready".into(), lines }
            } else {
                start_netcheck(app);
                return;
            }
        }
        Item::Abort => {
            app.quit = Some(Exit::Shell);
            return;
        }
    });
}

fn confirm_popup(app: &App) -> Popup {
    let cfg = &app.cfg;
    let d = cfg.disk.as_ref().unwrap();
    let prompt = match cfg.mode {
        Mode::Erase => {
            let n = app.layout.parts.len();
            let what = if n > 0 {
                let list: Vec<String> = app
                    .layout
                    .parts
                    .iter()
                    .map(|p| if p.label.is_empty() { p.fs.clone() } else { format!("{} '{}'", p.fs, p.label) })
                    .collect();
                format!(" Its {n} partition(s) ({}) will be destroyed.", list.join(", "))
            } else {
                String::new()
            };
            format!("This erases {} ({}, {}).{what} Type the disk name to continue:", d.path, d.model, human(d.size))
        }
        Mode::FreeSpace => format!(
            "A new partition is created in free space on {}. Other partitions are kept. The firmware gets a 'Wired Linux' boot entry. Type the disk name to continue:",
            d.path
        ),
        Mode::Existing => {
            let p = cfg.root_part.as_ref().unwrap();
            let warn = if p.looks_like_os_root() { " It looks like another system's root." } else { "" };
            format!("This formats {} ({}, {}).{warn} Other partitions are kept. Type the disk name to continue:", p.path, p.fs, human(p.size()))
        }
    };
    input("Last check", &prompt, "", false, Target::ConfirmErase)
}

/// Select a disk: rescan its partitions and reset the per-disk choices.
fn set_disk(app: &mut App, disk: Option<Disk>) {
    app.layout = disk.as_ref().map(system::scan).unwrap_or_default();
    app.cfg.disk = disk;
    app.cfg.free = None;
    app.cfg.root_part = None;
    app.cfg.esp_part = None;
    if app.cfg.mode.shared() && !app.layout.gpt {
        app.cfg.mode = Mode::Erase;
    }
    autopick(app);
}

/// Obvious choices: the only ESP, the biggest free region.
fn autopick(app: &mut App) {
    if !app.cfg.mode.shared() {
        return;
    }
    if app.cfg.esp_part.is_none() {
        if let [esp] = app.layout.esps().as_slice() {
            app.cfg.esp_part = Some((*esp).clone());
        }
    }
    if app.cfg.mode == Mode::FreeSpace && app.cfg.free.is_none() {
        app.cfg.free = app.layout.free.iter().max_by_key(|r| r.size_lba).cloned();
    }
}

fn fmt_input(mib: u64) -> String {
    if mib != 0 && mib % 1024 == 0 { format!("{}G", mib / 1024) } else { format!("{mib}M") }
}

fn filtered(items: &[String], filter: &str) -> Vec<usize> {
    let f = filter.to_lowercase();
    items
        .iter()
        .enumerate()
        .filter(|(_, s)| f.is_empty() || s.to_lowercase().contains(&f))
        .map(|(i, _)| i)
        .collect()
}

fn on_popup_key(app: &mut App, k: KeyEvent) {
    let Some(popup) = app.popup.as_mut() else { return };
    match popup {
        Popup::Message { .. } => {
            if matches!(k.code, KeyCode::Enter | KeyCode::Esc | KeyCode::Char(' ') | KeyCode::Char('q')) {
                app.popup = None;
                app.netcheck = None;
            }
        }
        Popup::Select { items, state, filter, target, .. } => {
            let visible = filtered(items, filter);
            let n = visible.len();
            let i = state.selected().unwrap_or(0).min(n.saturating_sub(1));
            match k.code {
                KeyCode::Esc => app.popup = None,
                KeyCode::Up => state.select(Some((i + n.max(1) - 1) % n.max(1))),
                KeyCode::Down | KeyCode::Tab => state.select(Some((i + 1) % n.max(1))),
                KeyCode::PageUp => state.select(Some(i.saturating_sub(10))),
                KeyCode::PageDown => state.select(Some((i + 10).min(n.saturating_sub(1)))),
                KeyCode::Home => state.select(Some(0)),
                KeyCode::End => state.select(Some(n.saturating_sub(1))),
                KeyCode::Backspace => {
                    filter.pop();
                    state.select(Some(0));
                }
                KeyCode::Char(c) => {
                    filter.push(c);
                    state.select(Some(0));
                }
                KeyCode::Enter if n > 0 => {
                    let idx = visible[i];
                    let value = items[idx].clone();
                    let target = target.clone();
                    app.popup = None;
                    apply_select(app, target, idx, value);
                }
                _ => {}
            }
        }
        Popup::Input { value, error, target, .. } => match k.code {
            KeyCode::Esc => app.popup = None,
            KeyCode::Backspace => {
                value.pop();
                *error = None;
            }
            KeyCode::Char('u') if k.modifiers.contains(KeyModifiers::CONTROL) => value.clear(),
            KeyCode::Char(c) => {
                value.push(c);
                *error = None;
            }
            KeyCode::Enter => {
                let v = value.clone();
                let t = target.clone();
                match apply_input(app, t, v) {
                    Ok(next) => app.popup = next,
                    Err(e) => {
                        if let Some(Popup::Input { error, .. }) = app.popup.as_mut() {
                            *error = Some(e);
                        }
                    }
                }
            }
            _ => {}
        },
    }
}

fn apply_select(app: &mut App, target: Target, idx: usize, value: String) {
    match target {
        Target::Keymap => {
            system::apply_keymap(&value);
            if let Some((locale, tz)) = install::regional_defaults(&value) {
                if !app.locale_touched {
                    app.cfg.locale = locale.into();
                }
                if !app.tz_touched {
                    app.cfg.timezone = tz.into();
                }
            }
            app.cfg.keymap = value;
        }
        Target::Disk(disks) => set_disk(app, disks.get(idx).cloned()),
        Target::Mode => {
            let mode = Mode::ALL[idx];
            if mode.shared() && !app.layout.gpt {
                app.popup = Some(Popup::Message {
                    title: "Can't share this disk".into(),
                    lines: vec![
                        "This disk has no GPT partition table (it's blank or uses MBR).".into(),
                        "Sharing needs GPT + UEFI. Use 'Erase the whole disk' instead.".into(),
                    ],
                });
            } else {
                app.cfg.mode = mode;
                autopick(app);
            }
        }
        Target::FreeRegion(regions) => app.cfg.free = regions.get(idx).cloned(),
        Target::Partition(parts) => app.cfg.root_part = parts.get(idx).cloned(),
        Target::EspPart(esps) => app.cfg.esp_part = esps.get(idx).cloned(),
        Target::DefaultBoot => app.cfg.default_boot = idx == 0,
        Target::Boot => app.cfg.boot = BootMode::ALL[idx],
        Target::Fs => app.cfg.fs = Fs::ALL[idx],
        Target::Encrypt => {
            if idx == 0 {
                app.cfg.encrypt = None;
            } else {
                app.popup = Some(input("Encryption passphrase", "Passphrase (asked at every boot):", "", true, Target::EncryptPw));
            }
        }
        Target::SwapKind => {
            let kind = Swap::ALL[idx];
            app.cfg.swap = kind;
            if matches!(kind, Swap::File | Swap::Partition) {
                let title = if kind == Swap::File { "Swap file size" } else { "Swap partition size" };
                app.popup = Some(input(title, "Size:", &fmt_input(app.cfg.swap_mib), false, Target::SwapSize));
            }
        }
        Target::Steam => app.cfg.steam = idx == 1,
        Target::Mirror => {
            if idx < MIRRORS.len() {
                app.cfg.mirror = MIRRORS[idx].0.into();
            } else {
                app.popup = Some(input("Custom mirror", "Repository URL:", &app.cfg.mirror, false, Target::MirrorCustom));
            }
        }
        Target::Desktop => app.cfg.desktop = Desktop::ALL[idx],
        Target::Locale => {
            app.locale_touched = true;
            app.cfg.locale = value;
        }
        Target::TzRegion => {
            app.tz_touched = true;
            if value == "UTC" {
                app.cfg.timezone = value;
            } else {
                let cities = system::tz_cities(&value);
                let cur = app.cfg.timezone.strip_prefix(&format!("{value}/")).map(String::from);
                app.popup = Some(select(
                    &format!("Timezone: {value}"),
                    cities,
                    cur.as_deref(),
                    Target::TzCity(value),
                ));
            }
        }
        Target::TzCity(region) => {
            app.tz_touched = true;
            app.cfg.timezone = format!("{region}/{value}");
        }
        Target::UserMenu => {
            if idx == 0 {
                app.popup = Some(input("New user", "Username:", "", false, Target::UserName));
            } else {
                app.cfg.user = None;
            }
        }
        _ => {}
    }
}

/// Returns the next popup (for multi-step inputs) or an error to show inline.
fn apply_input(app: &mut App, target: Target, v: String) -> Result<Option<Popup>, String> {
    let cfg = &mut app.cfg;
    match target {
        Target::Esp => {
            let m = system::parse_mib(&v).ok_or("not a size")?;
            if !(64..=8192).contains(&m) {
                return Err("must be between 64M and 8G".into());
            }
            cfg.esp_mib = m;
        }
        Target::SwapSize => {
            let m = system::parse_mib(&v).ok_or("not a size")?;
            if m < 64 {
                return Err("at least 64M".into());
            }
            cfg.swap_mib = m;
        }
        Target::EncryptPw => {
            if v.chars().count() < 8 {
                return Err("at least 8 characters".into());
            }
            return Ok(Some(input("Encryption passphrase", "Again:", "", true, Target::EncryptPwConfirm(v))));
        }
        Target::EncryptPwConfirm(first) => {
            if v != first {
                return Ok(Some(Popup::Input {
                    title: "Encryption passphrase".into(),
                    prompt: "Passphrase (asked at every boot):".into(),
                    value: String::new(),
                    masked: true,
                    error: Some("passphrases didn't match, try again".into()),
                    target: Target::EncryptPw,
                }));
            }
            cfg.encrypt = Some(v);
        }
        Target::Hostname => {
            system::valid_hostname(v.trim())?;
            cfg.hostname = v.trim().into();
        }
        Target::Kernel => cfg.kernel_params = v.trim().into(),
        Target::MirrorCustom => {
            let url = v.trim();
            if !(url.starts_with("http://") || url.starts_with("https://") || url.starts_with('/')) {
                return Err("must start with http://, https:// or /".into());
            }
            cfg.mirror = url.trim_end_matches('/').into();
        }
        Target::Packages => {
            let ok = |c: char| c.is_ascii_alphanumeric() || "-_.+ ".contains(c);
            if !v.chars().all(ok) {
                return Err("only package names separated by spaces".into());
            }
            cfg.packages = v.split_whitespace().collect::<Vec<_>>().join(" ");
        }
        Target::RootPw => {
            if v.is_empty() {
                return Err("can't be empty".into());
            }
            return Ok(Some(input("Root password", "Again:", "", true, Target::RootPwConfirm(v))));
        }
        Target::RootPwConfirm(first) => {
            if v != first {
                return Ok(Some(Popup::Input {
                    title: "Root password".into(),
                    prompt: "Password:".into(),
                    value: String::new(),
                    masked: true,
                    error: Some("passwords didn't match, try again".into()),
                    target: Target::RootPw,
                }));
            }
            cfg.root_password = Some(v);
        }
        Target::UserName => {
            system::valid_username(v.trim())?;
            let name = v.trim().to_string();
            return Ok(Some(input(&format!("Password for {name}"), "Password:", "", true, Target::UserPw(name))));
        }
        Target::UserPw(name) => {
            if v.is_empty() {
                return Err("can't be empty".into());
            }
            return Ok(Some(input(
                &format!("Password for {name}"),
                "Again:",
                "",
                true,
                Target::UserPwConfirm(name, v),
            )));
        }
        Target::UserPwConfirm(name, first) => {
            if v != first {
                return Ok(Some(Popup::Input {
                    title: format!("Password for {name}"),
                    prompt: "Password:".into(),
                    value: String::new(),
                    masked: true,
                    error: Some("passwords didn't match, try again".into()),
                    target: Target::UserPw(name),
                }));
            }
            cfg.user = Some(User { name, password: v });
        }
        Target::ConfirmErase => {
            let path = cfg.disk.as_ref().map(|d| d.path.clone()).unwrap_or_default();
            let typed = v.trim();
            if typed.is_empty() || (typed != path && Some(typed) != path.strip_prefix("/dev/")) {
                let name = path.strip_prefix("/dev/").unwrap_or(&path).to_string();
                return Err(format!("type {name} to continue, or Esc to go back"));
            }
            let (tx, rx) = mpsc::channel();
            install::spawn(cfg.clone(), tx);
            app.gauge = 0.0;
            app.phase = Phase::Installing { step: 0, sub: None, log: Vec::new(), scroll: 0, rx, started: Instant::now() };
        }
        _ => {}
    }
    Ok(None)
}

// ------------------------------------------------------------------- draw ---

fn draw(f: &mut Frame, app: &mut App) {
    let area = f.area();
    let [header, body, footer] =
        Layout::vertical([Constraint::Length(1), Constraint::Min(5), Constraint::Length(1)]).areas(area);

    let version = std::fs::read_to_string("/etc/os-release")
        .ok()
        .and_then(|s| s.lines().find_map(|l| l.strip_prefix("VERSION_ID=").map(|v| v.trim_matches('"').to_string())))
        .unwrap_or_default();
    let rule = (header.width as usize).saturating_sub(18 + version.len());
    f.render_widget(
        Line::from(vec![
            Span::styled(" WIRED-INSTALL ", Style::new().fg(theme::PAPER).bold()),
            Span::styled("─".repeat(rule), Style::new().fg(theme::LINE)),
            Span::styled(format!(" {version} "), Style::new().fg(DIM)),
        ]),
        header,
    );

    if let Phase::Installing { step, sub, .. } = &app.phase {
        let target = ((*step as f64 + sub.as_ref().map(|s| s.0).unwrap_or(0.0)) / STEPS.len() as f64).min(1.0);
        app.gauge += (target - app.gauge) * 0.12;
    }
    match &app.phase {
        Phase::Menu => {
            if app.ui == Ui::Guided {
                guided::draw(f, body, app);
            } else {
                draw_menu(f, body, app);
            }
            let keys = if app.popup.is_some() {
                match app.popup {
                    Some(Popup::Select { .. }) => " Up/Down move   type to filter   Enter choose   Esc cancel",
                    Some(Popup::Input { .. }) => " Enter confirm   Ctrl+U clear   Esc cancel",
                    _ => " Enter close",
                }
            } else if app.ui == Ui::Guided {
                guided::footer(app)
            } else {
                " Up/Down move   Enter edit   i install   g guided   q quit"
            };
            f.render_widget(Line::styled(keys, Style::new().fg(DIM)), footer);
            if let Some(p) = app.popup.as_mut() {
                draw_popup(f, area, p);
            }
        }
        Phase::Installing { step, sub, log, scroll, started, .. } => {
            let anim = Anim { gauge: app.gauge, t: app.born.elapsed().as_secs_f64(), elapsed: started.elapsed() };
            draw_progress(f, body, *step, sub.as_ref(), log, *scroll, None, anim);
            f.render_widget(
                Line::styled(" Installing... don't turn off the computer   Up/Down/PgUp/PgDn scroll the log", Style::new().fg(DIM)),
                footer,
            );
        }
        Phase::Finished { ok, error, log, scroll, step, took } => {
            let step = if *ok { STEPS.len() } else { *step };
            let anim = Anim { gauge: if *ok { 1.0 } else { app.gauge }, t: app.born.elapsed().as_secs_f64(), elapsed: *took };
            draw_progress(f, body, step, None, log, *scroll, Some((*ok, error.clone())), anim);
            let keys = if *ok {
                " r reboot   q exit to shell   Up/Down scroll the log"
            } else {
                " b back to the settings   q exit to shell   Up/Down/PgUp/PgDn scroll the log"
            };
            f.render_widget(Line::styled(keys, Style::new().fg(DIM)), footer);
        }
    }
}

fn value_of(cfg: &Config, item: Item) -> (String, bool) {
    // (text, is_set)
    match item {
        Item::Keymap => (cfg.keymap.clone(), true),
        Item::Disk => match &cfg.disk {
            Some(d) => (format!("{} ({})", d.path, human(d.size)), true),
            None => ("not set".into(), false),
        },
        Item::Mode => (cfg.mode.label().into(), true),
        Item::Space => match cfg.mode {
            Mode::FreeSpace => match &cfg.free {
                Some(r) => (format!("new partition, {}", human(r.size())), true),
                None => ("not set".into(), false),
            },
            _ => match &cfg.root_part {
                Some(p) => (format!("{} (format)", p.path), true),
                None => ("not set".into(), false),
            },
        },
        Item::EspPart => match &cfg.esp_part {
            Some(p) => (format!("{} (keep)", p.path), true),
            None => ("not set".into(), false),
        },
        Item::DefaultBoot => ((if cfg.default_boot { "yes" } else { "no" }).into(), true),
        Item::Boot => (cfg.boot.label().into(), true),
        Item::Esp => (fmt_mib(cfg.esp_mib), true),
        Item::Filesystem => ((if cfg.fs == Fs::Btrfs { "Btrfs (snapshots)" } else { "ext4" }).into(), true),
        Item::Encrypt => ((if cfg.encrypt.is_some() { "LUKS2 (passphrase set)" } else { "off" }).into(), true),
        Item::Swap => (
            match cfg.swap {
                Swap::Zram => "zram (in RAM)".into(),
                Swap::File => format!("file, {}", fmt_mib(cfg.swap_mib)),
                Swap::Partition => format!("partition, {}", fmt_mib(cfg.swap_mib)),
                Swap::None => "none".into(),
            },
            true,
        ),
        Item::Steam => ((if cfg.steam { "yes" } else { "no" }).into(), true),
        Item::Mirror => {
            let short = cfg.mirror.trim_start_matches("https://").trim_start_matches("http://");
            (short.split('/').next().unwrap_or(short).to_string(), true)
        }
        Item::Desktop => (cfg.desktop.label().into(), true),
        Item::Packages => (if cfg.packages.is_empty() { "none".into() } else { cfg.packages.clone() }, true),
        Item::Locale => (cfg.locale.clone(), true),
        Item::Hostname => (cfg.hostname.clone(), true),
        Item::Timezone => (cfg.timezone.clone(), true),
        Item::RootPw => match cfg.root_password {
            Some(_) => ("set".into(), true),
            None => ("not set".into(), false),
        },
        Item::User => match &cfg.user {
            Some(u) => (u.name.clone(), true),
            None => ("none".into(), true),
        },
        Item::Kernel => (if cfg.kernel_params.is_empty() { "(none)".into() } else { cfg.kernel_params.clone() }, true),
        Item::Install | Item::Abort => (String::new(), true),
    }
}

fn draw_menu(f: &mut Frame, area: Rect, app: &mut App) {
    let [left, right] = Layout::horizontal([Constraint::Percentage(55), Constraint::Percentage(45)]).areas(area);

    let ready = app.cfg.problems().is_empty();
    let menu_items = items(&app.cfg);
    if app.menu.selected().unwrap_or(0) >= menu_items.len() {
        app.menu.select(Some(menu_items.len() - 1));
    }
    let items: Vec<ListItem> = menu_items
        .iter()
        .map(|&it| {
            let (val, set) = value_of(&app.cfg, it);
            let line = match it {
                Item::Install => Line::from(Span::styled(
                    "Install",
                    if ready { Style::new().fg(theme::OK).bold() } else { Style::new().fg(DIM) },
                )),
                Item::Abort => Line::from(Span::styled("Abort", Style::new().fg(theme::ACCENT_TEXT))),
                _ => Line::from(vec![
                    Span::raw(format!("{:<20}", it.title())),
                    Span::styled(val, if set { Style::new().fg(ACCENT2) } else { Style::new().fg(theme::WARN) }),
                ]),
            };
            ListItem::new(line)
        })
        .collect();
    let list = List::new(items)
        .block(Block::bordered().border_type(BorderType::Plain).title(" Settings ").border_style(Style::new().fg(ACCENT)))
        .highlight_style(Style::new().bg(theme::SURFACE).fg(theme::PAPER).bold())
        .highlight_symbol("┃ ");
    f.render_stateful_widget(list, left, &mut app.menu);

    let [help_area, plan_area] = Layout::vertical([Constraint::Length(6), Constraint::Min(4)]).areas(right);
    let sel = menu_items[app.menu.selected().unwrap_or(0)];
    f.render_widget(
        Paragraph::new(sel.help())
            .wrap(Wrap { trim: true })
            .block(Block::bordered().title(format!(" {} ", sel.title())).border_style(Style::new().fg(DIM))),
        help_area,
    );

    let mut lines = Vec::new();
    match &app.cfg.disk {
        None => lines.push(Line::styled("No disk selected.", Style::new().fg(theme::WARN))),
        Some(d) => {
            lines.push(Line::from(Span::styled(d.describe(), Style::new().bold())));
            lines.push(Line::raw(""));
            if app.cfg.mode.shared() {
                shared_layout_lines(app, &mut lines);
            } else {
                if !app.layout.parts.is_empty() {
                    lines.push(Line::styled(
                        format!("{} existing partition(s) will be DESTROYED", app.layout.parts.len()),
                        Style::new().fg(theme::ACCENT_TEXT).bold(),
                    ));
                }
                erase_layout_lines(app, &mut lines);
            }
            lines.push(Line::raw(""));
            lines.push(Line::styled("Bootloader: Limine", Style::new().fg(DIM)));
            lines.push(Line::styled("Base: Void Linux (glibc) + Wired kernel", Style::new().fg(DIM)));
            let desktop = match app.cfg.desktop.display_manager() {
                Some(dm) => format!("Desktop: {} ({dm})", app.cfg.desktop.label()),
                None => "Desktop: none (console)".into(),
            };
            lines.push(Line::styled(desktop, Style::new().fg(DIM)));
            let fw = if system::is_uefi() { "UEFI" } else { "BIOS" };
            lines.push(Line::styled(format!("This PC booted in {fw} mode"), Style::new().fg(DIM)));
            if app.online.0 {
                lines.push(Line::styled("Network: connected", Style::new().fg(DIM)));
            } else {
                lines.push(Line::styled(
                    "Network: not connected (plug in a cable, or quit and run: wifi)",
                    Style::new().fg(theme::WARN),
                ));
            }
            let wifi = std::fs::read_to_string("/etc/wpa_supplicant/wpa_supplicant.conf")
                .map(|t| install::parse_wpa_networks(&t))
                .unwrap_or_default();
            if !wifi.is_empty() {
                let names: Vec<&str> = wifi.iter().map(|n| n.ssid.as_str()).collect();
                lines.push(Line::styled(format!("Wi-Fi carried over: {}", names.join(", ")), Style::new().fg(DIM)));
            }
        }
    }
    f.render_widget(
        Paragraph::new(lines).block(Block::bordered().title(" Disk layout ").border_style(Style::new().fg(DIM))),
        plan_area,
    );
}

/// Erase mode: the partitions that will be created.
fn erase_layout_lines(app: &App, lines: &mut Vec<Line<'static>>) {
            for (i, p) in app.cfg.plan().iter().enumerate() {
                let size = if p.mib == 0 { "too small".to_string() } else { fmt_mib(p.mib) };
                lines.push(Line::from(vec![
                    Span::styled(format!("{:>2} ", i + 1), Style::new().fg(DIM)),
                    Span::raw(format!("{:<11}", p.label)),
                    Span::styled(format!("{:>10}", size), Style::new().fg(ACCENT2)),
                    Span::raw(format!("  {:<6}", p.fs)),
                    Span::styled(p.mount, Style::new().fg(ACCENT)),
                ]));
            }
}

/// Shared modes: every existing partition with what happens to it, in disk order.
fn shared_layout_lines(app: &App, lines: &mut Vec<Line<'static>>) {
    let cfg = &app.cfg;
    // (start, line) so the new partition sorts into place
    let mut rows: Vec<(u64, Line<'static>)> = Vec::new();
    for p in &app.layout.parts {
        let (tag, style) = if cfg.mode == Mode::Existing && cfg.root_part.as_ref().is_some_and(|r| r.index == p.index) {
            ("FORMAT -> /", Style::new().fg(theme::ACCENT_TEXT).bold())
        } else if cfg.esp_part.as_ref().is_some_and(|e| e.index == p.index) {
            ("shared -> /boot", Style::new().fg(ACCENT))
        } else {
            ("keep", Style::new().fg(theme::OK))
        };
        let what = if p.label.is_empty() { p.fs.clone() } else { format!("{} '{}'", p.fs, p.label) };
        rows.push((
            p.start_lba,
            // the tag goes first: on narrow screens the end of the line gets clipped
            Line::from(vec![
                Span::styled(format!("{:>2} ", p.index), Style::new().fg(DIM)),
                Span::styled(format!("{tag:<16}"), style),
                Span::styled(format!("{:>10}", human(p.size())), Style::new().fg(ACCENT2)),
                Span::raw(format!("  {what}")),
            ]),
        ));
    }
    if cfg.mode == Mode::FreeSpace {
        if let Some(r) = &cfg.free {
            rows.push((
                r.start_lba,
                Line::from(vec![
                    Span::styled(" + ", Style::new().fg(theme::WARN)),
                    Span::styled(format!("{:<16}", "NEW -> /"), Style::new().fg(theme::WARN).bold()),
                    Span::styled(format!("{:>10}", human(r.size())), Style::new().fg(ACCENT2)),
                    Span::raw(format!("  {} 'wired'", cfg.root_fs_label())),
                ]),
            ));
        }
    }
    rows.sort_by_key(|(s, _)| *s);
    lines.extend(rows.into_iter().map(|(_, l)| l));
}



fn centered(area: Rect, w: u16, h: u16) -> Rect {
    let w = w.min(area.width.saturating_sub(2));
    let h = h.min(area.height.saturating_sub(2));
    Rect { x: area.x + (area.width - w) / 2, y: area.y + (area.height - h) / 2, width: w, height: h }
}

fn draw_popup(f: &mut Frame, area: Rect, p: &mut Popup) {
    match p {
        Popup::Message { title, lines } => {
            let r = centered(area, 60, lines.len() as u16 + 4);
            f.render_widget(Clear, r);
            let text: Vec<Line> = lines.iter().map(|l| Line::raw(l.as_str())).collect();
            f.render_widget(
                Paragraph::new(text)
                    .wrap(Wrap { trim: false })
                    .block(Block::bordered().title(format!(" {title} ")).border_style(Style::new().fg(theme::WARN))),
                r,
            );
        }
        Popup::Select { title, items, state, filter, .. } => {
            let visible = filtered(items, filter);
            let width = items.iter().map(|s| s.len()).max().unwrap_or(10).max(title.len() + 4).max(30) as u16 + 6;
            let r = centered(area, width, (visible.len() as u16 + 3).clamp(6, 22));
            f.render_widget(Clear, r);
            let [list_area, filter_area] = Layout::vertical([Constraint::Min(1), Constraint::Length(1)])
                .areas(Block::bordered().inner(r));
            f.render_widget(
                Block::bordered().title(format!(" {title} ")).border_style(Style::new().fg(ACCENT)),
                r,
            );
            let list_items: Vec<ListItem> = visible.iter().map(|&i| ListItem::new(items[i].as_str())).collect();
            let list = List::new(list_items)
                .highlight_style(Style::new().bg(theme::SURFACE).fg(theme::PAPER).bold())
                .highlight_symbol("┃ ");
            f.render_stateful_widget(list, list_area, state);
            let ftext = if filter.is_empty() {
                Line::styled("type to filter", Style::new().fg(DIM))
            } else {
                Line::from(vec![Span::styled("filter: ", Style::new().fg(DIM)), Span::raw(filter.as_str())])
            };
            f.render_widget(ftext, filter_area);
        }
        Popup::Input { title, prompt, value, masked, error, .. } => {
            let r = centered(area, 72, 10);
            f.render_widget(Clear, r);
            let shown = if *masked { "*".repeat(value.chars().count()) } else { value.clone() };
            let mut lines = vec![
                Line::raw(prompt.as_str()),
                Line::from(vec![
                    Span::styled("> ", Style::new().fg(ACCENT)),
                    Span::raw(shown),
                    Span::styled("_", Style::new().add_modifier(Modifier::SLOW_BLINK)),
                ]),
            ];
            if let Some(e) = error {
                lines.push(Line::styled(e.as_str(), Style::new().fg(theme::ACCENT_TEXT)));
            }
            f.render_widget(
                Paragraph::new(lines)
                    .wrap(Wrap { trim: false })
                    .block(Block::bordered().title(format!(" {title} ")).border_style(Style::new().fg(ACCENT))),
                r,
            );
        }
    }
}

struct Anim {
    gauge: f64,
    t: f64,
    elapsed: Duration,
}

const TIPS: &[&str] = &[
    "w -Syu updates everything: Void's packages, Wired's kernel and Wired itself.",
    "w -S name installs a package, w -Ss word searches, w -R name removes one.",
    "With Btrfs, wired-snapshot rollback undoes the last update.",
    "fetch shows what this machine is running.",
    "The previous kernel stays in the boot menu, in case an update misbehaves.",
    "No cable? wifi lists the networks around and connects to one.",
    "The full install log ends up in /var/log/wired-install.log.",
];

#[allow(clippy::too_many_arguments)]
fn draw_progress(
    f: &mut Frame,
    area: Rect,
    step: usize,
    sub: Option<&(f64, String)>,
    log: &[String],
    scroll: usize,
    done: Option<(bool, Option<String>)>,
    anim: Anim,
) {
    let [top, gauge_area, tip_area, log_area] = Layout::vertical([
        Constraint::Length(STEPS.len() as u16 + 2),
        Constraint::Length(2),
        Constraint::Length(1),
        Constraint::Min(3),
    ])
    .areas(area);

    let ok = done.as_ref().is_some_and(|d| d.0);
    let failed = matches!(done, Some((false, _)));
    let lines: Vec<Line> = STEPS
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let num = format!("{:02} ", i + 1);
            let name = s.to_uppercase();
            let mut spans = if ok || i < step {
                vec![
                    Span::raw("  "),
                    Span::styled(num, Style::new().fg(theme::MUTED_LIGHT)),
                    Span::styled(format!("{name:<28}"), Style::new().fg(DIM)),
                    Span::styled("√", Style::new().fg(theme::OK)),
                ]
            } else if i == step && failed {
                vec![
                    Span::styled("┃ ", Style::new().fg(ACCENT)),
                    Span::styled(num, Style::new().fg(theme::ACCENT_TEXT)),
                    Span::styled(format!("{name:<28}"), Style::new().fg(theme::PAPER).bold()),
                    Span::styled("×", Style::new().fg(theme::ACCENT_TEXT).bold()),
                ]
            } else if i == step && done.is_none() {
                vec![
                    Span::styled("┃ ", Style::new().fg(ACCENT)),
                    Span::styled(num, Style::new().fg(DIM)),
                    Span::styled(format!("{name:<28}"), Style::new().fg(theme::PAPER).bold()),
                    Span::styled(guided::spinner(anim.t), Style::new().fg(theme::PAPER)),
                ]
            } else {
                vec![
                    Span::raw("  "),
                    Span::styled(num, Style::new().fg(theme::MUTED_LIGHT)),
                    Span::styled(name, Style::new().fg(theme::MUTED_LIGHT)),
                ]
            };
            if i == step
                && done.is_none()
                && let Some((_, label)) = sub
            {
                spans.push(Span::styled(format!("  {label}"), Style::new().fg(DIM)));
            }
            Line::from(spans)
        })
        .collect();
    let secs = anim.elapsed.as_secs();
    let clock = format!(" {:02}:{:02} ", secs / 60, secs % 60);
    let title = match &done {
        None => " INSTALLING ",
        Some((true, _)) => " INSTALLED ",
        Some((false, _)) => " FAILED ",
    };
    f.render_widget(
        Paragraph::new(lines).block(
            Block::bordered()
                .border_type(BorderType::Plain)
                .title(Line::styled(title, Style::new().fg(theme::PAPER).bold()))
                .title_top(Line::styled(clock, Style::new().fg(DIM)).right_aligned())
                .border_style(Style::new().fg(theme::LINE)),
        ),
        top,
    );

    let ratio = if ok { 1.0 } else { anim.gauge.clamp(0.0, 1.0) };
    let w = gauge_area.width.saturating_sub(10) as usize;
    let filled = ((ratio * w as f64) as usize).min(w);
    let mut bar = vec![Span::raw("  ")];
    if filled > 0 {
        bar.push(Span::styled("━".repeat(filled - 1), Style::new().fg(theme::PAPER)));
        let tip = if ok { theme::PAPER } else if failed { theme::ACCENT_TEXT } else { ACCENT };
        bar.push(Span::styled("━", Style::new().fg(tip)));
    }
    bar.push(Span::styled("─".repeat(w - filled), Style::new().fg(theme::LINE)));
    bar.push(Span::styled(format!(" {:>3.0}%", ratio * 100.0), Style::new().fg(theme::PAPER)));
    let counter = format!("  {:02} / {:02}  {}", (step + usize::from(!ok && done.is_none())).min(STEPS.len()), STEPS.len(), STEPS.get(step).copied().unwrap_or("done"));
    f.render_widget(
        Paragraph::new(vec![Line::from(bar), Line::styled(counter, Style::new().fg(DIM))]),
        gauge_area,
    );

    if done.is_none() {
        let tip = TIPS[(anim.elapsed.as_secs() / 9) as usize % TIPS.len()];
        f.render_widget(
            Line::from(vec![Span::styled("  TIP   ", Style::new().fg(theme::MUTED_LIGHT)), Span::styled(tip, Style::new().fg(DIM))]),
            tip_area,
        );
    }

    let version = std::fs::read_to_string("/etc/os-release")
        .ok()
        .and_then(|s| s.lines().find_map(|l| l.strip_prefix("VERSION_ID=").map(|v| v.trim_matches('"').to_string())))
        .unwrap_or_default();
    let mut head: Vec<Line> = Vec::new();
    match &done {
        Some((true, _)) if scroll == 0 => {
            head = vec![
                Line::styled(format!("Wired Linux {version} is installed."), Style::new().fg(theme::PAPER).bold()),
                Line::styled(format!("Took {}:{:02}.", secs / 60, secs % 60), Style::new().fg(DIM)),
                Line::raw(""),
                Line::raw("Remove the install media, then press r to reboot."),
                Line::styled("Press q to go back to the live shell.", Style::new().fg(DIM)),
            ];
        }
        Some((false, Some(e))) => {
            head = vec![
                Line::styled(format!("× {e}"), Style::new().fg(theme::ACCENT_TEXT).bold()),
                Line::styled(format!("Full log: {}", install::LOG_FILE), Style::new().fg(DIM)),
                Line::raw(""),
            ];
        }
        _ => {}
    }
    let h = (log_area.height.saturating_sub(2) as usize).saturating_sub(head.len());
    let end = log.len().saturating_sub(scroll);
    let begin = end.saturating_sub(h);
    let mut text = head;
    if !matches!(&done, Some((true, _))) || scroll > 0 {
        text.extend(log[begin..end].iter().map(|l| Line::styled(l.as_str(), Style::new().fg(DIM))));
    }
    let title = if scroll > 0 {
        format!(" LOG  {}-{} / {}  End to follow ", begin + 1, end, log.len())
    } else {
        " LOG ".to_string()
    };
    f.render_widget(
        Paragraph::new(text).block(
            Block::bordered()
                .border_type(BorderType::Plain)
                .title(Line::styled(title, Style::new().fg(DIM)))
                .border_style(Style::new().fg(theme::LINE)),
        ),
        log_area,
    );
}
