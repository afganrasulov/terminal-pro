//! Right-click menu on a row of the side tab list.
//!
//! Drawn with the same box model as the list and the hover card, so it looks
//! the same on macOS and Windows. Arrow keys move, Enter picks, Escape closes;
//! the mouse works too. Actions that belong to the Lua configuration (icon,
//! color, Claude park) are sent there as window events.

use crate::termwindow::box_model::ComputedElement;
use crate::termwindow::modal::Modal;
use crate::TermWindow;
use std::cell::{Ref, RefCell};
use wezterm_term::{KeyCode, KeyModifiers, MouseEvent};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuAction {
    Edit,
    Icon,
    Color,
    OpenFolder,
    NewTabHere,
    CopyPath,
    ParkClaude,
    Close,
}

impl MenuAction {
    pub fn label(self) -> &'static str {
        match self {
            Self::Edit => crate::i18n::t("Başlık ve açıklama", "Title and description"),
            Self::Icon => crate::i18n::t("İkon seç", "Choose icon"),
            Self::Color => crate::i18n::t("Renk seç", "Choose color"),
            Self::OpenFolder => crate::i18n::t("Klasörü aç", "Open folder"),
            Self::NewTabHere => crate::i18n::t("Bu klasörde yeni sekme", "New tab in this folder"),
            Self::CopyPath => crate::i18n::t("Klasör yolunu kopyala", "Copy folder path"),
            Self::ParkClaude => crate::i18n::t("Claude'u park et (RAM)", "Park Claude (RAM)"),
            Self::Close => crate::i18n::t("Sekmeyi kapat", "Close tab"),
        }
    }

    /// Nerd Font glyph shown before the label.
    pub fn glyph(self) -> &'static str {
        match self {
            Self::Edit => "\u{f044}",
            Self::Icon => "\u{f118}",
            Self::Color => "\u{f1fc}",
            Self::OpenFolder => "\u{f07c}",
            Self::NewTabHere => "\u{f067}",
            Self::CopyPath => "\u{f0c5}",
            Self::ParkClaude => "\u{f186}",
            Self::Close => "\u{f00d}",
        }
    }

    /// A thin line is drawn above these, to group the menu.
    pub fn starts_group(self) -> bool {
        matches!(self, Self::OpenFolder | Self::ParkClaude | Self::Close)
    }

    pub fn is_destructive(self) -> bool {
        matches!(self, Self::Close)
    }
}

/// The menu items for a tab; folder items only when the tab has a folder.
pub fn menu_items(has_folder: bool) -> Vec<MenuAction> {
    let mut items = vec![MenuAction::Edit, MenuAction::Icon, MenuAction::Color];
    if has_folder {
        items.extend([MenuAction::OpenFolder, MenuAction::NewTabHere, MenuAction::CopyPath]);
    }
    items.extend([MenuAction::ParkClaude, MenuAction::Close]);
    items
}

pub struct SideTabMenu {
    pub tab_idx: usize,
    /// Where the menu was opened, in window pixels.
    pub x: f32,
    pub y: f32,
    pub items: Vec<MenuAction>,
    selected: RefCell<Option<usize>>,
    nothing: RefCell<Vec<ComputedElement>>,
}

impl SideTabMenu {
    pub fn new(tab_idx: usize, x: f32, y: f32, has_folder: bool) -> Self {
        Self {
            tab_idx,
            x,
            y,
            items: menu_items(has_folder),
            selected: RefCell::new(None),
            nothing: RefCell::new(vec![]),
        }
    }

    pub fn selected(&self) -> Option<usize> {
        *self.selected.borrow()
    }

    fn step(&self, by: isize) {
        let n = self.items.len() as isize;
        let next = match self.selected() {
            None if by > 0 => 0,
            None => n - 1,
            Some(i) => (i as isize + by).rem_euclid(n),
        };
        *self.selected.borrow_mut() = Some(next as usize);
    }
}

impl Modal for SideTabMenu {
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
            KeyCode::Escape => {
                term_window.cancel_modal();
            }
            KeyCode::UpArrow => self.step(-1),
            KeyCode::DownArrow | KeyCode::Tab => self.step(1),
            KeyCode::Enter => {
                if let Some(action) = self.selected().and_then(|i| self.items.get(i).copied()) {
                    let tab_idx = self.tab_idx;
                    term_window.cancel_modal();
                    term_window.run_side_tab_menu_action(tab_idx, action);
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
    fn folder_items_only_with_a_folder() {
        assert!(!menu_items(false).contains(&MenuAction::OpenFolder));
        assert!(menu_items(true).contains(&MenuAction::CopyPath));
        assert_eq!(menu_items(true).last(), Some(&MenuAction::Close));
    }

    #[test]
    fn arrows_wrap_around() {
        let m = SideTabMenu::new(0, 0., 0., false);
        m.step(-1);
        assert_eq!(m.selected(), Some(m.items.len() - 1));
        m.step(1);
        assert_eq!(m.selected(), Some(0));
    }
}
