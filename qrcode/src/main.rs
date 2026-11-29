#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod camera;
mod config;
mod decode;
mod generate;

use std::path::{Path, PathBuf};

use eframe::egui::{
    self, Color32, CornerRadius, Key, KeyboardShortcut, Modifiers, RichText, Stroke, TextureHandle, TextureOptions,
    Vec2,
};
use image::DynamicImage;

use camera::{CamMsg, CameraSession};
use common::{Lang, tr};
use config::{Config, WindowState};

/// Smallest and largest side of the QR code box.
const QR_MIN: f32 = 240.0;
const QR_MAX: f32 = 520.0;
/// Space between the text column and the QR code column.
const GAP: f32 = 16.0;
/// Fits the toolbar, the status line, a wide text box and the QR code side by side.
const DEFAULT_SIZE: [f32; 2] = [1000.0, 620.0];
const MIN_SIZE: [f32; 2] = [860.0, 500.0];
const IMAGE_EXTS: &[&str] = &["png", "jpg", "jpeg", "bmp", "gif", "webp", "tif", "tiff"];

const SC_OPEN: KeyboardShortcut = KeyboardShortcut::new(Modifiers::CTRL, Key::O);
const SC_PASTE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::CTRL.plus(Modifiers::SHIFT), Key::V);
const SC_GEN: KeyboardShortcut = KeyboardShortcut::new(Modifiers::CTRL, Key::G);
const SC_SAVE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::CTRL, Key::S);

enum Status {
    Info(String),
    Ok(String),
    Error(String),
}

struct Generated {
    matrix: generate::Matrix,
    texture: TextureHandle,
}

struct App {
    config: Config,
    dark: bool,
    window: Option<WindowState>,
    status: Status,
    text: String,
    generated: Option<Generated>,
    camera: Option<CameraSession>,
    camera_tex: Option<TextureHandle>,
}

impl App {
    fn new(config: Config, dark: bool) -> Self {
        Self {
            dark,
            window: config.window,
            config,
            status: Status::Info(welcome().into()),
            text: String::new(),
            generated: None,
            camera: None,
            camera_tex: None,
        }
    }

    // ------------------------------------------------------------ leitura

    fn show_result(&mut self, texts: Vec<String>, origem: &str) {
        if texts.is_empty() {
            self.status = Status::Error(match Lang::current() {
                Lang::PtBr => format!(
                    "Nenhum QR Code encontrado ({origem}). Tente uma imagem mais nítida, com o código inteiro visível e boa iluminação."
                ),
                Lang::En => format!(
                    "No QR code found ({origem}). Try a sharper image with the whole code visible and good lighting."
                ),
            });
            return;
        }
        let extra = if texts.len() > 1 {
            format!(" {} {}", texts.len(), tr("códigos encontrados.", "codes found."))
        } else {
            String::new()
        };
        self.status = Status::Ok(format!("{} ({origem}).{extra}", tr("QR Code lido com sucesso", "QR code read")));
        self.text = texts.join("\n");
    }

    fn read_image(&mut self, img: &DynamicImage, origem: &str) {
        let texts = decode::decode(img, true);
        self.show_result(texts, origem);
    }

    fn read_path(&mut self, path: &Path) {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        match image::ImageReader::open(path).and_then(|r| r.with_guessed_format()) {
            Ok(reader) => match reader.decode() {
                Ok(img) => self.read_image(&img, &name),
                Err(e) => {
                    self.status = Status::Error(match Lang::current() {
                        Lang::PtBr => format!(
                            "Não foi possível abrir a imagem ({name}). O arquivo pode estar corrompido ou em um formato não suportado. ({e})"
                        ),
                        Lang::En => format!(
                            "Could not open the image ({name}). The file may be damaged or in an unsupported format. ({e})"
                        ),
                    })
                }
            },
            Err(e) => {
                self.status = Status::Error(format!(
                    "{} {name}: {e}",
                    tr("Não foi possível ler o arquivo", "Could not read the file")
                ))
            }
        }
    }

    fn load_file(&mut self) {
        let mut dlg = rfd::FileDialog::new()
            .set_title(tr("Escolher imagem", "Choose an image"))
            .add_filter(tr("Imagens", "Images"), IMAGE_EXTS)
            .add_filter(tr("Todos os arquivos", "All files"), &["*"]);
        if let Some(dir) = &self.config.last_dir {
            dlg = dlg.set_directory(dir);
        }
        if let Some(path) = dlg.pick_file() {
            self.config.last_dir = path.parent().map(Path::to_path_buf);
            self.read_path(&path);
        }
    }

    fn paste_image(&mut self) {
        let mut cb = match arboard::Clipboard::new() {
            Ok(c) => c,
            Err(e) => {
                self.status = Status::Error(format!(
                    "{} {e}",
                    tr("Não foi possível acessar a área de transferência:", "Could not access the clipboard:")
                ));
                return;
            }
        };
        if let Ok(img) = cb.get_image() {
            let rgba = image::RgbaImage::from_raw(img.width as u32, img.height as u32, img.bytes.into_owned());
            match rgba {
                Some(rgba) => {
                    self.read_image(&DynamicImage::ImageRgba8(rgba), tr("área de transferência", "clipboard"))
                }
                None => {
                    self.status = Status::Error(
                        tr(
                            "A imagem da área de transferência está em um formato inválido.",
                            "The clipboard image has an invalid format.",
                        )
                        .into(),
                    )
                }
            }
            return;
        }
        // arquivo copiado no Explorer chega como lista de caminhos
        if let Ok(files) = cb.get().file_list()
            && let Some(p) = files.first()
        {
            self.read_path(p);
            return;
        }
        self.status = Status::Error(
            tr("A área de transferência não contém uma imagem.", "The clipboard does not contain an image.").into(),
        );
    }

    fn handle_drops(&mut self, ctx: &egui::Context) {
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        if let Some(f) = dropped.into_iter().next() {
            self.read_path(f.path());
        }
    }

    // ------------------------------------------------------------ câmera

    fn open_camera(&mut self, ctx: &egui::Context) {
        let ctx2 = ctx.clone();
        self.camera_tex = None;
        self.camera = Some(CameraSession::start(move || ctx2.request_repaint()));
    }

    fn poll_camera(&mut self, ctx: &egui::Context) {
        let Some(cam) = &self.camera else { return };
        let mut last_frame = None;
        let mut finish: Option<Result<Vec<String>, String>> = None;
        while let Ok(msg) = cam.rx.try_recv() {
            match msg {
                CamMsg::Frame(f) => last_frame = Some(f),
                CamMsg::Found(t) => finish = Some(Ok(t)),
                CamMsg::Error(e) => finish = Some(Err(e)),
            }
        }
        if let Some(f) = last_frame {
            let img = egui::ColorImage::from_rgb([f.width() as usize, f.height() as usize], f.as_raw());
            match &mut self.camera_tex {
                Some(t) => t.set(img, TextureOptions::LINEAR),
                None => self.camera_tex = Some(ctx.load_texture("camera", img, TextureOptions::LINEAR)),
            }
        }
        match finish {
            Some(Ok(texts)) => {
                self.close_camera();
                self.show_result(texts, tr("câmera", "camera"));
            }
            Some(Err(e)) => {
                self.close_camera();
                self.status = Status::Error(e);
            }
            None => {}
        }
    }

    fn close_camera(&mut self) {
        self.camera = None; // Drop encerra a thread e libera a câmera
        self.camera_tex = None;
    }

    fn camera_window(&mut self, ctx: &egui::Context) {
        if self.camera.is_none() {
            return;
        }
        let mut cancel = false;
        egui::Modal::new(egui::Id::unique(egui::IdSalt::new("camera"))).show(ctx, |ui| {
            ui.heading(tr("Ler QR Code pela câmera", "Read a QR code with the camera"));
            ui.add_space(6.0);
            let size = Vec2::new(640.0, 480.0).min(ctx.content_rect().size() - Vec2::splat(80.0));
            let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
            ui.painter().rect_filled(rect, 6.0, Color32::from_gray(20));
            match &self.camera_tex {
                Some(tex) => {
                    let fit = fit_inside(tex.size_vec2(), rect.size());
                    let r = egui::Rect::from_center_size(rect.center(), fit);
                    ui.painter().image(
                        tex.id(),
                        r,
                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
                None => {
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        tr("Abrindo câmera...", "Opening the camera..."),
                        egui::FontId::proportional(16.0),
                        Color32::LIGHT_GRAY,
                    );
                }
            }
            ui.add_space(6.0);
            ui.label(tr(
                "Aponte o QR Code para a câmera. A leitura é automática.",
                "Point the QR code at the camera. It is read automatically.",
            ));
            ui.add_space(4.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(tr("Cancelar", "Cancel")).clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                    cancel = true;
                }
            });
        });
        if cancel {
            self.close_camera();
        }
    }

    // ------------------------------------------------------------ geração

    fn generate(&mut self, ctx: &egui::Context) {
        if self.text.trim().is_empty() {
            return;
        }
        match generate::matrix(&self.text) {
            Ok(m) => {
                let img = generate::to_gray_image(&m, 1);
                let color = egui::ColorImage::from_gray([m.size, m.size], img.as_raw());
                let texture = ctx.load_texture("qr", color, TextureOptions::NEAREST);
                self.generated = Some(Generated { matrix: m, texture });
                self.status = Status::Ok(
                    tr("QR Code gerado a partir do texto atual.", "QR code generated from the current text.").into(),
                );
            }
            Err(e) => {
                self.status = Status::Error(format!(
                    "{} {e}",
                    tr("Não foi possível gerar o QR Code:", "Could not generate the QR code:")
                ))
            }
        }
    }

    fn save_qr(&mut self) {
        let Some(g) = &self.generated else { return };
        let mut dlg = rfd::FileDialog::new()
            .set_title(tr("Salvar QR Code", "Save QR code"))
            .set_file_name("qrcode.png")
            .add_filter("PNG", &["png"]);
        if let Some(dir) = &self.config.last_dir {
            dlg = dlg.set_directory(dir);
        }
        let Some(mut path): Option<PathBuf> = dlg.save_file() else { return };
        if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("png")) {
            path.set_extension("png");
        }
        match generate::to_gray_image(&g.matrix, 10).save(&path) {
            Ok(()) => {
                self.status = Status::Ok(format!("{} {}", tr("QR Code salvo em", "QR code saved to"), path.display()))
            }
            Err(e) => {
                self.status = Status::Error(format!(
                    "{} {}: {e}",
                    tr("Não foi possível salvar em", "Could not save to"),
                    path.display()
                ))
            }
        }
    }

    // ------------------------------------------------------------ janela

    fn track_window(&mut self, ctx: &egui::Context) {
        ctx.input(|i| {
            let vp = i.viewport();
            if vp.minimized == Some(true) || vp.maximized == Some(true) || vp.fullscreen == Some(true) {
                return;
            }
            if let (Some(outer), Some(inner)) = (vp.outer_rect, vp.inner_rect) {
                self.window = Some(WindowState {
                    x: outer.min.x,
                    y: outer.min.y,
                    w: inner.width(),
                    h: inner.height(),
                    ppp: vp.native_pixels_per_point.unwrap_or(1.0),
                });
            }
        });
    }

    fn toolbar(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let has_text = !self.text.trim().is_empty();
        let has_qr = self.generated.is_some();
        ui.horizontal(|ui| {
            ui.spacing_mut().button_padding = Vec2::new(8.0, 5.0);
            if icon_button(ui, true, "📂", tr("Carregar imagem (Ctrl+O)", "Load an image (Ctrl+O)")) {
                self.load_file();
            }
            if icon_button(ui, true, "📷", tr("Ler pela câmera", "Read with the camera")) {
                self.open_camera(ctx);
            }
            if icon_button(ui, true, "📋", tr("Colar imagem (Ctrl+Shift+V)", "Paste an image (Ctrl+Shift+V)")) {
                self.paste_image();
            }
            ui.separator();
            if icon_button(
                ui,
                has_text,
                "🔳",
                tr("Gerar QR Code do texto (Ctrl+G)", "Generate a QR code from the text (Ctrl+G)"),
            ) {
                self.generate(ctx);
            }
            if icon_button(ui, has_qr, "💾", tr("Salvar QR Code (Ctrl+S)", "Save the QR code (Ctrl+S)")) {
                self.save_qr();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let before = self.config.language;
                egui::ComboBox::from_id_salt("language")
                    .selected_text(RichText::new("🌐").size(16.0))
                    .width(0.0)
                    .show_ui(ui, |ui| {
                        for l in Lang::ALL {
                            ui.selectable_value(&mut self.config.language, l, l.name());
                        }
                    })
                    .response
                    .on_hover_text(format!("{}: {}", tr("Idioma", "Language"), self.config.language.name()));
                if before != self.config.language {
                    self.config.language.set();
                    ctx.send_viewport_cmd(egui::ViewportCommand::Title(window_title().into()));
                    if matches!(self.status, Status::Info(_)) {
                        self.status = Status::Info(welcome().into());
                    }
                }
                let (theme, hint) = if self.dark {
                    ("☀", tr("Tema claro", "Light theme"))
                } else {
                    ("🌙", tr("Tema escuro", "Dark theme"))
                };
                if icon_button(ui, true, theme, hint) {
                    self.dark = !self.dark;
                    ctx.set_theme(theme_of(self.dark));
                }
            });
        });
    }

    fn status_box(&self, ui: &mut egui::Ui) {
        let (bg, fg, bd, msg) = if self.dark {
            match &self.status {
                Status::Info(m) => (
                    Color32::from_rgb(0x26, 0x29, 0x2e),
                    Color32::from_rgb(0xd1, 0xd5, 0xdb),
                    Color32::from_rgb(0x3f, 0x44, 0x4c),
                    m,
                ),
                Status::Ok(m) => (
                    Color32::from_rgb(0x12, 0x2e, 0x1f),
                    Color32::from_rgb(0x86, 0xef, 0xac),
                    Color32::from_rgb(0x1f, 0x6b, 0x3f),
                    m,
                ),
                Status::Error(m) => (
                    Color32::from_rgb(0x3a, 0x16, 0x16),
                    Color32::from_rgb(0xfc, 0xa5, 0xa5),
                    Color32::from_rgb(0x7f, 0x1d, 0x1d),
                    m,
                ),
            }
        } else {
            match &self.status {
                Status::Info(m) => (
                    Color32::from_rgb(0xf3, 0xf4, 0xf6),
                    Color32::from_rgb(0x37, 0x41, 0x51),
                    Color32::from_rgb(0xd1, 0xd5, 0xdb),
                    m,
                ),
                Status::Ok(m) => (
                    Color32::from_rgb(0xec, 0xfd, 0xf3),
                    Color32::from_rgb(0x16, 0x65, 0x34),
                    Color32::from_rgb(0x86, 0xef, 0xac),
                    m,
                ),
                Status::Error(m) => (
                    Color32::from_rgb(0xfe, 0xf2, 0xf2),
                    Color32::from_rgb(0x99, 0x1b, 0x1b),
                    Color32::from_rgb(0xfc, 0xa5, 0xa5),
                    m,
                ),
            }
        };
        egui::Frame::new()
            .fill(bg)
            .stroke(Stroke::new(1.0, bd))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(egui::Margin::symmetric(10, 8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(msg).color(fg));
            });
    }

    /// Square box with the generated QR code, `side` points wide.
    fn qr_box(&self, ui: &mut egui::Ui, side: f32) {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(side), egui::Sense::hover());
        let p = ui.painter();
        // A QR code always sits on white, so it scans in both themes.
        let (fill, border) = match (&self.generated, self.dark) {
            (None, true) => (ui.visuals().extreme_bg_color, Color32::from_gray(70)),
            _ => (Color32::WHITE, Color32::from_gray(200)),
        };
        p.rect(rect, 10.0, fill, Stroke::new(1.0, border), egui::StrokeKind::Inside);
        match &self.generated {
            Some(g) => {
                let inner = egui::Rect::from_center_size(rect.center(), Vec2::splat(side - 24.0));
                p.image(
                    g.texture.id(),
                    inner,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
            None => {
                p.text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    tr("O QR Code gerado aparece aqui", "The generated QR code shows up here"),
                    egui::FontId::proportional(14.0),
                    Color32::from_gray(150),
                );
            }
        }
    }

    /// Text on the left, generated QR code on the right.
    fn body(&mut self, ui: &mut egui::Ui) {
        let avail = ui.available_size();
        let heading = 24.0;
        let qr_side = (avail.y - heading).min(avail.x * 0.45).clamp(QR_MIN, QR_MAX);
        // horizontal_top adds item spacing around the gap, on top of GAP itself.
        let spacing = ui.spacing().item_spacing.x * 2.0;
        let text_w = (avail.x - qr_side - GAP - spacing).max(200.0);
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(Vec2::new(text_w, avail.y), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(text_w);
                ui.label(RichText::new(tr("Texto", "Text")).strong());
                let h = ui.available_height();
                egui::ScrollArea::vertical().id_salt("text").max_height(h).auto_shrink([false, false]).show(ui, |ui| {
                    ui.add_sized(
                        [text_w, h],
                        egui::TextEdit::multiline(&mut self.text).hint_text(tr(
                            "O texto lido do QR Code aparece aqui. Você pode editá-lo e gerar um novo QR Code.",
                            "The text read from the QR code shows up here. You can edit it and generate a new QR code.",
                        )),
                    );
                });
            });
            ui.add_space(GAP);
            ui.allocate_ui_with_layout(Vec2::new(qr_side, avail.y), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.label(RichText::new("QR Code").strong());
                self.qr_box(ui, qr_side);
            });
        });
    }
}

/// Toolbar button showing only an icon; the text goes in the tooltip.
fn icon_button(ui: &mut egui::Ui, enabled: bool, icon: &str, hint: &str) -> bool {
    ui.add_enabled(enabled, egui::Button::new(RichText::new(icon).size(16.0)))
        .on_hover_text(hint)
        .on_disabled_hover_text(hint)
        .clicked()
}

fn theme_of(dark: bool) -> egui::Theme {
    if dark { egui::Theme::Dark } else { egui::Theme::Light }
}

fn welcome() -> &'static str {
    tr(
        "Carregue uma imagem, use a câmera ou arraste um arquivo para esta janela.",
        "Load an image, use the camera or drop a file on this window.",
    )
}

fn window_title() -> &'static str {
    tr("Leitor de QR Code", "QR Code Reader")
}

fn fit_inside(img: Vec2, area: Vec2) -> Vec2 {
    let s = (area.x / img.x).min(area.y / img.y);
    img * s
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.track_window(ctx);
        self.poll_camera(ctx);
        if self.camera.is_none() {
            self.handle_drops(ctx);
            if ctx.input_mut(|i| i.consume_shortcut(&SC_OPEN)) {
                self.load_file();
            }
            if ctx.input_mut(|i| i.consume_shortcut(&SC_PASTE)) {
                self.paste_image();
            }
            if ctx.input_mut(|i| i.consume_shortcut(&SC_GEN)) {
                self.generate(ctx);
            }
            if ctx.input_mut(|i| i.consume_shortcut(&SC_SAVE)) {
                self.save_qr();
            }
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        egui::Panel::top("toolbar").show(ui, |ui| {
            ui.add_space(4.0);
            self.toolbar(&ctx, ui);
            ui.add_space(4.0);
        });

        egui::CentralPanel::default().show(ui, |ui| {
            ui.add_space(4.0);
            self.status_box(ui);
            ui.add_space(10.0);
            self.body(ui);
        });

        self.camera_window(&ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.close_camera();
        self.config.window = self.window;
        self.config.dark = Some(self.dark);
        self.config.save();
    }
}

fn main() -> eframe::Result {
    let config = Config::load();
    config.language.set();
    let saved = config.window.filter(config::is_visible_on_some_monitor);

    let mut viewport = egui::ViewportBuilder::default()
        .with_title(window_title())
        .with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../assets/qrcode.png")).unwrap_or_default())
        .with_min_inner_size(MIN_SIZE)
        .with_drag_and_drop(true);
    let centered = match saved {
        Some(s) => {
            viewport = viewport.with_position([s.x, s.y]).with_inner_size([s.w, s.h]);
            false
        }
        None => {
            viewport = viewport.with_inner_size(DEFAULT_SIZE);
            true
        }
    };

    let options = eframe::NativeOptions { viewport, centered, ..Default::default() };
    let first_file = std::env::args_os().nth(1).map(PathBuf::from);
    eframe::run_native(
        "qrcode",
        options,
        Box::new(move |cc| {
            let dark = config.dark.unwrap_or_else(|| cc.egui_ctx.global_style().visuals.dark_mode);
            cc.egui_ctx.set_theme(theme_of(dark));
            let mut app = App::new(config, dark);
            if let Some(p) = first_file {
                app.read_path(&p);
            }
            Ok(Box::new(app))
        }),
    )
}
