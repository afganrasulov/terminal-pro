//! The settings panel behind the gear at the top right (also ⌘,).
//!
//! Every feature in one place, grouped by topic, each row showing its
//! shortcut so the shortcuts can be learned over time instead of memorised.
//! Left: topics. Right: what can be done there. Arrow keys, Enter and
//! Escape work; so does the mouse. Features that live in the Lua
//! configuration are sent there as window events (`settings-*`).

use crate::termwindow::box_model::ComputedElement;
use crate::termwindow::modal::Modal;
use crate::TermWindow;
use config::keyassignment::{
    KeyAssignment, Pattern, ScrollbackEraseMode, SpawnCommand, SpawnTabDomain,
};
use std::cell::{Cell, Ref, RefCell};
use wezterm_term::{KeyCode, KeyModifiers, MouseEvent};

/// What a row does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingAction {
    Theme,
    Background,
    FontBigger,
    FontSmaller,
    FontReset,
    FullScreen,
    TabSearch,
    NewTab,
    UndoClose,
    ClosedTabs,
    EditTab,
    TabIcon,
    TabColor,
    RecentFirst,
    Animations,
    SplitRight,
    SplitDown,
    ZoomPane,
    Clear,
    Find,
    QuickSelect,
    Workspaces,
    Commands,
    ParkClaude,
    AutoPark,
    OpenConfig,
    Language,
}

/// A two-state setting: shown with an on/off pill instead of a shortcut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toggle {
    RecentFirst,
    Animations,
    AutoPark,
}

#[derive(Clone, Copy, Debug)]
pub struct Row {
    pub glyph: &'static str,
    /// Turkish and English.
    pub label: Tx,
    /// Shortcut on macOS and on Windows/Linux; empty when there is none.
    pub mac: &'static str,
    pub other: &'static str,
    pub action: SettingAction,
}

pub struct Section {
    pub glyph: &'static str,
    pub title: Tx,
    pub hint: Tx,
    pub rows: &'static [Row],
}

/// A text in Turkish and English; see `crate::i18n`.
pub type Tx = (&'static str, &'static str);

/// The text of a pair in the chosen language.
pub fn tx(text: Tx) -> &'static str {
    crate::i18n::t(text.0, text.1)
}

const fn row(
    glyph: &'static str,
    label: Tx,
    mac: &'static str,
    other: &'static str,
    action: SettingAction,
) -> Row {
    Row {
        glyph,
        label,
        mac,
        other,
        action,
    }
}

use SettingAction as A;

pub const SECTIONS: &[Section] = &[
    Section {
        glyph: "\u{f1fc}",
        title: ("Görünüm", "Appearance"),
        hint: ("Tema, arka plan, yazı boyutu", "Theme, background, text size"),
        rows: &[
            row("\u{f042}", ("Tema…", "Theme…"), "", "", A::Theme),
            row("\u{f1ab}", ("Dil", "Language"), "", "", A::Language),
            row("\u{f03e}", ("Arka plan görseli…", "Background image…"), "⌘⇧B", "Ctrl+Shift+B", A::Background),
            row("\u{f00e}", ("Yazıyı büyüt", "Bigger text"), "⌘ +", "Ctrl +", A::FontBigger),
            row("\u{f010}", ("Yazıyı küçült", "Smaller text"), "⌘ −", "Ctrl −", A::FontSmaller),
            row("\u{f0e2}", ("Yazı boyutunu sıfırla", "Reset text size"), "⌘0", "Ctrl+0", A::FontReset),
            row("\u{f065}", ("Tam ekran", "Full screen"), "⌃⌘F", "Alt+Enter", A::FullScreen),
        ],
    },
    Section {
        glyph: "\u{f0ca}",
        title: ("Sekmeler", "Tabs"),
        hint: ("Bulma, düzenleme, sıralama", "Finding, editing, ordering"),
        rows: &[
            row("\u{f002}", ("Sekme ara", "Search tabs"), "⌘P", "Ctrl+Shift+P", A::TabSearch),
            row("\u{f067}", ("Yeni sekme", "New tab"), "⌘T", "Ctrl+Shift+T", A::NewTab),
            row("\u{f0e2}", ("Kapatılan sekmeyi geri aç", "Reopen closed tab"), "⌘⇧T", "Ctrl+Shift+Alt+T", A::UndoClose),
            row("\u{f1da}", ("Kapatılan sekmeler (geçmiş)…", "Closed tabs (history)…"), "⌘Y", "Ctrl+Shift+Y", A::ClosedTabs),
            row("\u{f044}", ("Başlık ve açıklama", "Title and description"), "⌘⇧R", "Ctrl+Shift+R", A::EditTab),
            row("\u{f118}", ("İkon seç", "Choose icon"), "⌘⇧I", "Ctrl+Shift+I", A::TabIcon),
            row("\u{f1fc}", ("Renk seç", "Choose color"), "", "", A::TabColor),
            row("\u{f160}", ("En son kullanılan üstte", "Most recent on top"), "", "", A::RecentFirst),
            row("\u{f0d0}", ("Yumuşak geçişler", "Smooth motion"), "", "", A::Animations),
        ],
    },
    Section {
        glyph: "\u{f0db}",
        title: ("Bölme", "Split"),
        hint: ("Bir sekmede yan yana çalış", "Work side by side in one tab"),
        rows: &[
            row("\u{f0db}", ("Yan yana böl", "Split right"), "⌘D", "Ctrl+Shift+D", A::SplitRight),
            row("\u{f0c9}", ("Alta böl", "Split down"), "⌘⇧D", "Ctrl+Shift+Alt+D", A::SplitDown),
            row("\u{f065}", ("Paneli büyüt / geri al", "Zoom pane / restore"), "⌘⇧↩", "Ctrl+Shift+Enter", A::ZoomPane),
        ],
    },
    Section {
        glyph: "\u{f120}",
        title: ("Terminal", "Terminal"),
        hint: ("Arama, temizleme, komutlar", "Search, clear, commands"),
        rows: &[
            row("\u{f12d}", ("Ekranı temizle", "Clear screen"), "⌘K", "Ctrl+Shift+K", A::Clear),
            row("\u{f002}", ("Metinde ara", "Find in text"), "⌘F", "Ctrl+Shift+F", A::Find),
            row("\u{f245}", ("Hızlı seç (yol, link, hash)", "Quick select (path, link, hash)"), "⌘⇧Space", "Ctrl+Shift+Space", A::QuickSelect),
            row("\u{f24d}", ("Çalışma alanları", "Workspaces"), "⌘⇧S", "Ctrl+Shift+S", A::Workspaces),
            row("\u{f120}", ("Tüm komutlar", "All commands"), "⌘⇧P", "Ctrl+Shift+Alt+P", A::Commands),
        ],
    },
    Section {
        glyph: "\u{f186}",
        title: ("Claude ve bellek", "Claude and memory"),
        hint: ("Boşta kalan Claude'u uyut", "Put idle Claude to sleep"),
        rows: &[
            row("\u{f186}", ("Bu sekmedeki Claude'u park et", "Park Claude in this tab"), "", "", A::ParkClaude),
            row("\u{f017}", ("Boştakileri kendiliğinden park et", "Park idle ones automatically"), "", "", A::AutoPark),
        ],
    },
    Section {
        glyph: "\u{f013}",
        title: ("Gelişmiş", "Advanced"),
        hint: ("Kendi ayar dosyan", "Your own settings file"),
        rows: &[row("\u{f15c}", ("Kişisel ayar dosyasını aç", "Open personal settings file"), "", "", A::OpenConfig)],
    },
];

impl SettingAction {
    pub fn toggle(self) -> Option<Toggle> {
        match self {
            A::RecentFirst => Some(Toggle::RecentFirst),
            A::Animations => Some(Toggle::Animations),
            A::AutoPark => Some(Toggle::AutoPark),
            _ => None,
        }
    }

    /// The built-in action, for rows that are plain key assignments.
    pub fn key_assignment(self) -> Option<KeyAssignment> {
        let here = || SpawnCommand {
            domain: SpawnTabDomain::CurrentPaneDomain,
            ..Default::default()
        };
        Some(match self {
            A::FontBigger => KeyAssignment::IncreaseFontSize,
            A::FontSmaller => KeyAssignment::DecreaseFontSize,
            A::FontReset => KeyAssignment::ResetFontSize,
            A::FullScreen => KeyAssignment::ToggleFullScreen,
            A::TabSearch => KeyAssignment::ActivateSideTabSearch,
            A::NewTab => KeyAssignment::SpawnTab(SpawnTabDomain::CurrentPaneDomain),
            A::EditTab => KeyAssignment::ActivateSideTabEdit,
            A::SplitRight => KeyAssignment::SplitHorizontal(here()),
            A::SplitDown => KeyAssignment::SplitVertical(here()),
            A::ZoomPane => KeyAssignment::TogglePaneZoomState,
            A::Clear => KeyAssignment::ClearScrollback(ScrollbackEraseMode::ScrollbackAndViewport),
            A::Find => KeyAssignment::Search(Pattern::CurrentSelectionOrEmptyString),
            A::QuickSelect => KeyAssignment::QuickSelect,
            A::Commands => KeyAssignment::ActivateCommandPalette,
            _ => return None,
        })
    }

    /// The Lua window event for rows handled by the configuration.
    pub fn event(self) -> Option<&'static str> {
        Some(match self {
            A::Theme => "settings-theme",
            A::Background => "settings-background",
            A::UndoClose => "settings-undo-close",
            A::ClosedTabs => "settings-closed-tabs",
            A::TabIcon => "side-tab-icon",
            A::TabColor => "side-tab-color",
            A::Workspaces => "settings-workspaces",
            A::ParkClaude => "side-tab-park",
            A::OpenConfig => "settings-open-config",
            A::Language => "settings-language",
            A::RecentFirst => "settings-toggle-recent-first",
            A::Animations => "settings-toggle-animations",
            A::AutoPark => "settings-toggle-auto-park",
            _ => return None,
        })
    }
}

impl Row {
    pub fn shortcut(&self) -> &'static str {
        if cfg!(target_os = "macos") {
            self.mac
        } else {
            self.other
        }
    }
}

pub struct SettingsPanel {
    section: Cell<usize>,
    selected: Cell<Option<usize>>,
    nothing: RefCell<Vec<ComputedElement>>,
}

impl SettingsPanel {
    pub fn new() -> Self {
        Self {
            section: Cell::new(0),
            selected: Cell::new(None),
            nothing: RefCell::new(vec![]),
        }
    }

    pub fn section(&self) -> usize {
        self.section.get()
    }

    pub fn selected(&self) -> Option<usize> {
        self.selected.get()
    }

    pub fn set_section(&self, idx: usize) {
        if idx < SECTIONS.len() && idx != self.section.get() {
            self.section.set(idx);
            self.selected.set(None);
        }
    }

    fn step_section(&self, by: isize) {
        let n = SECTIONS.len() as isize;
        let next = (self.section.get() as isize + by).rem_euclid(n) as usize;
        self.section.set(next);
        self.selected.set(None);
    }

    fn step_row(&self, by: isize) {
        let n = SECTIONS[self.section.get()].rows.len() as isize;
        let next = match self.selected.get() {
            None if by > 0 => 0,
            None => n - 1,
            Some(i) => (i as isize + by).rem_euclid(n),
        };
        self.selected.set(Some(next as usize));
    }
}

impl Modal for SettingsPanel {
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
            KeyCode::UpArrow => self.step_row(-1),
            KeyCode::DownArrow => self.step_row(1),
            KeyCode::LeftArrow => self.step_section(-1),
            KeyCode::RightArrow | KeyCode::Tab => self.step_section(1),
            KeyCode::Enter => {
                if let Some(row) = self
                    .selected()
                    .and_then(|i| SECTIONS[self.section()].rows.get(i).copied())
                {
                    term_window.run_setting(row.action);
                }
            }
            _ => {}
        }
        term_window.invalidate_settings();
        Ok(true)
    }

    fn computed_element(
        &self,
        _term_window: &mut TermWindow,
    ) -> anyhow::Result<Ref<'_, [ComputedElement]>> {
        Ok(Ref::map(self.nothing.borrow(), |v| v.as_slice()))
    }

    fn reconfigure(&self, term_window: &mut TermWindow) {
        term_window.invalidate_settings();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_row_does_something() {
        for s in SECTIONS {
            assert!(!s.rows.is_empty(), "{}", s.title.0);
            for r in s.rows {
                assert!(
                    r.action.key_assignment().is_some() || r.action.event().is_some(),
                    "{}",
                    r.label.0
                );
            }
        }
    }

    #[test]
    fn toggles_have_no_shortcut() {
        for s in SECTIONS {
            for r in s.rows {
                if r.action.toggle().is_some() {
                    assert!(r.shortcut().is_empty(), "{}", r.label.0);
                }
            }
        }
    }

    #[test]
    fn arrows_move_and_wrap() {
        let p = SettingsPanel::new();
        p.step_row(-1);
        assert_eq!(p.selected(), Some(SECTIONS[0].rows.len() - 1));
        p.step_section(-1);
        assert_eq!(p.section(), SECTIONS.len() - 1);
        assert_eq!(p.selected(), None);
    }
}
