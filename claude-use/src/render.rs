//! Draws the widget: an outer ring for the current session, an inner ring for
//! the week, the weekly percentage in the middle and the session percentage
//! written along the outer ring.

use std::f32::consts::PI;

use fontdue::Font;
use tiny_skia::{Color, FillRule, LineCap, Paint, PathBuilder, Pixmap, PixmapPaint, Stroke, Transform};

pub struct Fonts {
    bold: Font,
    regular: Font,
}

impl Fonts {
    /// Loads Segoe UI (or Arial) from the Windows fonts folder.
    pub fn load() -> Option<Self> {
        let dir =
            std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into())).join("Fonts");
        let load = |names: &[&str]| {
            names.iter().find_map(|n| {
                let data = std::fs::read(dir.join(n)).ok()?;
                Font::from_bytes(data, fontdue::FontSettings::default()).ok()
            })
        };
        Some(Self {
            bold: load(&["segoeuib.ttf", "seguisb.ttf", "arialbd.ttf"])?,
            regular: load(&["segoeui.ttf", "arial.ttf"])?,
        })
    }
}

/// What the widget shows. Percentages go from 0 to 100.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    pub session: Option<f64>,
    pub weekly: Option<f64>,
    /// The last refresh failed (a red dot appears at the bottom).
    pub error: bool,
    /// Label under the weekly percentage ("semana" / "week").
    pub week_label: String,
}

const SESSION: u32 = 0xD97757;
const WEEKLY: u32 = 0x7AA7F0;
const WARN: u32 = 0xF5A524;
const DANGER: u32 = 0xEF4444;

fn rgb(hex: u32, a: f32) -> Color {
    Color::from_rgba8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8, (a * 255.0) as u8)
}

/// Ring color: the base color, then amber from 70 % and red from 90 %.
fn level(base: u32, pct: f64) -> Color {
    match pct {
        p if p >= 90.0 => rgb(DANGER, 1.0),
        p if p >= 70.0 => rgb(WARN, 1.0),
        _ => rgb(base, 1.0),
    }
}

fn paint(color: Color) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(color);
    p.anti_alias = true;
    p
}

/// Arc starting at 12 o'clock and going clockwise for `deg` degrees.
fn arc(cx: f32, cy: f32, r: f32, deg: f32) -> Option<tiny_skia::Path> {
    let steps = ((deg / 3.0).ceil() as usize).max(2);
    let mut pb = PathBuilder::new();
    for i in 0..=steps {
        let a = (-90.0 + deg * i as f32 / steps as f32) * PI / 180.0;
        let (x, y) = (cx + r * a.cos(), cy + r * a.sin());
        if i == 0 { pb.move_to(x, y) } else { pb.line_to(x, y) }
    }
    pb.finish()
}

fn ring(px: &mut Pixmap, c: f32, r: f32, width: f32, pct: Option<f64>, base: u32) {
    let track = Stroke { width, ..Default::default() };
    if let Some(p) = PathBuilder::from_circle(c, c, r) {
        px.stroke_path(&p, &paint(Color::from_rgba8(255, 255, 255, 34)), &track, Transform::identity(), None);
    }
    let Some(pct) = pct else { return };
    let deg = (pct.clamp(0.0, 100.0) as f32) * 3.6;
    if deg <= 0.0 {
        return;
    }
    let stroke =
        Stroke { width, line_cap: if deg >= 359.0 { LineCap::Butt } else { LineCap::Round }, ..Default::default() };
    if let Some(p) = arc(c, c, r, deg.min(360.0)) {
        px.stroke_path(&p, &paint(level(base, pct)), &stroke, Transform::identity(), None);
    }
}

/// Renders `text` into its own pixmap (premultiplied RGBA).
fn text_pixmap(font: &Font, text: &str, size: f32, color: Color) -> Option<Pixmap> {
    let lm = font.horizontal_line_metrics(size)?;
    let glyphs: Vec<_> = text.chars().map(|c| font.rasterize(c, size)).collect();
    let width = glyphs.iter().map(|(m, _)| m.advance_width).sum::<f32>().ceil() as u32 + 2;
    let height = (lm.ascent - lm.descent).ceil() as u32 + 2;
    let mut px = Pixmap::new(width, height)?;
    let c = color.premultiply().to_color_u8();
    let data = px.data_mut();
    let mut pen = 1.0f32;
    for (m, cov) in &glyphs {
        let x0 = (pen + m.xmin as f32).round() as i32;
        let y0 = (1.0 + lm.ascent - m.height as f32 - m.ymin as f32).round() as i32;
        for gy in 0..m.height {
            for gx in 0..m.width {
                let (x, y) = (x0 + gx as i32, y0 + gy as i32);
                if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
                    continue;
                }
                let a = cov[gy * m.width + gx] as u32;
                let i = ((y as u32 * width + x as u32) * 4) as usize;
                let mix = |src: u8, dst: u8| ((src as u32 * a + dst as u32 * (255 - a)) / 255) as u8;
                data[i] = mix(c.red(), data[i]);
                data[i + 1] = mix(c.green(), data[i + 1]);
                data[i + 2] = mix(c.blue(), data[i + 2]);
                data[i + 3] = mix(c.alpha(), data[i + 3]);
            }
        }
        pen += m.advance_width;
    }
    Some(px)
}

/// Draws `text` centered on (x, y), rotated by `angle` radians.
#[allow(clippy::too_many_arguments)]
fn draw_text(px: &mut Pixmap, font: &Font, text: &str, size: f32, color: Color, x: f32, y: f32, angle: f32) {
    let Some(t) = text_pixmap(font, text, size, color) else { return };
    let (w, h) = (t.width() as f32, t.height() as f32);
    let tf = Transform::from_translate(x, y).pre_rotate(angle * 180.0 / PI).pre_translate(-w / 2.0, -h / 2.0);
    px.draw_pixmap(
        0,
        0,
        t.as_ref(),
        &PixmapPaint { quality: tiny_skia::FilterQuality::Bilinear, ..Default::default() },
        tf,
        None,
    );
}

fn text_width(font: &Font, text: &str, size: f32) -> f32 {
    text.chars().map(|c| font.metrics(c, size).advance_width).sum()
}

fn pct_text(p: f64) -> String {
    format!("{:.0}%", p.clamp(0.0, 999.0))
}

/// Draws the widget into a `size` x `size` pixmap.
pub fn widget(fonts: &Fonts, size: u32, v: &View) -> Option<Pixmap> {
    let mut px = Pixmap::new(size, size)?;
    let d = size as f32;
    let c = d / 2.0;
    let s = d / 120.0;

    if let Some(p) = PathBuilder::from_circle(c, c, c - 0.5) {
        px.fill_path(&p, &paint(Color::from_rgba8(24, 23, 22, 225)), FillRule::Winding, Transform::identity(), None);
    }

    // Outer ring: session. Its band is wide enough to carry the percentage.
    let outer_w = 19.0 * s;
    let outer_r = c - 4.0 * s - outer_w / 2.0;
    ring(&mut px, c, outer_r, outer_w, v.session, SESSION);

    // Inner ring: week.
    let inner_w = 9.0 * s;
    let inner_r = outer_r - outer_w / 2.0 - 6.0 * s - inner_w / 2.0;
    ring(&mut px, c, inner_r, inner_w, v.weekly, WEEKLY);

    // Session percentage along the outer ring, at the end of the filled arc
    // (or at the top while the arc is shorter than the text).
    if let Some(p) = v.session {
        let label = pct_text(p);
        let fs = 11.5 * s;
        let span = (text_width(&fonts.bold, &label, fs) + 6.0 * s) / outer_r; // radians
        let fill = (p.clamp(0.0, 100.0) as f32) * 3.6 * PI / 180.0;
        let along = (fill - span / 2.0).max(span / 2.0);
        let a = -PI / 2.0 + along;
        let (x, y) = (c + outer_r * a.cos(), c + outer_r * a.sin());
        // Tangent to the ring; flipped on the lower half so it never reads upside down.
        let mut rot = a + PI / 2.0;
        if a.sin() > 0.0 {
            rot += PI;
        }
        draw_text(&mut px, &fonts.bold, &label, fs, Color::WHITE, x, y, rot);
    }

    // Weekly percentage in the middle.
    let center = v.weekly.map(pct_text).unwrap_or_else(|| "–".into());
    draw_text(&mut px, &fonts.bold, &center, 22.0 * s, Color::WHITE, c, c - 3.0 * s, 0.0);
    draw_text(
        &mut px,
        &fonts.regular,
        &v.week_label,
        9.5 * s,
        Color::from_rgba8(200, 200, 200, 255),
        c,
        c + 13.0 * s,
        0.0,
    );

    if v.error
        && let Some(p) = PathBuilder::from_circle(c, c + 24.0 * s, 2.5 * s)
    {
        px.fill_path(&p, &paint(rgb(DANGER, 1.0)), FillRule::Winding, Transform::identity(), None);
    }
    Some(px)
}

/// Small version for the tray icon: just the two rings, no text.
pub fn tray_icon(size: u32, v: &View) -> Option<Pixmap> {
    let mut px = Pixmap::new(size, size)?;
    let d = size as f32;
    let c = d / 2.0;
    if let Some(p) = PathBuilder::from_circle(c, c, c - 0.5) {
        px.fill_path(&p, &paint(Color::from_rgba8(32, 30, 28, 255)), FillRule::Winding, Transform::identity(), None);
    }
    let ow = d * 0.17;
    let or = c - d * 0.04 - ow / 2.0;
    ring(&mut px, c, or, ow, v.session.or(Some(0.0)), SESSION);
    let iw = d * 0.13;
    let ir = or - ow / 2.0 - d * 0.06 - iw / 2.0;
    ring(&mut px, c, ir, iw, v.weekly.or(Some(0.0)), WEEKLY);
    if v.error
        && let Some(p) = PathBuilder::from_circle(c, c, d * 0.1)
    {
        px.fill_path(&p, &paint(rgb(DANGER, 1.0)), FillRule::Winding, Transform::identity(), None);
    }
    Some(px)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_follow_the_level() {
        assert_eq!(level(SESSION, 10.0), rgb(SESSION, 1.0));
        assert_eq!(level(SESSION, 75.0), rgb(WARN, 1.0));
        assert_eq!(level(SESSION, 95.0), rgb(DANGER, 1.0));
    }

    #[test]
    fn draws_without_fonts_dependent_panics() {
        let Some(fonts) = Fonts::load() else { return };
        for (s, w) in [(None, None), (Some(0.0), Some(0.0)), (Some(45.0), Some(30.0)), (Some(100.0), Some(100.0))] {
            let v = View { session: s, weekly: w, error: true, week_label: "semana".into() };
            assert!(widget(&fonts, 120, &v).is_some());
            assert!(widget(&fonts, 240, &v).is_some());
            assert!(tray_icon(32, &v).is_some());
        }
    }
}
