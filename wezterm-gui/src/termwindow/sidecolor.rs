//! Quick color picker: opens from the color strip at the left edge of a tab
//! row. A swatch paints the tab at once, a fill step sets how strongly the row
//! is painted; the card stays open so both can be tried, and closes with
//! Escape or a click outside.

use crate::termwindow::box_model::ComputedElement;
use crate::termwindow::modal::Modal;
use crate::TermWindow;
use std::cell::{Ref, RefCell};
use wezterm_term::{KeyCode, KeyModifiers, MouseEvent};

/// Swatches, the same palette as the `sekme` shell command plus two more.
pub const COLORS: [(&str, &str); 10] = [
    ("#4682dc", "Mavi"),
    ("#32aab4", "Turkuaz"),
    ("#3caa6e", "Yeşil"),
    ("#c8a532", "Sarı"),
    ("#d7783c", "Turuncu"),
    ("#d25064", "Kırmızı"),
    ("#e06fa8", "Pembe"),
    ("#aa64d2", "Mor"),
    ("#6a6fd6", "Lacivert"),
    ("#788296", "Gri"),
];
/// Fill steps, in percent.
pub const FILLS: [u8; 6] = [10, 20, 40, 60, 80, 100];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorChoice {
    Color(&'static str),
    Fill(u8),
    Remove,
    /// Use the picked color and fill for new tabs.
    MakeDefault,
}

pub const CHOICES: usize = COLORS.len() + FILLS.len() + 2;

/// Every choice in order: swatches, fill steps, then "remove".
pub fn choice(i: usize) -> Option<ColorChoice> {
    if i < COLORS.len() {
        return Some(ColorChoice::Color(COLORS[i].0));
    }
    let i = i - COLORS.len();
    if i < FILLS.len() {
        return Some(ColorChoice::Fill(FILLS[i]));
    }
    match i - FILLS.len() {
        0 => Some(ColorChoice::Remove),
        1 => Some(ColorChoice::MakeDefault),
        _ => None,
    }
}

pub struct SideTabColorPicker {
    pub tab_idx: usize,
    /// Top-left corner, in window pixels.
    pub x: f32,
    pub y: f32,
    /// The tab's color now (`#rrggbb`, lower case) and fill in percent.
    color: RefCell<Option<String>>,
    fill: RefCell<u8>,
    selected: RefCell<Option<usize>>,
    nothing: RefCell<Vec<ComputedElement>>,
}

impl SideTabColorPicker {
    pub fn new(tab_idx: usize, x: f32, y: f32, color: Option<String>, fill: u8) -> Self {
        let color = color.map(|c| c.trim().to_lowercase()).filter(|c| !c.is_empty());
        let selected = color
            .as_ref()
            .and_then(|c| COLORS.iter().position(|(hex, _)| hex == c));
        Self {
            tab_idx,
            x,
            y,
            color: RefCell::new(color),
            fill: RefCell::new(fill),
            selected: RefCell::new(selected),
            nothing: RefCell::new(vec![]),
        }
    }

    pub fn color(&self) -> Option<String> {
        self.color.borrow().clone()
    }

    pub fn fill(&self) -> u8 {
        *self.fill.borrow()
    }

    pub fn selected(&self) -> Option<usize> {
        *self.selected.borrow()
    }

    /// Whether choice `i` is what the tab has now (drawn as picked).
    pub fn is_current(&self, i: usize) -> bool {
        match choice(i) {
            Some(ColorChoice::Color(hex)) => self.color().as_deref() == Some(hex),
            Some(ColorChoice::Fill(f)) => self.color().is_some() && nearest_fill(self.fill()) == f,
            _ => false,
        }
    }

    fn step(&self, by: isize) {
        let n = CHOICES as isize;
        let next = match self.selected() {
            None if by > 0 => 0,
            None => n - 1,
            Some(i) => (i as isize + by).rem_euclid(n),
        };
        *self.selected.borrow_mut() = Some(next as usize);
    }

    /// Applies choice `i`. Returns false when the picker should close.
    pub fn pick(&self, i: usize, term_window: &mut TermWindow) -> bool {
        *self.selected.borrow_mut() = Some(i);
        match choice(i) {
            Some(ColorChoice::Color(hex)) => {
                *self.color.borrow_mut() = Some(hex.to_string());
                let fill = self.fill().to_string();
                term_window.set_side_tab_vars(
                    self.tab_idx,
                    &[("sekme_renk", hex), ("sekme_renk_doluluk", &fill)],
                );
                true
            }
            Some(ColorChoice::Fill(f)) => {
                *self.fill.borrow_mut() = f;
                // A fill with no color yet starts with the first swatch.
                let hex = self.color().unwrap_or_else(|| COLORS[0].0.to_string());
                *self.color.borrow_mut() = Some(hex.clone());
                term_window.set_side_tab_vars(
                    self.tab_idx,
                    &[("sekme_renk", &hex), ("sekme_renk_doluluk", &f.to_string())],
                );
                true
            }
            Some(ColorChoice::Remove) => {
                term_window.set_side_tab_vars(
                    self.tab_idx,
                    &[("sekme_renk", crate::tabbar::NO_TAB_COLOR), ("sekme_renk_doluluk", "")],
                );
                false
            }
            Some(ColorChoice::MakeDefault) => {
                // The tab keeps the color for itself too; the Lua config saves it
                // as the default for new tabs.
                let hex = self.color().unwrap_or_else(|| COLORS[0].0.to_string());
                let fill = self.fill().to_string();
                term_window.set_side_tab_vars(
                    self.tab_idx,
                    &[("sekme_renk", &hex), ("sekme_renk_doluluk", &fill)],
                );
                term_window.emit_side_tab_event(self.tab_idx, "side-tab-default-color");
                false
            }
            None => true,
        }
    }
}

/// The fill step closest to a stored percentage.
pub fn nearest_fill(fill: u8) -> u8 {
    *FILLS
        .iter()
        .min_by_key(|f| (i16::from(**f) - i16::from(fill)).abs())
        .unwrap_or(&100)
}

impl Modal for SideTabColorPicker {
    fn mouse_event(&self, _event: MouseEvent, _term_window: &mut TermWindow) -> anyhow::Result<()> {
        Ok(())
    }

    fn key_down(
        &self,
        key: KeyCode,
        _mods: KeyModifiers,
        term_window: &mut TermWindow,
    ) -> anyhow::Result<bool> {
        match key {
            KeyCode::Escape => term_window.cancel_modal(),
            KeyCode::RightArrow | KeyCode::Tab | KeyCode::DownArrow => self.step(1),
            KeyCode::LeftArrow | KeyCode::UpArrow => self.step(-1),
            KeyCode::Enter => {
                if let Some(i) = self.selected() {
                    if !self.pick(i, term_window) {
                        term_window.cancel_modal();
                    }
                }
            }
            _ => {}
        }
        term_window.invalidate_side_tab_bar();
        Ok(true)
    }

    fn computed_element(
        &self,
        _term_window: &mut TermWindow,
    ) -> anyhow::Result<Ref<'_, [ComputedElement]>> {
        Ok(Ref::map(self.nothing.borrow(), |v| v.as_slice()))
    }

    fn reconfigure(&self, term_window: &mut TermWindow) {
        term_window.invalidate_side_tab_bar();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swatches_then_fills_then_remove() {
        assert_eq!(choice(0), Some(ColorChoice::Color("#4682dc")));
        assert_eq!(choice(COLORS.len()), Some(ColorChoice::Fill(10)));
        assert_eq!(choice(CHOICES - 2), Some(ColorChoice::Remove));
        assert_eq!(choice(CHOICES - 1), Some(ColorChoice::MakeDefault));
        assert_eq!(choice(CHOICES), None);
    }

    #[test]
    fn opens_on_the_current_color() {
        let p = SideTabColorPicker::new(0, 0., 0., Some("#D7783C".into()), 100);
        assert_eq!(p.selected(), Some(4));
        assert!(p.is_current(4));
        assert!(p.is_current(COLORS.len() + FILLS.len() - 1));
    }

    #[test]
    fn fill_snaps_to_a_step() {
        assert_eq!(nearest_fill(55), 60);
        assert_eq!(nearest_fill(0), 10);
        assert_eq!(nearest_fill(100), 100);
    }
}
