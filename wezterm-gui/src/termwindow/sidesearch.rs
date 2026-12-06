//! Keyboard focus for the search box above the side tab list.
//!
//! While this modal is active, typing filters the list, ↑/↓ move the
//! selection, Enter switches to the selected tab and Escape closes the search.
//! The list itself is drawn by `render::side_tab_bar`; this modal draws nothing.

use crate::termwindow::box_model::ComputedElement;
use crate::termwindow::modal::Modal;
use crate::TermWindow;
use std::cell::{Ref, RefCell};
use wezterm_term::{KeyCode, KeyModifiers, MouseEvent};

pub struct SideTabSearch {
    query: RefCell<String>,
    selected: RefCell<usize>,
    nothing: RefCell<Vec<ComputedElement>>,
}

impl SideTabSearch {
    pub fn new() -> Self {
        Self {
            query: RefCell::new(String::new()),
            selected: RefCell::new(0),
            nothing: RefCell::new(vec![]),
        }
    }

    pub fn query(&self) -> String {
        self.query.borrow().clone()
    }

    pub fn selected(&self) -> usize {
        *self.selected.borrow()
    }

    fn close(term_window: &mut TermWindow) {
        term_window.cancel_modal();
        term_window.invalidate_side_tab_bar();
    }
}

impl Modal for SideTabSearch {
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
                let matches = term_window.side_tabs_filtered();
                let pick = matches
                    .get(self.selected().min(matches.len().saturating_sub(1)))
                    .map(|t| t.tab_idx);
                Self::close(term_window);
                if let Some(idx) = pick {
                    term_window.activate_tab(idx as isize).ok();
                }
                return Ok(true);
            }
            (KeyCode::UpArrow, KeyModifiers::NONE) | (KeyCode::Char('p'), KeyModifiers::CTRL) => {
                let mut sel = self.selected.borrow_mut();
                *sel = sel.saturating_sub(1);
            }
            (KeyCode::DownArrow, KeyModifiers::NONE)
            | (KeyCode::Char('n'), KeyModifiers::CTRL) => {
                let count = term_window.side_tabs_filtered().len();
                let mut sel = self.selected.borrow_mut();
                *sel = (*sel + 1).min(count.saturating_sub(1));
            }
            (KeyCode::Backspace, KeyModifiers::NONE) => {
                self.query.borrow_mut().pop();
                *self.selected.borrow_mut() = 0;
            }
            (KeyCode::Char('u'), KeyModifiers::CTRL) => {
                self.query.borrow_mut().clear();
                *self.selected.borrow_mut() = 0;
            }
            (KeyCode::Char(c), KeyModifiers::NONE)
            | (KeyCode::Char(c), KeyModifiers::SHIFT)
            | (KeyCode::Char(c), KeyModifiers::ALT) => {
                if !c.is_control() {
                    self.query.borrow_mut().push(c);
                    *self.selected.borrow_mut() = 0;
                }
            }
            // Leave other shortcuts (⌘T, ⌘P …) to the normal key bindings.
            _ => return Ok(false),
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
