//! Quick icon picker: a small grid that opens next to a tab's icon when it is
//! clicked. Two sets: colored emoji, and single-color glyphs drawn in the text
//! color. One click picks; arrows move, Enter picks, Escape closes.
//! "Daha fazla…" hands over to the full picker in the Lua config.

use crate::termwindow::box_model::ComputedElement;
use crate::termwindow::modal::Modal;
use crate::TermWindow;
use std::cell::{Ref, RefCell};
use wezterm_term::{KeyCode, KeyModifiers, MouseEvent};

/// Colored icons in rows of `COLUMNS`, one theme per row (project, work,
/// content, tech, colors) — the same set as the Lua picker.
pub const ICONS: [&str; 50] = [
    "🚀", "⭐", "🔥", "💡", "🎯", "🧪", "🛠", "📦", "🧩", "🏗", //
    "💼", "💰", "📈", "🛒", "📣", "🤝", "📊", "🧾", "🏦", "📅", //
    "🎬", "🎙", "📸", "✍️", "📚", "🎨", "🎵", "📝", "🖼", "📰", //
    "🤖", "🧠", "🖥", "📱", "🌐", "🗄", "🔒", "⚙️", "🐳", "🦀", //
    "🔴", "🟠", "🟡", "🟢", "🔵", "🟣", "⚫", "⚪", "🟤", "💎", //
];

/// Single-color icons (Nerd Font, bundled), drawn in the text color like letters.
pub const MONO_ICONS: [&str; 30] = [
    // terminal, code, folder, rocket, bolt, star, heart, fire, lightbulb, trophy
    "\u{f120}", "\u{f121}", "\u{f07b}", "\u{f135}", "\u{f0e7}", "\u{f005}", "\u{f004}", "\u{f06d}",
    "\u{f0eb}", "\u{f091}",
    // cog, wrench, database, globe, branch, bug, chip, cloud, lock, cube
    "\u{f013}", "\u{f0ad}", "\u{f1c0}", "\u{f0ac}", "\u{f126}", "\u{f188}", "\u{f2db}", "\u{f0c2}",
    "\u{f023}", "\u{f1b2}",
    // briefcase, chart, calendar, envelope, comment, book, music, camera, brush, coffee
    "\u{f0b1}", "\u{f080}", "\u{f073}", "\u{f0e0}", "\u{f075}", "\u{f02d}", "\u{f001}", "\u{f030}",
    "\u{f1fc}", "\u{f0f4}",
];
pub const COLUMNS: usize = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconChoice {
    Icon(&'static str),
    Remove,
    More,
    /// Show the colored set (false) or the single-color set (true).
    Mode(bool),
}

/// The icons of a set.
pub fn icons(mono: bool) -> &'static [&'static str] {
    if mono {
        &MONO_ICONS
    } else {
        &ICONS
    }
}

/// Every choice in order: the grid, the two buttons under it, then the two
/// set switches at the top.
pub fn choice(i: usize, mono: bool) -> Option<IconChoice> {
    let set = icons(mono);
    match i.checked_sub(set.len()) {
        None => Some(IconChoice::Icon(set[i])),
        Some(0) => Some(IconChoice::Remove),
        Some(1) => Some(IconChoice::More),
        Some(2) => Some(IconChoice::Mode(false)),
        Some(3) => Some(IconChoice::Mode(true)),
        Some(_) => None,
    }
}

/// Number of choices that arrows walk through (the grid and the two buttons).
fn steps(mono: bool) -> usize {
    icons(mono).len() + 2
}

pub struct SideTabIconPicker {
    pub tab_idx: usize,
    /// Top-left corner, in window pixels.
    pub x: f32,
    pub y: f32,
    /// The tab's icon now, shown as picked.
    pub current: String,
    mono: RefCell<bool>,
    selected: RefCell<Option<usize>>,
    nothing: RefCell<Vec<ComputedElement>>,
}

impl SideTabIconPicker {
    pub fn new(tab_idx: usize, x: f32, y: f32, current: String) -> Self {
        // Open on the set that holds the current icon.
        let mono = MONO_ICONS.contains(&current.as_str());
        let selected = icons(mono).iter().position(|i| *i == current);
        Self {
            tab_idx,
            x,
            y,
            current,
            mono: RefCell::new(mono),
            selected: RefCell::new(selected),
            nothing: RefCell::new(vec![]),
        }
    }

    pub fn mono(&self) -> bool {
        *self.mono.borrow()
    }

    pub fn selected(&self) -> Option<usize> {
        *self.selected.borrow()
    }

    fn set_mono(&self, mono: bool) {
        if self.mono() != mono {
            *self.mono.borrow_mut() = mono;
            *self.selected.borrow_mut() = icons(mono).iter().position(|i| *i == self.current);
        }
    }

    /// Moves the keyboard selection; the grid wraps, the buttons sit below it.
    fn step(&self, key: &KeyCode) {
        let n = icons(self.mono()).len();
        let all = steps(self.mono());
        let next = match (self.selected(), key) {
            (None, _) => 0,
            (Some(i), KeyCode::RightArrow | KeyCode::Tab) => (i + 1) % all,
            (Some(i), KeyCode::LeftArrow) => (i + all - 1) % all,
            (Some(i), KeyCode::DownArrow) if i < n => (i + COLUMNS).min(n),
            (Some(i), KeyCode::UpArrow) if i >= n => n - COLUMNS,
            (Some(i), KeyCode::UpArrow) => i.saturating_sub(COLUMNS),
            (Some(i), _) => i,
        };
        *self.selected.borrow_mut() = Some(next);
    }

    /// Applies choice `i`. Returns false when the picker should close.
    pub fn pick(&self, i: usize, term_window: &mut TermWindow) -> bool {
        match choice(i, self.mono()) {
            Some(IconChoice::Mode(mono)) => {
                self.set_mono(mono);
                true
            }
            Some(pick) => {
                term_window.pick_side_tab_icon(self.tab_idx, pick);
                false
            }
            None => true,
        }
    }
}

impl Modal for SideTabIconPicker {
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
            KeyCode::Enter => {
                if let Some(i) = self.selected() {
                    if !self.pick(i, term_window) {
                        term_window.cancel_modal();
                    }
                }
            }
            // Space switches between the colored and single-color sets.
            KeyCode::Char(' ') => self.set_mono(!self.mono()),
            other => self.step(&other),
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
    fn grid_then_buttons_then_switches() {
        assert_eq!(choice(0, false), Some(IconChoice::Icon("🚀")));
        assert_eq!(choice(0, true), Some(IconChoice::Icon("\u{f120}")));
        assert_eq!(choice(ICONS.len(), false), Some(IconChoice::Remove));
        assert_eq!(choice(MONO_ICONS.len() + 1, true), Some(IconChoice::More));
        assert_eq!(choice(ICONS.len() + 3, false), Some(IconChoice::Mode(true)));
        assert_eq!(choice(ICONS.len() + 4, false), None);
    }

    #[test]
    fn opens_on_the_set_of_the_current_icon() {
        let p = SideTabIconPicker::new(0, 0., 0., "🔥".to_string());
        assert!(!p.mono());
        assert_eq!(p.selected(), Some(2));
        let p = SideTabIconPicker::new(0, 0., 0., "\u{f121}".to_string());
        assert!(p.mono());
        assert_eq!(p.selected(), Some(1));
    }

    #[test]
    fn switching_sets_keeps_the_pick_only_where_it_is() {
        let p = SideTabIconPicker::new(0, 0., 0., "🔥".to_string());
        p.set_mono(true);
        assert_eq!(p.selected(), None);
        p.set_mono(false);
        assert_eq!(p.selected(), Some(2));
    }

    #[test]
    fn arrows_move_through_rows_and_buttons() {
        let p = SideTabIconPicker::new(0, 0., 0., "🔥".to_string());
        p.step(&KeyCode::DownArrow);
        assert_eq!(p.selected(), Some(12));
        p.step(&KeyCode::UpArrow);
        assert_eq!(p.selected(), Some(2));
        let last_row = SideTabIconPicker::new(0, 0., 0., "💎".to_string());
        last_row.step(&KeyCode::DownArrow);
        assert_eq!(last_row.selected(), Some(ICONS.len()));
        last_row.step(&KeyCode::UpArrow);
        assert_eq!(last_row.selected(), Some(ICONS.len() - COLUMNS));
    }
}
