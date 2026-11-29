use std::path::PathBuf;
use std::time::Duration;

use eframe::egui::{
    self, Align, Color32, CornerRadius, CursorIcon, FontId, Frame, Layout, Margin, Rect, RichText, ScrollArea, Sense,
    Stroke, TextBuffer, TextEdit, Ui, UiBuilder, Vec2,
};

use common::window::WindowState;
use common::{Lang, tr};

use crate::config::Config;
use crate::highlight::Memo;
use crate::json::{self, Indent, ParseError};

const HANDLE_WIDTH: f32 = 12.0;
const MIN_SPLIT: f32 = 0.15;
const MAX_SPLIT: f32 = 0.85;
const TOAST_SECONDS: f64 = 2.0;

pub struct JsonApp {
    input: String,
    output: String,
    indent: Indent,
    error: Option<ParseError>,
    /// Fração da largura ocupada pelo painel esquerdo.
    split: f32,
    dark: bool,
    font_size: f32,
    toast: Option<(String, f64)>,
    input_memo: Memo,
    output_memo: Memo,
    lang: Lang,
    window: Option<WindowState>,
}

impl JsonApp {
    pub fn new(cc: &eframe::CreationContext<'_>, cfg: Config) -> Self {
        let dark = cfg.dark.unwrap_or_else(|| cc.egui_ctx.global_style().visuals.dark_mode);
        let app = Self {
            input: String::new(),
            output: String::new(),
            indent: cfg.indent,
            error: None,
            split: cfg.split.clamp(MIN_SPLIT, MAX_SPLIT),
            dark,
            font_size: cfg.font_size.clamp(9.0, 28.0),
            toast: None,
            input_memo: Memo::default(),
            output_memo: Memo::default(),
            lang: cfg.language,
            window: cfg.window,
        };
        app.apply_style(&cc.egui_ctx);
        app
    }

    /// Loads a file given on the command line ("Open with").
    pub fn with_file(mut self, path: Option<PathBuf>) -> Self {
        if let Some(text) = path.and_then(|p| std::fs::read_to_string(p).ok()) {
            self.input = text;
            self.refresh();
        }
        self
    }

    fn apply_style(&self, ctx: &egui::Context) {
        ctx.set_theme(if self.dark { egui::Theme::Dark } else { egui::Theme::Light });
        ctx.all_styles_mut(|style| {
            style.spacing.item_spacing = Vec2::new(8.0, 6.0);
            style.spacing.button_padding = Vec2::new(10.0, 5.0);
            let r = CornerRadius::same(6);
            let w = &mut style.visuals.widgets;
            for state in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
                state.corner_radius = r;
            }
        });
    }

    fn config(&self) -> Config {
        Config {
            language: self.lang,
            dark: Some(self.dark),
            font_size: self.font_size,
            indent: self.indent,
            split: self.split,
            window: self.window,
        }
    }

    /// Remembers the window size and position for the next start.
    fn track_window(&mut self, ctx: &egui::Context) {
        ctx.input(|i| {
            let vp = i.viewport();
            common::window::track(
                &mut self.window,
                vp.minimized == Some(true),
                vp.maximized == Some(true) || vp.fullscreen == Some(true),
                vp.outer_rect.map(|r| (r.min.x, r.min.y)),
                vp.inner_rect.map(|r| (r.width(), r.height())),
                vp.native_pixels_per_point.unwrap_or(1.0),
            );
        });
    }

    /// Reprocessa a entrada. Se estiver inválida, a saída anterior é mantida
    /// e o erro aparece na barra de status.
    fn refresh(&mut self) {
        if self.input.trim().is_empty() {
            self.error = None;
            self.output.clear();
            return;
        }
        match json::format(&self.input, self.indent) {
            Ok(out) => {
                self.output = out;
                self.error = None;
            }
            Err(e) => self.error = Some(e),
        }
    }

    fn notify(&mut self, ui: &Ui, msg: impl Into<String>) {
        let now = ui.input(|i| i.time);
        self.toast = Some((msg.into(), now + TOAST_SECONDS));
    }

    fn compact_input(&mut self, ui: &Ui) {
        match json::compact(&self.input) {
            Ok(c) => {
                self.input = c;
                self.refresh();
                self.notify(ui, tr("JSON compactado", "JSON compacted"));
            }
            Err(e) => {
                self.error = Some(e);
                self.notify(ui, tr("Não foi possível compactar: JSON inválido", "Could not compact: invalid JSON"));
            }
        }
    }

    fn load_file(&mut self, ui: &Ui, path: PathBuf) {
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                self.input = text;
                self.refresh();
                self.notify(ui, format!("{} {}", tr("Aberto:", "Opened:"), file_name(&path)));
            }
            Err(e) => self.notify(ui, format!("{} {e}", tr("Erro ao abrir:", "Could not open:"))),
        }
    }

    fn copy(&mut self, ui: &Ui, text: String) {
        if text.is_empty() {
            self.notify(ui, tr("Nada para copiar", "Nothing to copy"));
            return;
        }
        ui.ctx().copy_text(text);
        self.notify(ui, tr("Copiado para a área de transferência", "Copied to the clipboard"));
    }

    fn save(&mut self, ui: &Ui, text: String, suggested: &str) {
        if text.is_empty() {
            self.notify(ui, tr("Nada para salvar", "Nothing to save"));
            return;
        }
        let Some(path) = rfd::FileDialog::new()
            .set_file_name(suggested)
            .add_filter("JSON", &["json"])
            .add_filter(tr("Texto", "Text"), &["txt"])
            .save_file()
        else {
            return;
        };
        match std::fs::write(&path, text) {
            Ok(()) => self.notify(ui, format!("{} {}", tr("Salvo em", "Saved to"), file_name(&path))),
            Err(e) => self.notify(ui, format!("{} {e}", tr("Erro ao salvar:", "Could not save:"))),
        }
    }

    // ---------- Layout ----------

    fn top_bar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("{ }").monospace().strong().size(18.0).color(accent(self.dark)));
            ui.label(RichText::new("JSON Formatter").strong().size(16.0));

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let before_lang = self.lang;
                egui::ComboBox::from_id_salt("language")
                    .selected_text(format!("🌐 {}", self.lang.name()))
                    .show_ui(ui, |ui| {
                        for l in Lang::ALL {
                            ui.selectable_value(&mut self.lang, l, l.name());
                        }
                    })
                    .response
                    .on_hover_text(tr("Idioma", "Language"));
                if before_lang != self.lang {
                    self.lang.set();
                    self.refresh();
                }

                ui.separator();
                let theme_label = if self.dark { tr("☀ Claro", "☀ Light") } else { tr("🌙 Escuro", "🌙 Dark") };
                if ui.button(theme_label).on_hover_text(tr("Alternar tema", "Toggle theme")).clicked() {
                    self.dark = !self.dark;
                    self.apply_style(ui.ctx());
                }

                ui.separator();
                if ui.button("A+").on_hover_text(tr("Aumentar fonte do editor", "Larger editor font")).clicked() {
                    self.font_size = (self.font_size + 1.0).min(28.0);
                }
                if ui.button("A−").on_hover_text(tr("Diminuir fonte do editor", "Smaller editor font")).clicked() {
                    self.font_size = (self.font_size - 1.0).max(9.0);
                }

                ui.separator();
                let before = self.indent;
                egui::ComboBox::from_id_salt("indent").selected_text(self.indent.label()).show_ui(ui, |ui| {
                    for i in Indent::ALL {
                        ui.selectable_value(&mut self.indent, i, i.label());
                    }
                });
                ui.label(tr("Indentação:", "Indentation:"));
                if before != self.indent {
                    self.refresh();
                }
            });
        });
    }

    fn status_bar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            if self.input.trim().is_empty() {
                ui.weak(tr(
                    "Cole ou arraste um arquivo JSON no painel da esquerda",
                    "Paste or drop a JSON file in the left panel",
                ));
            } else if let Some(err) = &self.error {
                ui.colored_label(error_color(self.dark), format!("✖ {err}"));
            } else {
                ui.colored_label(ok_color(self.dark), tr("✔ JSON válido", "✔ Valid JSON"));
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.weak(format!(
                    "{} {}  ·  {} {} ({} {})",
                    tr("Entrada:", "Input:"),
                    human_size(self.input.len()),
                    tr("Saída:", "Output:"),
                    human_size(self.output.len()),
                    if self.output.is_empty() { 0 } else { self.output.lines().count() },
                    tr("linhas", "lines"),
                ));
                if let Some((msg, until)) = &self.toast {
                    let now = ui.input(|i| i.time);
                    if now < *until {
                        ui.separator();
                        ui.label(RichText::new(msg).color(accent(self.dark)));
                        ui.ctx().request_repaint_after(Duration::from_millis(200));
                    } else {
                        self.toast = None;
                    }
                }
            });
        });
    }

    fn left_pane(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let compact = ui.available_width() < 540.0;
            ui.label(RichText::new(tr("Entrada", "Input")).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if tool_button(
                    ui,
                    compact,
                    "💾",
                    tr("Salvar", "Save"),
                    tr("Salvar a entrada em arquivo", "Save the input to a file"),
                ) {
                    self.save(ui, self.input.clone(), tr("entrada.json", "input.json"));
                }
                if tool_button(ui, compact, "📋", tr("Copiar", "Copy"), tr("Copiar a entrada", "Copy the input")) {
                    self.copy(ui, self.input.clone());
                }
                if tool_button(ui, compact, "🗑", tr("Limpar", "Clear"), tr("Limpar a entrada", "Clear the input")) {
                    self.input.clear();
                    self.refresh();
                }
                if tool_button(ui, compact, "📂", tr("Abrir", "Open"), tr("Abrir arquivo JSON", "Open a JSON file"))
                    && let Some(path) = rfd::FileDialog::new()
                        .add_filter("JSON", &["json"])
                        .add_filter(tr("Todos", "All files"), &["*"])
                        .pick_file()
                {
                    self.load_file(ui, path);
                }
                if tool_button(
                    ui,
                    compact,
                    "⇥",
                    tr("Compactar", "Compact"),
                    tr("Remove espaços, tabs e quebras de linha", "Removes spaces, tabs and line breaks"),
                ) {
                    self.compact_input(ui);
                }
            });
        });

        let changed = editor(
            ui,
            "input",
            &mut self.input,
            &mut self.input_memo,
            self.dark,
            self.font_size,
            tr("Cole seu JSON aqui…", "Paste your JSON here…"),
        );
        if changed {
            self.refresh();
        }
    }

    fn right_pane(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let compact = ui.available_width() < 380.0;
            ui.label(RichText::new(tr("Formatado", "Formatted")).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if tool_button(
                    ui,
                    compact,
                    "💾",
                    tr("Salvar", "Save"),
                    tr("Salvar o JSON formatado", "Save the formatted JSON"),
                ) {
                    self.save(ui, self.output.clone(), tr("formatado.json", "formatted.json"));
                }
                if tool_button(
                    ui,
                    compact,
                    "📋",
                    tr("Copiar", "Copy"),
                    tr("Copiar o JSON formatado", "Copy the formatted JSON"),
                ) {
                    self.copy(ui, self.output.clone());
                }
                if tool_button(ui, compact, "🗑", tr("Limpar", "Clear"), tr("Limpar a saída", "Clear the output")) {
                    self.output.clear();
                }
            });
        });

        editor(
            ui,
            "output",
            &mut self.output,
            &mut self.output_memo,
            self.dark,
            self.font_size,
            tr("O JSON formatado aparece aqui", "The formatted JSON shows up here"),
        );
    }

    fn splitter(&mut self, ui: &mut Ui) {
        let rect = ui.available_rect_before_wrap();
        let usable = (rect.width() - HANDLE_WIDTH).max(1.0);
        let left_w = usable * self.split;

        let left = Rect::from_min_size(rect.min, Vec2::new(left_w, rect.height()));
        let handle = Rect::from_min_size(egui::pos2(left.right(), rect.top()), Vec2::new(HANDLE_WIDTH, rect.height()));
        let right = Rect::from_min_max(egui::pos2(handle.right(), rect.top()), rect.max);

        let resp = ui.interact(handle, ui.scope_id().with("splitter"), Sense::click_and_drag());
        if resp.dragged()
            && let Some(p) = resp.interact_pointer_pos()
        {
            self.split = ((p.x - rect.left() - HANDLE_WIDTH / 2.0) / usable).clamp(MIN_SPLIT, MAX_SPLIT);
        }
        if resp.double_clicked() {
            self.split = 0.5;
        }
        if resp.hovered() || resp.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
        }
        let active = resp.hovered() || resp.dragged();
        let color = if active { accent(self.dark) } else { ui.visuals().widgets.noninteractive.bg_stroke.color };
        let pill = Rect::from_center_size(
            handle.center(),
            Vec2::new(if active { 4.0 } else { 3.0 }, 48.0_f32.min(rect.height())),
        );
        ui.painter().rect_filled(pill, CornerRadius::same(2), color);
        resp.on_hover_text(tr(
            "Arraste para redimensionar · duplo clique para centralizar",
            "Drag to resize · double-click to center",
        ));

        ui.scope_builder(UiBuilder::new().max_rect(left), |ui| self.left_pane(ui));
        ui.scope_builder(UiBuilder::new().max_rect(right), |ui| self.right_pane(ui));
        ui.allocate_rect(rect, Sense::hover());
    }
}

impl eframe::App for JsonApp {
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        let _ = self.config().save();
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.track_window(ui.ctx());
        // Arquivos arrastados para a janela vão para a entrada.
        let dropped = ui.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf()));
        if let Some(path) = dropped {
            self.load_file(ui, path);
        }

        let bar_frame = Frame::side_top_panel(ui.style()).inner_margin(Margin::symmetric(12, 8));
        egui::Panel::top("top").frame(bar_frame).show(ui, |ui| self.top_bar(ui));
        egui::Panel::bottom("status")
            .frame(bar_frame.inner_margin(Margin::symmetric(12, 5)))
            .show(ui, |ui| self.status_bar(ui));
        egui::CentralPanel::default()
            .frame(Frame::central_panel(ui.style()).inner_margin(Margin::same(12)))
            .show(ui, |ui| self.splitter(ui));

        // Destaque visual ao arrastar um arquivo sobre a janela.
        if ui.input(|i| !i.raw.hovered_files.is_empty()) {
            let screen = ui.ctx().content_rect();
            let painter =
                ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("drop_overlay")));
            painter.rect_filled(screen, 0.0, Color32::from_black_alpha(160));
            painter.text(
                screen.center(),
                egui::Align2::CENTER_CENTER,
                tr("Solte o arquivo para abrir", "Drop the file to open it"),
                FontId::proportional(22.0),
                Color32::WHITE,
            );
        }
    }
}

/// Editor de código com realce de sintaxe. Retorna `true` se o texto mudou.
fn editor(ui: &mut Ui, id: &str, text: &mut String, memo: &mut Memo, dark: bool, font_size: f32, hint: &str) -> bool {
    let bg = if dark { Color32::from_rgb(0x16, 0x19, 0x1e) } else { Color32::from_rgb(0xfb, 0xfc, 0xfd) };
    let mut changed = false;
    Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(8))
        .show(ui, |ui| {
            ScrollArea::both().id_salt(id).auto_shrink([false, false]).show(ui, |ui| {
                let font = FontId::monospace(font_size);
                let mut layouter = |ui: &Ui, buf: &dyn TextBuffer, _wrap: f32| {
                    let job = memo.get(buf.as_str(), font.clone(), dark);
                    ui.fonts_mut(|f| f.layout_job(job))
                };
                let resp = ui.add(
                    TextEdit::multiline(text)
                        .id_salt(id)
                        .code_editor()
                        .font(FontId::monospace(font_size))
                        .frame(Frame::NONE)
                        .desired_width(f32::INFINITY)
                        .min_size(ui.available_size())
                        .hint_text(hint)
                        .layouter(&mut layouter),
                );
                changed = resp.changed();
            });
        });
    changed
}

/// Botão da barra de um painel. Em painéis estreitos mostra só o ícone.
fn tool_button(ui: &mut Ui, compact: bool, icon: &str, label: &str, hint: &str) -> bool {
    let text = if compact { icon.to_string() } else { format!("{icon} {label}") };
    ui.button(text).on_hover_text(hint).clicked()
}

fn accent(dark: bool) -> Color32 {
    if dark { Color32::from_rgb(0x5b, 0xa8, 0xff) } else { Color32::from_rgb(0x1f, 0x6f, 0xeb) }
}

fn ok_color(dark: bool) -> Color32 {
    if dark { Color32::from_rgb(0x6f, 0xd0, 0x8c) } else { Color32::from_rgb(0x1a, 0x7f, 0x37) }
}

fn error_color(dark: bool) -> Color32 {
    if dark { Color32::from_rgb(0xff, 0x7b, 0x72) } else { Color32::from_rgb(0xcf, 0x22, 0x2e) }
}

fn human_size(bytes: usize) -> String {
    match bytes {
        b if b < 1024 => format!("{b} B"),
        b if b < 1024 * 1024 => format!("{:.1} KB", b as f64 / 1024.0),
        b => format!("{:.1} MB", b as f64 / (1024.0 * 1024.0)),
    }
}

fn file_name(path: &std::path::Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.display().to_string())
}
