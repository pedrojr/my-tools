//! A cleaning item: what the list shows and what the worker runs.

use std::collections::HashSet;
use std::path::Path;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use common::tr;

use crate::fsrule::{self, Found, Spec};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Group {
    Windows,
    System,
    Ai,
    Browsers,
    Apps,
    Dev,
    Leftovers,
    Registry,
}

impl Group {
    pub fn label(self) -> &'static str {
        match self {
            Group::Windows => tr("Limpeza de Disco do Windows", "Windows Disk Cleanup"),
            Group::System => tr("Sistema", "System"),
            Group::Ai => tr("Sessões de IA", "AI sessions"),
            Group::Browsers => tr("Navegadores", "Browsers"),
            Group::Apps => tr("Aplicativos", "Applications"),
            Group::Dev => tr("Ferramentas de desenvolvimento", "Developer tools"),
            Group::Leftovers => tr("Restos de programas desinstalados", "Leftovers of uninstalled programs"),
            Group::Registry => tr("Registro do Windows", "Windows Registry"),
        }
    }
}

/// How an item's amount is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Bytes,
    /// Registry entries and other things without a size worth showing.
    Entries,
}

#[derive(Clone, Debug)]
pub struct Info {
    /// Stable id, used to remember the checkbox.
    pub id: String,
    pub group: Group,
    pub label: String,
    /// Tooltip: what exactly is removed.
    pub detail: String,
    pub default_on: bool,
    pub unit: Unit,
}

impl Info {
    pub fn new(id: &str, group: Group, label: &str, detail: &str, default_on: bool) -> Self {
        Info { id: id.into(), group, label: label.into(), detail: detail.into(), default_on, unit: Unit::Bytes }
    }
}

/// Messages from the worker to the window.
#[derive(Debug)]
pub enum Event {
    /// Overall progress (0..=1) and the line under the bar.
    Progress {
        fraction: f32,
        label: String,
    },
    Added {
        idx: usize,
        info: Info,
    },
    /// New label or tooltip, known only after the item started.
    Renamed {
        idx: usize,
        label: String,
        detail: String,
        default_on: Option<bool>,
    },
    Found {
        idx: usize,
        bytes: u64,
        count: u64,
    },
    /// The item could not be measured (for example, it needs administrator rights).
    Note {
        idx: usize,
        text: String,
    },
    ScanDone,
    Cleaned {
        idx: usize,
        bytes: u64,
        count: u64,
        failed: u64,
        /// Left alone because they changed since the scan.
        skipped: u64,
    },
    /// An item's scan starts: it takes `span` of the bar and is expected to
    /// last `ms`. The window moves the bar through it as time passes.
    Pace {
        span: f32,
        ms: u64,
    },
    /// How long an item took to scan, so the next scan's bar can weigh it.
    Timed {
        idx: usize,
        ms: u64,
    },
    CleanDone {
        bytes: u64,
    },
}

/// Gives a running item a way to report back.
pub struct Ctx {
    pub idx: usize,
    pub tx: Sender<Event>,
    /// Paths taken by earlier items, so nothing is counted twice.
    pub seen: HashSet<String>,
    /// For progress while cleaning, in [`weight`] units: work done before
    /// this item, this item's own weight and the total.
    pub base: u64,
    pub weight: u64,
    pub total: u64,
    /// Line under the progress bar: `prefix` + `label` + the current file.
    pub prefix: String,
    pub label: String,
    last: Instant,
}

impl Ctx {
    pub fn new(tx: Sender<Event>) -> Self {
        Ctx {
            idx: 0,
            tx,
            seen: HashSet::new(),
            base: 0,
            weight: 0,
            total: 0,
            prefix: String::new(),
            label: String::new(),
            last: Instant::now(),
        }
    }

    pub fn found(&self, bytes: u64, count: u64) {
        let _ = self.tx.send(Event::Found { idx: self.idx, bytes, count });
    }

    pub fn note(&self, text: impl Into<String>) {
        let _ = self.tx.send(Event::Note { idx: self.idx, text: text.into() });
    }

    /// New label and tooltip. `default_on` replaces the item's default
    /// checkbox state (Disk Cleanup handlers tell theirs only once started).
    pub fn rename(&mut self, label: &str, detail: &str, default_on: Option<bool>) {
        self.label = label.to_string();
        let _ = self.tx.send(Event::Renamed { idx: self.idx, label: label.into(), detail: detail.into(), default_on });
    }

    /// Shows the file or step being handled under the progress bar.
    pub fn status(&mut self, what: &str, force: bool) {
        if !force && self.last.elapsed() < Duration::from_millis(80) {
            return;
        }
        self.last = Instant::now();
        let label = self.line(what);
        let _ = self.tx.send(Event::Progress { fraction: f32::NAN, label });
    }

    /// Cleaning progress: `done` [`weight`] units of the current item. The
    /// bar never goes past the end of the current item, so it never jumps back.
    pub fn freed(&mut self, done: u64, what: &str) {
        if self.last.elapsed() < Duration::from_millis(80) {
            return;
        }
        self.last = Instant::now();
        let label = self.line(what);
        let _ = self.tx.send(Event::Progress { fraction: self.fraction(done), label });
    }

    /// Overall cleaning fraction with `done` units of the current item.
    pub fn fraction(&self, done: u64) -> f32 {
        if self.total == 0 {
            return 0.0;
        }
        ((self.base + done.min(self.weight)) as f64 / self.total as f64).min(1.0) as f32
    }

    /// The line under the progress bar.
    pub fn line(&self, what: &str) -> String {
        if what.is_empty() {
            format!("{}{}", self.prefix, self.label)
        } else {
            format!("{}{} — {what}", self.prefix, self.label)
        }
    }
}

/// Result of cleaning one item.
#[derive(Debug, Default, Clone, Copy)]
pub struct Outcome {
    pub bytes: u64,
    pub count: u64,
    pub failed: u64,
    pub skipped: u64,
}

/// Expected cleaning effort of an item, used to move the progress bar.
/// Removing a file costs about the same whatever its size, so each file
/// counts as one unit and each MiB as another (the Disk Cleanup handlers
/// report only bytes).
pub fn weight(bytes: u64, files: u64) -> u64 {
    files + bytes / (1024 * 1024) + 1
}

pub trait Task {
    fn info(&self) -> &Info;
    /// Measures the item, reporting through `ctx.found`.
    fn scan(&mut self, ctx: &mut Ctx);
    fn clean(&mut self, ctx: &mut Ctx) -> Outcome;
}

/// An item made of file rules.
pub struct FileTask {
    info: Info,
    specs: Vec<Spec>,
    found: Found,
}

impl FileTask {
    pub fn new(info: Info, specs: Vec<Spec>) -> Self {
        FileTask { info, specs, found: Found::default() }
    }

    pub fn extend(&mut self, specs: impl IntoIterator<Item = Spec>) {
        self.specs.extend(specs);
    }
}

impl Task for FileTask {
    fn info(&self) -> &Info {
        &self.info
    }

    fn scan(&mut self, ctx: &mut Ctx) {
        let mut seen = std::mem::take(&mut ctx.seen);
        self.found = fsrule::scan(&self.specs, &mut seen, &mut |bytes, files, path: &Path| {
            ctx.found(bytes, files);
            ctx.status(&short(path), false);
        });
        ctx.seen = seen;
        if !crate::elevate::is_elevated_cached()
            && fsrule::drop_denied(&mut self.found) > 0
            && self.found.targets.is_empty()
        {
            ctx.note(tr("Precisa de administrador", "Needs administrator rights"));
        }
        ctx.found(self.found.bytes, self.found.files);
    }

    fn clean(&mut self, ctx: &mut Ctx) -> Outcome {
        let done = fsrule::clean(&self.found, &mut |bytes, files, path| ctx.freed(weight(bytes, files), &short(path)));
        Outcome { bytes: done.bytes, count: done.files, failed: done.failed, skipped: done.skipped }
    }
}

/// Last part of a path, for the line under the progress bar.
pub fn short(path: &Path) -> String {
    let s = path.to_string_lossy();
    if s.chars().count() <= 70 {
        return s.into_owned();
    }
    let tail: String = s.chars().rev().take(67).collect::<Vec<_>>().into_iter().rev().collect();
    format!("…{tail}")
}
