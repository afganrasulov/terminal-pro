//! Vertical tab list on the left side of the window, with a search box on top.
//!
//! Enabled by `side_tab_bar_width`. The terminal area is pushed right by the
//! same amount (see `side_tab_bar_pixels`, added to the left padding), so the
//! list never covers terminal content.

use crate::tabbar::{side_tab_drop_slot, side_tab_matches, side_tab_move_target, SideTabEntry, TabWork};
use crate::termwindow::box_model::*;
use crate::termwindow::sideedit::{EditField, SideTabEdit};
use crate::termwindow::sidecolor::SideTabColorPicker;
use crate::termwindow::sideicon::{IconChoice, SideTabIconPicker};
use crate::termwindow::sidemenu::{MenuAction, SideTabMenu};
use crate::termwindow::sidesearch::SideTabSearch;
use crate::termwindow::{SideTabDrag, UIItem, UIItemType};
use crate::utilsprites::RenderMetrics;
use config::{Dimension, DimensionContext, TabBarColors};
use window::color::LinearRgba;
use window::{CursorIcon, MouseEvent, MouseEventKind as WMEK, MousePress, WindowOps};

/// Width of the side tab list in pixels; zero when it is turned off.
pub fn side_tab_bar_pixels(config: &config::Config, ctx: DimensionContext) -> f32 {
    if !config.enable_tab_bar || config.side_tab_bar_collapsed {
        return 0.;
    }
    config
        .side_tab_bar_width
        .evaluate_as_pixels(ctx)
        .max(0.)
        .floor()
}

/// Rows of the list, as a share of one title-font cell height.
const ROW_PADDING: f32 = 0.75;
const ROW_GAP: f32 = 0.;
/// Width of the icon column at the start of a row, in title-font cells.
const ICON_COLUMN: f32 = 2.3;
/// Status colors (sRGB): working is amber, done is green.
const WORKING_COLOR: (u8, u8, u8) = (0xf5, 0xa3, 0x3b);
const DONE_COLOR: (u8, u8, u8) = (0x5f, 0xd0, 0x68);
/// The light that sweeps along a working row.
const SWEEP_COLOR: (u8, u8, u8) = (0x7c, 0xe8, 0x6a);
/// One pass of that light, in seconds, and how often it is redrawn.
const WORK_SWEEP_SECS: f32 = 1.8;
const WORK_FRAME: std::time::Duration = std::time::Duration::from_millis(33);
/// Space left and right of a row's content, in title-font cells.
const ROW_SIDE_PADDING: f32 = 1.1;
/// The color strip at the left edge of a row, in points (scaled by DPI).
const STRIP_POINTS: f32 = 6.;
/// Terminal glyph shown before a tab title that has no icon of its own (Nerd Font).
const TAB_GLYPH: &str = "\u{e795}";
/// How long the mouse rests on a row before its card appears.
const HOVER_DELAY: std::time::Duration = std::time::Duration::from_millis(550);
/// Folder glyph (Nerd Font, bundled with WezTerm).
const FOLDER_GLYPH: &str = "\u{f07c}";
/// How far (pixels) the pointer moves with the button held before a row drag starts.
const DRAG_THRESHOLD: f32 = 6.;

/// The visible tab rows as (tab index, top, height), top to bottom.
fn side_tab_rows(items: &[UIItem]) -> Vec<(usize, f32, f32)> {
    let mut rows: Vec<(usize, f32, f32)> = items
        .iter()
        .filter_map(|i| match i.item_type {
            UIItemType::SideTab(idx) => Some((idx, i.y as f32, i.height as f32)),
            _ => None,
        })
        .collect();
    rows.sort_by(|a, b| a.1.total_cmp(&b.1));
    rows.dedup_by_key(|r| r.0);
    rows
}


impl crate::TermWindow {
    pub fn side_tab_bar_enabled(&self) -> bool {
        self.side_tab_bar_width_px() > 0.
    }

    /// Whether this window uses the side tab list, shown or hidden.
    pub fn side_panel_configured(&self) -> bool {
        self.config.enable_tab_bar
            && self
                .config
                .side_tab_bar_width
                .evaluate_as_pixels(DimensionContext {
                    dpi: self.dimensions.dpi as f32,
                    pixel_max: self.terminal_size.pixel_width as f32,
                    pixel_cell: self.render_metrics.cell_size.width as f32,
                })
                > 0.
    }

    pub fn side_tab_bar_width_px(&self) -> f32 {
        side_tab_bar_pixels(
            &self.config,
            DimensionContext {
                dpi: self.dimensions.dpi as f32,
                pixel_max: self.terminal_size.pixel_width as f32,
                pixel_cell: self.render_metrics.cell_size.width as f32,
            },
        )
    }

    /// Starts watching a row press for a drag. Rows keep their own order only
    /// when the list is not sorted by last use.
    pub fn side_tab_drag_start(&mut self, tab_idx: usize, y: f32) {
        if self.config.side_tab_bar_recent_first || self.side_tab_edit().is_some() {
            return;
        }
        let top = side_tab_rows(&self.ui_items)
            .into_iter()
            .find(|r| r.0 == tab_idx)
            .map(|r| r.1)
            .unwrap_or(y);
        self.side_tab_drag = Some(SideTabDrag {
            tab_idx,
            start_y: y,
            y,
            grab: y - top,
            moving: false,
        });
    }

    /// Pointer moves and the release while a side tab row is held down.
    /// Returns true when the event belonged to a drag.
    pub fn side_tab_drag_event(&mut self, event: &MouseEvent, context: &dyn WindowOps) -> bool {
        let Some(mut drag) = self.side_tab_drag else {
            return false;
        };
        let y = event.coords.y as f32;
        match event.kind {
            WMEK::Move => {
                if !self.current_mouse_buttons.contains(&MousePress::Left) {
                    self.side_tab_drag = None;
                    if drag.moving {
                        self.invalidate_side_tab_bar();
                    }
                    return false;
                }
                if !drag.moving && (y - drag.start_y).abs() < DRAG_THRESHOLD {
                    return false;
                }
                if !drag.moving {
                    self.side_tab_hover = None;
                    self.side_tab_last_click = None;
                }
                drag.moving = true;
                drag.y = y;
                self.side_tab_drag = Some(drag);
                // Held near the top or bottom of the list: scroll it.
                let rows = side_tab_rows(&self.ui_items);
                if let (Some(first), Some(last)) = (rows.first(), rows.last()) {
                    let edge = first.2 * 0.5;
                    if y < first.1 + edge {
                        self.side_tab_scroll_by(-1);
                    } else if y > last.1 + last.2 - edge {
                        self.side_tab_scroll_by(1);
                    }
                }
                self.invalidate_side_tab_bar();
                context.set_cursor(Some(CursorIcon::Grabbing));
                true
            }
            WMEK::Release(MousePress::Left) => {
                self.side_tab_drag = None;
                if !drag.moving {
                    return false;
                }
                self.current_mouse_capture = None;
                self.current_mouse_buttons.retain(|p| *p != MousePress::Left);
                let rows = side_tab_rows(&self.ui_items);
                if let Some((before, _)) = side_tab_drop_slot(&rows, y) {
                    self.move_side_tab(drag.tab_idx, before);
                }
                self.invalidate_side_tab_bar();
                context.set_cursor(Some(CursorIcon::Default));
                true
            }
            _ => false,
        }
    }

    /// Moves a tab so it sits just before the tab at `before`.
    fn move_side_tab(&mut self, from: usize, before: usize) {
        let count = self.side_tabs.len();
        if from >= count {
            return;
        }
        let to = side_tab_move_target(from, before, count);
        if to == from {
            return;
        }
        if self.activate_tab(from as isize).is_ok() {
            if let Err(err) = self.move_tab(to) {
                log::warn!("side tab move: {err:#}");
            }
        }
    }

    pub fn invalidate_side_tab_bar(&mut self) {
        self.side_tab_bar.take();
        if let Some(window) = self.window.as_ref() {
            window.invalidate();
        }
    }

    /// The search modal, when the search box has focus.
    pub fn side_tab_search(&self) -> Option<std::rc::Rc<dyn crate::termwindow::modal::Modal>> {
        self.get_modal()
            .filter(|m| m.downcast_ref::<SideTabSearch>().is_some())
    }

    /// The in-place editor, when a row is being edited.
    pub fn side_tab_edit(&self) -> Option<std::rc::Rc<dyn crate::termwindow::modal::Modal>> {
        self.get_modal()
            .filter(|m| m.downcast_ref::<SideTabEdit>().is_some())
    }

    /// Turns the row of tab `tab_idx` into title + description fields.
    pub fn start_side_tab_edit(&mut self, tab_idx: usize) {
        let Some(entry) = self.side_tabs.iter().find(|t| t.tab_idx == tab_idx).cloned() else {
            return;
        };
        self.side_tab_hover = None;
        self.set_modal(std::rc::Rc::new(SideTabEdit::new(&entry)));
        self.invalidate_side_tab_bar();
    }

    /// Tabs that match the current search, in order.
    pub fn side_tabs_filtered(&self) -> Vec<SideTabEntry> {
        let query = self
            .side_tab_search()
            .and_then(|m| m.downcast_ref::<SideTabSearch>().map(|s| s.query()))
            .unwrap_or_default();
        self.side_tabs
            .iter()
            .filter(|t| side_tab_matches(&t.search_text, &query))
            .cloned()
            .collect()
    }

    pub fn activate_side_tab_search(&mut self) {
        if !self.side_tab_bar_enabled() {
            // No side list: fall back to the built-in fuzzy tab launcher.
            let args = config::keyassignment::LauncherActionArgs {
                flags: config::keyassignment::LauncherFlags::FUZZY
                    | config::keyassignment::LauncherFlags::TABS,
                title: None,
                help_text: None,
                fuzzy_help_text: None,
                alphabet: None,
            };
            self.show_launcher_impl(args, 0);
            return;
        }
        if self.side_tab_search().is_some() {
            self.cancel_modal();
        } else {
            self.side_tab_scroll = 0;
            self.set_modal(std::rc::Rc::new(SideTabSearch::new()));
        }
        self.invalidate_side_tab_bar();
    }

    pub fn side_tab_hover_start(&mut self, idx: usize) {
        if matches!(self.side_tab_hover, Some((i, _)) if i == idx) {
            return;
        }
        self.side_tab_hover = Some((idx, std::time::Instant::now()));
        if let Some(window) = self.window.clone() {
            promise::spawn::spawn(async move {
                smol::Timer::after(HOVER_DELAY).await;
                window.invalidate();
            })
            .detach();
        }
    }

    /// The right-click menu, when it is open.
    pub fn side_tab_menu(&self) -> Option<std::rc::Rc<dyn crate::termwindow::modal::Modal>> {
        self.get_modal()
            .filter(|m| m.downcast_ref::<SideTabMenu>().is_some())
    }

    pub fn open_side_tab_menu(&mut self, tab_idx: usize, x: f32, y: f32) {
        let has_folder = self
            .side_tabs
            .iter()
            .find(|t| t.tab_idx == tab_idx)
            .is_some_and(|t| t.folder.is_some());
        self.side_tab_hover = None;
        self.set_modal(std::rc::Rc::new(SideTabMenu::new(tab_idx, x, y, has_folder)));
        self.invalidate_side_tab_bar();
    }

    pub fn side_tab_icon_picker(&self) -> Option<std::rc::Rc<dyn crate::termwindow::modal::Modal>> {
        self.get_modal()
            .filter(|m| m.downcast_ref::<SideTabIconPicker>().is_some())
    }

    /// Whether a point at `x` (window pixels) is over the icon at the start of a row.
    pub fn side_tab_on_icon(&self, x: f32) -> bool {
        let Ok(font) = self.fonts.title_font() else {
            return false;
        };
        let cell_w = RenderMetrics::with_font_metrics(&font.metrics()).cell_size.width as f32;
        let left = self.side_list_area().min_x();
        !self.side_tab_on_color(x) && x >= left && x < left + cell_w * (ROW_SIDE_PADDING + 3.)
    }

    /// Opens the icon grid just under the row of `tab_idx`.
    pub fn open_side_tab_icon_picker(&mut self, tab_idx: usize, y: f32) {
        let current = self
            .side_tabs
            .iter()
            .find(|t| t.tab_idx == tab_idx)
            .and_then(|t| t.pane_id)
            .and_then(|id| mux::Mux::get().get_pane(id))
            .and_then(|pane| pane.copy_user_vars().get("sekme_ikon").cloned())
            .unwrap_or_default();
        let below = side_tab_rows(&self.ui_items)
            .into_iter()
            .find(|r| r.0 == tab_idx)
            .map(|(_, top, height)| top + height)
            .unwrap_or(y);
        let x = self.side_list_area().min_x() + 8.;
        self.side_tab_hover = None;
        self.set_modal(std::rc::Rc::new(SideTabIconPicker::new(tab_idx, x, below + 4., current)));
        self.invalidate_side_tab_bar();
    }

    /// Applies a choice from the icon grid to the tab's active pane.
    pub fn pick_side_tab_icon(&mut self, tab_idx: usize, pick: IconChoice) {
        let icon = match pick {
            IconChoice::Icon(icon) => icon,
            IconChoice::Remove => "",
            // Switching sets is handled by the picker itself.
            IconChoice::Mode(_) => return,
            IconChoice::More => {
                self.run_side_tab_menu_action(tab_idx, MenuAction::Icon);
                return;
            }
        };
        self.set_side_tab_vars(tab_idx, &[("sekme_ikon", icon)]);
    }

    /// Sends a window event to the Lua config for the active pane of a tab.
    pub fn emit_side_tab_event(&mut self, tab_idx: usize, name: &str) {
        let pane_id = self
            .side_tabs
            .iter()
            .find(|t| t.tab_idx == tab_idx)
            .and_then(|t| t.pane_id);
        self.emit_window_event(name, pane_id);
    }

    /// Sets user vars on the active pane of a tab, as the shell would.
    pub fn set_side_tab_vars(&mut self, tab_idx: usize, vars: &[(&str, &str)]) {
        let pane = self
            .side_tabs
            .iter()
            .find(|t| t.tab_idx == tab_idx)
            .and_then(|t| t.pane_id)
            .and_then(|id| mux::Mux::get().get_pane(id));
        if let Some(pane) = pane {
            let text: String = vars
                .iter()
                .map(|(name, value)| crate::termwindow::sideedit::set_user_var(name, value))
                .collect();
            let mut parser = termwiz::escape::parser::Parser::new();
            let mut actions = vec![];
            parser.parse(text.as_bytes(), |action| actions.push(action));
            pane.perform_actions(actions);
        }
        self.invalidate_side_tab_bar();
    }

    pub fn side_tab_color_picker(&self) -> Option<std::rc::Rc<dyn crate::termwindow::modal::Modal>> {
        self.get_modal()
            .filter(|m| m.downcast_ref::<SideTabColorPicker>().is_some())
    }

    /// Width of the color strip in pixels.
    fn side_strip_px(&self) -> f32 {
        (STRIP_POINTS * self.dimensions.dpi as f32 / 72.).round()
    }

    /// Whether a point at `x` (window pixels) is over the color strip of a row.
    pub fn side_tab_on_color(&self, x: f32) -> bool {
        let Ok(font) = self.fonts.title_font() else {
            return false;
        };
        let cell_w = RenderMetrics::with_font_metrics(&font.metrics()).cell_size.width as f32;
        let left = self.side_list_area().min_x();
        x >= left && x < left + self.side_strip_px() + cell_w * ROW_SIDE_PADDING * 0.6
    }

    /// Opens the color card just under the row of `tab_idx`.
    pub fn open_side_tab_color_picker(&mut self, tab_idx: usize, y: f32) {
        // The color the row shows now: its own, or the default for new tabs.
        let shown = self
            .side_tabs
            .iter()
            .find(|t| t.tab_idx == tab_idx)
            .and_then(|t| t.color);
        let fill = shown.map_or((crate::tabbar::DEFAULT_TAB_FILL * 100.) as u8, |(_, f)| {
            (f * 100.).round() as u8
        });
        let color = shown.map(|(c, _)| crate::tabbar::hex_color(c));
        let below = side_tab_rows(&self.ui_items)
            .into_iter()
            .find(|r| r.0 == tab_idx)
            .map(|(_, top, height)| top + height)
            .unwrap_or(y);
        let x = self.side_list_area().min_x() + 8.;
        self.side_tab_hover = None;
        self.set_modal(std::rc::Rc::new(SideTabColorPicker::new(
            tab_idx,
            x,
            below + 4.,
            color,
            fill,
        )));
        self.invalidate_side_tab_bar();
    }

    pub fn run_side_tab_menu_action(&mut self, tab_idx: usize, action: MenuAction) {
        let entry = self.side_tabs.iter().find(|t| t.tab_idx == tab_idx).cloned();
        let folder = entry.as_ref().and_then(|e| e.folder.clone());
        match action {
            MenuAction::Edit => {
                self.activate_tab(tab_idx as isize).ok();
                self.start_side_tab_edit(tab_idx);
            }
            MenuAction::Icon => {
                self.activate_tab(tab_idx as isize).ok();
                self.emit_window_event("side-tab-icon", None);
            }
            MenuAction::Color => {
                self.activate_tab(tab_idx as isize).ok();
                self.emit_window_event("side-tab-color", None);
            }
            MenuAction::OpenFolder => self.open_side_tab_folder(tab_idx),
            MenuAction::NewTabHere => {
                if let (Some(folder), Some(pane)) = (folder, self.get_active_pane_or_overlay()) {
                    let spawn = config::keyassignment::SpawnCommand {
                        cwd: Some(folder.into()),
                        ..Default::default()
                    };
                    self.perform_key_assignment(
                        &pane,
                        &config::keyassignment::KeyAssignment::SpawnCommandInNewTab(spawn),
                    )
                    .ok();
                }
            }
            MenuAction::CopyPath => {
                if let Some(folder) = folder {
                    self.copy_to_clipboard(
                        config::keyassignment::ClipboardCopyDestination::ClipboardAndPrimarySelection,
                        folder,
                    );
                }
            }
            MenuAction::ParkClaude => {
                let pane_id = entry.and_then(|e| e.pane_id);
                self.emit_window_event("side-tab-park", pane_id);
            }
            MenuAction::Close => self.close_specific_tab(tab_idx, true),
        }
        self.invalidate_side_tab_bar();
    }

    /// Opens the tab's folder in Finder / Explorer.
    pub fn open_side_tab_folder(&mut self, tab_idx: usize) {
        let Some(folder) = self
            .side_tabs
            .iter()
            .find(|t| t.tab_idx == tab_idx)
            .and_then(|t| t.folder.clone())
        else {
            return;
        };
        let opener = if cfg!(target_os = "macos") {
            "open"
        } else if cfg!(windows) {
            "explorer"
        } else {
            "xdg-open"
        };
        if let Err(err) = std::process::Command::new(opener).arg(&folder).spawn() {
            log::error!("open folder {folder}: {err:#}");
        }
    }

    /// Height of one row, used for scrolling.
    fn side_row_height(&self, metrics: &RenderMetrics) -> f32 {
        let cell = metrics.cell_size.height as f32;
        cell * (1. + 2. * ROW_PADDING + ROW_GAP)
    }

    fn side_list_area(&self) -> euclid::Rect<f32, ()> {
        let border = self.get_os_border();
        let top_bar = if self.show_tab_bar && !self.config.tab_bar_at_bottom {
            self.tab_bar_pixel_height().unwrap_or(0.)
        } else {
            0.
        };
        let bottom_bar = if self.show_tab_bar && self.config.tab_bar_at_bottom {
            self.tab_bar_pixel_height().unwrap_or(0.)
        } else {
            0.
        };
        let y = border.top.get() as f32 + top_bar;
        let height = (self.dimensions.pixel_height as f32
            - y
            - bottom_bar
            - border.bottom.get() as f32)
            .max(0.);
        euclid::rect(
            border.left.get() as f32,
            y,
            self.side_tab_bar_width_px(),
            height,
        )
    }

    /// How many rows fit below the search box.
    fn side_rows_that_fit(&self, metrics: &RenderMetrics) -> usize {
        let area = self.side_list_area();
        let search = self.side_row_height(metrics) * 1.6;
        ((area.height() - search) / self.side_row_height(metrics))
            .floor()
            .max(1.) as usize
    }

    pub fn side_tab_scroll_by(&mut self, rows: isize) {
        let total = self.side_tabs_filtered().len();
        let fits = self
            .fonts
            .title_font()
            .map(|f| self.side_rows_that_fit(&RenderMetrics::with_font_metrics(&f.metrics())))
            .unwrap_or(1);
        let max = total.saturating_sub(fits) as isize;
        let next = (self.side_tab_scroll as isize + rows).clamp(0, max.max(0));
        if next as usize != self.side_tab_scroll {
            self.side_tab_scroll = next as usize;
            self.invalidate_side_tab_bar();
        }
    }

    pub fn build_side_tab_bar(&mut self) -> anyhow::Result<ComputedElement> {
        let font = self.fonts.title_font()?;
        let metrics = RenderMetrics::with_font_metrics(&font.metrics());
        let palette = self.palette().clone();
        let colors = self
            .config
            .colors
            .as_ref()
            .and_then(|c| c.tab_bar.as_ref())
            .cloned()
            .unwrap_or_else(TabBarColors::default);
        let area = self.side_list_area();

        let bar_bg: LinearRgba = if self.focused.is_some() {
            self.config.window_frame.active_titlebar_bg
        } else {
            self.config.window_frame.inactive_titlebar_bg
        }
        .to_linear();
        let bar_fg: LinearRgba = self.config.window_frame.active_titlebar_fg.to_linear();
        let active = colors.active_tab();
        let inactive = colors.inactive_tab();
        let hover = colors.inactive_tab_hover();

        let search = self.side_tab_search();
        let search_state = search
            .as_ref()
            .and_then(|m| m.downcast_ref::<SideTabSearch>().map(|s| (s.query(), s.selected())));
        let filtered = self.side_tabs_filtered();

        // Keep the active tab (or the search selection) in view.
        let fits = self.side_rows_that_fit(&metrics);
        let focus_row = match &search_state {
            Some((_, selected)) => Some((*selected).min(filtered.len().saturating_sub(1))),
            None => filtered.iter().position(|t| t.active),
        };
        if let Some(row) = focus_row {
            if row < self.side_tab_scroll {
                self.side_tab_scroll = row;
            } else if row >= self.side_tab_scroll + fits {
                self.side_tab_scroll = row + 1 - fits;
            }
        }
        self.side_tab_scroll = self
            .side_tab_scroll
            .min(filtered.len().saturating_sub(fits));

        let mut children = vec![];
        // Rows fill the panel: content width = panel - margins - padding - border.
        let cell_w = metrics.cell_size.width as f32;
        let fill = |padding_cells: f32| {
            Some(Dimension::Pixels(
                (area.width() - cell_w * (1.2 + 2. * padding_cells)).max(0.),
            ))
        };

        // Search box.
        let (search_text, search_is_placeholder) = match &search_state {
            Some((query, _)) if !query.is_empty() => (format!("{query}▏"), false),
            Some(_) => ("▏".to_string(), false),
            None => (
                format!("\u{f002}   {}", self.config.side_tab_bar_search_placeholder),
                true,
            ),
        };
        // The search field sits on the panel itself, without a box.
        let field_bg = LinearRgba::TRANSPARENT;
        
        children.push(
            Element::new(&font, ElementContent::Text(search_text))
                .display(DisplayType::Block)
                .item_type(UIItemType::SideTabSearch)
                .min_width(fill(0.7))
                .margin(BoxDimension {
                    left: Dimension::Cells(0.6),
                    right: Dimension::Cells(0.6),
                    top: Dimension::Cells(0.5),
                    bottom: Dimension::Cells(0.5),
                })
                .padding(BoxDimension {
                    left: Dimension::Cells(0.7),
                    right: Dimension::Cells(0.7),
                    top: Dimension::Cells(0.45),
                    bottom: Dimension::Cells(0.45),
                })
                .colors(ElementColors {
                    border: BorderColor::new(field_bg),
                    bg: field_bg.into(),
                    text: if search_is_placeholder {
                        bar_fg.mul_alpha(0.5).into()
                    } else {
                        bar_fg.into()
                    },
                }),
        );

        if filtered.is_empty() {
            children.push(
                Element::new(&font, ElementContent::Text("—".to_string()))
                    .display(DisplayType::Block)
                    .margin(BoxDimension {
                        left: Dimension::Cells(1.3),
                        right: Dimension::Cells(0.),
                        top: Dimension::Cells(0.3),
                        bottom: Dimension::Cells(0.),
                    })
                    .colors(ElementColors {
                        border: BorderColor::default(),
                        bg: LinearRgba::TRANSPARENT.into(),
                        text: bar_fg.mul_alpha(0.45).into(),
                    }),
            );
        }

        let selected_row = search_state.as_ref().map(|(_, s)| *s);
        let editing = self.side_tab_edit().and_then(|m| {
            m.downcast_ref::<SideTabEdit>()
                .map(|e| (e.tab_idx, e.title(), e.description(), e.field()))
        });
        for (row, entry) in filtered
            .iter()
            .enumerate()
            .skip(self.side_tab_scroll)
            .take(fits)
        {
            if let Some((_, title, description, field)) =
                editing.as_ref().filter(|e| e.0 == entry.tab_idx)
            {
                let base = entry
                    .title
                    .get_cell(0)
                    .and_then(|c| match c.attrs().background() {
                        wezterm_term::color::ColorAttribute::Default => None,
                        col => Some(palette.resolve_bg(col).to_linear()),
                    })
                    .unwrap_or(active.bg_color.to_linear());
                let text_fg = active.fg_color.to_linear();
                let visible = ((area.width() / cell_w) - 3.5).max(4.) as usize;
                let field_el = |value: &str, placeholder: &str, focused: bool, top: f32, which: usize| {
                    let shown = if focused {
                        let tail: String = value
                            .chars()
                            .rev()
                            .take(visible.saturating_sub(1))
                            .collect::<Vec<_>>()
                            .into_iter()
                            .rev()
                            .collect();
                        format!("{tail}▏")
                    } else if value.is_empty() {
                        placeholder.to_string()
                    } else {
                        value.chars().take(visible).collect()
                    };
                    let color = if value.is_empty() && !focused {
                        text_fg.mul_alpha(0.45)
                    } else {
                        text_fg
                    };
                    let bg = if focused {
                        LinearRgba::with_components(0., 0., 0., 0.28)
                    } else {
                        LinearRgba::with_components(0., 0., 0., 0.12)
                    };
                    Element::new(&font, ElementContent::Text(shown))
                        .display(DisplayType::Block)
                        .item_type(UIItemType::SideTabEditField(which))
                        .min_width(fill(0.5 + 0.4))
                        .margin(BoxDimension {
                            left: Dimension::Cells(0.),
                            right: Dimension::Cells(0.),
                            top: Dimension::Cells(top),
                            bottom: Dimension::Cells(0.),
                        })
                        .padding(BoxDimension {
                            left: Dimension::Cells(0.4),
                            right: Dimension::Cells(0.4),
                            top: Dimension::Cells(0.25),
                            bottom: Dimension::Cells(0.25),
                        })
                        .colors(ElementColors {
                            border: BorderColor::new(bg),
                            bg: bg.into(),
                            text: color.into(),
                        })
                };
                let auto_name = if entry.plain_title.is_empty() {
                    crate::i18n::t("Ad ver", "Name it").to_string()
                } else {
                    entry.plain_title.clone()
                };
                let parts = vec![
                    field_el(title, &auto_name, *field == EditField::Title, 0., 0),
                    field_el(description, crate::i18n::t("Açıklama ekle…", "Add a description…"), *field == EditField::Description, 0.3, 1),
                    Element::new(&font, ElementContent::Text(crate::i18n::t("Enter kaydet · Tab geç · Esc vazgeç", "Enter save · Tab next · Esc cancel").to_string()))
                        .display(DisplayType::Block)
                        .margin(BoxDimension {
                            left: Dimension::Cells(0.2),
                            right: Dimension::Cells(0.),
                            top: Dimension::Cells(0.35),
                            bottom: Dimension::Cells(0.),
                        })
                        .colors(ElementColors {
                            border: BorderColor::default(),
                            bg: LinearRgba::TRANSPARENT.into(),
                            text: text_fg.mul_alpha(0.5).into(),
                        }),
                ];
                children.push(
                    Element::new(&font, ElementContent::Children(parts))
                        .display(DisplayType::Block)
                        .item_type(UIItemType::SideTab(entry.tab_idx))
                        .min_width(fill(0.5))
                        .max_width(Some(Dimension::Pixels(area.width() - cell_w * 1.2)))
                        .margin(BoxDimension {
                            left: Dimension::Cells(0.6),
                            right: Dimension::Cells(0.6),
                            top: Dimension::Cells(0.),
                            bottom: Dimension::Cells(ROW_GAP),
                        })
                        .padding(BoxDimension {
                            left: Dimension::Cells(0.45),
                            right: Dimension::Cells(0.45),
                            top: Dimension::Cells(0.45),
                            bottom: Dimension::Cells(0.45),
                        })
                        .colors(ElementColors {
                            border: BorderColor::new(base),
                            bg: base.into(),
                            text: text_fg.into(),
                        }),
                );
                continue;
            }
            let is_selected = selected_row == Some(row);
            // The tab color (from the color strip, or `sekme` in the shell) paints
            // the row as strongly as its fill; a background from format-tab-title
            // still works for other setups.
            let tab_color = entry.color.map(|(c, fill)| (c.to_linear(), fill));
            let custom_bg = tab_color
                .map(|(c, fill)| {
                    // The open tab stands out: a light fill gets stronger, others fade a little.
                    let alpha = if entry.active || is_selected {
                        if fill < 0.5 { fill + 0.15 } else { fill }
                    } else {
                        fill * 0.7
                    };
                    LinearRgba::with_components(c.0, c.1, c.2, alpha)
                })
                .or_else(|| {
                    entry.title.get_cell(0).and_then(|c| match c.attrs().background() {
                        wezterm_term::color::ColorAttribute::Default => None,
                        col => Some(palette.resolve_bg(col).to_linear()),
                    })
                });
            let strip = tab_color.map(|(c, _)| LinearRgba::with_components(c.0, c.1, c.2, 1.));
            let (bg, fg) = if entry.active {
                (active.bg_color.to_linear(), active.fg_color.to_linear())
            } else {
                (inactive.bg_color.to_linear(), inactive.fg_color.to_linear())
            };
            let bg = custom_bg.unwrap_or(bg);
            let bg = match (is_selected, custom_bg) {
                (true, None) => active.bg_color.to_linear(),
                // A colored tab under the search selection gets lighter.
                (true, Some(c)) => LinearRgba::with_components(
                    c.0 + (1. - c.0) * 0.3,
                    c.1 + (1. - c.1) * 0.3,
                    c.2 + (1. - c.2) * 0.3,
                    c.3,
                ),
                _ => bg,
            };
            let dragged = matches!(
                self.side_tab_drag,
                Some(d) if d.moving && d.tab_idx == entry.tab_idx
            );
            // The row in hand is lifted: a touch lighter than its resting color.
            let bg = if dragged {
                LinearRgba::with_components(
                    bg.0 + (1. - bg.0) * 0.07,
                    bg.1 + (1. - bg.1) * 0.07,
                    bg.2 + (1. - bg.2) * 0.07,
                    1.,
                )
            } else {
                bg
            };
            // Flat full-width rows: only the active, hovered or colored row gets a fill.
            let tint = |a: f32| LinearRgba::with_components(bar_fg.0, bar_fg.1, bar_fg.2, a);
            let bg = match custom_bg {
                Some(_) => bg,
                None if entry.active || is_selected || dragged => tint(0.085),
                None => LinearRgba::TRANSPARENT,
            };
            let hover_bg = custom_bg.unwrap_or_else(|| {
                if entry.active {
                    tint(0.085)
                } else {
                    tint(0.045)
                }
            });
            // White text once the color is strong enough to carry it.
            let fg = match tab_color {
                Some((_, fill)) if fill >= 0.5 => LinearRgba::with_components(1., 1., 1., 1.),
                _ => fg,
            };
            let strip_rest = strip.unwrap_or(LinearRgba::TRANSPARENT);
            // Without a color, the strip shows faintly under the mouse: it is clickable.
            let strip_hover = strip.unwrap_or_else(|| tint(0.3));
            let icon_color = self
                .config
                .side_tab_bar_icon_color
                .map(|c| c.to_linear())
                .unwrap_or_else(|| palette.cursor_bg.to_linear());
            // The icon sits in its own column so a status line can line up under the name.
            // The user's icon (emoji, or a single-color glyph drawn in the text color),
            // otherwise the terminal glyph in the accent color.
            let (icon_text, icon_fg) = if entry.icon.is_empty() {
                (TAB_GLYPH.to_string(), icon_color)
            } else {
                (entry.icon.clone(), fg)
            };
            let mut row_parts = vec![Element::new(&font, ElementContent::Text(icon_text))
                .min_width(Some(Dimension::Cells(ICON_COLUMN)))
                .max_width(Some(Dimension::Cells(ICON_COLUMN)))
                .colors(ElementColors {
                    border: BorderColor::default(),
                    bg: LinearRgba::TRANSPARENT.into(),
                    text: icon_fg.into(),
                })];
            row_parts.push(Element::with_line(&font, &entry.title, &palette).colors(
                ElementColors {
                    border: BorderColor::default(),
                    bg: LinearRgba::TRANSPARENT.into(),
                    text: fg.into(),
                },
            ));
            if entry.folder.is_some() {
                row_parts.push(
                    Element::new(&font, ElementContent::Text(FOLDER_GLYPH.to_string()))
                        .float(Float::Right)
                        .item_type(UIItemType::SideTabFolder(entry.tab_idx))
                        .padding(BoxDimension {
                            left: Dimension::Cells(0.4),
                            right: Dimension::Cells(0.),
                            top: Dimension::Cells(0.),
                            bottom: Dimension::Cells(0.),
                        })
                        .colors(ElementColors {
                            border: BorderColor::default(),
                            bg: LinearRgba::TRANSPARENT.into(),
                            text: fg.mul_alpha(0.35).into(),
                        })
                        .hover_colors(Some(ElementColors {
                            border: BorderColor::default(),
                            bg: LinearRgba::TRANSPARENT.into(),
                            text: fg.into(),
                        })),
                );
            }
            // Working / done: a dot at the right and a word under the name.
            let status = match entry.work {
                TabWork::Idle => None,
                TabWork::Working => Some((crate::i18n::t("çalışıyor", "working"), WORKING_COLOR)),
                TabWork::Done { .. } => Some((crate::i18n::t("bitti", "done"), DONE_COLOR)),
            };
            if let Some((word, (r, g, b))) = status {
                let color = LinearRgba::with_srgba(r, g, b, 255);
                row_parts.push(
                    Element::new(&font, ElementContent::Text("●".to_string()))
                        .float(Float::Right)
                        .padding(BoxDimension {
                            left: Dimension::Cells(0.4),
                            right: Dimension::Cells(0.2),
                            top: Dimension::Cells(0.),
                            bottom: Dimension::Cells(0.),
                        })
                        .colors(ElementColors {
                            border: BorderColor::default(),
                            bg: LinearRgba::TRANSPARENT.into(),
                            text: color.into(),
                        }),
                );
                row_parts.push(
                    Element::new(&font, ElementContent::Text(word.to_string()))
                        .display(DisplayType::Block)
                        .padding(BoxDimension {
                            // The name starts after a space; line the word up with it.
                            left: Dimension::Cells(ICON_COLUMN + 0.3),
                            right: Dimension::Cells(0.),
                            top: Dimension::Cells(0.1),
                            bottom: Dimension::Cells(0.),
                        })
                        .colors(ElementColors {
                            border: BorderColor::default(),
                            bg: LinearRgba::TRANSPARENT.into(),
                            text: color.into(),
                        }),
                );
            }
            let row_pad = ROW_SIDE_PADDING;
            let row_v_pad = if status.is_some() { ROW_PADDING * 0.55 } else { ROW_PADDING };
            let strip_px = self.side_strip_px();
            let row_width = (area.width() - 1. - strip_px - cell_w * 2. * row_pad).max(0.);
            children.push(
                Element::new(&font, ElementContent::Children(row_parts))
                    .display(DisplayType::Block)
                    .item_type(UIItemType::SideTab(entry.tab_idx))
                    .min_width(Some(Dimension::Pixels(row_width)))
                    .max_width(Some(Dimension::Pixels(area.width() - 1.)))
                    .padding(BoxDimension {
                        left: Dimension::Cells(row_pad),
                        right: Dimension::Cells(row_pad),
                        top: Dimension::Cells(row_v_pad),
                        bottom: Dimension::Cells(row_v_pad),
                    })
                    .border(BoxDimension {
                        left: Dimension::Pixels(strip_px),
                        right: Dimension::Pixels(0.),
                        top: Dimension::Pixels(0.),
                        bottom: Dimension::Pixels(0.),
                    })
                    .colors(ElementColors {
                        border: BorderColor {
                            left: strip_rest,
                            ..BorderColor::default()
                        },
                        bg: bg.into(),
                        text: fg.into(),
                    })
                    .hover_colors(Some(ElementColors {
                        border: BorderColor {
                            left: strip_hover,
                            ..BorderColor::default()
                        },
                        bg: hover_bg.into(),
                        text: if entry.active || tab_color.is_some() { fg } else { hover.fg_color.to_linear() }.into(),
                    })),
            );
        }

        // A thin line separating the list from the terminal.
        let divider = self
            .config
            .side_tab_bar_divider_color
            .map(|c| c.to_linear())
            .unwrap_or_else(|| LinearRgba::with_components(bar_fg.0, bar_fg.1, bar_fg.2, 0.08));
        let list = Element::new(&font, ElementContent::Children(children))
            .display(DisplayType::Block)
            .item_type(UIItemType::SideTabBar)
            .min_width(Some(Dimension::Pixels(area.width())))
            .max_width(Some(Dimension::Pixels(area.width())))
            .min_height(Some(Dimension::Pixels(area.height())))
            .border(BoxDimension {
                left: Dimension::Pixels(0.),
                right: Dimension::Pixels(1.),
                top: Dimension::Pixels(0.),
                bottom: Dimension::Pixels(0.),
            })
            .colors(ElementColors {
                border: BorderColor {
                    left: bar_bg,
                    top: bar_bg,
                    right: divider,
                    bottom: bar_bg,
                },
                bg: bar_bg.into(),
                text: bar_fg.into(),
            });

        let mut computed = self.compute_element(
            &LayoutContext {
                height: DimensionContext {
                    dpi: self.dimensions.dpi as f32,
                    pixel_max: area.height(),
                    pixel_cell: metrics.cell_size.height as f32,
                },
                width: DimensionContext {
                    dpi: self.dimensions.dpi as f32,
                    pixel_max: area.width(),
                    pixel_cell: metrics.cell_size.width as f32,
                },
                bounds: euclid::rect(0., 0., area.width(), area.height()),
                metrics: &metrics,
                gl_state: self.render_state.as_ref().unwrap(),
                zindex: 10,
            },
            &list,
        )?;
        computed.translate(euclid::vec2(area.min_x(), area.min_y()));
        Ok(computed)
    }

    /// Whether rows may move on screen (off when the system asks for less motion).
    fn side_tab_motion(&self) -> bool {
        use window::ConnectionOps;
        self.config.side_tab_bar_animations
            && !window::Connection::get().is_some_and(|c| c.prefers_reduced_motion())
    }

    /// Asks for one more frame while something in the list is moving.
    pub(crate) fn side_tab_next_frame(&self) {
        self.side_tab_next_frame_after(crate::termwindow::sideanim::FRAME);
    }

    pub(crate) fn side_tab_next_frame_after(&self, delay: std::time::Duration) {
        if self.side_anim_pending.replace(true) {
            return;
        }
        let pending = self.side_anim_pending.clone();
        if let Some(window) = self.window.clone() {
            promise::spawn::spawn(async move {
                smol::Timer::after(delay).await;
                pending.set(false);
                window.invalidate();
            })
            .detach();
        } else {
            pending.set(false);
        }
    }

    pub fn paint_side_tab_bar(&mut self) -> anyhow::Result<()> {
        if !self.side_tab_bar_enabled() {
            return Ok(());
        }
        if self.side_tab_bar.is_none() {
            let built = self.build_side_tab_bar()?;
            self.side_tab_bar.replace(built);
        }
        let motion = self.side_tab_motion();
        let dt = self.side_anim.tick();
        let scrolled = self.side_anim.note_scroll(self.side_tab_scroll);
        let drag = self.side_tab_drag.filter(|d| d.moving);

        let computed = self.side_tab_bar.as_ref().expect("built above");
        let mut ui_items = computed.ui_items();
        let rows = side_tab_rows(&ui_items);

        // Where each row should be this frame, and where it is drawn.
        let mut offsets: std::collections::HashMap<usize, f32> = Default::default();
        let mut moving = false;
        let from = drag.and_then(|d| rows.iter().position(|r| r.0 == d.tab_idx));
        let gap_info = match (drag, from) {
            (Some(d), Some(from)) => {
                let before = side_tab_drop_slot(&rows, d.y)
                    .and_then(|(b, _)| rows.iter().position(|r| r.0 == b))
                    .unwrap_or(rows.len());
                let gap = match (rows.first(), rows.get(1)) {
                    (Some(a), Some(b)) => (b.1 - a.1 - a.2).max(0.),
                    _ => 0.,
                };
                Some((from, before, rows[from].2 + gap))
            }
            _ => None,
        };
        let pitch = match (rows.first(), rows.get(1)) {
            (Some(a), Some(b)) => b.1 - a.1,
            (Some(a), None) => a.2,
            _ => 0.,
        };
        let list_top = rows.first().map(|r| r.1).unwrap_or(0.);
        let mut fades: std::collections::HashMap<usize, f32> = Default::default();
        let mut ids = vec![];
        for (pos, &(idx, top, _)) in rows.iter().enumerate() {
            let Some(id) = self.side_tabs.iter().find(|t| t.tab_idx == idx).map(|t| t.tab_id)
            else {
                continue;
            };
            ids.push(id);
            let in_hand = drag.is_some_and(|d| d.tab_idx == idx);
            let target = match (drag, gap_info) {
                (Some(d), _) if in_hand => d.y - d.grab,
                (_, Some((from, before, pitch))) if motion => {
                    top + crate::termwindow::sideanim::drag_shift(pos, from, before, pitch)
                }
                _ => top,
            };
            // Scrolled into view: it comes from where it was before the scroll.
            let enter_from = (scrolled != 0).then(|| target + scrolled as f32 * pitch);
            let shown = self.side_anim.glide(id, target, dt, in_hand || !motion, enter_from);
            if !in_hand {
                let alpha = crate::termwindow::sideanim::edge_alpha(shown, list_top, pitch);
                if alpha < 1. {
                    fades.insert(idx, alpha);
                }
            }
            if (shown - target).abs() > 0.01 {
                moving = true;
            }
            if (shown - top).abs() > 0.01 {
                offsets.insert(idx, shown - top);
            }
        }
        self.side_anim.retain(&ids);

        let gl_state = self.render_state.as_ref().unwrap();
        if offsets.is_empty() {
            self.render_element(computed, gl_state, None)?;
        } else {
            let mut shifted = computed.clone();
            if let ComputedElementContent::Children(kids) = &mut shifted.content {
                for kid in kids.iter_mut() {
                    if let Some(UIItemType::SideTab(idx)) = kid.item_type {
                        if let Some(dy) = offsets.get(&idx) {
                            kid.translate(euclid::vec2(0., *dy));
                        }
                        if let Some(alpha) = fades.get(&idx) {
                            crate::termwindow::sideanim::fade(kid, *alpha);
                        }
                    }
                }
                // The row in hand is drawn last, above the others.
                if let Some(d) = drag {
                    if let Some(i) = kids
                        .iter()
                        .position(|k| k.item_type == Some(UIItemType::SideTab(d.tab_idx)))
                    {
                        let row = kids.remove(i);
                        kids.push(row);
                    }
                }
            }
            self.render_element(&shifted, gl_state, None)?;
        }

        self.paint_side_tab_edge()?;
        let working = self.paint_side_tab_work(&rows, &offsets, motion)?;

        let editing = self.side_tab_edit().is_some();
        // Right after a card closed, the next one shows at once (no delay, no fade).
        let warm = self.side_anim.card.is_some()
            || self
                .side_anim
                .card_gone
                .is_some_and(|g| g.elapsed() < std::time::Duration::from_millis(300));
        let row = self
            .side_tab_hover
            .filter(|_| !editing && drag.is_none())
            .and_then(|(idx, since)| {
                (warm || since.elapsed() >= HOVER_DELAY)
                    .then(|| {
                        ui_items
                            .iter()
                            .find(|i| i.item_type == UIItemType::SideTab(idx))
                            .map(|i| (idx, i.y as f32, i.height as f32))
                    })
                    .flatten()
            });
        let card_t = match row {
            Some((idx, _, _)) => {
                let now = std::time::Instant::now();
                match self.side_anim.card {
                    Some((i, since)) if i == idx => {
                        crate::termwindow::sideanim::progress(since, crate::termwindow::sideanim::POP_IN)
                    }
                    _ => {
                        let since = if warm {
                            now.checked_sub(crate::termwindow::sideanim::POP_IN).unwrap_or(now)
                        } else {
                            now
                        };
                        self.side_anim.card = Some((idx, since));
                        if warm {
                            1.
                        } else {
                            0.
                        }
                    }
                }
            }
            None => {
                if self.side_anim.card.take().is_some() {
                    self.side_anim.card_gone = Some(std::time::Instant::now());
                }
                1.
            }
        };
        self.ui_items.append(&mut ui_items);
        if let Some((idx, y, height)) = row {
            let dy = offsets.get(&idx).copied().unwrap_or(0.);
            self.paint_side_tab_card(idx, y + dy, height, card_t, motion)?;
        }
        let menu_t = self.paint_side_tab_menu(motion)?;
        self.paint_side_tab_icon_picker()?;
        self.paint_side_tab_color_picker()?;
        if moving || card_t < 1. || menu_t < 1. {
            self.side_tab_next_frame();
        } else if working {
            // The working sweep is slow and thin: a calmer frame rate is enough.
            self.side_tab_next_frame_after(WORK_FRAME);
        }
        Ok(())
    }

    /// The edge between the list and the terminal, macOS style: a soft
    /// shadow falling onto the list, and (with a divider color) a hairline
    /// along the top of the terminal area too.
    fn paint_side_tab_edge(&mut self) -> anyhow::Result<()> {
        let strength = self.config.side_tab_bar_shadow.clamp(0., 1.);
        let line = self.config.side_tab_bar_divider_color.map(|c| c.to_linear());
        if strength <= 0. && line.is_none() {
            return Ok(());
        }
        let area = self.side_list_area();
        let gl_state = self.render_state.as_ref().unwrap();
        let layer = gl_state.layer_for_zindex(10)?;
        let mut layers = layer.quad_allocator();
        let edge = area.max_x() - 1.;
        if strength > 0. {
            let scale = self.dimensions.dpi as f32 / 72.;
            let width = (9. * scale).round().max(1.);
            let steps = width as usize;
            for i in 0..steps {
                // Darkest at the line, fading out to the left.
                let t = 1. - i as f32 / steps as f32;
                let alpha = 0.32 * strength * t * t;
                self.filled_rectangle(
                    &mut layers,
                    0,
                    euclid::rect(edge - 1. - i as f32, area.min_y(), 1., area.height()),
                    LinearRgba::with_components(0., 0., 0., alpha),
                )?;
            }
        }
        if let Some(line) = line {
            let right = self.dimensions.pixel_width as f32 - area.max_x();
            self.filled_rectangle(
                &mut layers,
                0,
                euclid::rect(area.max_x() - 1., area.min_y(), right + 1., 1.),
                line,
            )?;
        }
        Ok(())
    }

    /// A thin line along the top of each working row with a soft light
    /// sweeping across it. Without motion the line just glows. Returns whether
    /// any row is working.
    fn paint_side_tab_work(
        &mut self,
        rows: &[(usize, f32, f32)],
        offsets: &std::collections::HashMap<usize, f32>,
        motion: bool,
    ) -> anyhow::Result<bool> {
        let working: Vec<f32> = rows
            .iter()
            .filter(|(idx, _, _)| {
                self.side_tabs
                    .iter()
                    .any(|t| t.tab_idx == *idx && t.work == TabWork::Working)
            })
            .map(|(idx, y, _)| *y + offsets.get(idx).copied().unwrap_or(0.))
            .collect();
        if working.is_empty() {
            return Ok(false);
        }
        let area = self.side_list_area();
        let scale = self.dimensions.dpi as f32 / 72.;
        let thick = (1.5 * scale).round().max(1.);
        let left = area.min_x();
        let width = area.width() - 1.;
        let (r, g, b) = SWEEP_COLOR;
        let base = LinearRgba::with_srgba(r, g, b, 255);
        let tint = |a: f32| LinearRgba::with_components(base.0, base.1, base.2, a);
        // Where the light is, 0..1 across the row and a little past both ends.
        let since = *self.side_anim.work.get_or_insert_with(std::time::Instant::now);
        let phase = (since.elapsed().as_secs_f32() / WORK_SWEEP_SECS).fract();
        let glow = width * 0.45;
        let center = left - glow / 2. + phase * (width + glow);

        let gl_state = self.render_state.as_ref().unwrap();
        let layer = gl_state.layer_for_zindex(10)?;
        let mut layers = layer.quad_allocator();
        for y in working {
            if !motion {
                self.filled_rectangle(&mut layers, 0, euclid::rect(left, y, width, thick), tint(0.7))?;
                continue;
            }
            self.filled_rectangle(&mut layers, 0, euclid::rect(left, y, width, thick), tint(0.18))?;
            const SLICES: usize = 28;
            let slice = glow / SLICES as f32;
            for i in 0..SLICES {
                let x = center - glow / 2. + i as f32 * slice;
                let (x0, x1) = (x.max(left), (x + slice).min(left + width));
                if x1 <= x0 {
                    continue;
                }
                // Bright in the middle, fading to both sides.
                let t = (i as f32 + 0.5) / SLICES as f32;
                let a = (std::f32::consts::PI * t).sin().powi(2);
                self.filled_rectangle(
                    &mut layers,
                    0,
                    euclid::rect(x0, y, x1 - x0, thick),
                    tint(a * 0.95),
                )?;
            }
        }
        Ok(motion)
    }

    /// The button in the top bar that hides or shows the tab list: a small
    /// window outline with its left pane filled while the list is shown. It sits
    /// at the right edge of the list, or after the window buttons when hidden.
    pub fn paint_side_tab_toggle(&mut self) -> anyhow::Result<()> {
        self.top_button_items.retain(|i| i.item_type != UIItemType::SideTabToggle);
        if !self.side_panel_configured() || !self.show_tab_bar || self.config.tab_bar_at_bottom {
            return Ok(());
        }
        let scale = self.dimensions.dpi as f32 / 72.;
        let border = self.get_os_border();
        let bar_h = self.tab_bar_pixel_height().unwrap_or(0.);
        let (w, h) = ((17. * scale).round(), (13. * scale).round());
        let shown = self.side_tab_bar_enabled();
        let left = border.left.get() as f32;
        let x = if shown {
            left + self.side_tab_bar_width_px() - w - (14. * scale).round()
        } else if cfg!(target_os = "macos") {
            // Clear of the red, yellow and green buttons.
            left + (80. * scale).round()
        } else {
            left + (14. * scale).round()
        };
        let y = border.top.get() as f32 + ((bar_h - h) / 2.).round();

        // A larger, invisible hit area around the drawing.
        let pad = (6. * scale).round();
        let hit = euclid::rect(x - pad, y - pad, w + 2. * pad, h + 2. * pad);
        let hovered = matches!(
            self.last_ui_item.as_ref().map(|i| &i.item_type),
            Some(UIItemType::SideTabToggle)
        );
        let fg: LinearRgba = self.config.window_frame.active_titlebar_fg.to_linear();
        let ink = fg.mul_alpha(if hovered { 0.95 } else { 0.55 });

        let gl_state = self.render_state.as_ref().unwrap();
        let layer = gl_state.layer_for_zindex(10)?;
        let mut layers = layer.quad_allocator();
        if hovered {
            self.filled_rectangle(&mut layers, 0, hit, fg.mul_alpha(0.1))?;
        }
        let line = (1.2 * scale).round().max(1.);
        // Outline.
        for rect in [
            euclid::rect(x, y, w, line),
            euclid::rect(x, y + h - line, w, line),
            euclid::rect(x, y, line, h),
            euclid::rect(x + w - line, y, line, h),
        ] {
            self.filled_rectangle(&mut layers, 0, rect, ink)?;
        }
        // The left pane: filled while the list is shown, a divider when hidden.
        let pane_w = (5. * scale).round();
        if shown {
            self.filled_rectangle(
                &mut layers,
                0,
                euclid::rect(x + line, y + line, pane_w, h - 2. * line),
                ink,
            )?;
        } else {
            self.filled_rectangle(&mut layers, 0, euclid::rect(x + pane_w, y, line, h), ink)?;
        }
        drop(layers);
        self.top_button_items.push(UIItem {
            x: hit.min_x().max(0.) as usize,
            y: hit.min_y().max(0.) as usize,
            width: hit.width() as usize,
            height: hit.height() as usize,
            item_type: UIItemType::SideTabToggle,
        });
        Ok(())
    }

    /// Draws the open menu; returns how far its entrance has come (1 = done).
    fn paint_side_tab_menu(&mut self, motion: bool) -> anyhow::Result<f32> {
        let Some(modal) = self.side_tab_menu() else {
            self.side_anim.menu = None;
            return Ok(1.);
        };
        let Some(menu) = modal.downcast_ref::<SideTabMenu>() else {
            return Ok(1.);
        };
        let since = *self.side_anim.menu.get_or_insert_with(std::time::Instant::now);
        let t = crate::termwindow::sideanim::progress(since, crate::termwindow::sideanim::POP_IN);
        let font = self.fonts.title_font()?;
        let metrics = RenderMetrics::with_font_metrics(&font.metrics());
        let fg: LinearRgba = self.config.window_frame.active_titlebar_fg.to_linear();
        let base: LinearRgba = self.config.window_frame.active_titlebar_bg.to_linear();
        let lift = |k: f32| {
            LinearRgba::with_components(
                base.0 + (1. - base.0) * k,
                base.1 + (1. - base.1) * k,
                base.2 + (1. - base.2) * k,
                1.,
            )
        };
        let menu_bg = lift(0.022);
        let item_hover = lift(0.07);
        let danger = LinearRgba::with_components(0.93, 0.33, 0.36, 1.);
        let rule = LinearRgba::with_components(fg.0, fg.1, fg.2, 0.1);

        let mut children = vec![];
        for (i, action) in menu.items.iter().enumerate() {
            let text_color = if action.is_destructive() { danger } else { fg };
            let selected = menu.selected() == Some(i);
            let row_bg = if selected { item_hover } else { menu_bg };
            children.push(
                Element::new(
                    &font,
                    ElementContent::Text(format!("{}   {}", action.glyph(), action.label())),
                )
                .display(DisplayType::Block)
                .item_type(UIItemType::SideTabMenuItem(i))
                .min_width(Some(Dimension::Cells(24.)))
                .margin(BoxDimension {
                    left: Dimension::Cells(0.),
                    right: Dimension::Cells(0.),
                    top: Dimension::Pixels(if action.starts_group() && i > 0 { 7. } else { 0. }),
                    bottom: Dimension::Cells(0.),
                })
                .border(BoxDimension {
                    left: Dimension::Pixels(0.),
                    right: Dimension::Pixels(0.),
                    top: Dimension::Pixels(if action.starts_group() && i > 0 { 1. } else { 0. }),
                    bottom: Dimension::Pixels(0.),
                })
                .padding(BoxDimension {
                    left: Dimension::Cells(0.7),
                    right: Dimension::Cells(0.7),
                    top: Dimension::Cells(0.32),
                    bottom: Dimension::Cells(0.32),
                })
                .colors(ElementColors {
                    border: BorderColor {
                        left: row_bg,
                        right: row_bg,
                        top: rule,
                        bottom: row_bg,
                    },
                    bg: row_bg.into(),
                    text: text_color.mul_alpha(if selected { 1. } else { 0.9 }).into(),
                })
                .hover_colors(Some(ElementColors {
                    border: BorderColor {
                        left: item_hover,
                        right: item_hover,
                        top: rule,
                        bottom: item_hover,
                    },
                    bg: item_hover.into(),
                    text: text_color.into(),
                })),
            );
        }
        let card = Element::new(&font, ElementContent::Children(children))
            .display(DisplayType::Block)
            .padding(BoxDimension {
                left: Dimension::Cells(0.25),
                right: Dimension::Cells(0.25),
                top: Dimension::Cells(0.3),
                bottom: Dimension::Cells(0.3),
            })
            .colors(ElementColors {
                border: BorderColor::new(menu_bg),
                bg: menu_bg.into(),
                text: fg.into(),
            });

        let win_w = self.dimensions.pixel_width as f32;
        let win_h = self.dimensions.pixel_height as f32;
        let mut computed = self.compute_element(
            &LayoutContext {
                height: DimensionContext {
                    dpi: self.dimensions.dpi as f32,
                    pixel_max: win_h,
                    pixel_cell: metrics.cell_size.height as f32,
                },
                width: DimensionContext {
                    dpi: self.dimensions.dpi as f32,
                    pixel_max: win_w,
                    pixel_cell: metrics.cell_size.width as f32,
                },
                bounds: euclid::rect(0., 0., win_w, win_h),
                metrics: &metrics,
                gl_state: self.render_state.as_ref().unwrap(),
                zindex: 40,
            },
            &card,
        )?;
        let (w, h) = (computed.bounds.width(), computed.bounds.height());
        let x = (menu.x + 2.).min(win_w - w - 6.).max(4.);
        let y = (menu.y + 2.).min(win_h - h - 6.).max(4.);
        // Hit-testing uses the resting place; only the drawing slides in.
        computed.translate(euclid::vec2(x, y));
        let mut items = computed.ui_items();
        if t < 1. {
            let lift = if motion { -5. * (1. - t) } else { 0. };
            computed.translate(euclid::vec2(0., lift));
            crate::termwindow::sideanim::fade(&mut computed, t);
        }
        let gl_state = self.render_state.as_ref().unwrap();
        self.render_element(&computed, gl_state, None)?;
        self.ui_items.append(&mut items);
        Ok(t)
    }

    /// Draws the quick icon grid when it is open. It appears at once: it is a
    /// small, frequent action, so it skips the entrance animation.
    fn paint_side_tab_icon_picker(&mut self) -> anyhow::Result<()> {
        let Some(modal) = self.side_tab_icon_picker() else {
            return Ok(());
        };
        let Some(picker) = modal.downcast_ref::<SideTabIconPicker>() else {
            return Ok(());
        };
        use crate::termwindow::sideicon::{choice, icons, COLUMNS};
        let mono = picker.mono();
        let set = icons(mono);
        let font = self.fonts.title_font()?;
        let metrics = RenderMetrics::with_font_metrics(&font.metrics());
        let fg: LinearRgba = self.config.window_frame.active_titlebar_fg.to_linear();
        let base: LinearRgba = self.config.window_frame.active_titlebar_bg.to_linear();
        let lift = |k: f32| {
            LinearRgba::with_components(
                base.0 + (1. - base.0) * k,
                base.1 + (1. - base.1) * k,
                base.2 + (1. - base.2) * k,
                1.,
            )
        };
        let card_bg = lift(0.03);
        let hover_bg = lift(0.1);
        let picked_bg = lift(0.16);
        let rule = LinearRgba::with_components(fg.0, fg.1, fg.2, 0.1);
        let cell = |i: usize, text: String, wide: bool| {
            let selected = picker.selected() == Some(i);
            let current = match choice(i, mono) {
                Some(IconChoice::Icon(icon)) => icon == picker.current,
                Some(IconChoice::Mode(m)) => m == mono,
                _ => false,
            };
            let bg = if selected {
                hover_bg
            } else if current {
                picked_bg
            } else {
                card_bg
            };
            // Single-color glyphs are half as wide as emoji: more room keeps the grid even.
            let pad = if wide {
                0.8
            } else if mono {
                0.85
            } else {
                0.45
            };
            Element::new(&font, ElementContent::Text(text))
                .item_type(UIItemType::SideTabIconChoice(i))
                .padding(BoxDimension {
                    left: Dimension::Cells(pad),
                    right: Dimension::Cells(pad),
                    top: Dimension::Cells(0.35),
                    bottom: Dimension::Cells(0.35),
                })
                .colors(ElementColors {
                    border: BorderColor::new(bg),
                    bg: bg.into(),
                    text: fg.mul_alpha(if wide { 0.8 } else { 1. }).into(),
                })
                .hover_colors(Some(ElementColors {
                    border: BorderColor::new(hover_bg),
                    bg: hover_bg.into(),
                    text: fg.into(),
                }))
        };
        // The set switch on top: colored emoji, or glyphs in the text color.
        let mut rows = vec![Element::new(
            &font,
            ElementContent::Children(vec![
                cell(set.len() + 2, crate::i18n::t("Renkli", "Color").to_string(), true),
                cell(set.len() + 3, crate::i18n::t("Tek renk", "Mono").to_string(), true),
            ]),
        )
        .display(DisplayType::Block)
        .margin(BoxDimension {
            left: Dimension::Cells(0.),
            right: Dimension::Cells(0.),
            top: Dimension::Cells(0.),
            bottom: Dimension::Pixels(6.),
        })];
        for (r, chunk) in set.chunks(COLUMNS).enumerate() {
            let cells = chunk
                .iter()
                .enumerate()
                .map(|(c, icon)| cell(r * COLUMNS + c, icon.to_string(), false))
                .collect();
            rows.push(Element::new(&font, ElementContent::Children(cells)).display(DisplayType::Block));
        }
        rows.push(
            Element::new(
                &font,
                ElementContent::Children(vec![
                    cell(set.len(), format!("\u{f00d}  {}", crate::i18n::t("Kaldır", "Remove")), true),
                    cell(set.len() + 1, format!("\u{f141}  {}", crate::i18n::t("Daha fazla…", "More…")), true),
                ]),
            )
            .display(DisplayType::Block)
            .margin(BoxDimension {
                left: Dimension::Cells(0.),
                right: Dimension::Cells(0.),
                top: Dimension::Pixels(6.),
                bottom: Dimension::Cells(0.),
            })
            .padding(BoxDimension {
                left: Dimension::Cells(0.),
                right: Dimension::Cells(0.),
                top: Dimension::Pixels(6.),
                bottom: Dimension::Cells(0.),
            })
            .border(BoxDimension {
                left: Dimension::Pixels(0.),
                right: Dimension::Pixels(0.),
                top: Dimension::Pixels(1.),
                bottom: Dimension::Pixels(0.),
            })
            .colors(ElementColors {
                border: BorderColor {
                    left: card_bg,
                    right: card_bg,
                    top: rule,
                    bottom: card_bg,
                },
                bg: card_bg.into(),
                text: fg.into(),
            }),
        );
        let card = Element::new(&font, ElementContent::Children(rows))
            .display(DisplayType::Block)
            .padding(BoxDimension {
                left: Dimension::Cells(0.4),
                right: Dimension::Cells(0.4),
                top: Dimension::Cells(0.4),
                bottom: Dimension::Cells(0.4),
            })
            .colors(ElementColors {
                border: BorderColor::new(card_bg),
                bg: card_bg.into(),
                text: fg.into(),
            });

        let win_w = self.dimensions.pixel_width as f32;
        let win_h = self.dimensions.pixel_height as f32;
        let mut computed = self.compute_element(
            &LayoutContext {
                height: DimensionContext {
                    dpi: self.dimensions.dpi as f32,
                    pixel_max: win_h,
                    pixel_cell: metrics.cell_size.height as f32,
                },
                width: DimensionContext {
                    dpi: self.dimensions.dpi as f32,
                    pixel_max: win_w,
                    pixel_cell: metrics.cell_size.width as f32,
                },
                bounds: euclid::rect(0., 0., win_w, win_h),
                metrics: &metrics,
                gl_state: self.render_state.as_ref().unwrap(),
                zindex: 40,
            },
            &card,
        )?;
        let (w, h) = (computed.bounds.width(), computed.bounds.height());
        let x = picker.x.min(win_w - w - 6.).max(4.);
        // Under the row when it fits, otherwise above the bottom edge.
        let y = picker.y.min(win_h - h - 6.).max(4.);
        computed.translate(euclid::vec2(x, y));
        let mut items = computed.ui_items();
        let gl_state = self.render_state.as_ref().unwrap();
        self.render_element(&computed, gl_state, None)?;
        self.ui_items.append(&mut items);
        Ok(())
    }

    /// Draws the color card when it is open: swatches, fill steps, remove.
    fn paint_side_tab_color_picker(&mut self) -> anyhow::Result<()> {
        let Some(modal) = self.side_tab_color_picker() else {
            return Ok(());
        };
        let Some(picker) = modal.downcast_ref::<SideTabColorPicker>() else {
            return Ok(());
        };
        use crate::termwindow::sidecolor::{COLORS, FILLS};
        let font = self.fonts.title_font()?;
        let metrics = RenderMetrics::with_font_metrics(&font.metrics());
        let fg: LinearRgba = self.config.window_frame.active_titlebar_fg.to_linear();
        let base: LinearRgba = self.config.window_frame.active_titlebar_bg.to_linear();
        let lift = |k: f32| {
            LinearRgba::with_components(
                base.0 + (1. - base.0) * k,
                base.1 + (1. - base.1) * k,
                base.2 + (1. - base.2) * k,
                1.,
            )
        };
        let card_bg = lift(0.03);
        let hover_bg = lift(0.1);
        let rule = LinearRgba::with_components(fg.0, fg.1, fg.2, 0.1);
        let white = LinearRgba::with_components(1., 1., 1., 1.);
        let pad = |l: f32, r: f32, t: f32, b: f32| BoxDimension {
            left: Dimension::Cells(l),
            right: Dimension::Cells(r),
            top: Dimension::Cells(t),
            bottom: Dimension::Cells(b),
        };
        let label = |text: &str| {
            Element::new(&font, ElementContent::Text(text.to_string()))
                .display(DisplayType::Block)
                .padding(pad(0.3, 0., 0.2, 0.25))
                .colors(ElementColors {
                    border: BorderColor::default(),
                    bg: LinearRgba::TRANSPARENT.into(),
                    text: fg.mul_alpha(0.55).into(),
                })
        };

        // Swatches: the picked one carries a check mark; under the mouse, a light ring.
        let swatches = COLORS
            .iter()
            .enumerate()
            .map(|(i, (hex, _))| {
                let color = hex
                    .parse::<wezterm_term::color::SrgbaTuple>()
                    .map(|c| c.to_linear())
                    .unwrap_or(fg);
                let current = picker.is_current(i);
                let selected = picker.selected() == Some(i);
                let ring = if selected { fg.mul_alpha(0.8) } else { color };
                Element::new(&font, ElementContent::Text(if current { "✓".into() } else { " ".into() }))
                    .item_type(UIItemType::SideTabColorChoice(i))
                    .margin(BoxDimension {
                        left: Dimension::Pixels(2.),
                        right: Dimension::Pixels(2.),
                        top: Dimension::Pixels(0.),
                        bottom: Dimension::Pixels(0.),
                    })
                    .padding(pad(0.55, 0.55, 0.2, 0.2))
                    .border(BoxDimension::new(Dimension::Pixels(2.)))
                    .colors(ElementColors {
                        border: BorderColor::new(ring),
                        bg: color.into(),
                        text: white.into(),
                    })
                    .hover_colors(Some(ElementColors {
                        border: BorderColor::new(fg.mul_alpha(0.8)),
                        bg: color.into(),
                        text: white.into(),
                    }))
            })
            .collect();

        // Fill steps, each previewed in the picked color at that strength.
        let preview = picker
            .color()
            .and_then(|hex| hex.parse::<wezterm_term::color::SrgbaTuple>().ok())
            .map(|c| c.to_linear())
            .unwrap_or_else(|| {
                COLORS[0]
                    .0
                    .parse::<wezterm_term::color::SrgbaTuple>()
                    .map(|c| c.to_linear())
                    .unwrap_or(fg)
            });
        let steps = FILLS
            .iter()
            .enumerate()
            .map(|(k, f)| {
                let i = COLORS.len() + k;
                let a = f32::from(*f) / 100.;
                let tinted = LinearRgba::with_components(preview.0, preview.1, preview.2, a);
                let current = picker.is_current(i);
                let selected = picker.selected() == Some(i);
                let ring = if current || selected { fg.mul_alpha(0.85) } else { rule };
                Element::new(&font, ElementContent::Text(format!("%{f}")))
                    .item_type(UIItemType::SideTabColorChoice(i))
                    .margin(BoxDimension {
                        left: Dimension::Pixels(2.),
                        right: Dimension::Pixels(2.),
                        top: Dimension::Pixels(0.),
                        bottom: Dimension::Pixels(0.),
                    })
                    .padding(pad(0.55, 0.55, 0.25, 0.25))
                    .border(BoxDimension::new(Dimension::Pixels(if current { 2. } else { 1. })))
                    .colors(ElementColors {
                        border: BorderColor::new(ring),
                        bg: tinted.into(),
                        text: (if a >= 0.5 { white } else { fg }).into(),
                    })
                    .hover_colors(Some(ElementColors {
                        border: BorderColor::new(fg.mul_alpha(0.85)),
                        bg: tinted.into(),
                        text: (if a >= 0.5 { white } else { fg }).into(),
                    }))
            })
            .collect();

        let remove_i = COLORS.len() + FILLS.len();
        let remove_bg = if picker.selected() == Some(remove_i) { hover_bg } else { card_bg };
        let remove = Element::new(&font, ElementContent::Text(format!("\u{f00d}  {}", crate::i18n::t("Rengi kaldır", "Remove color"))))
            .item_type(UIItemType::SideTabColorChoice(remove_i))
            .padding(pad(0.6, 0.6, 0.3, 0.3))
            .colors(ElementColors {
                border: BorderColor::new(remove_bg),
                bg: remove_bg.into(),
                text: fg.mul_alpha(0.8).into(),
            })
            .hover_colors(Some(ElementColors {
                border: BorderColor::new(hover_bg),
                bg: hover_bg.into(),
                text: fg.into(),
            }));

        let default_i = remove_i + 1;
        let default_bg = if picker.selected() == Some(default_i) { hover_bg } else { card_bg };
        let make_default = Element::new(
            &font,
            ElementContent::Text(format!("\u{f067}  {}", crate::i18n::t("Yeni sekmelerde bu renk", "Use for new tabs"))),
        )
        .item_type(UIItemType::SideTabColorChoice(default_i))
        .margin(BoxDimension {
            left: Dimension::Pixels(4.),
            right: Dimension::Pixels(0.),
            top: Dimension::Pixels(0.),
            bottom: Dimension::Pixels(0.),
        })
        .padding(pad(0.6, 0.6, 0.3, 0.3))
        .colors(ElementColors {
            border: BorderColor::new(default_bg),
            bg: default_bg.into(),
            text: fg.mul_alpha(0.8).into(),
        })
        .hover_colors(Some(ElementColors {
            border: BorderColor::new(hover_bg),
            bg: hover_bg.into(),
            text: fg.into(),
        }));

        let rows = vec![
            label(crate::i18n::t("Renk", "Color")),
            Element::new(&font, ElementContent::Children(swatches)).display(DisplayType::Block),
            label(crate::i18n::t("Doluluk", "Fill")),
            Element::new(&font, ElementContent::Children(steps)).display(DisplayType::Block),
            Element::new(&font, ElementContent::Children(vec![remove, make_default]))
                .display(DisplayType::Block)
                .margin(BoxDimension {
                    left: Dimension::Cells(0.),
                    right: Dimension::Cells(0.),
                    top: Dimension::Pixels(8.),
                    bottom: Dimension::Cells(0.),
                })
                .padding(BoxDimension {
                    left: Dimension::Cells(0.),
                    right: Dimension::Cells(0.),
                    top: Dimension::Pixels(6.),
                    bottom: Dimension::Cells(0.),
                })
                .border(BoxDimension {
                    left: Dimension::Pixels(0.),
                    right: Dimension::Pixels(0.),
                    top: Dimension::Pixels(1.),
                    bottom: Dimension::Pixels(0.),
                })
                .colors(ElementColors {
                    border: BorderColor {
                        left: card_bg,
                        right: card_bg,
                        top: rule,
                        bottom: card_bg,
                    },
                    bg: card_bg.into(),
                    text: fg.into(),
                }),
        ];
        let card = Element::new(&font, ElementContent::Children(rows))
            .display(DisplayType::Block)
            .padding(pad(0.5, 0.5, 0.4, 0.5))
            .colors(ElementColors {
                border: BorderColor::new(card_bg),
                bg: card_bg.into(),
                text: fg.into(),
            });

        let win_w = self.dimensions.pixel_width as f32;
        let win_h = self.dimensions.pixel_height as f32;
        let mut computed = self.compute_element(
            &LayoutContext {
                height: DimensionContext {
                    dpi: self.dimensions.dpi as f32,
                    pixel_max: win_h,
                    pixel_cell: metrics.cell_size.height as f32,
                },
                width: DimensionContext {
                    dpi: self.dimensions.dpi as f32,
                    pixel_max: win_w,
                    pixel_cell: metrics.cell_size.width as f32,
                },
                bounds: euclid::rect(0., 0., win_w, win_h),
                metrics: &metrics,
                gl_state: self.render_state.as_ref().unwrap(),
                zindex: 40,
            },
            &card,
        )?;
        let (w, h) = (computed.bounds.width(), computed.bounds.height());
        let x = picker.x.min(win_w - w - 6.).max(4.);
        let y = picker.y.min(win_h - h - 6.).max(4.);
        computed.translate(euclid::vec2(x, y));
        let mut items = computed.ui_items();
        let gl_state = self.render_state.as_ref().unwrap();
        self.render_element(&computed, gl_state, None)?;
        self.ui_items.append(&mut items);
        Ok(())
    }

    /// The card shown next to a row after the mouse rests on it: name,
    /// description, folder and how long the tab has gone unused.
    fn paint_side_tab_card(
        &mut self,
        tab_idx: usize,
        row_y: f32,
        row_h: f32,
        t: f32,
        motion: bool,
    ) -> anyhow::Result<()> {
        let Some(entry) = self.side_tabs.iter().find(|t| t.tab_idx == tab_idx).cloned() else {
            return Ok(());
        };
        let font = self.fonts.title_font()?;
        let metrics = RenderMetrics::with_font_metrics(&font.metrics());
        let area = self.side_list_area();
        let fg: LinearRgba = self.config.window_frame.active_titlebar_fg.to_linear();
        let base: LinearRgba = self.config.window_frame.active_titlebar_bg.to_linear();
        let card_bg = LinearRgba::with_components(
            base.0 + (1. - base.0) * 0.018,
            base.1 + (1. - base.1) * 0.018,
            base.2 + (1. - base.2) * 0.018,
            1.,
        );

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let used = self
            .side_tab_last_used
            .get(&entry.tab_id)
            .copied()
            .or(entry.saved_last_used);
        let age = crate::tabbar::side_tab_age_text(entry.active, used, now);

        let line = |text: String, color: LinearRgba, top: f32| {
            Element::new(&font, ElementContent::Text(text))
                .display(DisplayType::Block)
                .margin(BoxDimension {
                    left: Dimension::Cells(0.),
                    right: Dimension::Cells(0.),
                    top: Dimension::Cells(top),
                    bottom: Dimension::Cells(0.),
                })
                .colors(ElementColors {
                    border: BorderColor::default(),
                    bg: LinearRgba::TRANSPARENT.into(),
                    text: color.into(),
                })
        };
        let wrap = 38;
        let heading = if entry.icon.is_empty() {
            entry.plain_title.clone()
        } else {
            format!("{}  {}", entry.icon, entry.plain_title)
        };
        let mut lines = vec![line(heading, fg, 0.)];
        for (i, part) in wrap_words(&entry.description, wrap).into_iter().take(4).enumerate() {
            lines.push(line(part, fg.mul_alpha(0.82), if i == 0 { 0.35 } else { 0. }));
        }
        if let Some(folder) = &entry.folder {
            let home = config::HOME_DIR.to_string_lossy().into_owned();
            let shown = match folder.strip_prefix(&home) {
                Some(rest) => format!("~{rest}"),
                None => folder.clone(),
            };
            let shown: String = if shown.chars().count() > wrap + 4 {
                let tail: String = shown.chars().rev().take(wrap + 1).collect::<Vec<_>>().into_iter().rev().collect();
                format!("…{tail}")
            } else {
                shown
            };
            lines.push(line(format!("{FOLDER_GLYPH}  {shown}"), fg.mul_alpha(0.55), 0.5));
        }
        let age_color = if entry.active {
            LinearRgba::with_components(0.25, 0.75, 0.45, 1.)
        } else {
            fg.mul_alpha(0.55)
        };
        lines.push(line(format!("\u{f017}  {age}"), age_color, 0.15));

        let card = Element::new(&font, ElementContent::Children(lines))
            .display(DisplayType::Block)
            .padding(BoxDimension {
                left: Dimension::Cells(0.9),
                right: Dimension::Cells(0.9),
                top: Dimension::Cells(0.6),
                bottom: Dimension::Cells(0.6),
            })
            .colors(ElementColors {
                border: BorderColor::new(card_bg),
                bg: card_bg.into(),
                text: fg.into(),
            });

        let win_w = self.dimensions.pixel_width as f32;
        let win_h = self.dimensions.pixel_height as f32;
        let x = area.max_x() + 6.;
        let mut computed = self.compute_element(
            &LayoutContext {
                height: DimensionContext {
                    dpi: self.dimensions.dpi as f32,
                    pixel_max: win_h,
                    pixel_cell: metrics.cell_size.height as f32,
                },
                width: DimensionContext {
                    dpi: self.dimensions.dpi as f32,
                    pixel_max: (win_w - x).max(1.),
                    pixel_cell: metrics.cell_size.width as f32,
                },
                bounds: euclid::rect(0., 0., (win_w - x).max(1.), win_h),
                metrics: &metrics,
                gl_state: self.render_state.as_ref().unwrap(),
                zindex: 30,
            },
            &card,
        )?;
        let card_h = computed.bounds.height();
        // Line the card up with the row, but keep it inside the window.
        let y = (row_y + row_h / 2. - card_h / 2.)
            .min(win_h - card_h - 8.)
            .max(area.min_y() + 4.);
        // Slides in from the list it belongs to.
        let slide = if motion { -6. * (1. - t) } else { 0. };
        computed.translate(euclid::vec2(x + slide, y));
        crate::termwindow::sideanim::fade(&mut computed, t);
        let gl_state = self.render_state.as_ref().unwrap();
        self.render_element(&computed, gl_state, None)?;
        Ok(())
    }
}

/// Splits text into lines of at most `width` characters, at spaces.
fn wrap_words(text: &str, width: usize) -> Vec<String> {
    let mut lines = vec![];
    let mut current = String::new();
    for word in text.split_whitespace() {
        if !current.is_empty() && current.chars().count() + 1 + word.chars().count() > width {
            lines.push(std::mem::take(&mut current));
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(word);
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::wrap_words;

    #[test]
    fn wraps_at_spaces() {
        assert_eq!(wrap_words("bir iki üç dört", 7), vec!["bir iki", "üç dört"]);
        assert!(wrap_words("   ", 10).is_empty());
    }
}
