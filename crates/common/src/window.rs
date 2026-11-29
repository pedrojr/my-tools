//! Last window size and position, so an app reopens where the user left it.
//!
//! The apps read the viewport every frame and pass it to [`track`]; on exit
//! they save the result in their config file. On the next start
//! [`WindowState::on_screen`] drops a position that no longer fits on any
//! monitor (unplugged screen, changed resolution), and the app falls back to
//! its default size, centered.

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct WindowState {
    /// Outer window position, in logical points.
    pub x: f32,
    pub y: f32,
    /// Inner size, in logical points.
    pub w: f32,
    pub h: f32,
    /// Scale (pixels per point) when it was saved.
    pub ppp: f32,
    /// The window was maximized; `x`, `y`, `w` and `h` keep its normal size.
    #[serde(default)]
    pub maximized: bool,
}

/// Updates `saved` with what the window looks like in this frame. A minimized
/// window changes nothing, and a maximized one keeps its last normal size and
/// position, so restoring it later does not bring back a full-screen rect.
pub fn track(
    saved: &mut Option<WindowState>,
    minimized: bool,
    maximized: bool,
    outer_pos: Option<(f32, f32)>,
    inner_size: Option<(f32, f32)>,
    ppp: f32,
) {
    if minimized {
        return;
    }
    if maximized {
        if let Some(s) = saved {
            s.maximized = true;
        }
        return;
    }
    if let (Some((x, y)), Some((w, h))) = (outer_pos, inner_size) {
        *saved = Some(WindowState { x, y, w, h, ppp, maximized: false });
    }
}

impl WindowState {
    /// Is the title bar of the saved window still on some monitor? Having it
    /// visible is enough to drag the window back.
    #[cfg(windows)]
    pub fn on_screen(&self) -> bool {
        use windows_sys::Win32::Foundation::RECT;
        use windows_sys::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONULL, MonitorFromRect};
        if !(self.w > 0.0 && self.h > 0.0 && self.ppp > 0.0) {
            return false;
        }
        let r = RECT {
            left: (self.x * self.ppp) as i32 + 40,
            top: (self.y * self.ppp) as i32,
            right: ((self.x + self.w) * self.ppp) as i32 - 40,
            bottom: (self.y * self.ppp) as i32 + 30,
        };
        if r.right <= r.left {
            return false;
        }
        !unsafe { MonitorFromRect(&r, MONITOR_DEFAULTTONULL) }.is_null()
    }

    #[cfg(not(windows))]
    pub fn on_screen(&self) -> bool {
        self.w > 0.0 && self.h > 0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_normal_rect_while_maximized() {
        let mut s = None;
        track(&mut s, false, false, Some((10.0, 20.0)), Some((800.0, 600.0)), 1.5);
        track(&mut s, false, true, Some((0.0, 0.0)), Some((1920.0, 1040.0)), 1.5);
        let s = s.unwrap();
        assert!(s.maximized);
        assert_eq!((s.x, s.y, s.w, s.h), (10.0, 20.0, 800.0, 600.0));
    }

    #[test]
    fn ignores_minimized_frames() {
        let mut s = None;
        track(&mut s, false, false, Some((10.0, 20.0)), Some((800.0, 600.0)), 1.0);
        track(&mut s, true, false, Some((-32000.0, -32000.0)), Some((0.0, 0.0)), 1.0);
        assert_eq!(s.unwrap().x, 10.0);
    }

    #[test]
    fn reads_configs_without_the_maximized_field() {
        let s: WindowState = serde_json::from_str(r#"{"x":1,"y":2,"w":3,"h":4,"ppp":1}"#).unwrap();
        assert!(!s.maximized);
    }
}
