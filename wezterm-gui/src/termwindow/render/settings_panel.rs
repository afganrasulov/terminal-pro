//! Drawing of the gear button (top right) and the settings panel.

use crate::termwindow::box_model::*;
use crate::termwindow::render::corners::*;
use crate::termwindow::settings::{SettingAction, SettingsPanel, Toggle, SECTIONS};
use crate::termwindow::sideanim;
use crate::termwindow::UIItemType;
use crate::utilsprites::RenderMetrics;
use config::{Dimension, DimensionContext};
use window::color::LinearRgba;
use window::WindowOps;

const GEAR: &str = "\u{f0493}";
const MINUS: &str = "\u{f0374}";
const PLUS: &str = "\u{f0415}";
const NAV_W: f32 = 21.;
const CONTENT_W: f32 = 44.;

fn rounded(radius: Dimension) -> Corners {
    Corners {
        top_left: SizedPoly {
            width: radius,
            height: radius,
            poly: TOP_LEFT_ROUNDED_CORNER,
        },
        top_right: SizedPoly {
            width: radius,
            height: radius,
            poly: TOP_RIGHT_ROUNDED_CORNER,
        },
        bottom_left: SizedPoly {
            width: radius,
            height: radius,
            poly: BOTTOM_LEFT_ROUNDED_CORNER,
        },
        bottom_right: SizedPoly {
            width: radius,
            height: radius,
            poly: BOTTOM_RIGHT_ROUNDED_CORNER,
        },
    }
}

fn cells(l: f32, r: f32, t: f32, b: f32) -> BoxDimension {
    BoxDimension {
        left: Dimension::Cells(l),
        right: Dimension::Cells(r),
        top: Dimension::Cells(t),
        bottom: Dimension::Cells(b),
    }
}

/// `a` blended towards `b` by `t`, opaque. Text ignores alpha, so dim text
/// needs a real color.
fn mix(a: LinearRgba, b: LinearRgba, t: f32) -> LinearRgba {
    LinearRgba::with_components(
        a.0 + (b.0 - a.0) * t,
        a.1 + (b.1 - a.1) * t,
        a.2 + (b.2 - a.2) * t,
        1.,
    )
}

fn plain(bg: LinearRgba, text: LinearRgba) -> ElementColors {
    ElementColors {
        border: BorderColor::new(bg),
        bg: bg.into(),
        text: text.into(),
    }
}

impl crate::TermWindow {
    /// The open settings panel, if any.
    pub fn settings_panel(&self) -> Option<std::rc::Rc<dyn crate::termwindow::modal::Modal>> {
        self.get_modal()
            .filter(|m| m.downcast_ref::<SettingsPanel>().is_some())
    }

    pub fn open_settings(&mut self) {
        if self.settings_panel().is_some() {
            self.cancel_modal();
        } else {
            self.side_tab_hover = None;
            self.set_modal(std::rc::Rc::new(SettingsPanel::new()));
        }
        self.invalidate_settings();
    }

    /// Terminal text only: the window and the side list keep their size.
    pub fn change_font_size(&mut self, bigger: bool) {
        let assignment = if bigger {
            config::keyassignment::KeyAssignment::IncreaseFontSize
        } else {
            config::keyassignment::KeyAssignment::DecreaseFontSize
        };
        if let Some(pane) = self.get_active_pane_or_overlay() {
            if let Err(err) = self.perform_key_assignment(&pane, &assignment) {
                log::warn!("font size: {err:#}");
            }
        }
    }

    pub fn invalidate_settings(&mut self) {
        if let Some(window) = self.window.as_ref() {
            window.invalidate();
        }
    }

    pub fn setting_on(&self, toggle: Toggle) -> bool {
        match toggle {
            Toggle::RecentFirst => self.config.side_tab_bar_recent_first,
            Toggle::Animations => self.config.side_tab_bar_animations,
            Toggle::AutoPark => self.config.claude_auto_park,
        }
    }

    /// Runs a row of the panel. Switches stay open so the change is seen;
    /// everything else closes the panel first.
    pub fn run_setting(&mut self, action: SettingAction) {
        if action.toggle().is_some() {
            if let Some(name) = action.event() {
                self.emit_window_event(name, None);
            }
            return;
        }
        self.cancel_modal();
        if let Some(assignment) = action.key_assignment() {
            if let Some(pane) = self.get_active_pane_or_overlay() {
                if let Err(err) = self.perform_key_assignment(&pane, &assignment) {
                    log::warn!("settings: {err:#}");
                }
            }
        } else if let Some(name) = action.event() {
            self.emit_window_event(name, None);
        }
        self.invalidate_side_tab_bar();
    }

    fn settings_colors(&self) -> (LinearRgba, LinearRgba, impl Fn(f32) -> LinearRgba) {
        let fg: LinearRgba = self.config.window_frame.active_titlebar_fg.to_linear();
        let base: LinearRgba = self.config.window_frame.active_titlebar_bg.to_linear();
        let lift = move |k: f32| {
            LinearRgba::with_components(
                base.0 + (1. - base.0) * k,
                base.1 + (1. - base.1) * k,
                base.2 + (1. - base.2) * k,
                1.,
            )
        };
        (fg, base, lift)
    }

    fn settings_context<'a>(
        &'a self,
        metrics: &'a RenderMetrics,
        w: f32,
        h: f32,
        zindex: i8,
    ) -> LayoutContext<'a> {
        LayoutContext {
            height: DimensionContext {
                dpi: self.dimensions.dpi as f32,
                pixel_max: h,
                pixel_cell: metrics.cell_size.height as f32,
            },
            width: DimensionContext {
                dpi: self.dimensions.dpi as f32,
                pixel_max: w,
                pixel_cell: metrics.cell_size.width as f32,
            },
            bounds: euclid::rect(0., 0., w, h),
            metrics,
            gl_state: self.render_state.as_ref().unwrap(),
            zindex,
        }
    }

    /// The gear at the top right of the title/tab bar, then the panel.
    pub fn paint_settings(&mut self) -> anyhow::Result<()> {
        if !self.side_tab_bar_enabled() {
            return Ok(());
        }
        if self.show_tab_bar && !self.config.tab_bar_at_bottom {
            self.paint_settings_button()?;
        }
        self.paint_settings_panel()
    }

    fn paint_settings_button(&mut self) -> anyhow::Result<()> {
        let font = self.fonts.title_font()?;
        let metrics = RenderMetrics::with_font_metrics(&font.metrics());
        let (fg, _, lift) = self.settings_colors();
        let open = self.settings_panel().is_some();
        let bar_h = self.tab_bar_pixel_height().unwrap_or(0.);
        let border = self.get_os_border();
        let win_w = self.dimensions.pixel_width as f32;
        // Plain icons like the status ones on their left (memory, battery):
        // same font, same family, same gray. They brighten under the mouse.
        let status = self
            .config
            .colors
            .as_ref()
            .and_then(|c| c.tab_bar.as_ref())
            .map(|t| t.inactive_tab().fg_color.to_linear())
            .unwrap_or_else(|| mix(lift(0.), fg, 0.5));
        let icons = [
            (GEAR, UIItemType::SettingsButton, open),
            (PLUS, UIItemType::FontBigger, false),
            (MINUS, UIItemType::FontSmaller, false),
        ];
        let cell_w = metrics.cell_size.width as f32;
        let mut right = win_w - border.right.get() as f32 - cell_w * 0.6;
        for (glyph, item, on) in icons {
            let el = Element::new(&font, ElementContent::Text(glyph.to_string()))
                .item_type(item)
                .padding(cells(0.55, 0.55, 0.1, 0.1))
                .colors(plain(LinearRgba::TRANSPARENT, if on { fg } else { status }))
                .hover_colors(Some(plain(LinearRgba::TRANSPARENT, fg)));
            let mut computed = self.compute_element(
                &self.settings_context(&metrics, win_w, bar_h.max(1.), 12),
                &el,
            )?;
            let (w, h) = (computed.bounds.width(), computed.bounds.height());
            let x = right - w;
            right = x;
            let y = border.top.get() as f32 + ((bar_h - h) / 2.).max(0.);
            computed.translate(euclid::vec2(x, y));
            let mut items = computed.ui_items();
            let gl_state = self.render_state.as_ref().unwrap();
            self.render_element(&computed, gl_state, None)?;
            self.ui_items.append(&mut items);
        }
        Ok(())
    }

    fn paint_settings_panel(&mut self) -> anyhow::Result<()> {
        let Some(modal) = self.settings_panel() else {
            self.side_anim.settings = None;
            return Ok(());
        };
        let Some(panel) = modal.downcast_ref::<SettingsPanel>() else {
            return Ok(());
        };
        let since = *self
            .side_anim
            .settings
            .get_or_insert_with(std::time::Instant::now);
        let t = sideanim::progress(since, sideanim::POP_IN);
        let motion = self.config.side_tab_bar_animations;

        let font = self.fonts.title_font()?;
        let metrics = RenderMetrics::with_font_metrics(&font.metrics());
        let cell_w = metrics.cell_size.width as f32;
        let (fg, _, lift) = self.settings_colors();
        let panel_bg = lift(0.025);
        let nav_on = lift(0.09);
        let row_hover = lift(0.07);
        let chip_bg = lift(0.1);
        let dim = mix(panel_bg, fg, 0.5);
        let on_color = LinearRgba::with_srgba(52, 199, 89, 255);
        let win_w = self.dimensions.pixel_width as f32;
        let win_h = self.dimensions.pixel_height as f32;

        // Dim everything behind; a click there closes the panel.
        let shade = LinearRgba::with_components(0., 0., 0., 0.38 * t);
        let backdrop = Element::new(&font, ElementContent::Children(vec![]))
            .item_type(UIItemType::SettingsBackdrop)
            .min_width(Some(Dimension::Pixels(win_w)))
            .min_height(Some(Dimension::Pixels(win_h)))
            .colors(plain(shade, shade));
        let backdrop = self.compute_element(&self.settings_context(&metrics, win_w, win_h, 36), &backdrop)?;

        // Left: topics.
        let section = panel.section();
        let mut nav = vec![Element::new(&font, ElementContent::Text("Ayarlar".to_string()))
            .display(DisplayType::Block)
            .padding(cells(0.7, 0.7, 0.2, 0.7))
            .colors(plain(LinearRgba::TRANSPARENT, fg))];
        for (i, s) in SECTIONS.iter().enumerate() {
            let active = i == section;
            let bg = if active { nav_on } else { LinearRgba::TRANSPARENT };
            nav.push(
                Element::new(&font, ElementContent::Text(format!("{}   {}", s.glyph, s.title)))
                    .display(DisplayType::Block)
                    .item_type(UIItemType::SettingsSection(i))
                    .min_width(Some(Dimension::Cells(NAV_W - 1.)))
                    .margin(cells(0., 0., 0., 0.15))
                    .padding(cells(0.7, 0.7, 0.5, 0.5))
                    .border_corners(Some(rounded(Dimension::Cells(0.45))))
                    .colors(plain(bg, if active { fg } else { mix(panel_bg, fg, 0.72) }))
                    .hover_colors(Some(plain(if active { nav_on } else { row_hover }, fg))),
            );
        }
        let nav = Element::new(&font, ElementContent::Children(nav))
            .display(DisplayType::Block)
            .min_width(Some(Dimension::Cells(NAV_W)))
            .padding(cells(0.5, 0.5, 0.8, 0.8))
            .colors(plain(LinearRgba::TRANSPARENT, fg));

        // Right: what can be done in that topic.
        let s = &SECTIONS[section];
        let mut rows = vec![
            Element::new(&font, ElementContent::Text(s.title.to_string()))
                .display(DisplayType::Block)
                .padding(cells(0.7, 0.7, 0.2, 0.))
                .colors(plain(LinearRgba::TRANSPARENT, fg)),
            Element::new(&font, ElementContent::Text(s.hint.to_string()))
                .display(DisplayType::Block)
                .padding(cells(0.7, 0.7, 0.15, 0.7))
                .colors(plain(LinearRgba::TRANSPARENT, dim)),
        ];
        for (i, r) in s.rows.iter().enumerate() {
            let selected = panel.selected() == Some(i);
            let bg = if selected { row_hover } else { LinearRgba::TRANSPARENT };
            let chip = match r.action.toggle() {
                Some(toggle) => {
                    let on = self.setting_on(toggle);
                    let (cbg, ctext, label) = if on {
                        (on_color, LinearRgba::with_components(1., 1., 1., 1.), "Açık")
                    } else {
                        (chip_bg, dim, "Kapalı")
                    };
                    Some(
                        Element::new(&font, ElementContent::Text(label.to_string()))
                            .float(Float::Right)
                            .padding(cells(0.7, 0.7, 0.05, 0.05))
                            .border_corners(Some(rounded(Dimension::Cells(0.6))))
                            .colors(plain(cbg, ctext)),
                    )
                }
                None if !r.shortcut().is_empty() => Some(
                    Element::new(&font, ElementContent::Text(r.shortcut().to_string()))
                        .float(Float::Right)
                        .padding(cells(0.5, 0.5, 0.05, 0.05))
                        .border_corners(Some(rounded(Dimension::Cells(0.35))))
                        .colors(plain(chip_bg, mix(chip_bg, fg, 0.7))),
                ),
                None => None,
            };
            let mut parts = vec![
                Element::new(&font, ElementContent::Text(format!("{}   {}", r.glyph, r.label)))
                    .colors(plain(LinearRgba::TRANSPARENT, fg)),
            ];
            parts.extend(chip);
            rows.push(
                Element::new(&font, ElementContent::Children(parts))
                    .display(DisplayType::Block)
                    .item_type(UIItemType::SettingsItem(i))
                    .min_width(Some(Dimension::Cells(CONTENT_W - 1.)))
                    .max_width(Some(Dimension::Cells(CONTENT_W - 1.)))
                    .margin(cells(0., 0., 0., 0.15))
                    .padding(cells(0.7, 0.7, 0.5, 0.5))
                    .border_corners(Some(rounded(Dimension::Cells(0.45))))
                    .colors(plain(bg, fg))
                    .hover_colors(Some(plain(row_hover, fg))),
            );
        }
        let content = Element::new(&font, ElementContent::Children(rows))
            .display(DisplayType::Block)
            .min_width(Some(Dimension::Cells(CONTENT_W)))
            .padding(cells(0.5, 0.5, 0.8, 0.8))
            .colors(plain(LinearRgba::TRANSPARENT, fg));

        let mut nav = self.compute_element(&self.settings_context(&metrics, win_w, win_h, 40), &nav)?;
        let mut content =
            self.compute_element(&self.settings_context(&metrics, win_w, win_h, 40), &content)?;
        // Same height for every topic, so the panel doesn't jump while browsing.
        let tallest = SECTIONS.iter().map(|s| s.rows.len()).max().unwrap_or(1) as f32;
        let cell_h = metrics.cell_size.height as f32;
        let min_h = (tallest * 2.15 + 4.6) * cell_h;
        let w = nav.bounds.width() + content.bounds.width() + 1.;
        let h = nav.bounds.height().max(content.bounds.height()).max(min_h);

        let divider = mix(panel_bg, fg, 0.08);
        let card = Element::new(&font, ElementContent::Children(vec![]))
            .min_width(Some(Dimension::Pixels(w)))
            .min_height(Some(Dimension::Pixels(h)))
            .border(BoxDimension {
                left: Dimension::Pixels(0.),
                right: Dimension::Pixels(0.),
                top: Dimension::Pixels(0.),
                bottom: Dimension::Pixels(0.),
            })
            .border_corners(Some(rounded(Dimension::Cells(0.9))))
            .colors(plain(panel_bg, fg));
        let mut card = self.compute_element(&self.settings_context(&metrics, win_w, win_h, 40), &card)?;
        let line = Element::new(&font, ElementContent::Children(vec![]))
            .min_width(Some(Dimension::Pixels(1.)))
            .min_height(Some(Dimension::Pixels(h - cell_w * 2.)))
            .colors(plain(divider, divider));
        let mut line = self.compute_element(&self.settings_context(&metrics, win_w, win_h, 40), &line)?;

        let x = ((win_w - w) / 2.).max(8.);
        let y = ((win_h - h) * 0.3).max(8.);
        card.translate(euclid::vec2(x, y));
        nav.translate(euclid::vec2(x, y));
        line.translate(euclid::vec2(x + nav.bounds.width(), y + cell_w));
        content.translate(euclid::vec2(x + nav.bounds.width() + 1., y));

        // Hit-testing uses the resting place; only the drawing rises in.
        let mut items = backdrop.ui_items();
        items.extend(nav.ui_items());
        items.extend(content.ui_items());

        let rise = if motion { 8. * (1. - t) } else { 0. };
        for el in [&mut card, &mut nav, &mut line, &mut content] {
            if t < 1. {
                el.translate(euclid::vec2(0., rise));
                sideanim::fade(el, t);
            }
        }
        let gl_state = self.render_state.as_ref().unwrap();
        self.render_element(&backdrop, gl_state, None)?;
        self.render_element(&card, gl_state, None)?;
        self.render_element(&line, gl_state, None)?;
        self.render_element(&nav, gl_state, None)?;
        self.render_element(&content, gl_state, None)?;
        self.ui_items.append(&mut items);
        if t < 1. {
            self.side_tab_next_frame();
        }
        Ok(())
    }
}
