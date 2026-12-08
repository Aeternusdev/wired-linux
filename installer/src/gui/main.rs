slint::include_modules!();

#[allow(dead_code)]
#[path = "../efi.rs"]
mod efi;
#[allow(dead_code)]
#[path = "../hw.rs"]
mod hw;
#[allow(dead_code)]
#[path = "../install.rs"]
mod install;
#[allow(dead_code)]
#[path = "../system.rs"]
mod system;

use std::cell::{Cell, RefCell};
use std::process::Command;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use slint::{ComponentHandle, Model, ModelRc, SharedString, Timer, TimerMode, VecModel};

use install::{Config, Desktop, Fs, LOCALES, Mode, Msg, STEPS, User};
use system::{Disk, DiskLayout, FreeRegion, PartInfo, human};

const EXIT_SHELL: i32 = 20;
const EXIT_REBOOT: i32 = 10;

const TIPS: &[&str] = &[
    "w -Syu updates everything: Void's packages, Wired's kernel and Wired itself.",
    "w -S name installs a program; w -Ss word searches for one.",
    "With snapshots on, wired-snapshot rollback undoes the last update.",
    "The previous kernel stays in the boot menu, in case an update misbehaves.",
    "fetch shows what your machine is running.",
    "The full install log is kept in /var/log/wired-install.log.",
];

enum Target {
    Free(FreeRegion),
    Part(PartInfo),
}

enum WifiMsg {
    List(Option<Vec<(String, i32, bool)>>),
    Connected(Result<(), String>),
}

struct State {
    cfg: Config,
    layout: DiskLayout,
    disks: Vec<Disk>,
    keymaps: Vec<String>,
    regions: Vec<String>,
    cities: Vec<String>,
    targets: Vec<Target>,
    esps: Vec<PartInfo>,
    locale_touched: bool,
    tz_touched: bool,
    net_rx: Option<Receiver<Result<(), String>>>,
    net_ok: bool,
    was_online: bool,
    check_rx: Option<Receiver<Result<(), String>>>,
    wifi_rx: Option<Receiver<WifiMsg>>,
    install_rx: Option<Receiver<Msg>>,
    step: usize,
    sub: f64,
    sub_label: String,
    started: Instant,
    log: Rc<VecModel<SharedString>>,
    demo: bool,
}

fn ss(s: impl AsRef<str>) -> SharedString {
    SharedString::from(s.as_ref())
}

fn strings(v: &[String]) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(v.iter().map(ss).collect::<Vec<_>>()))
}

fn xkb_layout(keymap: &str) -> (&'static str, &'static str) {
    match keymap {
        "br-abnt2" => ("br", ""),
        "br-latin1" | "us-intl" => ("us", "intl"),
        "de" => ("de", ""),
        "de-nodeadkeys" => ("de", "nodeadkeys"),
        "dvorak" => ("us", "dvorak"),
        "es" => ("es", ""),
        "fr" => ("fr", ""),
        "it" => ("it", ""),
        "la-latin1" => ("latam", ""),
        "pt-latin1" => ("pt", ""),
        "uk" => ("gb", ""),
        _ => ("us", ""),
    }
}

fn strength(pw: &str) -> i32 {
    let n = pw.chars().count();
    let kinds = [
        pw.chars().any(|c| c.is_ascii_lowercase()),
        pw.chars().any(|c| c.is_ascii_uppercase()),
        pw.chars().any(|c| c.is_ascii_digit()),
        pw.chars().any(|c| !c.is_ascii_alphanumeric()),
    ]
    .iter()
    .filter(|b| **b)
    .count() as i32;
    match n {
        0 => 0,
        1..=5 => 1,
        6..=9 => 2 + (kinds >= 3) as i32,
        10..=13 => 3 + (kinds >= 2) as i32,
        _ => (4 + (kinds >= 2) as i32).min(5),
    }
}

fn online() -> bool {
    install::has_default_route()
}

fn wifi_adapter() -> bool {
    std::fs::read_dir("/sys/class/net")
        .map(|rd| rd.flatten().any(|e| e.path().join("wireless").is_dir()))
        .unwrap_or(false)
}

fn parse_wifi(out: &str) -> Vec<(String, i32, bool)> {
    let mut v = Vec::new();
    for line in out.lines() {
        let t = line.trim_start();
        let Some((num, rest)) = t.split_once(' ') else { continue };
        if num.parse::<u32>().is_err() {
            continue;
        }
        let rest = rest.trim_start();
        let Some((dbm, rest)) = rest.split_once(" dBm") else { continue };
        let rest = rest.trim_start();
        let Some((sec, name)) = rest.split_once(' ') else { continue };
        let dbm: i32 = dbm.trim().parse().unwrap_or(-90);
        let bars = match dbm {
            d if d >= -55 => 4,
            d if d >= -65 => 3,
            d if d >= -75 => 2,
            _ => 1,
        };
        v.push((name.trim().to_string(), bars, sec != "open"));
    }
    v
}

impl State {
    fn new(demo: bool) -> Self {
        let keymaps = if demo {
            ["us", "us-intl", "br-abnt2", "de", "es", "fr", "it", "pt-latin1", "uk"].iter().map(|s| s.to_string()).collect()
        } else {
            let mut k = system::keymaps();
            if k.is_empty() {
                k.push("us".into());
            }
            k
        };
        let mut regions = system::tz_regions();
        if regions.is_empty() {
            regions.push("UTC".into());
        }
        State {
            cfg: Config::default(),
            layout: DiskLayout::default(),
            disks: Vec::new(),
            keymaps,
            regions,
            cities: Vec::new(),
            targets: Vec::new(),
            esps: Vec::new(),
            locale_touched: false,
            tz_touched: false,
            net_rx: None,
            net_ok: false,
            was_online: false,
            check_rx: None,
            wifi_rx: None,
            install_rx: None,
            step: 0,
            sub: 0.0,
            sub_label: String::new(),
            started: Instant::now(),
            log: Rc::new(VecModel::default()),
            demo,
        }
    }

    fn region(&self) -> String {
        self.cfg.timezone.split('/').next().unwrap_or("UTC").to_string()
    }

    fn set_disk(&mut self, disk: Option<Disk>) {
        if !self.demo {
            self.layout = disk.as_ref().map(system::scan).unwrap_or_default();
        }
        self.cfg.disk = disk;
        self.cfg.free = None;
        self.cfg.root_part = None;
        self.cfg.esp_part = None;
        if self.cfg.mode.shared() && !self.share_ok() {
            self.cfg.mode = Mode::Erase;
        }
        self.autopick();
    }

    fn share_ok(&self) -> bool {
        self.layout.gpt && (self.demo || system::is_uefi())
    }

    fn autopick(&mut self) {
        self.targets = match self.cfg.mode {
            Mode::Erase => Vec::new(),
            Mode::FreeSpace => self.layout.free.iter().cloned().map(Target::Free).collect(),
            Mode::Existing => self.layout.parts.iter().filter(|p| !p.is_esp()).cloned().map(Target::Part).collect(),
        };
        self.esps = self.layout.esps().into_iter().cloned().collect();
        if self.cfg.mode.shared() {
            if self.cfg.esp_part.is_none() {
                self.cfg.esp_part = self.esps.first().cloned();
            }
            if self.cfg.mode == Mode::FreeSpace && self.cfg.free.is_none() {
                self.cfg.free = self.layout.free.iter().max_by_key(|r| r.size_lba).cloned();
            }
        }
    }

    fn segments(&self) -> Vec<Segment> {
        let cfg = &self.cfg;
        let Some(disk) = &cfg.disk else { return Vec::new() };
        let total = disk.size.max(1) as f64;
        let seg = |label: String, kind: &str, bytes: u64, target: bool| Segment {
            label: ss(label),
            kind: ss(kind),
            frac: (bytes as f64 / total) as f32,
            target,
        };
        if cfg.mode == Mode::Erase {
            return cfg
                .plan()
                .iter()
                .map(|p| {
                    let kind = match p.label {
                        "Root" => "wired",
                        "EFI system" => "efi",
                        "Swap" => "swap",
                        _ => "bios",
                    };
                    seg(p.label.to_string(), kind, p.mib * 1024 * 1024, p.label == "Root")
                })
                .collect();
        }
        let mut items: Vec<(u64, Segment)> = Vec::new();
        for p in &self.layout.parts {
            let replaced = cfg.mode == Mode::Existing && cfg.root_part.as_ref().is_some_and(|r| r.index == p.index);
            let kind = if p.is_esp() {
                "efi"
            } else if p.kind.starts_with("Windows") || p.kind.starts_with("Microsoft") {
                "windows"
            } else {
                "linux"
            };
            let label = if p.is_esp() {
                "EFI".to_string()
            } else if !p.label.is_empty() {
                p.label.clone()
            } else if kind == "windows" {
                "Windows".to_string()
            } else {
                p.fs.clone()
            };
            items.push((p.start_lba, seg(label, kind, p.size(), replaced)));
        }
        for r in &self.layout.free {
            let chosen = cfg.mode == Mode::FreeSpace && cfg.free.as_ref() == Some(r);
            items.push((r.start_lba, seg("free".into(), "free", r.size(), chosen)));
        }
        items.sort_by_key(|(s, _)| *s);
        items.into_iter().map(|(_, s)| s).collect()
    }

    fn disk_note(&self) -> (String, bool) {
        let cfg = &self.cfg;
        let Some(d) = &cfg.disk else { return (String::new(), false) };
        match cfg.mode {
            Mode::Erase if self.layout.parts.is_empty() => ("The disk is empty.".into(), false),
            Mode::Erase => {
                let n = self.layout.parts.len();
                let list: Vec<String> = self
                    .layout
                    .parts
                    .iter()
                    .take(4)
                    .map(|p| match (p.fs.is_empty(), p.label.is_empty()) {
                        (true, true) => p.kind.to_string(),
                        (_, true) => p.fs.clone(),
                        (true, false) => format!("'{}'", p.label),
                        (false, false) => format!("{} '{}'", p.fs, p.label),
                    })
                    .collect();
                (
                    format!(
                        "Everything on {} is erased: {n} partition{} ({}).",
                        d.path,
                        if n == 1 { "" } else { "s" },
                        list.join(", ")
                    ),
                    true,
                )
            }
            Mode::FreeSpace => ("Your other systems and files stay as they are; a menu at boot lets you pick.".into(), false),
            Mode::Existing => match &cfg.root_part {
                Some(p) if p.looks_like_os_root() => {
                    (format!("{} looks like another system's root! It will be formatted.", p.path), true)
                }
                Some(p) => (format!("{} is formatted; the other partitions are kept.", p.path), true),
                None => ("Pick the partition to replace.".into(), true),
            },
        }
    }

    fn root_space(&self) -> Option<u64> {
        let cfg = &self.cfg;
        match cfg.mode {
            Mode::Erase => cfg.disk.as_ref().map(|_| cfg.plan().last().map(|r| r.mib * 1024 * 1024).unwrap_or(0)),
            Mode::FreeSpace => cfg.free.as_ref().map(|r| r.size()),
            Mode::Existing => cfg.root_part.as_ref().map(|p| p.size()),
        }
    }
}

fn push_disks(ui: &Installer, st: &State) {
    let items: Vec<DiskItem> = st
        .disks
        .iter()
        .map(|d| DiskItem {
            title: ss(&d.model),
            detail: ss(format!("{}, {}{}", human(d.size), d.path, if d.removable { ", removable" } else { "" })),
        })
        .collect();
    ui.set_disks(ModelRc::new(VecModel::from(items)));
    let idx = st
        .cfg
        .disk
        .as_ref()
        .and_then(|c| st.disks.iter().position(|d| d.path == c.path))
        .map(|i| i as i32)
        .unwrap_or(-1);
    ui.set_disk_index(idx);
    ui.set_mode(match st.cfg.mode {
        Mode::Erase => 0,
        Mode::FreeSpace => 1,
        Mode::Existing => 2,
    });
    let share = st.share_ok();
    ui.set_share_ok(share);
    ui.set_share_why(ss(if !st.demo && !system::is_uefi() { "Needs UEFI" } else { "Needs a GPT disk" }));
    let segs = st.segments();
    let mut legend: Vec<Segment> = Vec::new();
    for g in segs.iter().filter(|g| g.target || g.kind != "free") {
        let name = if g.target { ss("Wired Linux") } else { g.label.clone() };
        if !legend.iter().any(|l| l.label == name) {
            legend.push(Segment { label: name, ..g.clone() });
        }
    }
    ui.set_legend(ModelRc::new(VecModel::from(legend)));
    ui.set_segments(ModelRc::new(VecModel::from(segs)));
    let (note, danger) = st.disk_note();
    ui.set_disk_note(ss(note));
    ui.set_disk_danger(danger);
    let targets: Vec<String> = st
        .targets
        .iter()
        .map(|t| match t {
            Target::Free(r) => format!("{} free", human(r.size())),
            Target::Part(p) => {
                let what = if p.label.is_empty() { p.fs.clone() } else { format!("{} '{}'", p.fs, p.label) };
                format!("{}  {}  {what}", p.path, human(p.size()))
            }
        })
        .collect();
    ui.set_targets(strings(&targets));
    let ti = st
        .targets
        .iter()
        .position(|t| match t {
            Target::Free(r) => st.cfg.free.as_ref() == Some(r),
            Target::Part(p) => st.cfg.root_part.as_ref().is_some_and(|q| q.index == p.index),
        })
        .map(|i| i as i32)
        .unwrap_or(-1);
    ui.set_target_index(ti);
    let esps: Vec<String> = st.esps.iter().map(|p| format!("{}  {}", p.path, human(p.size()))).collect();
    ui.set_esps(strings(&esps));
    ui.set_esp_index(
        st.cfg
            .esp_part
            .as_ref()
            .and_then(|e| st.esps.iter().position(|p| p.index == e.index))
            .map(|i| i as i32)
            .unwrap_or(-1),
    );
    push_space(ui, st);
}

struct Canvas {
    px: Vec<[f32; 3]>,
    w: usize,
    h: usize,
    s: f32,
}

impl Canvas {
    fn blend(&mut self, x: i64, y: i64, c: [f32; 3], a: f32) {
        if x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h || a <= 0.0 {
            return;
        }
        let p = &mut self.px[y as usize * self.w + x as usize];
        for k in 0..3 {
            p[k] += (c[k] - p[k]) * a.min(1.0);
        }
    }

    fn rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: [f32; 3]) {
        let (x0, y0, x1, y1) = (x0 * self.s, y0 * self.s, x1 * self.s, y1 * self.s);
        for y in y0.floor() as i64..y1.ceil() as i64 {
            let cy = ((y as f32 + 1.0).min(y1) - (y as f32).max(y0)).clamp(0.0, 1.0);
            for x in x0.floor() as i64..x1.ceil() as i64 {
                let cx = ((x as f32 + 1.0).min(x1) - (x as f32).max(x0)).clamp(0.0, 1.0);
                self.blend(x, y, c, cx * cy);
            }
        }
    }

    fn wire(&mut self, ax: f32, bx: f32, ay: f32, sag: f32, thick: f32, c: [f32; 3]) {
        let (ax, bx, ay, sag, th) = (ax * self.s, bx * self.s, ay * self.s, sag * self.s, thick * self.s);
        for x in ax.floor() as i64..bx.ceil() as i64 {
            let t = ((x as f32 + 0.5 - ax) / (bx - ax)).clamp(0.0, 1.0);
            let yc = ay + 4.0 * sag * t * (1.0 - t);
            for y in (yc - th - 1.0).floor() as i64..(yc + th + 1.0).ceil() as i64 {
                let d = (y as f32 + 0.5 - yc).abs();
                self.blend(x, y, c, (th / 2.0 + 0.5 - d).clamp(0.0, 1.0));
            }
        }
    }
}

fn rgb(hex: u32) -> [f32; 3] {
    [((hex >> 16) & 255) as f32, ((hex >> 8) & 255) as f32, (hex & 255) as f32]
}

fn backdrop(pw: u32, ph: u32, scale: f32) -> slint::Image {
    let (pw, ph) = (pw.max(1) as usize, ph.max(1) as usize);
    let s = scale.max(0.5);
    let (w, h) = (pw as f32 / s, ph as f32 / s);
    let top = rgb(0x120d24);
    let mid = rgb(0x221a3e);
    let low = rgb(0x3a2850);
    let warm = rgb(0xc2643c);
    let mut c = Canvas { px: Vec::with_capacity(pw * ph), w: pw, h: ph, s };
    for y in 0..ph {
        let v = (y as f32 + 0.5) / ph as f32;
        let base: [f32; 3] = if v < 0.6 {
            let t = v / 0.6;
            std::array::from_fn(|k| top[k] + (mid[k] - top[k]) * t)
        } else {
            let t = (v - 0.6) / 0.4;
            std::array::from_fn(|k| mid[k] + (low[k] - mid[k]) * t)
        };
        for x in 0..pw {
            let u = (x as f32 + 0.5) / pw as f32 - 0.5;
            let glow = 0.2 * (-(1.0 - v) / 0.16).exp() * (1.0 - u * u * 2.2).max(0.0);
            c.px.push(std::array::from_fn(|k| base[k] + (warm[k] - base[k]) * glow));
        }
    }
    let roof = rgb(0x171030);
    let mut x = 0.0f32;
    let mut seed = 0x9e37u32;
    while x < w {
        seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
        let bw = 40.0 + (seed >> 16 & 63) as f32 * 1.6;
        let bh = 18.0 + (seed >> 8 & 31) as f32 * 1.7;
        let edge = (x / w - 0.5).abs() * 2.0;
        let bh = bh * (0.55 + 0.6 * edge);
        c.rect(x, h - bh, x + bw, h, roof);
        if seed & 7 == 0 {
            c.rect(x + bw * 0.3, h - bh - 14.0, x + bw * 0.3 + 3.0, h - bh, roof);
        }
        x += bw;
    }
    let ink = rgb(0x0c0918);
    let line = rgb(0x0a0814);
    for pole in [56.0, w - 56.0] {
        c.rect(pole - 6.0, -4.0, pole + 6.0, h, ink);
        c.rect(pole - 80.0, 88.0, pole + 80.0, 96.0, ink);
        c.rect(pole - 52.0, 140.0, pole + 52.0, 146.0, ink);
        for dx in [-50.0, 20.0, 60.0] {
            c.rect(pole + dx - 2.5, 79.0, pole + dx + 2.5, 88.0, rgb(0x2a2340));
        }
        for dx in [-38.0, 38.0] {
            c.rect(pole + dx - 2.0, 133.0, pole + dx + 2.0, 140.0, rgb(0x2a2340));
        }
        c.rect(pole - 4.0, 96.0, pole + 4.0, 98.0, ink);
    }
    c.rect(56.0 + 8.0, 190.0, 56.0 + 40.0, 252.0, ink);
    c.rect(56.0 + 12.0, 184.0, 56.0 + 36.0, 190.0, ink);
    c.wire(6.0, w - 6.0, 82.0, 62.0, 1.4, line);
    c.wire(76.0, w - 76.0, 82.0, 54.0, 1.4, line);
    c.wire(94.0, w - 94.0, 135.0, 40.0, 1.6, line);
    c.wire(18.0, w - 18.0, 135.0, 70.0, 1.2, line);
    let mut buf = slint::SharedPixelBuffer::<slint::Rgb8Pixel>::new(pw as u32, ph as u32);
    for (i, (dst, src)) in buf.make_mut_slice().iter_mut().zip(c.px.iter()).enumerate() {
        let dither = ((i * 7 + (i / pw) * 13) % 16) as f32 / 16.0 - 0.5;
        let ch = |k: usize| (src[k] + dither).round().clamp(0.0, 255.0) as u8;
        *dst = slint::Rgb8Pixel::new(ch(0), ch(1), ch(2));
    }
    slint::Image::from_rgb8(buf)
}

fn reveal_bar(ui: &Installer) {
    ui.set_bar_reveal(0.0);
    let weak = ui.as_weak();
    Timer::single_shot(Duration::from_millis(30), move || {
        if let Some(ui) = weak.upgrade() {
            ui.set_bar_reveal(1.0);
        }
    });
}

fn push_space(ui: &Installer, st: &State) {
    let d = st.cfg.desktop;
    let need = d.min_root_gib();
    match st.root_space() {
        Some(space) if space < need * 1024 * 1024 * 1024 => {
            ui.set_desktop_space(ss(format!("{} needs {need} GiB; only {} is available for Wired.", d.label(), human(space))));
            ui.set_desktop_space_ok(false);
        }
        Some(space) => {
            ui.set_desktop_space(ss(format!("{} needs {need} GiB; {} is available.", d.label(), human(space))));
            ui.set_desktop_space_ok(true);
        }
        None => {
            ui.set_desktop_space(ss(format!("{} needs {need} GiB.", d.label())));
            ui.set_desktop_space_ok(true);
        }
    }
}

fn push_language(ui: &Installer, st: &State) {
    ui.set_keymaps(strings(&st.keymaps));
    ui.set_keymap_index(st.keymaps.iter().position(|k| *k == st.cfg.keymap).unwrap_or(0) as i32);
    let locales: Vec<String> = LOCALES.iter().map(|s| s.to_string()).collect();
    ui.set_locales(strings(&locales));
    ui.set_locale_index(LOCALES.iter().position(|l| *l == st.cfg.locale).unwrap_or(0) as i32);
    ui.set_regions(strings(&st.regions));
    let region = st.region();
    ui.set_region_index(st.regions.iter().position(|r| *r == region).unwrap_or(0) as i32);
    if st.cities.is_empty() {
        ui.set_cities(strings(std::slice::from_ref(&region)));
        ui.set_city_index(0);
    } else {
        ui.set_cities(strings(&st.cities));
        let city = st.cfg.timezone.split_once('/').map(|(_, c)| c.to_string()).unwrap_or_default();
        ui.set_city_index(st.cities.iter().position(|c| *c == city).map(|i| i as i32).unwrap_or(0));
    }
}

fn load_cities(st: &mut State) {
    let region = st.region();
    st.cities = if st.demo {
        match region.as_str() {
            "America" => vec!["New_York".into(), "Sao_Paulo".into(), "Toronto".into()],
            "Europe" => vec!["Berlin".into(), "Lisbon".into(), "London".into(), "Paris".into()],
            _ => Vec::new(),
        }
    } else {
        system::tz_cities(&region)
    };
}

fn push_summary(ui: &Installer, st: &State) {
    let cfg = &st.cfg;
    let mut rows = Vec::new();
    let row = |l: &str, v: String| SummaryRow { label: ss(l), value: ss(v) };
    if let Some(d) = &cfg.disk {
        rows.push(row("Disk", format!("{}, {} ({})", d.model, human(d.size), d.path)));
        rows.push(row(
            "How",
            match cfg.mode {
                Mode::Erase => "Erase the disk".into(),
                Mode::FreeSpace => "Alongside the other systems, in free space".into(),
                Mode::Existing => format!("Replace {}", cfg.root_part.as_ref().map(|p| p.path.as_str()).unwrap_or("?")),
            },
        ));
    }
    rows.push(row("Desktop", format!("{}{}", cfg.desktop.label(), if cfg.steam { " + Steam" } else { "" })));
    rows.push(row("Language", format!("{}, keyboard {}", cfg.locale, cfg.keymap)));
    rows.push(row("Time zone", cfg.timezone.clone()));
    if let Some(u) = &cfg.user {
        rows.push(row("Account", format!("{} on {}", u.name, cfg.hostname)));
    }
    rows.push(row(
        "Security",
        format!(
            "{}, {}",
            if cfg.encrypt.is_some() { "Encrypted" } else { "Not encrypted" },
            if cfg.fs == Fs::Btrfs { "Btrfs with snapshots" } else { "ext4" }
        ),
    ));
    ui.set_summary(ModelRc::new(VecModel::from(rows)));
    let problems = cfg.problems();
    if !problems.is_empty() {
        ui.set_review_note(ss(format!("Still to do: {}.", problems.join("; "))));
        ui.set_review_danger(true);
    } else {
        let (note, danger) = st.disk_note();
        ui.set_review_note(ss(note));
        ui.set_review_danger(danger);
    }
}

fn leave(ui: &Installer, st: &mut State, page: i32) -> Result<(), String> {
    match page {
        3 => {
            if st.cfg.disk.is_none() {
                return Err("Pick a disk.".into());
            }
            match st.cfg.mode {
                Mode::FreeSpace if st.cfg.free.is_none() => return Err("Pick the free space to use.".into()),
                Mode::Existing if st.cfg.root_part.is_none() => return Err("Pick the partition to replace.".into()),
                _ => {}
            }
            if st.cfg.mode.shared() && st.cfg.esp_part.is_none() {
                return Err("Pick the EFI partition to share.".into());
            }
        }
        4 => {
            if !st.cfg.desktop.graphical() {
                st.cfg.steam = false;
            }
        }
        5 => {
            let name = ui.get_username().trim().to_string();
            system::valid_username(&name).map_err(|e| format!("Username: {e}."))?;
            let pw = ui.get_password().to_string();
            if pw.is_empty() {
                return Err("Choose a password.".into());
            }
            if pw != ui.get_password2().as_str() {
                return Err("The two passwords don't match.".into());
            }
            let host = ui.get_hostname().trim().to_string();
            let host = if host.is_empty() { "wired".to_string() } else { host };
            system::valid_hostname(&host).map_err(|e| format!("Computer name: {e}."))?;
            let root = if ui.get_root_same() {
                pw.clone()
            } else {
                let r = ui.get_root_pw().to_string();
                if r.is_empty() {
                    return Err("Choose a root password.".into());
                }
                if r != ui.get_root_pw2().as_str() {
                    return Err("The two root passwords don't match.".into());
                }
                r
            };
            st.cfg.user = Some(User { name, password: pw });
            st.cfg.root_password = Some(root);
            st.cfg.hostname = host;
        }
        6 => {
            if ui.get_encrypt() {
                let p = ui.get_luks().to_string();
                if p.chars().count() < 8 {
                    return Err("The passphrase needs at least 8 characters.".into());
                }
                if p != ui.get_luks2().as_str() {
                    return Err("The two passphrases don't match.".into());
                }
                st.cfg.encrypt = Some(p);
            } else {
                st.cfg.encrypt = None;
            }
            st.cfg.fs = if ui.get_btrfs() { Fs::Btrfs } else { Fs::Ext4 };
        }
        _ => {}
    }
    Ok(())
}

fn start_net(st: &mut State, ui: &Installer) {
    ui.set_net_state(0);
    ui.set_net_detail(ss(format!("Reaching {}", mirror_host(&st.cfg.mirror))));
    if st.demo {
        return;
    }
    let (tx, rx) = mpsc::channel();
    let mirror = st.cfg.mirror.clone();
    std::thread::spawn(move || {
        let _ = tx.send(install::check_mirror(&mirror));
    });
    st.net_rx = Some(rx);
}

fn mirror_host(m: &str) -> String {
    m.split("://").nth(1).unwrap_or(m).split('/').next().unwrap_or(m).to_string()
}

fn wifi_scan(st: &mut State, ui: &Installer) {
    if st.demo || st.wifi_rx.is_some() {
        return;
    }
    ui.set_wifi_busy(true);
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let out = Command::new("wifi").stdin(std::process::Stdio::null()).output();
        let list = out.ok().filter(|o| o.status.success()).map(|o| parse_wifi(&String::from_utf8_lossy(&o.stdout)));
        let _ = tx.send(WifiMsg::List(list));
    });
    st.wifi_rx = Some(rx);
}

fn wifi_connect(st: &mut State, ui: &Installer, name: String, pass: String) {
    if st.demo || st.wifi_rx.is_some() {
        return;
    }
    ui.set_wifi_busy(true);
    ui.set_wifi_status(ss(format!("Connecting to {name}...")));
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut c = Command::new("wifi");
        c.arg("connect").arg(&name).stdin(std::process::Stdio::null());
        if !pass.is_empty() {
            c.arg(&pass);
        }
        let r = match c.output() {
            Ok(o) if o.status.success() => Ok(()),
            Ok(o) => {
                let e = String::from_utf8_lossy(&o.stderr).trim().to_string();
                Err(e.trim_start_matches("wifi: ").to_string())
            }
            Err(e) => Err(e.to_string()),
        };
        let _ = tx.send(WifiMsg::Connected(r));
    });
    st.wifi_rx = Some(rx);
}

fn confirm(ui: &Installer, st: &State) {
    let cfg = &st.cfg;
    let Some(d) = &cfg.disk else { return };
    match cfg.mode {
        Mode::Erase => {
            ui.set_confirm_title(ss(format!("Erase {} and install Wired Linux?", d.model)));
            let what = if st.layout.parts.is_empty() {
                String::new()
            } else {
                format!(" Its {} partition(s) are deleted.", st.layout.parts.len())
            };
            ui.set_confirm_text(ss(format!(
                "Everything on {} ({}) will be lost.{what} This can't be undone.",
                d.path,
                human(d.size)
            )));
            ui.set_confirm_button(ss("Erase and install"));
            ui.set_confirm_danger(true);
        }
        Mode::FreeSpace => {
            ui.set_confirm_title(ss("Install Wired Linux alongside?"));
            ui.set_confirm_text(ss(format!(
                "A new partition is created in the free space of {}. Your other partitions are kept, and a menu at boot lets you choose the system.",
                d.path
            )));
            ui.set_confirm_button(ss("Install"));
            ui.set_confirm_danger(false);
        }
        Mode::Existing => {
            let p = cfg.root_part.as_ref().map(|p| format!("{} ({}, {})", p.path, p.fs, human(p.size()))).unwrap_or_default();
            ui.set_confirm_title(ss("Replace this partition?"));
            ui.set_confirm_text(ss(format!("{p} will be formatted and what's on it lost. The other partitions are kept.")));
            ui.set_confirm_button(ss("Replace and install"));
            ui.set_confirm_danger(true);
        }
    }
    ui.set_confirm_open(true);
}

fn start_install(st: &mut State, ui: &Installer) {
    st.step = 0;
    st.sub = 0.0;
    st.sub_label.clear();
    st.started = Instant::now();
    st.log = Rc::new(VecModel::default());
    ui.set_log(ModelRc::from(st.log.clone()));
    ui.set_failed(false);
    ui.set_progress(0.0);
    ui.set_page(8);
    if st.demo {
        return;
    }
    let (tx, rx) = mpsc::channel();
    install::spawn(st.cfg.clone(), tx);
    st.install_rx = Some(rx);
}

fn mmss(d: Duration) -> String {
    let s = d.as_secs();
    format!("{}:{:02}", s / 60, s % 60)
}

fn tick(ui: &Installer, st: &mut State) {
    let on = online();
    if on && !st.was_online && !st.net_ok && st.net_rx.is_none() && !st.demo {
        start_net(st, ui);
    }
    st.was_online = on;
    ui.set_link_up(on);

    if let Some(rx) = &st.net_rx
        && let Ok(r) = rx.try_recv()
    {
        st.net_rx = None;
        match r {
            Ok(()) => {
                st.net_ok = true;
                ui.set_net_state(1);
                ui.set_net_detail(ss(format!("{} answered", mirror_host(&st.cfg.mirror))));
            }
            Err(e) => {
                st.net_ok = false;
                ui.set_net_state(2);
                let hint = if wifi_adapter() { "Pick a Wi-Fi network below, or plug in a cable." } else { "Plug in a network cable." };
                ui.set_net_detail(ss(format!("{hint}  ({e})")));
            }
        }
    }

    if let Some(rx) = &st.check_rx
        && let Ok(r) = rx.try_recv()
    {
        st.check_rx = None;
        ui.set_busy(false);
        match r {
            Ok(()) => confirm(ui, st),
            Err(e) => ui.set_error(ss(format!("No connection: {e}. Go back to Network to connect."))),
        }
    }

    if let Some(rx) = &st.wifi_rx
        && let Ok(m) = rx.try_recv()
    {
        st.wifi_rx = None;
        ui.set_wifi_busy(false);
        match m {
            WifiMsg::List(Some(list)) => {
                let items: Vec<WifiItem> =
                    list.into_iter().map(|(name, signal, secure)| WifiItem { name: ss(name), signal, secure }).collect();
                ui.set_wifi(ModelRc::new(VecModel::from(items)));
            }
            WifiMsg::List(None) => ui.set_wifi_status(ss("Couldn't scan for networks.")),
            WifiMsg::Connected(Ok(())) => {
                ui.set_wifi_status(ss(format!("Connected to {}.", ui.get_wifi_selected())));
                ui.set_wifi_selected(ss(""));
                start_net(st, ui);
            }
            WifiMsg::Connected(Err(e)) => ui.set_wifi_status(ss(format!("Couldn't connect: {e}"))),
        }
    }

    let mut done = None;
    if let Some(rx) = &st.install_rx {
        while let Ok(m) = rx.try_recv() {
            match m {
                Msg::Step(i) => {
                    st.step = i;
                    st.sub = 0.0;
                    st.sub_label.clear();
                }
                Msg::Progress(r, label) => {
                    st.sub = r;
                    st.sub_label = label;
                }
                Msg::Log(l) => {
                    st.log.push(ss(l));
                    if st.log.row_count() > 800 {
                        st.log.remove(0);
                    }
                }
                Msg::Done(r) => done = Some(r),
            }
        }
    }
    if ui.get_page() == 8 && !ui.get_failed() {
        let ratio = ((st.step as f64 + st.sub) / STEPS.len() as f64).min(1.0);
        ui.set_progress(ratio as f32);
        ui.set_step_text(ss(format!("{}...", STEPS[st.step.min(STEPS.len() - 1)])));
        ui.set_sub_text(ss(&st.sub_label));
        let el = st.started.elapsed();
        ui.set_elapsed(ss(mmss(el)));
        ui.set_tip(ss(TIPS[(el.as_secs() / 8) as usize % TIPS.len()]));
    }
    if let Some(r) = done {
        st.install_rx = None;
        match r {
            Ok(()) => {
                ui.set_progress(1.0);
                ui.set_took(ss(mmss(st.started.elapsed())));
                ui.set_page(9);
            }
            Err(e) => {
                ui.set_failed(true);
                ui.set_fail_text(ss(format!("{e}. Nothing else was changed; the full log is in {}.", install::LOG_FILE)));
            }
        }
    }
}

fn wire(ui: &Installer, st: &Rc<RefCell<State>>, exit: &Rc<Cell<i32>>) {
    let weak = ui.as_weak();
    macro_rules! with {
        (|$ui:ident, $st:ident| $body:expr) => {{
            let weak = weak.clone();
            let st = st.clone();
            move || {
                let Some($ui) = weak.upgrade() else { return };
                let $st = &mut *st.borrow_mut();
                $body
            }
        }};
        (|$ui:ident, $st:ident, $a:ident| $body:expr) => {{
            let weak = weak.clone();
            let st = st.clone();
            move |$a| {
                let Some($ui) = weak.upgrade() else { return };
                let $st = &mut *st.borrow_mut();
                $body
            }
        }};
        (|$ui:ident, $st:ident, $a:ident, $b:ident| $body:expr) => {{
            let weak = weak.clone();
            let st = st.clone();
            move |$a, $b| {
                let Some($ui) = weak.upgrade() else { return };
                let $st = &mut *st.borrow_mut();
                $body
            }
        }};
    }

    ui.on_next(with!(|ui, st| {
        ui.set_error(ss(""));
        let page = ui.get_page();
        if page == 7 {
            let problems = st.cfg.problems();
            if !problems.is_empty() {
                ui.set_error(ss(format!("Still to do: {}.", problems.join("; "))));
                return;
            }
            if st.demo {
                confirm(&ui, st);
                return;
            }
            ui.set_busy(true);
            let (tx, rx) = mpsc::channel();
            let mirror = st.cfg.mirror.clone();
            std::thread::spawn(move || {
                let _ = tx.send(install::check_mirror(&mirror));
            });
            st.check_rx = Some(rx);
            return;
        }
        if let Err(e) = leave(&ui, st, page) {
            ui.set_error(ss(e));
            return;
        }
        let to = page + 1;
        match to {
            2 if !st.net_ok && st.net_rx.is_none() => {
                start_net(st, &ui);
                if wifi_adapter() {
                    ui.set_wifi_available(true);
                    wifi_scan(st, &ui);
                }
            }
            3 => {
                if !st.demo {
                    st.disks = system::disks();
                }
                if st.cfg.disk.is_none() && st.disks.len() == 1 {
                    let d = st.disks[0].clone();
                    st.set_disk(Some(d));
                }
                push_disks(&ui, st);
                reveal_bar(&ui);
            }
            4 => push_space(&ui, st),
            7 => {
                push_summary(&ui, st);
                reveal_bar(&ui);
            }
            _ => {}
        }
        ui.set_page(to);
    }));

    ui.on_back(with!(|ui, st| {
        let _ = &st;
        ui.set_error(ss(""));
        let p = ui.get_page();
        if (1..=7).contains(&p) {
            ui.set_page(p - 1);
        }
    }));

    let exit2 = exit.clone();
    ui.on_terminal(move || {
        exit2.set(EXIT_SHELL);
        let _ = slint::quit_event_loop();
    });
    let exit3 = exit.clone();
    ui.on_reboot(move || {
        exit3.set(EXIT_REBOOT);
        let _ = slint::quit_event_loop();
    });

    ui.on_retry(with!(|ui, st| {
        let d = st.cfg.disk.clone();
        let mode = st.cfg.mode;
        st.set_disk(d);
        if mode.shared() && st.share_ok() {
            st.cfg.mode = mode;
            st.autopick();
        }
        push_disks(&ui, st);
        push_summary(&ui, st);
        ui.set_failed(false);
        ui.set_show_log(false);
        ui.set_page(7);
    }));

    ui.on_keymap_selected(with!(|ui, st, i| {
        let Some(k) = st.keymaps.get(i as usize).cloned() else { return };
        system::apply_keymap(&k);
        if let Some((locale, tz)) = install::regional_defaults(&k) {
            if !st.locale_touched {
                st.cfg.locale = locale.into();
            }
            if !st.tz_touched {
                st.cfg.timezone = tz.into();
                load_cities(st);
            }
        }
        st.cfg.keymap = k.clone();
        if !st.demo {
            reexec(st);
        }
        push_language(&ui, st);
    }));
    ui.on_locale_selected(with!(|ui, st, i| {
        let _ = &ui;
        if let Some(l) = LOCALES.get(i as usize) {
            st.cfg.locale = l.to_string();
            st.locale_touched = true;
        }
    }));
    ui.on_region_selected(with!(|ui, st, i| {
        let Some(r) = st.regions.get(i as usize).cloned() else { return };
        st.tz_touched = true;
        st.cfg.timezone = r.clone();
        load_cities(st);
        if let Some(c) = st.cities.first() {
            st.cfg.timezone = format!("{r}/{c}");
        }
        push_language(&ui, st);
    }));
    ui.on_city_selected(with!(|ui, st, i| {
        let _ = &ui;
        if let Some(c) = st.cities.get(i as usize) {
            st.tz_touched = true;
            st.cfg.timezone = format!("{}/{c}", st.region());
        }
    }));

    ui.on_recheck(with!(|ui, st| start_net(st, &ui)));
    ui.on_wifi_scan(with!(|ui, st| wifi_scan(st, &ui)));
    ui.on_wifi_connect(with!(|ui, st, name, pass| wifi_connect(st, &ui, name.to_string(), pass.to_string())));

    ui.on_pick_disk(with!(|ui, st, i| {
        let d = st.disks.get(i as usize).cloned();
        if d.as_ref().map(|d| &d.path) != st.cfg.disk.as_ref().map(|d| &d.path) {
            st.set_disk(d);
            push_disks(&ui, st);
            reveal_bar(&ui);
        }
    }));
    ui.on_pick_mode(with!(|ui, st, i| {
        let m = Mode::ALL[i.clamp(0, 2) as usize];
        if m != st.cfg.mode && (!m.shared() || st.share_ok()) {
            st.cfg.mode = m;
            st.autopick();
            push_disks(&ui, st);
            reveal_bar(&ui);
        }
    }));
    ui.on_pick_target(with!(|ui, st, i| {
        match st.targets.get(i as usize) {
            Some(Target::Free(r)) => st.cfg.free = Some(r.clone()),
            Some(Target::Part(p)) => st.cfg.root_part = Some(p.clone()),
            None => return,
        }
        push_disks(&ui, st);
        reveal_bar(&ui);
    }));
    ui.on_pick_esp(with!(|ui, st, i| {
        st.cfg.esp_part = st.esps.get(i as usize).cloned();
        push_disks(&ui, st);
    }));

    ui.on_pick_desktop(with!(|ui, st, i| {
        st.cfg.desktop = Desktop::ALL[i.clamp(0, 5) as usize];
        if !st.cfg.desktop.graphical() {
            st.cfg.steam = false;
            ui.set_steam(false);
        }
        ui.set_desktop(i);
        push_space(&ui, st);
    }));
    ui.on_set_steam(with!(|ui, st, v| {
        st.cfg.steam = v;
        ui.set_steam(v);
    }));
    ui.on_password_edited(with!(|ui, st, t| {
        let _ = &st;
        ui.set_strength(strength(&t));
    }));

    ui.on_confirmed(with!(|ui, st| start_install(st, &ui)));

    let weak2 = weak.clone();
    let last = Cell::new((0u32, 0u32));
    ui.on_resized(move |w, h| {
        let Some(ui) = weak2.upgrade() else { return };
        let scale = ui.window().scale_factor();
        let size = ((w * scale).round() as u32, (h * scale).round() as u32);
        if size != last.get() && size.0 > 0 && size.1 > 0 {
            last.set(size);
            ui.set_backdrop(backdrop(size.0, size.1, scale));
        }
    });
    let weak3 = weak.clone();
    Timer::single_shot(Duration::ZERO, move || {
        if let Some(ui) = weak3.upgrade() {
            let size = ui.window().size();
            let scale = ui.window().scale_factor();
            ui.invoke_resized(size.width as f32 / scale, size.height as f32 / scale);
        }
    });
}

mod vt {
    use std::sync::atomic::{AtomicI64, Ordering};

    const KDSETMODE: libc::c_ulong = 0x4B3A;
    const KDGKBMODE: libc::c_ulong = 0x4B44;
    const KDSKBMODE: libc::c_ulong = 0x4B45;
    const KD_TEXT: libc::c_int = 0;
    const KD_GRAPHICS: libc::c_int = 1;
    const K_OFF: libc::c_int = 4;

    static SAVED: AtomicI64 = AtomicI64::new(-1);

    pub fn grab() {
        let mut mode: libc::c_int = 0;
        if unsafe { libc::ioctl(0, KDGKBMODE, &mut mode) } != 0 {
            return;
        }
        SAVED.store(mode as i64, Ordering::SeqCst);
        unsafe {
            libc::ioctl(0, KDSKBMODE, K_OFF);
            libc::ioctl(0, KDSETMODE, KD_GRAPHICS);
        }
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            release();
            prev(info);
        }));
    }

    pub fn release() {
        let mode = SAVED.swap(-1, Ordering::SeqCst);
        if mode < 0 {
            return;
        }
        unsafe {
            libc::ioctl(0, KDSETMODE, KD_TEXT);
            libc::ioctl(0, KDSKBMODE, mode as libc::c_int);
            libc::tcflush(0, libc::TCIFLUSH);
        }
    }
}

fn reexec(st: &State) {
    use std::os::unix::process::CommandExt;
    vt::release();
    let (layout, variant) = xkb_layout(&st.cfg.keymap);
    let Ok(me) = std::env::current_exe() else { return };
    let _ = Command::new(me)
        .args(["--resume", &st.cfg.keymap, &st.cfg.locale, &st.cfg.timezone])
        .env("XKB_DEFAULT_LAYOUT", layout)
        .env("XKB_DEFAULT_VARIANT", variant)
        .exec();
    vt::grab();
}

fn setup(demo: bool, resume: Option<(String, String, String)>) -> (Installer, Rc<RefCell<State>>, Rc<Cell<i32>>) {
    let ui = Installer::new().expect("the installer window");
    let mut st = State::new(demo);
    let version = std::fs::read_to_string("/etc/os-release")
        .ok()
        .and_then(|s| s.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=").map(|v| v.trim_matches('"').to_string())))
        .filter(|v| v.starts_with("Wired"))
        .unwrap_or_else(|| "Wired Linux".into());
    ui.set_version(ss(version));
    if let Some((k, l, t)) = &resume {
        st.cfg.keymap = k.clone();
        st.cfg.locale = l.clone();
        st.cfg.timezone = t.clone();
        st.locale_touched = true;
        st.tz_touched = true;
        system::apply_keymap(k);
        ui.set_page(1);
    }
    load_cities(&mut st);
    push_language(&ui, &st);
    ui.set_hostname(ss(&st.cfg.hostname));
    ui.set_desktop(0);
    ui.set_wifi_available(!demo && wifi_adapter());
    let st = Rc::new(RefCell::new(st));
    let exit = Rc::new(Cell::new(EXIT_SHELL));
    wire(&ui, &st, &exit);
    (ui, st, exit)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("--screenshot") => {
            let dir = args.get(2).cloned().unwrap_or_else(|| ".".into());
            shots::run(&dir);
            return;
        }
        Some("-h" | "--help") => {
            println!("usage: wired-install-gui                 graphical installer (needs a DRM display)");
            println!("       wired-install-gui --screenshot DIR  render every page to DIR/*.png");
            return;
        }
        _ => {}
    }
    let resume = (args.get(1).map(String::as_str) == Some("--resume") && args.len() >= 5)
        .then(|| (args[2].clone(), args[3].clone(), args[4].clone()));
    let (ui, st, exit) = setup(false, resume);
    let timer = Timer::default();
    let weak = ui.as_weak();
    let st2 = st.clone();
    timer.start(TimerMode::Repeated, Duration::from_millis(80), move || {
        if let Some(ui) = weak.upgrade() {
            tick(&ui, &mut st2.borrow_mut());
        }
    });
    vt::grab();
    let r = ui.run();
    vt::release();
    if let Err(e) = r {
        eprintln!("wired-install-gui: {e}");
        std::process::exit(1);
    }
    std::process::exit(exit.get());
}

mod shots {
    use super::*;
    use slint::Rgb8Pixel;
    use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
    use slint::platform::{Platform, PlatformError, WindowAdapter};

    const W: u32 = 1280;
    const H: u32 = 800;

    struct ShotPlatform {
        window: Rc<MinimalSoftwareWindow>,
        clock: Rc<Cell<Duration>>,
    }

    impl Platform for ShotPlatform {
        fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
            Ok(self.window.clone())
        }
        fn duration_since_start(&self) -> Duration {
            self.clock.get()
        }
    }

    fn demo_layout() -> (Disk, DiskLayout) {
        let lb = 512u64;
        let gib = 1024 * 1024 * 1024 / lb;
        let disk = Disk {
            name: "nvme0n1".into(),
            path: "/dev/nvme0n1".into(),
            size: 1000 * gib * lb,
            sector: lb,
            model: "Samsung SSD 980 1TB".into(),
            removable: false,
        };
        let part = |index: u32, start: u64, size: u64, kind: &'static str, fs: &str, label: &str| PartInfo {
            index,
            path: format!("/dev/nvme0n1p{index}"),
            start_lba: start,
            size_lba: size,
            lb,
            kind,
            part_guid: uuid::Uuid::new_v4(),
            name: String::new(),
            fs: fs.into(),
            label: label.into(),
            last_mounted: String::new(),
        };
        let layout = DiskLayout {
            gpt: true,
            parts: vec![
                part(1, 2048, gib / 4, "EFI system", "vfat", "SYSTEM"),
                part(2, 2048 + gib / 4, gib / 64, "Microsoft reserved", "", ""),
                part(3, 2048 + gib / 2, 560 * gib, "Windows data", "ntfs", "Windows"),
                part(4, 561 * gib, gib, "Windows recovery", "ntfs", "Recovery"),
            ],
            free: vec![FreeRegion { start_lba: 562 * gib, size_lba: 438 * gib, lb }],
        };
        (disk, layout)
    }

    fn render(window: &MinimalSoftwareWindow, clock: &Cell<Duration>, path: &str, settle: Duration) {
        let step = Duration::from_millis(16);
        let mut t = Duration::ZERO;
        while t < settle {
            clock.set(clock.get() + step);
            t += step;
            slint::platform::update_timers_and_animations();
        }
        let mut buf = vec![Rgb8Pixel::new(0, 0, 0); (W * H) as usize];
        window.request_redraw();
        window.draw_if_needed(|r| {
            r.render(&mut buf, W as usize);
        });
        let file = std::fs::File::create(path).expect(path);
        let mut enc = png::Encoder::new(std::io::BufWriter::new(file), W, H);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().unwrap();
        let bytes: Vec<u8> = buf.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
        w.write_image_data(&bytes).unwrap();
        println!("{path}");
    }

    pub fn run(dir: &str) {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        window.set_size(slint::PhysicalSize::new(W, H));
        let clock = Rc::new(Cell::new(Duration::ZERO));
        slint::platform::set_platform(Box::new(ShotPlatform { window: window.clone(), clock: clock.clone() })).unwrap();
        let (ui, st, _exit) = setup(true, None);
        ui.show().unwrap();
        let settle = Duration::from_millis(1500);
        let shot = |name: &str| render(&window, &clock, &format!("{dir}/{name}.png"), settle);
        let only = std::env::var("SHOT").ok();
        let want = |n: &str| only.as_deref().is_none_or(|o| o.split(',').any(|x| x == n));

        if want("welcome") {
            shot("welcome");
        }
        ui.invoke_next();
        if want("language") {
            shot("language");
        }
        ui.invoke_next();
        ui.set_wifi_available(true);
        ui.set_wifi(ModelRc::new(VecModel::from(vec![
            WifiItem { name: ss("Casa 5G"), signal: 4, secure: true },
            WifiItem { name: ss("Vizinho"), signal: 2, secure: true },
            WifiItem { name: ss("Cafe Livre"), signal: 1, secure: false },
        ])));
        ui.set_wifi_selected(ss("Casa 5G"));
        if want("network") {
            shot("network-checking");
        }
        ui.set_net_state(1);
        ui.set_net_detail(ss("repo-fastly.voidlinux.org answered"));
        ui.set_wifi_selected(ss(""));
        {
            let mut s = st.borrow_mut();
            let (disk, layout) = demo_layout();
            s.disks = vec![
                disk.clone(),
                Disk {
                    name: "sda".into(),
                    path: "/dev/sda".into(),
                    size: 32 * 1024 * 1024 * 1024,
                    sector: 512,
                    model: "SanDisk Ultra".into(),
                    removable: true,
                },
            ];
            s.cfg.disk = Some(disk);
            s.layout = layout;
            s.cfg.mode = Mode::FreeSpace;
            s.autopick();
        }
        if want("network") {
            shot("network");
        }
        ui.invoke_next();
        if want("disk") {
            shot("disk-alongside");
            ui.invoke_pick_mode(0);
            shot("disk-erase");
            ui.invoke_pick_mode(1);
        }
        ui.invoke_next();
        ui.invoke_pick_desktop(1);
        if want("desktop") {
            shot("desktop");
        }
        ui.invoke_next();
        ui.set_username(ss("lain"));
        ui.set_password(ss("Navi-1998!"));
        ui.set_password2(ss("Navi-1998"));
        ui.invoke_password_edited(ss("Navi-1998!"));
        if want("account") {
            shot("account");
        }
        ui.set_password2(ss("Navi-1998!"));
        ui.invoke_next();
        ui.set_encrypt(true);
        if want("security") {
            shot("security");
        }
        ui.set_encrypt(false);
        ui.set_btrfs(true);
        ui.invoke_next();
        if want("review") {
            shot("review");
        }
        ui.invoke_next();
        if want("confirm") {
            shot("confirm");
        }
        ui.set_confirm_open(false);
        ui.invoke_confirmed();
        {
            let mut s = st.borrow_mut();
            s.step = 5;
            s.sub = 0.4;
            s.sub_label = "downloading 312/840 packages".into();
            for i in 0..30 {
                s.log.push(ss(format!("  kde-plasma-6.5.{i}_1: unpacking ...")));
            }
        }
        tick(&ui, &mut st.borrow_mut());
        if want("installing") {
            shot("installing");
            ui.set_show_log(true);
            shot("installing-log");
            ui.set_show_log(false);
        }
        ui.set_failed(true);
        ui.set_fail_text(ss("xbps-install failed (exit status: 1). Nothing else was changed; the full log is in /tmp/wired-install.log."));
        if want("failed") {
            shot("failed");
        }
        ui.set_failed(false);
        ui.set_took(ss("11:42"));
        ui.set_page(9);
        if want("done") {
            shot("done");
        }
    }
}
