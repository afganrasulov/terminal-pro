//! Motion for the side tab list: rows glide to new places (reorder, drag,
//! tabs opening and closing, the edit row growing) and the hover card and
//! the right-click menu fade in. Keyboard actions are not animated.

use crate::termwindow::box_model::{ComputedElement, ComputedElementContent, InheritableColor};
use mux::tab::TabId;
use std::collections::HashMap;
use std::time::{Duration, Instant};
use window::color::LinearRgba;

/// About one display frame.
pub const FRAME: Duration = Duration::from_millis(16);
/// Time constant of the row glide: rows settle in ~180ms.
const GLIDE_TAU: f32 = 0.045;
/// Card and menu entrance.
pub const POP_IN: Duration = Duration::from_millis(170);
/// Rows closer than this to their place snap to it.
const SNAP: f32 = 0.5;

#[derive(Default)]
pub struct SideTabAnim {
    /// Where each row was drawn last frame (top, in window pixels).
    shown: HashMap<TabId, f32>,
    last_scroll: Option<usize>,
    last_tick: Option<Instant>,
    /// The card being shown: tab index and when it appeared.
    pub card: Option<(usize, Instant)>,
    /// When the last card went away; a new one right after shows at once.
    pub card_gone: Option<Instant>,
    /// When the open menu appeared.
    pub menu: Option<Instant>,
    /// Start of the clock for the working sweep (shared, so rows move together).
    pub work: Option<Instant>,
    /// When the settings panel appeared.
    pub settings: Option<Instant>,
}

impl SideTabAnim {
    /// Seconds since the previous frame, capped so a long pause doesn't jump.
    pub fn tick(&mut self) -> f32 {
        let now = Instant::now();
        let dt = self
            .last_tick
            .map(|t| now.duration_since(t).as_secs_f32())
            .unwrap_or(FRAME.as_secs_f32());
        self.last_tick = Some(now);
        dt.clamp(0.001, 0.05)
    }

    /// How many rows the list scrolled since the last frame (down is positive).
    /// Rows keep their drawn places, so they glide to the new ones.
    pub fn note_scroll(&mut self, scroll: usize) -> isize {
        let delta = self
            .last_scroll
            .map(|prev| scroll as isize - prev as isize)
            .unwrap_or(0);
        self.last_scroll = Some(scroll);
        delta
    }

    /// Moves a row one frame towards `target` and returns where to draw it.
    /// A row seen for the first time starts at `enter_from` (a row scrolled
    /// into view comes from where it was), otherwise in place.
    pub fn glide(
        &mut self,
        tab: TabId,
        target: f32,
        dt: f32,
        instant: bool,
        enter_from: Option<f32>,
    ) -> f32 {
        let shown = match (self.shown.get(&tab), enter_from) {
            _ if instant => target,
            (Some(&prev), _) => step(prev, target, dt),
            (None, Some(from)) => step(from, target, dt),
            (None, None) => target,
        };
        self.shown.insert(tab, shown);
        shown
    }

    /// Drops rows that are no longer listed.
    pub fn retain(&mut self, tabs: &[TabId]) {
        self.shown.retain(|t, _| tabs.contains(t));
    }
}

/// One frame of a critically damped glide from `from` towards `to`.
pub fn step(from: f32, to: f32, dt: f32) -> f32 {
    let next = from + (to - from) * (1. - (-dt / GLIDE_TAU).exp());
    if (to - next).abs() < SNAP {
        to
    } else {
        next
    }
}

/// Rows sliding above the top of the list fade out over one row pitch.
pub fn edge_alpha(shown: f32, list_top: f32, pitch: f32) -> f32 {
    if shown >= list_top || pitch <= 0. {
        1.
    } else {
        (1. - (list_top - shown) / pitch).clamp(0., 1.)
    }
}

/// Strong ease-out: quick start, soft landing.
pub fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    1. - (1. - t).powi(4)
}

/// Progress of an entrance that started at `since`, 0 to 1.
pub fn progress(since: Instant, length: Duration) -> f32 {
    ease_out(since.elapsed().as_secs_f32() / length.as_secs_f32())
}

fn fade_color(c: &mut InheritableColor, alpha: f32) {
    match c {
        InheritableColor::Color(col) => *col = col.mul_alpha(alpha),
        InheritableColor::Animated {
            color, alt_color, ..
        } => {
            *color = color.mul_alpha(alpha);
            *alt_color = alt_color.mul_alpha(alpha);
        }
        InheritableColor::Inherited => {}
    }
}

fn fade_rgba(c: &mut LinearRgba, alpha: f32) {
    *c = c.mul_alpha(alpha);
}

/// Multiplies every color of an element and its children by `alpha`.
pub fn fade(el: &mut ComputedElement, alpha: f32) {
    if alpha >= 1. {
        return;
    }
    for colors in std::iter::once(&mut el.colors).chain(el.hover_colors.as_mut()) {
        fade_color(&mut colors.bg, alpha);
        fade_color(&mut colors.text, alpha);
        fade_rgba(&mut colors.border.left, alpha);
        fade_rgba(&mut colors.border.top, alpha);
        fade_rgba(&mut colors.border.right, alpha);
        fade_rgba(&mut colors.border.bottom, alpha);
    }
    if let ComputedElementContent::Children(kids) = &mut el.content {
        for kid in kids {
            fade(kid, alpha);
        }
    }
}

/// Vertical shift of each row while one is dragged: rows between the
/// dragged row and the drop point move by one row pitch to open a gap.
/// `order` is the row positions top to bottom; `from` and `before` are
/// positions in it.
pub fn drag_shift(pos: usize, from: usize, before: usize, pitch: f32) -> f32 {
    if from < before && pos > from && pos < before {
        -pitch
    } else if before <= from && pos >= before && pos < from {
        pitch
    } else {
        0.
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn glide_settles() {
        let mut y = 0.;
        for _ in 0..30 {
            y = step(y, 100., 0.016);
        }
        assert_eq!(y, 100.);
        // Moves most of the way within the first ~100ms.
        let mut y = 0.;
        for _ in 0..6 {
            y = step(y, 100., 0.016);
        }
        assert!(y > 85. && y < 100.);
    }

    #[test]
    fn new_rows_appear_in_place() {
        let mut anim = SideTabAnim::default();
        assert_eq!(anim.glide(1, 40., 0.016, false, None), 40.);
        let next = anim.glide(1, 80., 0.016, false, None);
        assert!(next > 40. && next < 80.);
        assert_eq!(anim.glide(1, 120., 0.016, true, None), 120.);
    }

    #[test]
    fn scrolled_in_rows_slide_from_outside() {
        let mut anim = SideTabAnim::default();
        assert_eq!(anim.note_scroll(0), 0);
        assert_eq!(anim.note_scroll(3), 3);
        // A row coming in from below starts below its place.
        let y = anim.glide(7, 100., 0.016, false, Some(160.));
        assert!(y > 100. && y < 160.);
    }

    #[test]
    fn edge_fade() {
        assert_eq!(edge_alpha(50., 40., 20.), 1.);
        assert_eq!(edge_alpha(30., 40., 20.), 0.5);
        assert_eq!(edge_alpha(0., 40., 20.), 0.);
    }

    #[test]
    fn drag_opens_a_gap() {
        // Row 1 dragged below row 3 (before position 4): rows 2 and 3 move up.
        let shifts: Vec<f32> = (0..5).map(|p| drag_shift(p, 1, 4, 10.)).collect();
        assert_eq!(shifts, vec![0., 0., -10., -10., 0.]);
        // Row 3 dragged above row 1: rows 1 and 2 move down.
        let shifts: Vec<f32> = (0..5).map(|p| drag_shift(p, 3, 1, 10.)).collect();
        assert_eq!(shifts, vec![0., 10., 10., 0., 0.]);
    }

    #[test]
    fn ease_out_is_front_loaded() {
        assert_eq!(ease_out(0.), 0.);
        assert_eq!(ease_out(1.), 1.);
        assert!(ease_out(0.3) > 0.7);
    }
}
