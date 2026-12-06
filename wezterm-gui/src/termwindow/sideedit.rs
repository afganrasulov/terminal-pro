//! Editing a tab right inside its row of the side tab list: the row turns
//! into two fields, the title and the description. Tab switches between them,
//! Enter (or a click elsewhere) saves, Escape cancels.
//!
//! The values are stored the same way the shell's `sekme` command stores them
//! (user vars `sekme` and `sekme_aciklama`), so they survive restarts through
//! the session file and show up in the hover card and in search.

use crate::tabbar::SideTabEntry;
use crate::termwindow::box_model::ComputedElement;
use crate::termwindow::modal::Modal;
use crate::TermWindow;
use mux::pane::PaneId;
use mux::tab::TabId;
use mux::Mux;
use std::cell::{Ref, RefCell};
use wezterm_term::{KeyCode, KeyModifiers, MouseEvent};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditField {
    Title,
    Description,
}

pub struct SideTabEdit {
    pub tab_idx: usize,
    tab_id: TabId,
    pane_id: Option<PaneId>,
    title: RefCell<String>,
    description: RefCell<String>,
    field: RefCell<EditField>,
    nothing: RefCell<Vec<ComputedElement>>,
}

impl SideTabEdit {
    pub fn new(entry: &SideTabEntry) -> Self {
        Self {
            tab_idx: entry.tab_idx,
            tab_id: entry.tab_id,
            pane_id: entry.pane_id,
            title: RefCell::new(entry.name.clone()),
            description: RefCell::new(entry.description.clone()),
            field: RefCell::new(EditField::Title),
            nothing: RefCell::new(vec![]),
        }
    }

    pub fn title(&self) -> String {
        self.title.borrow().clone()
    }

    pub fn description(&self) -> String {
        self.description.borrow().clone()
    }

    pub fn field(&self) -> EditField {
        *self.field.borrow()
    }

    fn current(&self) -> std::cell::RefMut<'_, String> {
        match self.field() {
            EditField::Title => self.title.borrow_mut(),
            EditField::Description => self.description.borrow_mut(),
        }
    }

    /// Focus a field (a click on it).
    pub fn focus(&self, field: EditField) {
        *self.field.borrow_mut() = field;
    }

    fn switch_field(&self) {
        let next = match self.field() {
            EditField::Title => EditField::Description,
            EditField::Description => EditField::Title,
        };
        *self.field.borrow_mut() = next;
    }

    /// Writes the values to the tab and closes the editor.
    pub fn commit(&self, term_window: &mut TermWindow) {
        let mux = Mux::get();
        if let Some(tab) = mux.get_tab(self.tab_id) {
            // The name lives in the user var; a fixed tab title would hide it.
            tab.set_title("");
        }
        if let Some(pane) = self.pane_id.and_then(|id| mux.get_pane(id)) {
            let mut text = set_user_var("sekme", self.title.borrow().trim());
            text.push_str(&set_user_var("sekme_aciklama", self.description.borrow().trim()));
            let mut parser = termwiz::escape::parser::Parser::new();
            let mut actions = vec![];
            parser.parse(text.as_bytes(), |action| actions.push(action));
            pane.perform_actions(actions);
        }
        Self::close(term_window);
    }

    fn close(term_window: &mut TermWindow) {
        term_window.cancel_modal();
        term_window.invalidate_side_tab_bar();
    }
}

/// OSC 1337 SetUserVar, as the shell would send it.
pub fn set_user_var(name: &str, value: &str) -> String {
    format!("\x1b]1337;SetUserVar={name}={}\x07", base64(value.as_bytes()))
}

fn base64(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(TABLE[((n >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

impl Modal for SideTabEdit {
    fn mouse_event(&self, _event: MouseEvent, _term_window: &mut TermWindow) -> anyhow::Result<()> {
        Ok(())
    }

    fn key_down(
        &self,
        key: KeyCode,
        mods: KeyModifiers,
        term_window: &mut TermWindow,
    ) -> anyhow::Result<bool> {
        match (key, mods) {
            (KeyCode::Escape, _) => {
                Self::close(term_window);
                return Ok(true);
            }
            (KeyCode::Enter, KeyModifiers::NONE) => {
                self.commit(term_window);
                return Ok(true);
            }
            (KeyCode::Tab, _) | (KeyCode::UpArrow, _) | (KeyCode::DownArrow, _) => {
                self.switch_field();
            }
            (KeyCode::Backspace, KeyModifiers::NONE) => {
                self.current().pop();
            }
            (KeyCode::Backspace, KeyModifiers::ALT) | (KeyCode::Char('w'), KeyModifiers::CTRL) => {
                let mut text = self.current();
                let keep = text.trim_end().rfind(' ').map(|i| i + 1).unwrap_or(0);
                text.truncate(keep);
            }
            (KeyCode::Backspace, KeyModifiers::SUPER) | (KeyCode::Char('u'), KeyModifiers::CTRL) => {
                self.current().clear();
            }
            (KeyCode::Char(c), KeyModifiers::NONE)
            | (KeyCode::Char(c), KeyModifiers::SHIFT)
            | (KeyCode::Char(c), KeyModifiers::ALT) => {
                if !c.is_control() {
                    self.current().push(c);
                }
            }
            // ⌘ shortcuts keep working.
            (_, m) if m.contains(KeyModifiers::SUPER) => return Ok(false),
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
    use super::{base64, set_user_var};

    #[test]
    fn base64_matches_the_shell() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64("sweep ı".as_bytes()), "c3dlZXAgxLE=");
        assert_eq!(set_user_var("sekme", "a"), "\x1b]1337;SetUserVar=sekme=YQ==\x07");
    }
}
