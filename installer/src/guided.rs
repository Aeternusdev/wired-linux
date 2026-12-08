use std::sync::mpsc::{self, Receiver};
use std::time::Instant;

use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Paragraph, Widget, Wrap};

use super::{ACCENT, ACCENT2, App, DIM, Exit, Item, Ui, autopick, open_item, set_disk};
use crate::install::{self, Desktop, Fs, Mode, User};
use crate::system::{self, Disk, human};

const SLIDE_MS: f64 = 260.0;
const BAR_MS: f64 = 700.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Welcome,
    Language,
    Network,
    Disk,
    Desktop,
    Account,
    Security,
    Review,
}

const PAGES: [Page; 8] =
    [Page::Welcome, Page::Language, Page::Network, Page::Disk, Page::Desktop, Page::Account, Page::Security, Page::Review];

impl Page {
    fn title(self) -> &'static str {
        match self {
            Page::Welcome => "Welcome",
            Page::Language => "Language",
            Page::Network => "Network",
            Page::Disk => "Disk",
            Page::Desktop => "Desktop",
            Page::Account => "Account",
            Page::Security => "Security",
            Page::Review => "Review",
        }
    }

    fn heading(self) -> &'static str {
        match self {
            Page::Welcome => "",
            Page::Language => "Language and region",
            Page::Network => "Internet connection",
            Page::Disk => "Where should Wired Linux go?",
            Page::Desktop => "Pick a desktop",
            Page::Account => "Create your account",
            Page::Security => "Security and storage",
            Page::Review => "Ready to install",
        }
    }

    fn subheading(self) -> &'static str {
        match self {
            Page::Welcome => "",
            Page::Language => "The keyboard layout is applied right away, so you can type your passwords with it.",
            Page::Network => "Wired Linux is downloaded while it installs, so it needs the internet.",
            Page::Disk => "Pick the disk, then how to use it. Nothing is written until the last step.",
            Page::Desktop => "The graphical environment you'll log into. You can add others later with w -S.",
            Page::Account => "Your everyday user can run administrator commands with sudo.",
            Page::Security => "Both are optional. The defaults are a good start.",
            Page::Review => "Check everything below. Installing starts only after you confirm.",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum F {
    Test,
    User,
    Pw,
    Pw2,
    Host,
    RootPw,
    RootPw2,
    Luks,
    Luks2,
}

#[derive(Clone, Copy)]
enum Act {
    Next,
    Advanced,
    Shell,
    Open(Item),
    Disk(usize),
    Mode(Mode),
    Desktop(Desktop),
    Steam,
    Encrypt,
    Btrfs,
    RootSame,
    Retry,
    Install,
}

enum Row {
    Gap,
    Note(Line<'static>),
    Button { text: String, act: Act, primary: bool },
    Radio { text: String, detail: String, on: bool, enabled: bool, act: Act },
    Check { text: String, detail: String, on: bool, act: Act },
    Value { label: String, value: String, act: Act },
    Input { label: String, f: F, masked: bool },
}

impl Row {
    fn selectable(&self) -> bool {
        match self {
            Row::Gap | Row::Note(_) => false,
            Row::Radio { enabled, .. } => *enabled,
            _ => true,
        }
    }
}

enum Net {
    Idle,
    Checking(Instant, Receiver<Result<(), String>>),
    Ok,
    Failed(String),
}

pub struct Guided {
    pub page: usize,
    from: usize,
    since: Instant,
    focus: [usize; PAGES.len()],
    fields: [String; 9],
    root_same: bool,
    encrypt: bool,
    error: Option<String>,
    net: Net,
    was_online: bool,
    bar_since: Instant,
    disks: Vec<Disk>,
    born: Instant,
}

impl Guided {
    pub fn new() -> Self {
        let now = Instant::now();
        Guided {
            page: 0,
            from: 0,
            since: now,
            focus: [0; PAGES.len()],
            fields: Default::default(),
            root_same: true,
            encrypt: false,
            error: None,
            net: Net::Idle,
            was_online: false,
            bar_since: now,
            disks: Vec::new(),
            born: now,
        }
    }

    fn field(&self, f: F) -> &str {
        &self.fields[f as usize]
    }

    fn field_mut(&mut self, f: F) -> &mut String {
        &mut self.fields[f as usize]
    }
}

fn ease(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

fn secs(since: Instant) -> f64 {
    since.elapsed().as_secs_f64()
}

pub fn spinner(t: f64) -> &'static str {
    const FRAMES: [&str; 4] = ["■  ", " ■ ", "  ■", " ■ "];
    FRAMES[(t * 8.0) as usize % FRAMES.len()]
}


pub fn tick(app: &mut App) {
    let g = &mut app.guided;
    if let Net::Checking(_, rx) = &g.net
        && let Ok(r) = rx.try_recv()
    {
        g.net = match r {
            Ok(()) => Net::Ok,
            Err(e) => Net::Failed(e),
        };
    }
    let online = app.online.0;
    if online && !g.was_online && matches!(g.net, Net::Failed(_) | Net::Idle) && PAGES[g.page] == Page::Network {
        start_check(app);
    }
    app.guided.was_online = online;
}

fn start_check(app: &mut App) {
    let (tx, rx) = mpsc::channel();
    let mirror = app.cfg.mirror.clone();
    std::thread::spawn(move || {
        let _ = tx.send(install::check_mirror(&mirror));
    });
    app.guided.net = Net::Checking(Instant::now(), rx);
}

fn go(app: &mut App, to: usize) {
    let g = &mut app.guided;
    if to == g.page || to >= PAGES.len() {
        return;
    }
    g.from = g.page;
    g.page = to;
    g.since = Instant::now();
    g.error = None;
    match PAGES[to] {
        Page::Network if !matches!(app.guided.net, Net::Ok | Net::Checking(..)) => start_check(app),
        Page::Disk => {
            app.guided.disks = system::disks();
            app.guided.bar_since = Instant::now();
        }
        Page::Account => {
            if app.guided.field(F::Host).is_empty() {
                *app.guided.field_mut(F::Host) = app.cfg.hostname.clone();
            }
            if let Some(u) = &app.cfg.user
                && app.guided.field(F::User).is_empty()
            {
                *app.guided.field_mut(F::User) = u.name.clone();
            }
        }
        Page::Review => app.guided.bar_since = Instant::now(),
        _ => {}
    }
}

fn next(app: &mut App) {
    let page = PAGES[app.guided.page];
    match leave(app, page) {
        Ok(()) => go(app, app.guided.page + 1),
        Err(e) => app.guided.error = Some(e),
    }
}

fn back(app: &mut App) {
    if app.guided.page > 0 {
        go(app, app.guided.page - 1);
    }
}

fn leave(app: &mut App, page: Page) -> Result<(), String> {
    let g = &app.guided;
    let cfg = &mut app.cfg;
    match page {
        Page::Disk => {
            if cfg.disk.is_none() {
                return Err("pick a disk".into());
            }
            match cfg.mode {
                Mode::Erase => {}
                Mode::FreeSpace if cfg.free.is_none() => return Err("pick the free space to use".into()),
                Mode::Existing if cfg.root_part.is_none() => return Err("pick the partition to replace".into()),
                _ => {}
            }
            if cfg.mode.shared() && cfg.esp_part.is_none() {
                return Err("pick the EFI partition to share".into());
            }
        }
        Page::Desktop => {
            if !cfg.desktop.graphical() {
                cfg.steam = false;
            }
        }
        Page::Account => {
            let name = g.field(F::User).trim().to_string();
            system::valid_username(&name).map_err(|e| format!("username: {e}"))?;
            let pw = g.field(F::Pw).to_string();
            if pw.is_empty() {
                return Err("choose a password".into());
            }
            if pw != g.field(F::Pw2) {
                return Err("the two passwords don't match".into());
            }
            let host = g.field(F::Host).trim().to_string();
            system::valid_hostname(&host).map_err(|e| format!("computer name: {e}"))?;
            let root = if g.root_same {
                pw.clone()
            } else {
                let r = g.field(F::RootPw).to_string();
                if r.is_empty() {
                    return Err("choose a root password".into());
                }
                if r != g.field(F::RootPw2) {
                    return Err("the two root passwords don't match".into());
                }
                r
            };
            cfg.user = Some(User { name, password: pw });
            cfg.root_password = Some(root);
            cfg.hostname = host;
        }
        Page::Security => {
            if g.encrypt {
                let p = g.field(F::Luks).to_string();
                if p.chars().count() < 8 {
                    return Err("the encryption passphrase needs at least 8 characters".into());
                }
                if p != g.field(F::Luks2) {
                    return Err("the two passphrases don't match".into());
                }
                cfg.encrypt = Some(p);
            } else {
                cfg.encrypt = None;
            }
        }
        _ => {}
    }
    Ok(())
}


fn rows(app: &App, page: Page) -> Vec<Row> {
    let g = &app.guided;
    let cfg = &app.cfg;
    let mut v = Vec::new();
    let cont = || Row::Button { text: "Continue".into(), act: Act::Next, primary: true };
    match page {
        Page::Welcome => {
            v.push(Row::Button { text: "Install Wired Linux".into(), act: Act::Next, primary: true });
            v.push(Row::Button { text: "All settings on one screen (advanced)".into(), act: Act::Advanced, primary: false });
            v.push(Row::Button { text: "Exit to the live shell".into(), act: Act::Shell, primary: false });
        }
        Page::Language => {
            v.push(Row::Value { label: "Keyboard".into(), value: cfg.keymap.clone(), act: Act::Open(Item::Keymap) });
            v.push(Row::Value { label: "Language".into(), value: cfg.locale.clone(), act: Act::Open(Item::Locale) });
            v.push(Row::Value { label: "Timezone".into(), value: cfg.timezone.clone(), act: Act::Open(Item::Timezone) });
            v.push(Row::Gap);
            v.push(Row::Input { label: "Try it".into(), f: F::Test, masked: false });
            v.push(Row::Gap);
            v.push(cont());
        }
        Page::Network => {
            v.push(Row::Button { text: "Check again".into(), act: Act::Retry, primary: false });
            v.push(Row::Gap);
            v.push(cont());
        }
        Page::Disk => {
            v.push(Row::Note(Line::styled("Disk", Style::new().fg(DIM))));
            for (i, d) in g.disks.iter().enumerate() {
                let on = cfg.disk.as_ref().is_some_and(|c| c.path == d.path);
                let rm = if d.removable { ", removable" } else { "" };
                v.push(Row::Radio {
                    text: format!("{}  {}", d.path, human(d.size)),
                    detail: format!("{}{rm}", d.model),
                    on,
                    enabled: true,
                    act: Act::Disk(i),
                });
            }
            if g.disks.is_empty() {
                v.push(Row::Note(Line::styled("No disk was found.", Style::new().fg(Color::Yellow))));
            }
            if cfg.disk.is_some() {
                v.push(Row::Gap);
                v.push(Row::Note(Line::styled("How", Style::new().fg(DIM))));
                let share_ok = app.layout.gpt && system::is_uefi();
                let why = if !system::is_uefi() {
                    "needs this PC started in UEFI mode"
                } else {
                    "needs a GPT disk"
                };
                for m in Mode::ALL {
                    let (text, detail) = match m {
                        Mode::Erase => ("Erase the disk and install", "everything on it is deleted"),
                        Mode::FreeSpace => ("Install alongside", "in unallocated space, keeps the rest"),
                        Mode::Existing => ("Replace a partition", "formats one partition, keeps the rest"),
                    };
                    let enabled = !m.shared() || share_ok;
                    v.push(Row::Radio {
                        text: text.into(),
                        detail: if enabled { detail.into() } else { why.into() },
                        on: cfg.mode == m,
                        enabled,
                        act: Act::Mode(m),
                    });
                }
                if cfg.mode.shared() {
                    v.push(Row::Gap);
                    let target = match cfg.mode {
                        Mode::FreeSpace => cfg.free.as_ref().map(|r| format!("new partition, {}", human(r.size()))),
                        _ => cfg.root_part.as_ref().map(|p| format!("{} ({}, {})", p.path, p.fs, human(p.size()))),
                    };
                    v.push(Row::Value {
                        label: "Install to".into(),
                        value: target.unwrap_or_else(|| "choose...".into()),
                        act: Act::Open(Item::Space),
                    });
                    v.push(Row::Value {
                        label: "EFI partition".into(),
                        value: cfg.esp_part.as_ref().map(|p| p.path.clone()).unwrap_or_else(|| "choose...".into()),
                        act: Act::Open(Item::EspPart),
                    });
                    v.push(Row::Value {
                        label: "Start Wired first".into(),
                        value: (if cfg.default_boot { "yes" } else { "no" }).into(),
                        act: Act::Open(Item::DefaultBoot),
                    });
                }
            }
            v.push(Row::Gap);
            v.push(cont());
        }
        Page::Desktop => {
            for d in Desktop::ALL {
                let detail = match d {
                    Desktop::Gnome => "modern and simple, Wayland",
                    Desktop::Plasma => "familiar and very configurable, Wayland",
                    Desktop::Xfce => "light and classic, X11",
                    Desktop::Sway => "tiling, keyboard driven, Wayland",
                    Desktop::Labwc => "minimal floating windows, Wayland",
                    Desktop::None => "console only",
                };
                v.push(Row::Radio {
                    text: d.label().into(),
                    detail: detail.into(),
                    on: cfg.desktop == d,
                    enabled: true,
                    act: Act::Desktop(d),
                });
            }
            v.push(Row::Gap);
            if cfg.desktop.graphical() {
                v.push(Row::Check {
                    text: "Steam".into(),
                    detail: "games, with the 32-bit libraries they need".into(),
                    on: cfg.steam,
                    act: Act::Steam,
                });
                v.push(Row::Gap);
            }
            v.push(cont());
        }
        Page::Account => {
            v.push(Row::Input { label: "Username".into(), f: F::User, masked: false });
            v.push(Row::Input { label: "Password".into(), f: F::Pw, masked: true });
            v.push(Row::Input { label: "Again".into(), f: F::Pw2, masked: true });
            v.push(Row::Gap);
            v.push(Row::Input { label: "Computer name".into(), f: F::Host, masked: false });
            v.push(Row::Gap);
            v.push(Row::Check {
                text: "Same password for root".into(),
                detail: "the administrator account".into(),
                on: g.root_same,
                act: Act::RootSame,
            });
            if !g.root_same {
                v.push(Row::Input { label: "Root password".into(), f: F::RootPw, masked: true });
                v.push(Row::Input { label: "Again".into(), f: F::RootPw2, masked: true });
            }
            v.push(Row::Gap);
            v.push(cont());
        }
        Page::Security => {
            v.push(Row::Check {
                text: "Encrypt the system".into(),
                detail: "LUKS2, a passphrase at every boot".into(),
                on: g.encrypt,
                act: Act::Encrypt,
            });
            if g.encrypt {
                v.push(Row::Input { label: "Passphrase".into(), f: F::Luks, masked: true });
                v.push(Row::Input { label: "Again".into(), f: F::Luks2, masked: true });
            }
            v.push(Row::Gap);
            v.push(Row::Check {
                text: "Snapshots (Btrfs)".into(),
                detail: "undo a bad update".into(),
                on: cfg.fs == Fs::Btrfs,
                act: Act::Btrfs,
            });
            v.push(Row::Gap);
            v.push(cont());
        }
        Page::Review => {
            v.push(Row::Button { text: "Install now".into(), act: Act::Install, primary: true });
            v.push(Row::Button { text: "Fine-tune everything (advanced)".into(), act: Act::Advanced, primary: false });
        }
    }
    v
}

fn selectable(rows: &[Row]) -> Vec<usize> {
    rows.iter().enumerate().filter(|(_, r)| r.selectable()).map(|(i, _)| i).collect()
}

fn focused_row(app: &App) -> Option<(usize, Vec<Row>)> {
    let page = PAGES[app.guided.page];
    let rows = rows(app, page);
    let sel = selectable(&rows);
    if sel.is_empty() {
        return None;
    }
    let f = app.guided.focus[app.guided.page].min(sel.len() - 1);
    Some((sel[f], rows))
}


pub fn on_key(app: &mut App, k: KeyEvent) {
    app.guided.error = None;
    let page = app.guided.page;
    let Some((ri, rows)) = focused_row(app) else {
        match k.code {
            KeyCode::Esc | KeyCode::Left => back(app),
            KeyCode::Right | KeyCode::Enter => next(app),
            _ => {}
        }
        return;
    };
    let n = selectable(&rows).len();
    let focus = app.guided.focus[page].min(n - 1);
    let move_by = |app: &mut App, d: isize| {
        let f = (focus as isize + d).rem_euclid(n as isize) as usize;
        app.guided.focus[page] = f;
    };

    if let Row::Input { f, .. } = rows[ri] {
        match k.code {
            KeyCode::Char('u') if k.modifiers.contains(KeyModifiers::CONTROL) => app.guided.field_mut(f).clear(),
            KeyCode::Char(c) if !c.is_control() => {
                if app.guided.field(f).chars().count() < 128 {
                    app.guided.field_mut(f).push(c);
                }
            }
            KeyCode::Backspace => {
                app.guided.field_mut(f).pop();
            }
            KeyCode::Enter | KeyCode::Down | KeyCode::Tab => move_by(app, 1),
            KeyCode::Up | KeyCode::BackTab => move_by(app, -1),
            KeyCode::Esc => back(app),
            KeyCode::PageDown => next(app),
            KeyCode::PageUp => back(app),
            _ => {}
        }
        return;
    }

    match k.code {
        KeyCode::Up | KeyCode::Char('k') | KeyCode::BackTab => move_by(app, -1),
        KeyCode::Down | KeyCode::Char('j') | KeyCode::Tab => move_by(app, 1),
        KeyCode::Home => app.guided.focus[page] = 0,
        KeyCode::End => app.guided.focus[page] = n - 1,
        KeyCode::Right | KeyCode::PageDown if page > 0 && PAGES[page] != Page::Review => next(app),
        KeyCode::Left | KeyCode::Esc | KeyCode::Backspace | KeyCode::PageUp => back(app),
        KeyCode::Char('q') => app.quit = Some(Exit::Shell),
        KeyCode::Enter | KeyCode::Char(' ') => {
            let act = match &rows[ri] {
                Row::Button { act, .. } | Row::Radio { act, .. } | Row::Check { act, .. } | Row::Value { act, .. } => *act,
                _ => return,
            };
            activate(app, act);
        }
        _ => {}
    }
}

fn activate(app: &mut App, act: Act) {
    match act {
        Act::Next => next(app),
        Act::Advanced => app.ui = Ui::Advanced,
        Act::Shell => app.quit = Some(Exit::Shell),
        Act::Open(item) => open_item(app, item),
        Act::Disk(i) => {
            let d = app.guided.disks.get(i).cloned();
            if d.as_ref().map(|d| &d.path) != app.cfg.disk.as_ref().map(|d| &d.path) {
                set_disk(app, d);
                app.guided.bar_since = Instant::now();
            }
        }
        Act::Mode(m) => {
            if app.cfg.mode != m {
                app.cfg.mode = m;
                autopick(app);
                app.guided.bar_since = Instant::now();
            }
        }
        Act::Desktop(d) => app.cfg.desktop = d,
        Act::Steam => app.cfg.steam = !app.cfg.steam,
        Act::Encrypt => app.guided.encrypt = !app.guided.encrypt,
        Act::Btrfs => app.cfg.fs = if app.cfg.fs == Fs::Btrfs { Fs::Ext4 } else { Fs::Btrfs },
        Act::RootSame => app.guided.root_same = !app.guided.root_same,
        Act::Retry => start_check(app),
        Act::Install => open_item(app, Item::Install),
    }
}

pub fn footer(app: &App) -> &'static str {
    match focused_row(app) {
        Some((ri, rows)) if matches!(rows[ri], Row::Input { .. }) => {
            " type   Enter/Down next field   Up previous   PgDn continue   Esc back"
        }
        _ if app.guided.page == 0 => " Up/Down move   Enter choose   q quit",
        _ if PAGES[app.guided.page] == Page::Review => " Up/Down move   Enter choose   Left/Esc back   q quit",
        _ => " Up/Down move   Enter/Space choose   Right continue   Left/Esc back   q quit",
    }
}


pub fn draw(f: &mut Frame, area: Rect, app: &App) {
    let g = &app.guided;
    let [steps, body, err] =
        Layout::vertical([Constraint::Length(2), Constraint::Min(5), Constraint::Length(1)]).areas(area);
    draw_steps(f.buffer_mut(), steps, app);

    let t = secs(g.since) * 1000.0 / SLIDE_MS;
    if t < 1.0 && g.from != g.page {
        let mut old = Buffer::empty(body);
        let mut new = Buffer::empty(body);
        draw_page(&mut old, body, app, PAGES[g.from], false);
        draw_page(&mut new, body, app, PAGES[g.page], true);
        let dir: f64 = if g.page > g.from { 1.0 } else { -1.0 };
        let w = body.width as f64;
        let off_new = ((1.0 - ease(t)) * w * dir).round() as i32;
        let off_old = off_new - (w * dir) as i32;
        let out = f.buffer_mut();
        for y in body.y..body.y + body.height {
            for x in body.x..body.x + body.width {
                let rel = (x - body.x) as i32;
                let (src, sx) = if dir > 0.0 {
                    if rel >= off_new { (&new, rel - off_new) } else { (&old, rel - off_old) }
                } else if rel < off_new + body.width as i32 {
                    (&new, rel - off_new)
                } else {
                    (&old, rel - off_old)
                };
                if sx < 0 || sx >= body.width as i32 {
                    continue;
                }
                if let (Some(c), Some(o)) = (src.cell((body.x + sx as u16, y)), out.cell_mut((x, y))) {
                    *o = c.clone();
                }
            }
        }
    } else {
        draw_page(f.buffer_mut(), body, app, PAGES[g.page], true);
    }

    if let Some(e) = &g.error {
        Line::from(vec![Span::styled("  ! ", Style::new().fg(Color::Red).bold()), Span::styled(e.clone(), Style::new().fg(Color::Red))])
            .render(err, f.buffer_mut());
    }
}

fn draw_steps(buf: &mut Buffer, area: Rect, app: &App) {
    let g = &app.guided;
    if g.page == 0 {
        return;
    }
    let mut spans = vec![Span::raw(" ")];
    let full: usize = PAGES[1..].iter().map(|p| p.title().len() + 5).sum();
    let compact = full > area.width as usize;
    for (i, p) in PAGES.iter().enumerate().skip(1) {
        let (mark, style) = if i < g.page {
            ("√", Style::new().fg(Color::Green))
        } else if i == g.page {
            ("►", Style::new().fg(Color::Black).bg(ACCENT).bold())
        } else {
            ("·", Style::new().fg(DIM))
        };
        if compact && i != g.page {
            spans.push(Span::styled(format!(" {mark} "), style));
        } else {
            spans.push(Span::styled(format!(" {mark} {} ", p.title()), style));
        }
        if i < PAGES.len() - 1 {
            let done = i < g.page;
            spans.push(Span::styled("─", Style::new().fg(if done { Color::Green } else { DIM })));
        }
    }
    Line::from(spans).render(Rect { height: 1, ..area }, buf);
    let total = (PAGES.len() - 2) as f64;
    let target = (g.page - 1) as f64 / total;
    let prev = (g.from.max(1) - 1) as f64 / total;
    let t = ease(secs(g.since) * 1000.0 / (SLIDE_MS * 2.0));
    let ratio = prev + (target - prev) * t;
    let w = area.width.saturating_sub(2) as usize;
    let filled = (ratio * w as f64).round() as usize;
    let bar = Line::from(vec![
        Span::raw(" "),
        Span::styled("▀".repeat(filled), Style::new().fg(ACCENT)),
        Span::styled("▀".repeat(w - filled.min(w)), Style::new().fg(Color::DarkGray)),
    ]);
    bar.render(Rect { y: area.y + 1, height: 1, ..area }, buf);
}

fn container(area: Rect, max: u16) -> Rect {
    let w = area.width.min(max);
    Rect { x: area.x + (area.width - w) / 2, width: w, ..area }
}

fn draw_page(buf: &mut Buffer, area: Rect, app: &App, page: Page, live: bool) {
    let area = container(area, 110);
    if page == Page::Welcome {
        draw_welcome(buf, area, app, live);
        return;
    }
    let [head, _, main] =
        Layout::vertical([Constraint::Length(2), Constraint::Length(1), Constraint::Min(3)]).areas(area);
    let head = Rect { x: head.x + 2, width: head.width.saturating_sub(4), ..head };
    Paragraph::new(vec![
        Line::styled(page.heading(), Style::new().fg(Color::White).add_modifier(Modifier::BOLD)),
        Line::styled(page.subheading(), Style::new().fg(DIM)),
    ])
    .render(head, buf);

    let [left, right] = Layout::horizontal([Constraint::Percentage(52), Constraint::Percentage(48)]).areas(main);
    let left = Rect { x: left.x + 1, width: left.width.saturating_sub(1), ..left };
    let rows = rows(app, page);
    draw_rows(buf, left, app, &rows, page, live);
    let info = Block::bordered().border_type(BorderType::Rounded).border_style(Style::new().fg(DIM));
    let inner = info.inner(right);
    info.render(right, buf);
    let inner = Rect { x: inner.x + 1, width: inner.width.saturating_sub(2), ..inner };
    match page {
        Page::Language => info_language(buf, inner, app),
        Page::Network => info_network(buf, inner, app),
        Page::Disk => info_disk(buf, inner, app),
        Page::Desktop => info_desktop(buf, inner, app),
        Page::Account => info_account(buf, inner, app),
        Page::Security => info_security(buf, inner, app),
        Page::Review => info_review(buf, inner, app),
        Page::Welcome => {}
    }
}

fn draw_rows(buf: &mut Buffer, area: Rect, app: &App, rows: &[Row], page: Page, live: bool) {
    let g = &app.guided;
    let idx = PAGES.iter().position(|p| *p == page).unwrap_or(0);
    let sel = selectable(rows);
    let focus = sel.get(g.focus[idx].min(sel.len().saturating_sub(1))).copied();
    let t = secs(g.born);
    let mut lines: Vec<Line> = Vec::new();
    let mut focus_line = 0;
    for (i, r) in rows.iter().enumerate() {
        let focused = live && Some(i) == focus;
        if Some(i) == focus {
            focus_line = lines.len();
        }
        let mark = if focused { Span::styled("► ", Style::new().fg(ACCENT).bold()) } else { Span::raw("  ") };
        let hl = |s: Style| if focused { s.fg(Color::White).add_modifier(Modifier::BOLD) } else { s };
        match r {
            Row::Gap => lines.push(Line::raw("")),
            Row::Note(l) => lines.push(l.clone()),
            Row::Button { text, primary, .. } => {
                let style = match (focused, primary) {
                    (true, _) => Style::new().fg(Color::Black).bg(ACCENT).bold(),
                    (false, true) => Style::new().fg(ACCENT).bold(),
                    (false, false) => Style::new().fg(Color::Gray),
                };
                lines.push(Line::from(vec![mark, Span::styled(format!(" {text} "), style)]));
            }
            Row::Radio { text, detail, on, enabled, .. } => {
                let dot = if *on { "(•)" } else { "( )" };
                let base = if !enabled {
                    Style::new().fg(DIM)
                } else if *on {
                    Style::new().fg(ACCENT2)
                } else {
                    Style::new()
                };
                push_with_detail(&mut lines, area.width, focused, vec![mark, Span::styled(format!("{dot} "), base), Span::styled(text.clone(), hl(base))], detail);
            }
            Row::Check { text, detail, on, .. } => {
                let b = if *on { "[√]" } else { "[ ]" };
                let base = if *on { Style::new().fg(ACCENT2) } else { Style::new() };
                push_with_detail(&mut lines, area.width, focused, vec![mark, Span::styled(format!("{b} "), base), Span::styled(text.clone(), hl(base))], detail);
            }
            Row::Value { label, value, .. } => {
                lines.push(Line::from(vec![
                    mark,
                    Span::styled(format!("{label:<18}"), hl(Style::new())),
                    Span::styled(value.clone(), Style::new().fg(ACCENT2)),
                    Span::styled(if focused { "  Enter to change" } else { "" }, Style::new().fg(DIM)),
                ]));
            }
            Row::Input { label, f, masked } => {
                let v = g.field(*f);
                let shown = if *masked { "•".repeat(v.chars().count()) } else { v.to_string() };
                let width = (area.width as usize).saturating_sub(24).clamp(8, 40);
                let shown: String = {
                    let c = shown.chars().count();
                    shown.chars().skip(c.saturating_sub(width - 1)).collect()
                };
                let cursor = if focused && ((t * 2.0) as u64).is_multiple_of(2) { "█" } else { " " };
                let pad = width.saturating_sub(shown.chars().count() + 1);
                let field_style = if focused { Style::new().fg(Color::White) } else { Style::new().fg(ACCENT2) };
                lines.push(Line::from(vec![
                    mark,
                    Span::styled(format!("{label:<18}"), hl(Style::new())),
                    Span::styled("▐", Style::new().fg(DIM)),
                    Span::styled(shown, field_style),
                    Span::styled(cursor, Style::new().fg(ACCENT)),
                    Span::styled("_".repeat(pad), Style::new().fg(Color::DarkGray)),
                    Span::styled("▌", Style::new().fg(DIM)),
                ]));
            }
        }
    }
    let h = area.height as usize;
    let off = if lines.len() > h { focus_line.saturating_sub(h / 2).min(lines.len() - h) } else { 0 };
    Paragraph::new(lines.into_iter().skip(off).collect::<Vec<_>>()).render(area, buf);
}

fn push_with_detail(lines: &mut Vec<Line<'static>>, width: u16, focused: bool, mut spans: Vec<Span<'static>>, detail: &str) {
    let used: usize = spans.iter().map(|s| s.content.chars().count()).sum();
    if used + 2 + detail.chars().count() <= width as usize {
        spans.push(Span::styled(format!("  {detail}"), Style::new().fg(DIM)));
        lines.push(Line::from(spans));
    } else {
        lines.push(Line::from(spans));
        if focused {
            lines.push(Line::styled(format!("      {detail}"), Style::new().fg(DIM)));
        }
    }
}


const LOGO: [&str; 6] = ["██╗    ██╗", "██║    ██║", "██║ █╗ ██║", "██║███╗██║", "╚███╔███╔╝", " ╚══╝╚══╝ "];

fn draw_welcome(buf: &mut Buffer, area: Rect, app: &App, live: bool) {
    let g = &app.guided;
    let t = secs(g.born);
    let version = std::fs::read_to_string("/etc/os-release")
        .ok()
        .and_then(|s| s.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=").map(|v| v.trim_matches('"').to_string())))
        .unwrap_or_else(|| "Wired Linux".into());
    let top = area.y + area.height.saturating_sub(20) / 2;
    let logo_w = 10u16;
    let x0 = area.x + area.width.saturating_sub(logo_w) / 2;
    let sweep = (t % 3.0) / 1.6 * 16.0 - 3.0;
    for (row, line) in LOGO.iter().enumerate() {
        let shown = ease((t - row as f64 * 0.07) / 0.35);
        if shown <= 0.0 {
            continue;
        }
        let y = top + row as u16;
        if y >= area.y + area.height {
            break;
        }
        let chars: Vec<char> = line.chars().collect();
        let visible = (chars.len() as f64 * shown).ceil() as usize;
        for (col, ch) in chars.iter().enumerate().take(visible) {
            let d = col as f64 + row as f64 * 0.5 - sweep;
            let color = if d.abs() < 1.0 {
                Color::White
            } else if d.abs() < 2.5 {
                Color::LightMagenta
            } else {
                ACCENT
            };
            if let Some(c) = buf.cell_mut((x0 + col as u16, y)) {
                c.set_char(*ch).set_style(Style::new().fg(color));
            }
        }
    }
    let text_y = top + LOGO.len() as u16 + 1;
    let fade = ease((t - 0.3) / 0.5);
    let title_style = if fade < 0.5 { Style::new().fg(DIM) } else { Style::new().fg(Color::White).bold() };
    let mut lines = vec![
        Line::styled(version, title_style).centered(),
        Line::styled("A small Linux on a Void base, with its own kernel.", Style::new().fg(DIM)).centered(),
        Line::raw(""),
        Line::styled("This will install Wired Linux on this computer.", Style::new()).centered(),
        Line::styled("It takes 5 to 20 minutes, depending on the desktop and your connection.", Style::new().fg(DIM))
            .centered(),
        Line::raw(""),
    ];
    if fade <= 0.0 {
        lines.clear();
    }
    let text_h = lines.len() as u16;
    if text_y < area.y + area.height {
        Paragraph::new(lines).render(
            Rect { x: area.x, y: text_y, width: area.width, height: text_h.min(area.y + area.height - text_y) },
            buf,
        );
    }
    let rows = rows(app, Page::Welcome);
    let by = text_y + text_h;
    if by < area.y + area.height && fade > 0.0 {
        let w = 46.min(area.width);
        let r = Rect { x: area.x + (area.width - w) / 2, y: by, width: w, height: (area.y + area.height - by).min(4) };
        draw_rows(buf, r, app, &rows, Page::Welcome, live);
    }
}


fn para(buf: &mut Buffer, area: Rect, lines: Vec<Line<'static>>) {
    Paragraph::new(lines).wrap(Wrap { trim: false }).render(area, buf);
}

fn kv(k: &str, v: String) -> Line<'static> {
    Line::from(vec![Span::styled(format!("{k:<12}"), Style::new().fg(DIM)), Span::styled(v, Style::new().fg(ACCENT2))])
}

fn info_language(buf: &mut Buffer, area: Rect, app: &App) {
    let cfg = &app.cfg;
    para(
        buf,
        area,
        vec![
            kv("Keyboard", cfg.keymap.clone()),
            kv("Language", cfg.locale.clone()),
            kv("Timezone", cfg.timezone.clone()),
            Line::raw(""),
            Line::styled("Picking a keyboard also suggests the language and timezone that usually go with it.", Style::new().fg(DIM)),
            Line::raw(""),
            Line::styled("Type in \"Try it\" to check that accents and symbols come out right before choosing passwords.", Style::new().fg(DIM)),
        ],
    );
}

fn info_network(buf: &mut Buffer, area: Rect, app: &App) {
    let g = &app.guided;
    let t = secs(g.born);
    let mirror = super::value_of(&app.cfg, Item::Mirror).0;
    let link = if app.online.0 {
        Line::from(vec![Span::styled("√ ", Style::new().fg(Color::Green).bold()), Span::raw("network link is up")])
    } else {
        Line::from(vec![Span::styled("× ", Style::new().fg(Color::Yellow).bold()), Span::raw("no network link")])
    };
    let mut lines = vec![link, Line::raw("")];
    match &g.net {
        Net::Idle => lines.push(Line::styled("Not checked yet.", Style::new().fg(DIM))),
        Net::Checking(since, _) => {
            lines.push(Line::from(vec![
                Span::styled(format!("[{}] ", spinner(t)), Style::new().fg(ACCENT)),
                Span::raw(format!("reaching {mirror}")),
            ]));
            lines.push(Line::styled(format!("    {:.0} s", secs(*since)), Style::new().fg(DIM)));
        }
        Net::Ok => {
            let pulse = if ((secs(g.since) * 3.0) as u64).is_multiple_of(2) { Color::LightGreen } else { Color::Green };
            lines.push(Line::from(vec![
                Span::styled("√ ", Style::new().fg(pulse).bold()),
                Span::raw(format!("{mirror} answered")),
            ]));
            lines.push(Line::raw(""));
            lines.push(Line::styled("You're online. Continue.", Style::new().fg(Color::Green)));
        }
        Net::Failed(e) => {
            lines.push(Line::from(vec![Span::styled("× ", Style::new().fg(Color::Red).bold()), Span::raw(e.clone())]));
            lines.push(Line::raw(""));
            lines.push(Line::styled("Cable: plug it in, this page checks again by itself.", Style::new()));
            lines.push(Line::styled("Wi-Fi: press q, run  wifi  to connect, then wired-install again.", Style::new()));
            lines.push(Line::raw(""));
            lines.push(Line::styled("You can go on choosing settings; installing waits for a connection.", Style::new().fg(DIM)));
        }
    }
    let wifi = std::fs::read_to_string("/etc/wpa_supplicant/wpa_supplicant.conf")
        .map(|t| install::parse_wpa_networks(&t))
        .unwrap_or_default();
    if !wifi.is_empty() {
        lines.push(Line::raw(""));
        let names: Vec<String> = wifi.into_iter().map(|n| n.ssid).collect();
        lines.push(Line::styled(format!("Saved Wi-Fi, carried over: {}", names.join(", ")), Style::new().fg(DIM)));
    }
    para(buf, area, lines);
}

struct Seg {
    frac: f64,
    color: Color,
    target: bool,
    label: String,
}

fn segments(app: &App) -> Vec<Seg> {
    let cfg = &app.cfg;
    let Some(disk) = &cfg.disk else { return Vec::new() };
    let total = disk.size.max(1) as f64;
    let mut segs = Vec::new();
    if cfg.mode == Mode::Erase {
        for p in cfg.plan() {
            let (color, target) = match p.label {
                "Root" => (ACCENT, true),
                "EFI system" => (Color::Cyan, false),
                "Swap" => (Color::Yellow, false),
                _ => (Color::DarkGray, false),
            };
            let label = if p.label == "Root" { "Wired Linux".to_string() } else { p.label.to_string() };
            segs.push(Seg { frac: (p.mib * 1024 * 1024) as f64 / total, color, target, label });
        }
        return segs;
    }
    let mut items: Vec<(u64, Seg)> = Vec::new();
    for p in &app.layout.parts {
        let replaced = cfg.mode == Mode::Existing && cfg.root_part.as_ref().is_some_and(|r| r.index == p.index);
        let (color, label) = if replaced {
            (ACCENT, "Wired Linux".to_string())
        } else if p.is_esp() {
            (Color::Cyan, "EFI".to_string())
        } else if p.kind.starts_with("Windows") || p.kind.starts_with("Microsoft") {
            (Color::Blue, if p.label.is_empty() { p.kind.to_string() } else { p.label.clone() })
        } else {
            (Color::Green, if p.label.is_empty() { p.fs.clone() } else { p.label.clone() })
        };
        items.push((p.start_lba, Seg { frac: p.size() as f64 / total, color, target: replaced, label }));
    }
    for r in &app.layout.free {
        let chosen = cfg.mode == Mode::FreeSpace && cfg.free.as_ref() == Some(r);
        let (color, label) = if chosen { (ACCENT, "Wired Linux".to_string()) } else { (Color::DarkGray, "free".to_string()) };
        items.push((r.start_lba, Seg { frac: r.size() as f64 / total, color, target: chosen, label }));
    }
    items.sort_by_key(|(s, _)| *s);
    items.into_iter().map(|(_, s)| s).collect()
}

fn disk_bar(app: &App, width: usize, since: Instant) -> Vec<Line<'static>> {
    let segs = segments(app);
    if segs.is_empty() || width < 10 {
        return Vec::new();
    }
    let mut widths: Vec<usize> = segs.iter().map(|s| ((s.frac * width as f64).round() as usize).max(1)).collect();
    let sum: usize = widths.iter().sum();
    if sum != width {
        let big = (0..widths.len()).max_by_key(|&i| widths[i]).unwrap_or(0);
        widths[big] = (widths[big] as isize + width as isize - sum as isize).max(1) as usize;
    }
    let grow = ease(secs(since) * 1000.0 / BAR_MS);
    let pulse = (secs(since) * 2.0).sin() > 0.0;
    let mut top = Vec::new();
    let mut legend = Vec::new();
    for (s, w) in segs.iter().zip(&widths) {
        if s.target {
            let full = ((*w as f64) * grow).round() as usize;
            let c = if grow >= 1.0 && pulse { Color::LightMagenta } else { s.color };
            top.push(Span::styled("█".repeat(full), Style::new().fg(c)));
            top.push(Span::styled("░".repeat(w - full), Style::new().fg(Color::DarkGray)));
        } else {
            let ch = if s.label == "free" { "░" } else { "█" };
            top.push(Span::styled(ch.repeat(*w), Style::new().fg(s.color)));
        }
    }
    for s in &segs {
        if s.label == "free" && !s.target {
            continue;
        }
        legend.push(Span::styled("■ ", Style::new().fg(s.color)));
        legend.push(Span::styled(format!("{}  ", s.label), if s.target { Style::new().bold() } else { Style::new().fg(DIM) }));
    }
    vec![Line::from(top.clone()), Line::from(top), Line::from(legend)]
}

fn info_disk(buf: &mut Buffer, area: Rect, app: &App) {
    let cfg = &app.cfg;
    let Some(d) = &cfg.disk else {
        para(buf, area, vec![Line::styled("Pick a disk on the left.", Style::new().fg(DIM))]);
        return;
    };
    let mut lines = vec![
        Line::styled(format!("{}  {}", d.model, human(d.size)), Style::new().bold()),
        Line::raw(""),
    ];
    lines.extend(disk_bar(app, area.width as usize, app.guided.bar_since));
    lines.push(Line::raw(""));
    match cfg.mode {
        Mode::Erase => {
            let n = app.layout.parts.len();
            if n > 0 {
                lines.push(Line::styled(
                    format!("Everything on this disk is erased ({n} partition{}).", if n == 1 { "" } else { "s" }),
                    Style::new().fg(Color::Red).bold(),
                ));
                for p in app.layout.parts.iter().take(5) {
                    let what = if p.label.is_empty() { p.fs.clone() } else { format!("{} '{}'", p.fs, p.label) };
                    lines.push(Line::styled(format!("  × {}  {}  {what}", p.path, human(p.size())), Style::new().fg(Color::Red)));
                }
            } else {
                lines.push(Line::styled("The disk is empty.", Style::new().fg(Color::Green)));
            }
        }
        Mode::FreeSpace => {
            lines.push(Line::styled("A new partition is made in the free space.", Style::new()));
            lines.push(Line::styled("Your other systems and files stay as they are.", Style::new().fg(Color::Green)));
        }
        Mode::Existing => {
            if let Some(p) = &cfg.root_part {
                lines.push(Line::styled(format!("{} is formatted: what's on it is lost.", p.path), Style::new().fg(Color::Red)));
                if p.looks_like_os_root() {
                    lines.push(Line::styled("It looks like another system's root!", Style::new().fg(Color::Red).bold()));
                }
            }
            lines.push(Line::styled("The other partitions stay as they are.", Style::new().fg(Color::Green)));
        }
    }
    if cfg.mode.shared() {
        lines.push(Line::raw(""));
        lines.push(Line::styled("At boot, a menu lets you pick Wired or the other systems.", Style::new().fg(DIM)));
    }
    para(buf, area, lines);
}

fn info_desktop(buf: &mut Buffer, area: Rect, app: &App) {
    let d = app.cfg.desktop;
    let mut lines = vec![Line::styled(d.label(), Style::new().fg(ACCENT).bold()), Line::raw("")];
    let about: &[&str] = match d {
        Desktop::Gnome => &["A clean, focused desktop: one top bar, an overview of your windows and apps."],
        Desktop::Plasma => &["A taskbar, a start menu and settings for nearly everything."],
        Desktop::Xfce => &["Light on memory, a classic panel and menu. Good on older PCs."],
        Desktop::Sway => &["Windows tile themselves. Driven from the keyboard (Super+Enter: terminal)."],
        Desktop::Labwc => &["Floating windows with almost nothing else. Right-click the desktop: menu."],
        Desktop::None => &["Text console only. Add a desktop later with w -S."],
    };
    lines.extend(about.iter().map(|s| Line::raw(*s)));
    lines.push(Line::raw(""));
    if let Some(dm) = d.display_manager() {
        lines.push(kv("Login", dm.to_string()));
        lines.push(kv("Network", (if d.network_manager() { "NetworkManager" } else { "dhcpcd + wifi" }).to_string()));
        lines.push(kv("Sound", "PipeWire".into()));
    }
    lines.push(kv("Needs", format!("{} GiB or more", d.min_root_gib())));
    if let Some(space) = root_space(app) {
        let need = d.min_root_gib() * 1024 * 1024 * 1024;
        lines.push(Line::raw(""));
        if space < need {
            lines.push(Line::styled(format!("Only {} for Wired: too small", human(space)), Style::new().fg(Color::Red).bold()));
        } else {
            lines.push(Line::styled(format!("{} for Wired: plenty", human(space)), Style::new().fg(Color::Green)));
        }
    }
    para(buf, area, lines);
}

fn root_space(app: &App) -> Option<u64> {
    let cfg = &app.cfg;
    match cfg.mode {
        Mode::Erase => cfg.disk.as_ref().map(|_| cfg.plan().last().map(|r| r.mib * 1024 * 1024).unwrap_or(0)),
        Mode::FreeSpace => cfg.free.as_ref().map(|r| r.size()),
        Mode::Existing => cfg.root_part.as_ref().map(|p| p.size()),
    }
}

fn strength(pw: &str) -> (usize, &'static str, Color) {
    let n = pw.chars().count();
    let kinds = [
        pw.chars().any(|c| c.is_ascii_lowercase()),
        pw.chars().any(|c| c.is_ascii_uppercase()),
        pw.chars().any(|c| c.is_ascii_digit()),
        pw.chars().any(|c| !c.is_ascii_alphanumeric()),
    ]
    .iter()
    .filter(|b| **b)
    .count();
    let score = match n {
        0 => 0,
        1..=5 => 1,
        6..=9 => 2 + (kinds >= 3) as usize,
        10..=13 => 3 + (kinds >= 2) as usize,
        _ => 4 + (kinds >= 2) as usize,
    }
    .min(5);
    let (label, color) = match score {
        0 => ("", DIM),
        1 => ("too short", Color::Red),
        2 => ("weak", Color::Red),
        3 => ("fair", Color::Yellow),
        4 => ("good", Color::Green),
        _ => ("strong", Color::LightGreen),
    };
    (score, label, color)
}

fn meter(pw: &str, width: usize) -> Line<'static> {
    let (score, label, color) = strength(pw);
    let filled = width * score / 5;
    Line::from(vec![
        Span::styled("█".repeat(filled), Style::new().fg(color)),
        Span::styled("░".repeat(width - filled), Style::new().fg(Color::DarkGray)),
        Span::styled(format!(" {label}"), Style::new().fg(color)),
    ])
}

fn info_account(buf: &mut Buffer, area: Rect, app: &App) {
    let g = &app.guided;
    let w = (area.width as usize).saturating_sub(12).min(24);
    let mut lines = vec![Line::styled("Password strength", Style::new().fg(DIM)), meter(g.field(F::Pw), w)];
    let (a, b) = (g.field(F::Pw), g.field(F::Pw2));
    if !b.is_empty() {
        lines.push(if a == b {
            Line::styled("√ the passwords match", Style::new().fg(Color::Green))
        } else {
            Line::styled("× the passwords don't match yet", Style::new().fg(Color::Yellow))
        });
    } else {
        lines.push(Line::raw(""));
    }
    lines.push(Line::raw(""));
    let user = g.field(F::User).trim();
    if !user.is_empty() {
        match system::valid_username(user) {
            Ok(()) => lines.push(Line::styled(format!("√ you'll log in as {user}"), Style::new().fg(Color::Green))),
            Err(e) => lines.push(Line::styled(format!("× username: {e}"), Style::new().fg(Color::Yellow))),
        }
    } else {
        lines.push(Line::styled("Lowercase letters and digits, like lain.", Style::new().fg(DIM)));
    }
    lines.push(Line::raw(""));
    lines.push(Line::styled("The computer name is how this PC shows up on your network.", Style::new().fg(DIM)));
    if g.root_same {
        lines.push(Line::raw(""));
        lines.push(Line::styled("root gets the same password; change it any time with: sudo passwd root", Style::new().fg(DIM)));
    }
    para(buf, area, lines);
}

fn info_security(buf: &mut Buffer, area: Rect, app: &App) {
    let g = &app.guided;
    let mut lines = vec![Line::styled("Encryption", Style::new().bold())];
    lines.push(Line::styled("If the PC or its disk is stolen, your files can't be read. Lose the passphrase and they're gone for good: there's no way to recover it.", Style::new().fg(DIM)));
    if g.encrypt {
        let w = (area.width as usize).saturating_sub(12).min(24);
        lines.push(meter(g.field(F::Luks), w));
    }
    lines.push(Line::raw(""));
    lines.push(Line::styled("Snapshots", Style::new().bold()));
    lines.push(Line::styled("Before every update (w -Syu) the system is saved; wired-snapshot rollback brings it back.", Style::new().fg(DIM)));
    lines.push(Line::raw(""));
    lines.push(Line::styled("Swap is compressed RAM (zram). Other kinds: the advanced screen.", Style::new().fg(DIM)));
    para(buf, area, lines);
}

fn info_review(buf: &mut Buffer, area: Rect, app: &App) {
    let cfg = &app.cfg;
    let g = &app.guided;
    let mut lines = Vec::new();
    if let Some(d) = &cfg.disk {
        let how = match cfg.mode {
            Mode::Erase => "erase it all",
            Mode::FreeSpace => "alongside, in free space",
            Mode::Existing => "replace a partition",
        };
        lines.push(kv("Disk", format!("{} {}", d.path, human(d.size))));
        lines.push(kv("How", how.into()));
        lines.extend(disk_bar(app, area.width as usize, g.bar_since).into_iter().take(1));
    } else {
        lines.push(kv("Disk", "not chosen".into()));
    }
    lines.push(kv("Desktop", format!("{}{}", cfg.desktop.label(), if cfg.steam { " + Steam" } else { "" })));
    lines.push(kv("Language", cfg.locale.clone()));
    lines.push(kv("Keyboard", cfg.keymap.clone()));
    lines.push(kv("Timezone", cfg.timezone.clone()));
    let user = cfg.user.as_ref().map(|u| u.name.clone()).unwrap_or_else(|| "none".into());
    lines.push(kv("User", format!("{user} (sudo) on {}", cfg.hostname)));
    lines.push(kv(
        "Security",
        format!(
            "{} · {}",
            if cfg.encrypt.is_some() { "encrypted" } else { "not encrypted" },
            if cfg.fs == Fs::Btrfs { "Btrfs snapshots" } else { "ext4" }
        ),
    ));
    let problems = cfg.problems();
    lines.push(Line::raw(""));
    if problems.is_empty() {
        lines.push(Line::styled("√ Everything is set.", Style::new().fg(Color::Green).bold()));
        if cfg.mode == Mode::Erase && !app.layout.parts.is_empty() {
            lines.push(Line::styled("You'll be asked to type yes: the disk is erased.", Style::new().fg(Color::Red)));
        }
    } else {
        lines.push(Line::styled("Still missing:", Style::new().fg(Color::Yellow).bold()));
        lines.extend(problems.into_iter().map(|p| Line::styled(format!("  • {p}"), Style::new().fg(Color::Yellow))));
    }
    para(buf, area, lines);
}
