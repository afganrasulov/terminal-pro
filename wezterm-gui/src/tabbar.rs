use crate::termwindow::{PaneInformation, TabInformation, UIItem, UIItemType};
use config::{ConfigHandle, TabBarColors};
use finl_unicode::grapheme_clusters::Graphemes;
use mlua::FromLua;
use std::sync::LazyLock;
use std::time::{Duration, Instant};
use termwiz::cell::{unicode_column_width, Cell, CellAttributes};
use termwiz::color::{AnsiColor, ColorSpec};
use termwiz::escape::csi::Sgr;
use termwiz::escape::parser::Parser;
use termwiz::escape::{Action, ControlCode, CSI};
use termwiz::surface::SEQ_ZERO;
use termwiz_funcs::{format_as_escapes, FormatColor, FormatItem};
use wezterm_term::color::SrgbaTuple;
use wezterm_term::{Line, Progress};
use window::{IntegratedTitleButton, IntegratedTitleButtonAlignment, IntegratedTitleButtonStyle};

#[derive(Clone, Debug, PartialEq)]
pub struct TabBarState {
    line: Line,
    items: Vec<TabEntry>,
    /// When a tab shows the built-in indeterminate progress spinner, the instant
    /// at which the tab bar should be rebuilt to advance to the next frame;
    /// None when no spinner is visible.
    next_progress_frame_due: Option<Instant>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabBarItem {
    None,
    LeftStatus,
    RightStatus,
    Tab { tab_idx: usize, active: bool },
    NewTabButton,
    WindowButton(IntegratedTitleButton),
}

#[derive(Clone, Debug, PartialEq)]
pub struct TabEntry {
    pub item: TabBarItem,
    pub title: Line,
    x: usize,
    width: usize,
}

#[derive(Clone, Debug)]
struct TitleText {
    items: Vec<FormatItem>,
    len: usize,
    /// True when the built-in title path rendered an indeterminate spinner
    /// frame. A custom format-tab-title callback always leaves this false.
    has_indeterminate: bool,
}

fn call_format_tab_title(
    tab: &TabInformation,
    tab_info: &[TabInformation],
    pane_info: &[PaneInformation],
    config: &ConfigHandle,
    hover: bool,
    tab_max_width: usize,
) -> Option<TitleText> {
    match config::run_immediate_with_lua_config(|lua| {
        if let Some(lua) = lua {
            let tabs = lua.create_sequence_from(tab_info.iter().cloned())?;
            let panes = lua.create_sequence_from(pane_info.iter().cloned())?;

            let v = config::lua::emit_sync_callback(
                &*lua,
                (
                    "format-tab-title".to_string(),
                    (
                        tab.clone(),
                        tabs,
                        panes,
                        (**config).clone(),
                        hover,
                        tab_max_width,
                    ),
                ),
            )?;
            match &v {
                mlua::Value::Nil => Ok(None),
                mlua::Value::Table(_) => {
                    let items = <Vec<FormatItem>>::from_lua(v, &*lua)?;

                    let esc = format_as_escapes(items.clone())?;
                    let line = parse_status_text(&esc, CellAttributes::default());

                    Ok(Some(TitleText {
                        items,
                        len: line.len(),
                        has_indeterminate: false,
                    }))
                }
                _ => {
                    let s = String::from_lua(v, &*lua)?;
                    let line = parse_status_text(&s, CellAttributes::default());
                    Ok(Some(TitleText {
                        len: line.len(),
                        items: vec![FormatItem::Text(s)],
                        has_indeterminate: false,
                    }))
                }
            }
        } else {
            Ok(None)
        }
    }) {
        Ok(s) => s,
        Err(err) => {
            log::warn!("format-tab-title: {}", err);
            None
        }
    }
}

/// pct is a percentage in the range 0-100.
/// We want to map it to one of the nerdfonts:
///
/// * `md-checkbox_blank_circle_outline` (0xf0130) for an empty circle
/// * `md_circle_slice_1..=7` (0xf0a9e ..= 0xf0aa4) for a partly filled
///   circle
/// * `md_circle_slice_8` (0xf0aa5) for a filled circle
///
/// We use an empty circle for values close to 0%, a filled circle for values
/// close to 100%, and a partly filled circle for the rest (roughly evenly
/// distributed).
fn pct_to_glyph(pct: u8) -> char {
    match pct {
        0..=5 => '\u{f0130}',    // empty circle
        6..=18 => '\u{f0a9e}',   // centered at 12 (slightly smaller than 12.5)
        19..=31 => '\u{f0a9f}',  // centered at 25
        32..=43 => '\u{f0aa0}',  // centered at 37.5
        44..=56 => '\u{f0aa1}',  // half-filled circle, centered at 50
        57..=68 => '\u{f0aa2}',  // centered at 62.5
        69..=81 => '\u{f0aa3}',  // centered at 75
        82..=94 => '\u{f0aa4}',  // centered at 88 (slightly larger than 87.5)
        95..=100 => '\u{f0aa5}', // filled circle
        // Any other value is mapped to a filled circle.
        _ => '\u{f0aa5}',
    }
}

/// How long each indeterminate progress spinner frame is shown before the next
/// is due.
const INDETERMINATE_SPINNER_INTERVAL: Duration = Duration::from_millis(100);

/// Reference instant for the indeterminate spinner. The displayed frame and its
/// next-due time are both derived from the elapsed time since this instant, so
/// they stay in step no matter when a repaint happens to rebuild the tab bar.
static SPINNER_EPOCH: LazyLock<Instant> = LazyLock::new(Instant::now);

/// Renders `value` as a braille cell whose lit dots count up in the cell's
/// reading order, down the left column then down the right column. Stepping
/// `value` through 0..=255 reproduces the `dots8Bit` animation of
/// https://github.com/sindresorhus/cli-spinners without a lookup table.
fn braille_counter(value: u8) -> char {
    // Unicode braille dot bit values in reading order: dots 1, 2, 3, 7 fill the
    // left column and dots 4, 5, 6, 8 the right column.
    const DOTS: [u32; 8] = [0x01, 0x02, 0x04, 0x40, 0x08, 0x10, 0x20, 0x80];
    let mut pattern = 0u32;
    for (bit, dot) in DOTS.iter().enumerate() {
        if value & (1 << bit) != 0 {
            pattern |= dot;
        }
    }
    char::from_u32(0x2800 + pattern).expect("braille pattern is a valid codepoint")
}

/// Returns the spinner glyph to show for the current moment, advancing one
/// frame per INDETERMINATE_SPINNER_INTERVAL. `seed` offsets the starting frame
/// so that tabs busy at the same time do not animate in lock step.
fn indeterminate_spinner_glyph(seed: u64) -> char {
    let elapsed = SPINNER_EPOCH.elapsed().as_millis() as u64;
    let interval = INDETERMINATE_SPINNER_INTERVAL.as_millis() as u64;
    // braille_counter wraps at 256, matching the animation's frame count.
    braille_counter((elapsed / interval + seed) as u8)
}

/// Returns the instant at which the spinner next advances a frame, snapped to
/// the frame grid measured from SPINNER_EPOCH. Because the result falls on a
/// grid boundary rather than a fixed offset from now, repeated rebuilds within
/// one frame all return the same instant and the animation advances steadily
/// even when unrelated repaints rebuild the tab bar in between.
fn next_spinner_frame_due() -> Instant {
    let interval = INDETERMINATE_SPINNER_INTERVAL.as_nanos();
    let elapsed = SPINNER_EPOCH.elapsed().as_nanos();
    let next_frame = elapsed / interval + 1;
    *SPINNER_EPOCH + Duration::from_nanos((next_frame * interval) as u64)
}

/// Scrambles a tab id into a spinner phase offset. Tab ids are usually handed
/// out sequentially, which would leave adjacent tabs only one frame apart; the
/// splitmix64 finalizer avalanches the low bits so their spinners spread across
/// the animation instead.
fn spinner_phase(tab_id: usize) -> u64 {
    let mut z = tab_id as u64;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
    z ^ (z >> 31)
}

fn compute_tab_title(
    tab: &TabInformation,
    tab_info: &[TabInformation],
    pane_info: &[PaneInformation],
    config: &ConfigHandle,
    hover: bool,
    tab_max_width: usize,
) -> TitleText {
    let title = call_format_tab_title(tab, tab_info, pane_info, config, hover, tab_max_width);

    match title {
        Some(title) => title,
        None => {
            let mut items = vec![];
            let mut len = 0;
            let mut has_indeterminate = false;

            if let Some(pane) = &tab.active_pane {
                let mut title = if tab.tab_title.is_empty() {
                    pane.title.clone()
                } else {
                    tab.tab_title.clone()
                };

                let classic_spacing = if config.use_fancy_tab_bar { "" } else { " " };
                if config.show_tab_index_in_tab_bar {
                    let index = format!(
                        "{classic_spacing}{}: ",
                        tab.tab_index
                            + if config.tab_and_split_indices_are_zero_based {
                                0
                            } else {
                                1
                            }
                    );
                    len += unicode_column_width(&index, None);
                    items.push(FormatItem::Text(index));

                    title = format!("{}{classic_spacing}", title);
                }

                match pane.progress {
                    Progress::None => {}
                    Progress::Percentage(pct) | Progress::Error(pct) => {
                        let graphic = format!("{} ", pct_to_glyph(pct));
                        len += unicode_column_width(&graphic, None);
                        let color = if matches!(pane.progress, Progress::Percentage(_)) {
                            FormatItem::Foreground(FormatColor::AnsiColor(AnsiColor::Green))
                        } else {
                            FormatItem::Foreground(FormatColor::AnsiColor(AnsiColor::Red))
                        };
                        items.push(color);
                        items.push(FormatItem::Text(graphic));
                        items.push(FormatItem::Foreground(FormatColor::Default));
                    }
                    Progress::Indeterminate => {
                        has_indeterminate = true;
                        let graphic = format!(
                            "{} ",
                            indeterminate_spinner_glyph(spinner_phase(tab.tab_id))
                        );
                        len += unicode_column_width(&graphic, None);
                        items.push(FormatItem::Foreground(FormatColor::AnsiColor(
                            AnsiColor::Green,
                        )));
                        items.push(FormatItem::Text(graphic));
                        items.push(FormatItem::Foreground(FormatColor::Default));
                    }
                }

                // We have a preferred soft minimum on tab width to make it
                // easier to click on tab titles, but we'll still go below
                // this if there are too many tabs to fit the window at
                // this width.
                if !config.use_fancy_tab_bar {
                    while len + unicode_column_width(&title, None) < 5 {
                        title.push(' ');
                    }
                }

                len += unicode_column_width(&title, None);
                items.push(FormatItem::Text(title));
            } else {
                let title = " no pane ".to_string();
                len += unicode_column_width(&title, None);
                items.push(FormatItem::Text(title));
            };

            TitleText {
                len,
                items,
                has_indeterminate,
            }
        }
    }
}

fn is_tab_hover(mouse_x: Option<usize>, x: usize, tab_title_len: usize) -> bool {
    return mouse_x
        .map(|mouse_x| mouse_x >= x && mouse_x < x + tab_title_len)
        .unwrap_or(false);
}

impl TabBarState {
    pub fn default() -> Self {
        Self {
            line: Line::with_width(1, SEQ_ZERO),
            items: vec![TabEntry {
                item: TabBarItem::None,
                title: Line::from_text(" ", &CellAttributes::blank(), 1, None),
                x: 1,
                width: 1,
            }],
            next_progress_frame_due: None,
        }
    }

    pub fn line(&self) -> &Line {
        &self.line
    }

    pub fn items(&self) -> &[TabEntry] {
        &self.items
    }

    pub fn next_progress_frame_due(&self) -> Option<Instant> {
        self.next_progress_frame_due
    }

    fn integrated_title_buttons(
        mouse_x: Option<usize>,
        x: &mut usize,
        config: &ConfigHandle,
        items: &mut Vec<TabEntry>,
        line: &mut Line,
        colors: &TabBarColors,
    ) {
        let default_cell = if config.use_fancy_tab_bar {
            CellAttributes::default()
        } else {
            colors.new_tab().as_cell_attributes()
        };

        let default_cell_hover = if config.use_fancy_tab_bar {
            CellAttributes::default()
        } else {
            colors.new_tab_hover().as_cell_attributes()
        };

        let window_hide =
            parse_status_text(&config.tab_bar_style.window_hide, default_cell.clone());
        let window_hide_hover = parse_status_text(
            &config.tab_bar_style.window_hide_hover,
            default_cell_hover.clone(),
        );

        let window_maximize =
            parse_status_text(&config.tab_bar_style.window_maximize, default_cell.clone());
        let window_maximize_hover = parse_status_text(
            &config.tab_bar_style.window_maximize_hover,
            default_cell_hover.clone(),
        );

        let window_close =
            parse_status_text(&config.tab_bar_style.window_close, default_cell.clone());
        let window_close_hover = parse_status_text(
            &config.tab_bar_style.window_close_hover,
            default_cell_hover.clone(),
        );

        for button in &config.integrated_title_buttons {
            use IntegratedTitleButton as Button;
            let title = match button {
                Button::Hide => {
                    let hover = is_tab_hover(mouse_x, *x, window_hide_hover.len());

                    if hover {
                        &window_hide_hover
                    } else {
                        &window_hide
                    }
                }
                Button::Maximize => {
                    let hover = is_tab_hover(mouse_x, *x, window_maximize_hover.len());

                    if hover {
                        &window_maximize_hover
                    } else {
                        &window_maximize
                    }
                }
                Button::Close => {
                    let hover = is_tab_hover(mouse_x, *x, window_close_hover.len());

                    if hover {
                        &window_close_hover
                    } else {
                        &window_close
                    }
                }
            };

            line.append_line(title.to_owned(), SEQ_ZERO);

            let width = title.len();
            items.push(TabEntry {
                item: TabBarItem::WindowButton(*button),
                title: title.to_owned(),
                x: *x,
                width,
            });

            *x += width;
        }
    }

    /// Build a new tab bar from the current state
    /// mouse_x is some if the mouse is on the same row as the tab bar.
    /// title_width is the total number of cell columns in the window.
    /// window allows access to the tabs associated with the window.
    pub fn new(
        title_width: usize,
        mouse_x: Option<usize>,
        tab_info: &[TabInformation],
        pane_info: &[PaneInformation],
        colors: Option<&TabBarColors>,
        config: &ConfigHandle,
        left_status: &str,
        right_status: &str,
    ) -> Self {
        let colors = colors.cloned().unwrap_or_else(TabBarColors::default);

        let active_cell_attrs = colors.active_tab().as_cell_attributes();
        let inactive_hover_attrs = colors.inactive_tab_hover().as_cell_attributes();
        let inactive_cell_attrs = colors.inactive_tab().as_cell_attributes();
        let new_tab_hover_attrs = colors.new_tab_hover().as_cell_attributes();
        let new_tab_attrs = colors.new_tab().as_cell_attributes();

        let new_tab = parse_status_text(
            &config.tab_bar_style.new_tab,
            if config.use_fancy_tab_bar {
                CellAttributes::default()
            } else {
                new_tab_attrs.clone()
            },
        );
        let new_tab_hover = parse_status_text(
            &config.tab_bar_style.new_tab_hover,
            if config.use_fancy_tab_bar {
                CellAttributes::default()
            } else {
                new_tab_hover_attrs.clone()
            },
        );

        let use_integrated_title_buttons = config
            .window_decorations
            .contains(window::WindowDecorations::INTEGRATED_BUTTONS);

        // We ultimately want to produce a line looking like this:
        // ` | tab1-title x | tab2-title x |  +      . - X `
        // Where the `+` sign will spawn a new tab (or show a context
        // menu with tab creation options) and the other three chars
        // are symbols representing minimize, maximize and close.

        let mut active_tab_no = 0;

        let tab_titles: Vec<TitleText> = if config.show_tabs_in_tab_bar {
            tab_info
                .iter()
                .map(|tab| {
                    if tab.is_active {
                        active_tab_no = tab.tab_index;
                    }
                    compute_tab_title(
                        tab,
                        tab_info,
                        pane_info,
                        config,
                        false,
                        config.tab_max_width,
                    )
                })
                .collect()
        } else {
            vec![]
        };
        let titles_len: usize = tab_titles.iter().map(|s| s.len).sum();
        let number_of_tabs = tab_titles.len();

        let available_cells =
            title_width.saturating_sub(number_of_tabs.saturating_sub(1) + new_tab.len());
        let tab_width_max = if config.use_fancy_tab_bar || available_cells >= titles_len {
            // We can render each title with its full width
            usize::MAX
        } else {
            // We need to clamp the length to balance them out
            available_cells / number_of_tabs
        }
        .min(config.tab_max_width);

        let mut line = Line::with_width(0, SEQ_ZERO);

        let mut x = 0;
        let mut items = vec![];
        let mut has_indeterminate_progress = false;

        let black_cell = Cell::blank_with_attrs(
            CellAttributes::default()
                .set_background(ColorSpec::TrueColor(*colors.background()))
                .clone(),
        );

        if use_integrated_title_buttons
            && config.integrated_title_button_style == IntegratedTitleButtonStyle::MacOsNative
            && config.use_fancy_tab_bar == false
            && config.tab_bar_at_bottom == false
        {
            for _ in 0..10 as usize {
                line.insert_cell(0, black_cell.clone(), title_width, SEQ_ZERO);
                x += 1;
            }
        }

        if use_integrated_title_buttons
            && config.integrated_title_button_style != IntegratedTitleButtonStyle::MacOsNative
            && config.integrated_title_button_alignment == IntegratedTitleButtonAlignment::Left
        {
            Self::integrated_title_buttons(mouse_x, &mut x, config, &mut items, &mut line, &colors);
        }

        // The fancy bar paints its own background behind the status text;
        // painting it again per cell would darken a translucent bar.
        let status_attrs = if config.use_fancy_tab_bar {
            CellAttributes::default()
        } else {
            black_cell.attrs().clone()
        };
        let left_status_line = parse_status_text(left_status, status_attrs.clone());
        if left_status_line.len() > 0 {
            items.push(TabEntry {
                item: TabBarItem::LeftStatus,
                title: left_status_line.clone(),
                x,
                width: left_status_line.len(),
            });
            x += left_status_line.len();
            line.append_line(left_status_line, SEQ_ZERO);
        }

        for (tab_idx, tab_title) in tab_titles.iter().enumerate() {
            let tab_title_len = tab_title.len.min(tab_width_max);
            let active = tab_idx == active_tab_no;
            let hover = !active && is_tab_hover(mouse_x, x, tab_title_len);

            // Recompute the title so that it factors in both the hover state
            // and the adjusted maximum tab width based on available space.
            let tab_title = compute_tab_title(
                &tab_info[tab_idx],
                tab_info,
                pane_info,
                config,
                hover,
                tab_width_max,
            );

            let cell_attrs = if active {
                &active_cell_attrs
            } else if hover {
                &inactive_hover_attrs
            } else {
                &inactive_cell_attrs
            };

            let tab_start_idx = x;

            has_indeterminate_progress |= tab_title.has_indeterminate;

            let esc = format_as_escapes(tab_title.items.clone()).expect("already parsed ok above");
            let mut tab_line = parse_status_text(
                &esc,
                if config.use_fancy_tab_bar {
                    CellAttributes::default()
                } else {
                    cell_attrs.clone()
                },
            );

            let title = tab_line.clone();
            if tab_line.len() > tab_width_max {
                tab_line.resize(tab_width_max, SEQ_ZERO);
            }

            let width = tab_line.len();

            items.push(TabEntry {
                item: TabBarItem::Tab { tab_idx, active },
                title,
                x: tab_start_idx,
                width,
            });

            line.append_line(tab_line, SEQ_ZERO);
            x += width;
        }

        // New tab button
        if config.show_new_tab_button_in_tab_bar {
            let hover = is_tab_hover(mouse_x, x, new_tab_hover.len());

            let new_tab_button = if hover { &new_tab_hover } else { &new_tab };

            let button_start = x;
            let width = new_tab_button.len();

            line.append_line(new_tab_button.clone(), SEQ_ZERO);

            items.push(TabEntry {
                item: TabBarItem::NewTabButton,
                title: new_tab_button.clone(),
                x: button_start,
                width,
            });

            x += width;
        }

        // Reserve place for integrated title buttons
        let title_width = if use_integrated_title_buttons
            && config.integrated_title_button_style != IntegratedTitleButtonStyle::MacOsNative
            && config.integrated_title_button_alignment == IntegratedTitleButtonAlignment::Right
        {
            let window_hide =
                parse_status_text(&config.tab_bar_style.window_hide, CellAttributes::default());
            let window_hide_hover = parse_status_text(
                &config.tab_bar_style.window_hide_hover,
                CellAttributes::default(),
            );

            let window_maximize = parse_status_text(
                &config.tab_bar_style.window_maximize,
                CellAttributes::default(),
            );
            let window_maximize_hover = parse_status_text(
                &config.tab_bar_style.window_maximize_hover,
                CellAttributes::default(),
            );
            let window_close = parse_status_text(
                &config.tab_bar_style.window_close,
                CellAttributes::default(),
            );
            let window_close_hover = parse_status_text(
                &config.tab_bar_style.window_close_hover,
                CellAttributes::default(),
            );

            let hide_len = window_hide.len().max(window_hide_hover.len());
            let maximize_len = window_maximize.len().max(window_maximize_hover.len());
            let close_len = window_close.len().max(window_close_hover.len());

            let mut width_to_reserve = 0;
            for button in &config.integrated_title_buttons {
                use IntegratedTitleButton as Button;
                let button_len = match button {
                    Button::Hide => hide_len,
                    Button::Maximize => maximize_len,
                    Button::Close => close_len,
                };
                width_to_reserve += button_len;
            }

            title_width.saturating_sub(width_to_reserve)
        } else {
            title_width
        };

        let status_space_available = title_width.saturating_sub(x);

        let mut right_status_line = parse_status_text(right_status, status_attrs.clone());
        items.push(TabEntry {
            item: TabBarItem::RightStatus,
            title: right_status_line.clone(),
            x,
            width: status_space_available,
        });

        while right_status_line.len() > status_space_available {
            right_status_line.remove_cell(0, SEQ_ZERO);
        }

        line.append_line(right_status_line, SEQ_ZERO);
        while line.len() < title_width {
            line.insert_cell(x, black_cell.clone(), title_width, SEQ_ZERO);
        }

        if use_integrated_title_buttons
            && config.integrated_title_button_style != IntegratedTitleButtonStyle::MacOsNative
            && config.integrated_title_button_alignment == IntegratedTitleButtonAlignment::Right
        {
            x = title_width;
            Self::integrated_title_buttons(mouse_x, &mut x, config, &mut items, &mut line, &colors);
        }

        Self {
            line,
            items,
            next_progress_frame_due: has_indeterminate_progress.then(next_spinner_frame_due),
        }
    }

    pub fn compute_ui_items(&self, y: usize, cell_height: usize, cell_width: usize) -> Vec<UIItem> {
        let mut items = vec![];

        for entry in self.items.iter() {
            items.push(UIItem {
                x: entry.x * cell_width,
                width: entry.width * cell_width,
                y,
                height: cell_height,
                item_type: UIItemType::TabBar(entry.item),
            });
        }

        items
    }
}

pub fn parse_status_text(text: &str, default_cell: CellAttributes) -> Line {
    let mut pen = default_cell.clone();
    let mut cells = vec![];
    let mut ignoring = false;
    let mut print_buffer = String::new();

    fn flush_print(buf: &mut String, cells: &mut Vec<Cell>, pen: &CellAttributes) {
        for g in Graphemes::new(buf.as_str()) {
            let cell = Cell::new_grapheme(g, pen.clone(), None);
            let width = cell.width();
            cells.push(cell);
            for _ in 1..width {
                // Line/Screen expect double wide graphemes to be followed by a blank in
                // the next column position, otherwise we'll render incorrectly
                cells.push(Cell::blank_with_attrs(pen.clone()));
            }
        }
        buf.clear();
    }

    let mut parser = Parser::new();
    parser.parse(text.as_bytes(), |action| {
        if ignoring {
            return;
        }
        match action {
            Action::Print(c) => print_buffer.push(c),
            Action::PrintString(s) => print_buffer.push_str(&s),
            Action::Control(c) => {
                flush_print(&mut print_buffer, &mut cells, &pen);
                match c {
                    ControlCode::CarriageReturn | ControlCode::LineFeed => {
                        ignoring = true;
                    }
                    _ => {}
                }
            }
            Action::CSI(csi) => {
                flush_print(&mut print_buffer, &mut cells, &pen);
                match csi {
                    CSI::Sgr(sgr) => match sgr {
                        Sgr::Reset => pen = default_cell.clone(),
                        Sgr::Intensity(i) => {
                            pen.set_intensity(i);
                        }
                        Sgr::Underline(u) => {
                            pen.set_underline(u);
                        }
                        Sgr::Overline(o) => {
                            pen.set_overline(o);
                        }
                        Sgr::VerticalAlign(o) => {
                            pen.set_vertical_align(o);
                        }
                        Sgr::Blink(b) => {
                            pen.set_blink(b);
                        }
                        Sgr::Italic(i) => {
                            pen.set_italic(i);
                        }
                        Sgr::Inverse(inverse) => {
                            pen.set_reverse(inverse);
                        }
                        Sgr::Invisible(invis) => {
                            pen.set_invisible(invis);
                        }
                        Sgr::StrikeThrough(strike) => {
                            pen.set_strikethrough(strike);
                        }
                        Sgr::Foreground(col) => {
                            if let ColorSpec::Default = col {
                                pen.set_foreground(default_cell.foreground());
                            } else {
                                pen.set_foreground(col);
                            }
                        }
                        Sgr::Background(col) => {
                            if let ColorSpec::Default = col {
                                pen.set_background(default_cell.background());
                            } else {
                                pen.set_background(col);
                            }
                        }
                        Sgr::UnderlineColor(col) => {
                            pen.set_underline_color(col);
                        }
                        Sgr::Font(_) => {}
                    },
                    _ => {}
                }
            }
            Action::OperatingSystemCommand(_)
            | Action::DeviceControl(_)
            | Action::Esc(_)
            | Action::KittyImage(_)
            | Action::XtGetTcap(_)
            | Action::Sixel(_) => {
                flush_print(&mut print_buffer, &mut cells, &pen);
            }
        }
    });
    flush_print(&mut print_buffer, &mut cells, &pen);
    Line::from_cells(cells, SEQ_ZERO)
}

/// One row of the vertical tab list on the left side of the window.
#[derive(Clone, Debug, PartialEq)]
pub struct SideTabEntry {
    pub tab_idx: usize,
    pub tab_id: mux::tab::TabId,
    pub pane_id: Option<mux::pane::PaneId>,
    /// The name the user gave (tab title or user var `sekme`), empty when automatic.
    pub name: String,
    pub active: bool,
    pub title: Line,
    /// Plain text of the title, lower-cased, used for search.
    pub search_text: String,
    /// The title as plain text, for the hover card.
    pub plain_title: String,
    /// Free text set by the user (user var `sekme_aciklama`).
    pub description: String,
    /// The folder of the tab's active pane.
    pub folder: Option<String>,
    /// Last use carried over from a previous run (user var `sekme_son`, unix seconds).
    pub saved_last_used: Option<u64>,
    /// The tab color (user var `sekme_renk`) and how full the row is painted,
    /// 0 to 1 (user var `sekme_renk_doluluk`, a percentage; 10% when unset).
    pub color: Option<(SrgbaTuple, f32)>,
    /// The icon the user picked (user var `sekme_ikon`), empty when none.
    pub icon: String,
    /// A program in the tab reports that it is working: a progress report
    /// (OSC 9;4) or a spinner at the start of the pane title, as Claude Code does.
    pub busy: bool,
    /// Working / done, kept across updates by the window.
    pub work: TabWork,
}

/// What a tab's program is doing, as shown under its name.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TabWork {
    #[default]
    Idle,
    Working,
    /// Finished; `seen` once the tab has been open since then.
    Done { seen: bool },
}

/// The next work state of a tab. "Done" stays until the tab has been open and
/// is then left, so a result finished in the background is not missed.
pub fn next_tab_work(prev: TabWork, busy: bool, active: bool) -> TabWork {
    match (prev, busy) {
        (_, true) => TabWork::Working,
        (TabWork::Working, false) => TabWork::Done { seen: active },
        (TabWork::Done { seen: false }, false) if active => TabWork::Done { seen: true },
        (TabWork::Done { seen: true }, false) if !active => TabWork::Idle,
        (other, false) => other,
    }
}

/// Whether a pane title starts with a spinner frame (braille dots), the way
/// Claude Code and other tools show they are working.
pub fn title_shows_spinner(title: &str) -> bool {
    title
        .trim_start()
        .chars()
        .next()
        .is_some_and(|c| ('\u{2801}'..='\u{28ff}').contains(&c))
}

/// How strongly a colored row is painted when no fill was chosen.
pub const DEFAULT_TAB_FILL: f32 = 0.1;

/// Value of `sekme_renk` for a tab the user made plain on purpose.
pub const NO_TAB_COLOR: &str = "yok";

/// The color new tabs get, from `side_tab_bar_default_color` / `_fill`.
pub fn side_tab_default_color(config: &ConfigHandle) -> Option<(SrgbaTuple, f32)> {
    let color: SrgbaTuple = config.side_tab_bar_default_color?.into();
    let fill = config
        .side_tab_bar_default_fill
        .map_or(DEFAULT_TAB_FILL, |f| f.clamp(0., 1.));
    Some((color, fill))
}

/// `#rrggbb` for a color.
pub fn hex_color(c: SrgbaTuple) -> String {
    let (r, g, b, _) = c.to_srgb_u8();
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// Reads the tab color user vars: `#rrggbb` and a fill percentage.
pub fn side_tab_color(color: Option<&String>, fill: Option<&String>) -> Option<(SrgbaTuple, f32)> {
    let color: SrgbaTuple = color?.trim().parse().ok()?;
    let fill = fill
        .and_then(|f| f.trim().trim_end_matches('%').parse::<f32>().ok())
        .map_or(DEFAULT_TAB_FILL, |f| (f / 100.).clamp(0., 1.));
    Some((color, fill))
}

fn pane_folder(pane_id: mux::pane::PaneId) -> Option<String> {
    let pane = mux::Mux::try_get()?.get_pane(pane_id)?;
    let url = pane.get_current_working_dir(mux::pane::CachePolicy::AllowStale)?;
    if url.scheme() != "file" {
        return None;
    }
    url.to_file_path()
        .ok()
        .map(|p| p.to_string_lossy().into_owned())
}

/// Titles for the side tab list. Uses the same `format-tab-title` callback
/// as the regular tab bar, so names and colors match.
pub fn side_tab_entries(
    tab_info: &[TabInformation],
    pane_info: &[PaneInformation],
    config: &ConfigHandle,
    max_width: usize,
) -> Vec<SideTabEntry> {
    tab_info
        .iter()
        .enumerate()
        .map(|(tab_idx, tab)| {
            let title = compute_tab_title(tab, tab_info, pane_info, config, false, max_width);
            let esc = format_as_escapes(title.items).unwrap_or_default();
            let mut line = parse_status_text(&esc, CellAttributes::default());
            if line.len() > max_width {
                line.resize(max_width, SEQ_ZERO);
            }
            let mut search_text = side_tab_fold(&line.as_str());
            let mut description = String::new();
            let mut folder = None;
            let mut saved_last_used = None;
            let mut color = None;
            let mut icon = String::new();
            let mut busy = false;
            let mut name = tab.tab_title.clone();
            if let Some(pane) = &tab.active_pane {
                if name.is_empty() {
                    name = pane.user_vars.get("sekme").cloned().unwrap_or_default();
                }
                search_text.push(' ');
                search_text.push_str(&side_tab_fold(&pane.title));
                description = pane
                    .user_vars
                    .get("sekme_aciklama")
                    .cloned()
                    .unwrap_or_default();
                if !description.is_empty() {
                    search_text.push(' ');
                    search_text.push_str(&side_tab_fold(&description));
                }
                saved_last_used = pane
                    .user_vars
                    .get("sekme_son")
                    .and_then(|v| v.trim().parse().ok());
                folder = pane_folder(pane.pane_id);
                icon = pane
                    .user_vars
                    .get("sekme_ikon")
                    .map(|v| v.trim().to_string())
                    .unwrap_or_default();
                busy = !matches!(pane.progress, Progress::None) || title_shows_spinner(&pane.title);
                color = match pane.user_vars.get("sekme_renk").map(|v| v.trim()) {
                    // Chosen "no color": stays plain even with a default color.
                    Some(NO_TAB_COLOR) => None,
                    Some(v) if !v.is_empty() => side_tab_color(
                        pane.user_vars.get("sekme_renk"),
                        pane.user_vars.get("sekme_renk_doluluk"),
                    ),
                    _ => side_tab_default_color(config),
                };
            }
            let plain_title = line
                .as_str()
                .trim()
                .trim_start_matches('●')
                .trim()
                .to_string();
            SideTabEntry {
                tab_idx,
                tab_id: tab.tab_id,
                pane_id: tab.active_pane.as_ref().map(|p| p.pane_id),
                name,
                active: tab.is_active,
                title: line,
                search_text,
                plain_title,
                description,
                folder,
                saved_last_used,
                color,
                icon,
                busy,
                work: TabWork::Idle,
            }
        })
        .collect()
}

/// Where a dragged side tab would land. `rows` are the visible rows as
/// (tab index, top, height) in screen order; `y` is the pointer. Returns the
/// tab index to insert before (one past the last row when below the list) and
/// the y of the drop line between rows.
pub fn side_tab_drop_slot(rows: &[(usize, f32, f32)], y: f32) -> Option<(usize, f32)> {
    let last = rows.last()?;
    for (i, &(idx, top, height)) in rows.iter().enumerate() {
        if y < top + height / 2. {
            let line = match i.checked_sub(1).and_then(|p| rows.get(p)) {
                Some(&(_, ptop, ph)) => (ptop + ph + top) / 2.,
                None => top - 2.,
            };
            return Some((idx, line));
        }
    }
    Some((last.0 + 1, last.1 + last.2 + 2.))
}

/// The index a tab ends up at when moved from `from` to just before `before`.
pub fn side_tab_move_target(from: usize, before: usize, count: usize) -> usize {
    let to = if from < before { before - 1 } else { before };
    to.min(count.saturating_sub(1))
}

/// Orders the side list: the active tab first, then the most recently used.
pub fn side_tab_sort_recent(
    entries: &mut [SideTabEntry],
    last_used: &std::collections::HashMap<mux::tab::TabId, u64>,
) {
    entries.sort_by_key(|e| {
        let used = last_used
            .get(&e.tab_id)
            .copied()
            .or(e.saved_last_used)
            .unwrap_or(0);
        (!e.active, std::cmp::Reverse(used), e.tab_idx)
    });
}

/// "Şu an açık", "5 dakika önce", "3 gündür kullanılmıyor" … for the hover card.
pub fn side_tab_age_text(active: bool, last_used: Option<u64>, now: u64) -> String {
    if active {
        return crate::i18n::t("Şu an açık", "Open now").to_string();
    }
    let Some(used) = last_used else {
        return crate::i18n::t("Bu oturumda henüz açılmadı", "Not opened yet this session").to_string();
    };
    let secs = now.saturating_sub(used);
    if crate::i18n::english() {
        return match secs {
            0..=59 => "Used just now".to_string(),
            60..=3599 => format!("Used {} min ago", secs / 60),
            3600..=86_399 => format!("Used {} h ago", secs / 3600),
            86_400..=172_799 => "Unused since yesterday".to_string(),
            _ => format!("Unused for {} days", secs / 86_400),
        };
    }
    match secs {
        0..=59 => "Az önce kullanıldı".to_string(),
        60..=3599 => format!("{} dakika önce kullanıldı", secs / 60),
        3600..=86_399 => format!("{} saat önce kullanıldı", secs / 3600),
        86_400..=172_799 => "Dünden beri kullanılmıyor".to_string(),
        _ => format!("{} gündür kullanılmıyor", secs / 86_400),
    }
}

/// Lower-case for search; dotted/dotless i are treated as the same letter
/// so that Turkish text matches whichever way it was typed.
pub fn side_tab_fold(text: &str) -> String {
    text.to_lowercase().replace('ı', "i").replace("i\u{307}", "i")
}

/// True when every word of `query` appears in `text` (already folded).
pub fn side_tab_matches(text: &str, query: &str) -> bool {
    side_tab_fold(query)
        .split_whitespace()
        .all(|word| text.contains(word))
}

#[cfg(test)]
mod drag_tests {
    use super::*;

    #[test]
    fn drop_slot_between_rows() {
        let rows = [(0, 0., 20.), (1, 22., 20.), (2, 44., 20.)];
        assert_eq!(side_tab_drop_slot(&rows, 5.), Some((0, -2.)));
        assert_eq!(side_tab_drop_slot(&rows, 35.), Some((2, 43.)));
        assert_eq!(side_tab_drop_slot(&rows, 60.), Some((3, 66.)));
        assert_eq!(side_tab_drop_slot(&[], 5.), None);
    }

    #[test]
    fn move_target_accounts_for_removed_tab() {
        // Moving down: the tab leaves its place first.
        assert_eq!(side_tab_move_target(0, 3, 5), 2);
        // Moving up.
        assert_eq!(side_tab_move_target(4, 1, 5), 1);
        // Dropped right below itself: stays.
        assert_eq!(side_tab_move_target(2, 3, 5), 2);
        // Past the end.
        assert_eq!(side_tab_move_target(1, 5, 5), 4);
    }
}

#[cfg(test)]
mod side_tab_tests {
    use super::{side_tab_fold, side_tab_matches};

    #[test]
    fn every_word_must_match() {
        assert!(side_tab_matches("sweep · rust core", "sweep"));
        assert!(side_tab_matches("sweep · rust core", "core SWEEP"));
        assert!(!side_tab_matches("sweep · rust core", "sweep swift"));
        assert!(side_tab_matches("anything", ""));
    }

    #[test]
    fn turkish_letters() {
        assert!(side_tab_matches(&side_tab_fold("Çalışma Alanı"), "ÇALIŞ"));
        assert!(side_tab_matches(&side_tab_fold("İstanbul"), "istan"));
    }

    #[test]
    fn age_text() {
        use super::side_tab_age_text as age;
        let now = 1_000_000;
        assert_eq!(age(true, Some(0), now), "Şu an açık");
        assert_eq!(age(false, None, now), "Bu oturumda henüz açılmadı");
        assert_eq!(age(false, Some(now - 10), now), "Az önce kullanıldı");
        assert_eq!(age(false, Some(now - 300), now), "5 dakika önce kullanıldı");
        assert_eq!(age(false, Some(now - 7200), now), "2 saat önce kullanıldı");
        assert_eq!(age(false, Some(now - 90_000), now), "Dünden beri kullanılmıyor");
        assert_eq!(age(false, Some(now - 3 * 86_400), now), "3 gündür kullanılmıyor");
    }

    #[test]
    fn work_state_shows_done_until_seen_and_left() {
        use super::{next_tab_work, TabWork::*};
        // Finished in the background: done until opened and then left.
        let s = next_tab_work(Idle, true, false);
        assert_eq!(s, Working);
        let s = next_tab_work(s, false, false);
        assert_eq!(s, Done { seen: false });
        assert_eq!(next_tab_work(s, false, false), Done { seen: false });
        let s = next_tab_work(s, false, true);
        assert_eq!(s, Done { seen: true });
        assert_eq!(next_tab_work(s, false, true), Done { seen: true });
        assert_eq!(next_tab_work(s, false, false), Idle);
        // Finished while open: done until left.
        assert_eq!(next_tab_work(Working, false, true), Done { seen: true });
        // New work replaces done.
        assert_eq!(next_tab_work(Done { seen: false }, true, false), Working);
    }

    #[test]
    fn spinner_titles() {
        use super::title_shows_spinner;
        assert!(title_shows_spinner("⠂ Fixing tests"));
        assert!(title_shows_spinner("⠐ Fixing tests"));
        assert!(!title_shows_spinner("✳ Fixing tests"));
        assert!(!title_shows_spinner("zsh"));
        assert!(!title_shows_spinner("⠀ blank braille"));
    }

    #[test]
    fn tab_color_and_fill() {
        use super::side_tab_color;
        let c = |v: &str| Some(v.to_string());
        let (_, fill) = side_tab_color(c("#d7783c").as_ref(), None).unwrap();
        assert_eq!(fill, super::DEFAULT_TAB_FILL);
        let (_, fill) = side_tab_color(c("#d7783c").as_ref(), c("40").as_ref()).unwrap();
        assert!((fill - 0.4).abs() < 1e-6);
        assert!(side_tab_color(c("").as_ref(), c("40").as_ref()).is_none());
        assert!(side_tab_color(None, None).is_none());
    }

    #[test]
    fn recent_first() {
        use super::{side_tab_sort_recent, SideTabEntry};
        let entry = |tab_idx: usize, active: bool, saved: Option<u64>| SideTabEntry {
            tab_idx,
            tab_id: tab_idx as mux::tab::TabId,
            pane_id: None,
            name: String::new(),
            active,
            title: wezterm_term::Line::from_text("", &Default::default(), 0, None),
            search_text: String::new(),
            plain_title: String::new(),
            description: String::new(),
            folder: None,
            saved_last_used: saved,
            color: None,
            icon: String::new(),
            busy: false,
            work: Default::default(),
        };
        let mut list = vec![entry(0, false, Some(10)), entry(1, false, None), entry(2, true, None), entry(3, false, Some(5))];
        let mut live = std::collections::HashMap::new();
        live.insert(3, 50);
        side_tab_sort_recent(&mut list, &live);
        let order: Vec<usize> = list.iter().map(|e| e.tab_idx).collect();
        assert_eq!(order, vec![2, 3, 0, 1]);
    }
}
