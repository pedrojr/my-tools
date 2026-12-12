use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Color32, CornerRadius, Frame, Layout, Margin, ProgressBar, RichText, ScrollArea, Ui, Vec2,
};

use common::{Lang, tr};

use crate::config::Config;
use crate::engine::{self, Command};
use crate::task::{Event, Group, Info, Unit};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Scanning,
    Ready,
    Cleaning,
    Done,
}

struct Row {
    info: Info,
    bytes: u64,
    count: u64,
    note: Option<String>,
    checked: bool,
    /// Bytes freed, entries removed, failures and items skipped because
    /// they changed since the scan, after the clean.
    cleaned: Option<(u64, u64, u64, u64)>,
}

impl Row {
    fn has_work(&self) -> bool {
        self.bytes > 0 || self.count > 0
    }

    /// Rows whose checkbox the user can change once the scan is over.
    fn toggleable(&self) -> bool {
        self.has_work() && self.cleaned.is_none()
    }

    fn weight(&self) -> u64 {
        crate::task::weight(self.bytes, self.count)
    }
}

pub struct WclearApp {
    cmd: Sender<Command>,
    events: Receiver<Event>,
    rows: Vec<Row>,
    /// Item being scanned now; the ones before it are finished.
    current: usize,
    phase: Phase,
    fraction: f32,
    /// The item being scanned: where it starts on the bar, its share, when
    /// it started and how long it should take (ms).
    pace: Option<(f32, f32, Instant, u64)>,
    line: String,
    freed: u64,
    cfg: Config,
    dark: bool,
    elevated: bool,
    days_changed: bool,
}

impl WclearApp {
    pub fn new(cc: &eframe::CreationContext<'_>, cfg: Config) -> Self {
        let dark = cfg.dark.unwrap_or_else(|| cc.egui_ctx.global_style().visuals.dark_mode);
        let ctx = cc.egui_ctx.clone();
        let (cmd, events) = engine::spawn(move || ctx.request_repaint());
        let mut app = Self {
            cmd,
            events,
            rows: Vec::new(),
            current: 0,
            phase: Phase::Scanning,
            fraction: 0.0,
            pace: None,
            line: String::new(),
            freed: 0,
            cfg,
            dark,
            elevated: crate::elevate::is_elevated(),
            days_changed: false,
        };
        app.apply_style(&cc.egui_ctx);
        app.start_scan();
        app
    }

    fn apply_style(&self, ctx: &egui::Context) {
        ctx.set_theme(if self.dark { egui::Theme::Dark } else { egui::Theme::Light });
        ctx.all_styles_mut(|style| {
            style.spacing.item_spacing = Vec2::new(8.0, 6.0);
            style.spacing.button_padding = Vec2::new(12.0, 6.0);
            let r = CornerRadius::same(6);
            let w = &mut style.visuals.widgets;
            for state in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
                state.corner_radius = r;
            }
        });
    }

    fn start_scan(&mut self) {
        self.rows.clear();
        self.current = 0;
        self.freed = 0;
        self.fraction = 0.0;
        self.pace = None;
        self.days_changed = false;
        self.line = tr("Preparando a análise…", "Preparing the scan…").into();
        self.phase = Phase::Scanning;
        let _ = self.cmd.send(Command::Scan { session_days: self.cfg.session_days, timings: self.cfg.timings.clone() });
    }

    fn start_clean(&mut self) {
        let items: Vec<(usize, u64)> = self
            .rows
            .iter()
            .enumerate()
            .filter(|(_, r)| r.checked && r.has_work())
            .map(|(i, r)| (i, r.weight()))
            .collect();
        if items.is_empty() {
            return;
        }
        self.fraction = 0.0;
        self.pace = None;
        self.phase = Phase::Cleaning;
        let _ = self.cmd.send(Command::Clean { items });
    }

    fn poll(&mut self) {
        while let Ok(ev) = self.events.try_recv() {
            match ev {
                Event::Progress { fraction, label } => {
                    if !fraction.is_nan() {
                        self.fraction = fraction;
                    }
                    self.line = label;
                }
                Event::Added { idx, info } => {
                    let checked = self.cfg.selection.get(&info.id).copied().unwrap_or(info.default_on);
                    let row = Row { info, bytes: 0, count: 0, note: None, checked, cleaned: None };
                    if idx < self.rows.len() {
                        self.rows[idx] = row;
                    } else {
                        self.rows.push(row);
                    }
                }
                Event::Renamed { idx, label, detail, default_on } => {
                    if let Some(r) = self.rows.get_mut(idx) {
                        r.info.label = label;
                        r.info.detail = detail;
                        // Handlers tell their own default once started; a choice the user made wins.
                        if let Some(on) = default_on {
                            r.info.default_on = on;
                            r.checked = self.cfg.selection.get(&r.info.id).copied().unwrap_or(on);
                        }
                    }
                }
                Event::Found { idx, bytes, count } => {
                    self.current = self.current.max(idx);
                    if let Some(r) = self.rows.get_mut(idx) {
                        r.bytes = bytes;
                        r.count = count;
                    }
                }
                Event::Note { idx, text } => {
                    if let Some(r) = self.rows.get_mut(idx) {
                        r.note = Some(text);
                    }
                }
                Event::Pace { span, ms } => self.pace = Some((self.fraction, span, Instant::now(), ms)),
                Event::Timed { idx, ms } => {
                    if let Some(r) = self.rows.get(idx) {
                        self.cfg.timings.insert(r.info.id.clone(), ms);
                    }
                }
                Event::ScanDone => {
                    self.current = self.rows.len();
                    self.pace = None;
                    self.phase = Phase::Ready;
                    // Items that are gone from this machine are forgotten.
                    let ids: std::collections::HashSet<&str> = self.rows.iter().map(|r| r.info.id.as_str()).collect();
                    self.cfg.timings.retain(|id, _| ids.contains(id.as_str()));
                }
                Event::Cleaned { idx, bytes, count, failed, skipped } => {
                    if let Some(r) = self.rows.get_mut(idx) {
                        r.cleaned = Some((bytes, count, failed, skipped));
                    }
                }
                Event::CleanDone { bytes } => {
                    self.freed = bytes;
                    self.phase = Phase::Done;
                    self.line = format!(
                        "{} {}",
                        tr("Limpeza concluída. Espaço liberado:", "Cleaning finished. Space freed:"),
                        human_size(bytes)
                    );
                }
            }
        }
    }

    fn selected_total(&self) -> (u64, u64, usize) {
        self.rows.iter().filter(|r| r.checked && r.has_work()).fold((0, 0, 0), |(b, c, n), r| {
            (b + r.bytes, c + if r.info.unit == Unit::Entries { r.count } else { 0 }, n + 1)
        })
    }

    /// What the bar shows: while an item is scanned, it moves through that
    /// item's share at the pace of the last scan, and waits at 95% of it.
    fn shown_fraction(&self) -> f32 {
        let paced = match self.pace {
            Some((base, span, start, ms)) if self.phase == Phase::Scanning => {
                base + span * (start.elapsed().as_millis() as f32 / ms.max(1) as f32).min(0.95)
            }
            _ => 0.0,
        };
        self.fraction.max(paced).clamp(0.0, 1.0)
    }

    fn busy(&self) -> bool {
        matches!(self.phase, Phase::Scanning | Phase::Cleaning)
    }

    /// How many of the items `pick` accepts can be selected, and how many of
    /// those are.
    fn checked_of(&self, pick: impl Fn(&Row) -> bool) -> (usize, usize) {
        self.rows
            .iter()
            .filter(|r| r.toggleable() && pick(r))
            .fold((0, 0), |(n, on), r| (n + 1, on + r.checked as usize))
    }

    /// Selects or clears every item `pick` accepts that can be selected, and remembers it.
    fn set_checked(&mut self, on: bool, pick: impl Fn(&Row) -> bool) {
        for r in self.rows.iter_mut().filter(|r| r.toggleable() && pick(r)) {
            r.checked = on;
            self.cfg.selection.insert(r.info.id.clone(), on);
        }
    }

    /// A checkbox that selects or clears a set of items. It shows a dash when
    /// only some of them are selected. Returns the new state when clicked.
    fn mass_checkbox(ui: &mut Ui, (n, on): (usize, usize), enabled: bool, text: RichText) -> Option<bool> {
        let mut all = n > 0 && on == n;
        let resp =
            ui.add_enabled(enabled && n > 0, egui::Checkbox::new(&mut all, text).indeterminate(on > 0 && on < n));
        resp.clicked().then_some(on < n)
    }

    // ---------- Layout ----------

    /// Top bar: a thin progress bar with its status line on the left, and
    /// every control on the right as an icon with a tooltip. The status line
    /// is cut at the controls, so the two never overlap.
    fn top(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().button_padding = Vec2::new(8.0, 5.0);
                let busy = self.busy();
                let (bytes, entries, n) = self.selected_total();
                let can_clean = self.phase == Phase::Ready && n > 0;

                let delete = egui::Button::new(icon("🗑").color(Color32::WHITE))
                    .fill(if can_clean { danger(self.dark) } else { Color32::GRAY });
                let hint = format!(
                    "{}\n{} {}{}",
                    tr("Excluir os itens selecionados", "Delete the selected items"),
                    tr("Libera cerca de", "Frees about"),
                    human_size(bytes),
                    entries_suffix(entries)
                );
                if ui
                    .add_enabled(can_clean, delete)
                    .on_hover_text(hint)
                    .on_disabled_hover_text(tr(
                        "Excluir: disponível quando a análise terminar e houver itens selecionados",
                        "Delete: available when the scan finishes and some items are selected",
                    ))
                    .clicked()
                {
                    self.start_clean();
                }
                if ui
                    .add_enabled(!busy, egui::Button::new(icon("⟳")))
                    .on_hover_text(tr("Analisar de novo", "Scan again"))
                    .clicked()
                {
                    self.start_scan();
                }

                ui.separator();
                let before = self.cfg.language;
                egui::ComboBox::from_id_salt("language")
                    .selected_text(icon("🌐"))
                    .width(0.0)
                    .show_ui(ui, |ui| {
                        for l in Lang::ALL {
                            ui.selectable_value(&mut self.cfg.language, l, l.name());
                        }
                    })
                    .response
                    .on_hover_text(format!("{}: {}", tr("Idioma", "Language"), self.cfg.language.name()));
                if before != self.cfg.language {
                    self.cfg.language.set();
                    if !busy {
                        self.start_scan(); // item names come from the worker in the new language
                    }
                }

                let (theme, theme_hint) = if self.dark {
                    ("☀", tr("Tema claro", "Light theme"))
                } else {
                    ("🌙", tr("Tema escuro", "Dark theme"))
                };
                if ui.add(egui::Button::new(icon(theme))).on_hover_text(theme_hint).clicked() {
                    self.dark = !self.dark;
                    self.apply_style(ui.ctx());
                }

                if !self.elevated {
                    let admin = ui.add_enabled(!busy, egui::Button::new(icon("🛡"))).on_hover_text(tr(
                        "Abrir como administrador\nInclui arquivos do sistema, como limpeza do Windows Update e instalações anteriores",
                        "Run as administrator\nIncludes system files, such as Windows Update cleanup and previous installations",
                    ));
                    if admin.clicked() {
                        let _ = self.config().save();
                        if crate::elevate::relaunch_as_admin() {
                            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    }
                }

                ui.separator();
                let days_hint = tr(
                    "Sessões de IA com mais destes dias entram na limpeza",
                    "AI sessions older than this many days are cleaned",
                );
                let days = ui
                    .add_enabled(
                        !busy,
                        egui::DragValue::new(&mut self.cfg.session_days)
                            .range(1..=365)
                            .speed(0.2)
                            .suffix(tr(" dias", " days")),
                    )
                    .on_hover_text(days_hint);
                ui.label(icon("🕑")).on_hover_text(days_hint);
                if days.changed() {
                    self.days_changed = true;
                }
                if self.days_changed && !days.dragged() && !days.has_focus() && !busy {
                    self.start_scan();
                }

                ui.add_space(8.0);
                // What is left of the row: progress bar over the status line.
                let width = ui.available_width().max(60.0);
                ui.allocate_ui_with_layout(Vec2::new(width, 0.0), Layout::top_down(Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    let fraction = self.shown_fraction();
                    let bar = ProgressBar::new(fraction)
                        .desired_width(width)
                        .desired_height(6.0)
                        .fill(accent(self.dark))
                        .animate(busy);
                    ui.add(bar);
                    let line = if busy {
                        format!("{:.0}%  ·  {}", fraction * 100.0, self.line)
                    } else {
                        self.line.clone()
                    };
                    ui.add(egui::Label::new(RichText::new(line).weak().size(12.0)).truncate())
                        .on_hover_text(&self.line);
                });
            });
        });
    }

    fn status(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let (bytes, entries, n) = self.selected_total();
            let text = match self.phase {
                Phase::Done => RichText::new(format!("✔ {} {}", tr("Liberado:", "Freed:"), human_size(self.freed)))
                    .color(accent(self.dark)),
                _ => RichText::new(format!(
                    "{} {}{}  ·  {n} {}",
                    tr("Selecionado:", "Selected:"),
                    human_size(bytes),
                    entries_suffix(entries),
                    tr("itens", "items")
                )),
            };
            ui.add(egui::Label::new(text).truncate());
        });
    }

    fn list(&mut self, ui: &mut Ui) {
        let done_scanning = !matches!(self.phase, Phase::Scanning);
        let mut groups: Vec<Group> = self.rows.iter().map(|r| r.info.group).collect();
        groups.sort();
        groups.dedup();
        let dark = self.dark;
        let busy = self.busy();
        let current = self.current;
        let ready = self.phase == Phase::Ready;
        let mut toggle: Option<(bool, Option<Group>)> = None;
        // Select or clear everything, above the list.
        let counts = self.checked_of(|_| true);
        if counts.0 > 0 || ready {
            ui.horizontal(|ui| {
                let text = RichText::new(tr("Marcar todos", "Select all")).strong();
                if let Some(on) = Self::mass_checkbox(ui, counts, ready, text) {
                    toggle = Some((on, None));
                }
                ui.weak(format!("{} / {} {}", counts.1, counts.0, tr("selecionados", "selected")));
            });
        }
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let mut empty = true;
            for group in groups {
                let visible: Vec<usize> = (0..self.rows.len())
                    .filter(|&i| {
                        let r = &self.rows[i];
                        r.info.group == group && (r.has_work() || r.note.is_some() || (!done_scanning && i >= current))
                    })
                    .collect();
                if visible.is_empty() {
                    continue;
                }
                empty = false;
                let subtotal: u64 = visible.iter().map(|&i| &self.rows[i]).filter(|r| r.checked).map(|r| r.bytes).sum();
                ui.add_space(6.0);
                let in_group = self.checked_of(|r| r.info.group == group);
                ui.horizontal(|ui| {
                    let title = RichText::new(group.label()).strong().size(15.0).color(accent(dark));
                    if in_group.0 > 0 {
                        // The group title also selects or clears its whole group.
                        if let Some(on) = Self::mass_checkbox(ui, in_group, ready, title) {
                            toggle = Some((on, Some(group)));
                        }
                    } else {
                        ui.label(title);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if subtotal > 0 {
                            ui.label(RichText::new(human_size(subtotal)).strong());
                        }
                    });
                });
                ui.separator();
                for i in visible {
                    let scanning = !done_scanning && i == current;
                    let pending = !done_scanning && i > current;
                    let row = &mut self.rows[i];
                    let changed = row_ui(ui, row, dark, busy, scanning, pending);
                    if changed {
                        self.cfg.selection.insert(row.info.id.clone(), row.checked);
                    }
                }
            }
            if empty && done_scanning {
                ui.add_space(40.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new(tr("Nada para limpar.", "Nothing to clean.")).size(16.0).weak());
                });
            }
        });
        if let Some((on, group)) = toggle {
            self.set_checked(on, |r| group.is_none_or(|g| r.info.group == g));
        }
    }

    fn config(&self) -> Config {
        Config { dark: Some(self.dark), ..self.cfg.clone() }
    }
}

/// One line of the list. Returns `true` when the checkbox changed.
fn row_ui(ui: &mut Ui, row: &mut Row, dark: bool, busy: bool, scanning: bool, pending: bool) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        let usable = row.has_work() && !busy && row.cleaned.is_none();
        let mut label = RichText::new(&row.info.label);
        if !row.has_work() {
            label = label.weak();
        }
        let resp = ui.add_enabled(usable, egui::Checkbox::new(&mut row.checked, label));
        changed = resp.changed();
        let mut tip = row.info.detail.clone();
        if row.info.unit == Unit::Bytes && row.count > 0 {
            tip.push_str(&format!("\n{} {}", row.count, tr("arquivos", "files")));
        }
        if !tip.is_empty() {
            resp.on_hover_text(tip);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let amount = match row.info.unit {
                Unit::Bytes => human_size(row.bytes),
                Unit::Entries => format!("{} {}", row.count, tr("entradas", "entries")),
            };
            if let Some((bytes, count, failed, skipped)) = row.cleaned {
                let mut text = match row.info.unit {
                    Unit::Bytes => format!("✔ {} {}", human_size(bytes), tr("liberados", "freed")),
                    Unit::Entries => format!("✔ {count} {}", tr("removidas", "removed")),
                };
                let mut why = Vec::new();
                if failed > 0 {
                    text.push_str(&format!("  ·  {failed} {}", tr("em uso ou bloqueados", "in use or locked")));
                    why.push(tr(
                        "Em uso ou bloqueados: um programa aberto estava usando esses arquivos, ou eles precisam de administrador. Feche o programa e analise de novo.",
                        "In use or locked: an open program was using these files, or they need administrator rights. Close the program and scan again.",
                    ));
                }
                if skipped > 0 {
                    text.push_str(&format!("  ·  {skipped} {}", tr("alterados após a análise", "changed after the scan")));
                    why.push(tr(
                        "Alterados após a análise: foram usados de novo depois da análise e ficaram por segurança.",
                        "Changed after the scan: they were used again after the scan and were kept to be safe.",
                    ));
                }
                let label = ui.colored_label(if failed + skipped > 0 { warn(dark) } else { accent(dark) }, text);
                if !why.is_empty() {
                    label.on_hover_text(why.join("\n"));
                }
            } else if pending {
                ui.weak(tr("aguardando", "waiting"));
            } else if scanning {
                ui.spinner();
                ui.label(amount);
            } else if let Some(note) = &row.note {
                ui.weak(note);
            } else {
                ui.label(RichText::new(amount).monospace());
            }
        });
    });
    changed
}

/// Icon text for the toolbar buttons.
fn icon(s: &str) -> RichText {
    RichText::new(s).size(16.0)
}

fn entries_suffix(entries: u64) -> String {
    if entries == 0 { String::new() } else { format!(" + {entries} {}", tr("entradas", "entries")) }
}

fn accent(dark: bool) -> Color32 {
    if dark { Color32::from_rgb(64, 196, 178) } else { Color32::from_rgb(16, 132, 120) }
}

fn warn(dark: bool) -> Color32 {
    if dark { Color32::from_rgb(230, 170, 60) } else { Color32::from_rgb(170, 100, 0) }
}

fn danger(dark: bool) -> Color32 {
    if dark { Color32::from_rgb(200, 70, 60) } else { Color32::from_rgb(190, 50, 40) }
}

pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = bytes as f64;
    let mut u = 0;
    while v >= 1024.0 && u < UNITS.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    let text = if u == 0 { format!("{bytes} B") } else { format!("{v:.1} {}", UNITS[u]) };
    if Lang::current() == Lang::PtBr { text.replace('.', ",") } else { text }
}

impl eframe::App for WclearApp {
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        let _ = self.config().save();
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        // Remembers the window size and position for the next start.
        ui.ctx().input(|i| {
            let vp = i.viewport();
            common::window::track(
                &mut self.cfg.window,
                vp.minimized == Some(true),
                vp.maximized == Some(true) || vp.fullscreen == Some(true),
                vp.outer_rect.map(|r| (r.min.x, r.min.y)),
                vp.inner_rect.map(|r| (r.width(), r.height())),
                vp.native_pixels_per_point.unwrap_or(1.0),
            );
        });
        self.poll();
        if self.busy() {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
        let bar = Frame::side_top_panel(ui.style()).inner_margin(Margin::symmetric(14, 10));
        egui::Panel::top("progress").frame(bar).show(ui, |ui| self.top(ui));
        egui::Panel::bottom("status").frame(bar.inner_margin(Margin::symmetric(14, 6))).show(ui, |ui| self.status(ui));
        egui::CentralPanel::default()
            .frame(Frame::central_panel(ui.style()).inner_margin(Margin::symmetric(14, 6)))
            .show(ui, |ui| self.list(ui));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes() {
        Lang::En.set();
        assert_eq!(human_size(512), "512 B");
        assert_eq!(human_size(1536), "1.5 KB");
        assert_eq!(human_size(3 * 1024 * 1024 * 1024), "3.0 GB");
        Lang::PtBr.set();
        assert_eq!(human_size(1536), "1,5 KB");
    }
}
