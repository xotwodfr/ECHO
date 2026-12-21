//! Design system tokens, ported from `src/client/tokens.css` and `themes.css`.
//! All layout dimensions and colors come from here so the Rust client stays
//! pixel-consistent with the web app.

use eframe::egui;

// ── Spacing ───────────────────────────────────────────────────────────────

pub const SP1: f32 = 4.0;
pub const SP2: f32 = 8.0;
pub const SP3: f32 = 12.0;
pub const SP4: f32 = 16.0;
pub const SP5: f32 = 24.0;
pub const SP6: f32 = 32.0;
pub const SP7: f32 = 48.0;
pub const SP8: f32 = 64.0;
pub const SP9: f32 = 96.0;

// ── Frame dimensions ──────────────────────────────────────────────────────

pub const TOPBAR: f32 = 64.0;
pub const LIBRARY_W: f32 = 280.0;
pub const NP_W: f32 = 300.0;
pub const PILL_H: f32 = 72.0;
pub const PILL_INSET: f32 = 16.0;
pub const SHEET_W: f32 = 400.0;
pub const DOCK_WIDE: f32 = 1099.98;

// ── Component sizes ───────────────────────────────────────────────────────

pub const CONTROL_H: f32 = 32.0;
pub const INPUT_H: f32 = 48.0;
pub const ROW_H: f32 = 56.0;
pub const ICON: f32 = 20.0;
pub const ICON_LG: f32 = 24.0;
pub const HIT_LG: f32 = 32.0;
pub const PLAY: f32 = 40.0;
pub const PLAY_XL: f32 = 56.0;
pub const ART_ROW: f32 = 40.0;
pub const ART_LIST: f32 = 48.0;
pub const ART_DOCK: f32 = 56.0;
pub const ART_DETAIL: f32 = 232.0;
pub const ART_SHORTCUT: f32 = 64.0;
pub const SEARCH_H: f32 = 48.0;
pub const MENU_ITEM_H: f32 = 40.0;
pub const CHIP_H: f32 = 32.0;

// ── Radius ────────────────────────────────────────────────────────────────

pub const R_CONTROL: f32 = 4.0;
pub const R_PANEL: f32 = 8.0;
pub const R_PILL: f32 = 999.0;
pub const R_ART: f32 = 4.0;
pub const R_ART_LG: f32 = 8.0;
pub const R_CARD: f32 = 8.0;
pub const R_DOCK: f32 = 999.0;

// ── Line width ────────────────────────────────────────────────────────────

pub const RULE: f32 = 1.0;

// ── Type sizes ────────────────────────────────────────────────────────────

pub const FS_TITLE: f32 = 20.0;
pub const FS_SECTION: f32 = 16.0;
pub const FS_FIGURE: f32 = 24.0;
pub const FS_BODY: f32 = 14.0;
pub const FS_SMALL: f32 = 12.0;

// ── Slider dimensions ─────────────────────────────────────────────────────

pub const SCRUB_TRACK: f32 = 4.0;
pub const SCRUB_THUMB: f32 = 20.0;
pub const SCRUB_THUMB_RING: f32 = 5.0;
pub const SCRUB_THUMB_RING_HOVER: f32 = 4.0;
pub const SCRUB_HIT: f32 = 24.0;

// ── Toggle/switch dimensions ──────────────────────────────────────────────

pub const FL_SWITCH_W: f32 = 40.0;
pub const FL_SWITCH_H: f32 = 24.0;
pub const FL_SWITCH_TRACK_H: f32 = 20.0;
pub const FL_SWITCH_HANDLE_OFF: f32 = 12.0;

// ── Colors (Fluent 2 dark, from tokens.css) ───────────────────────────────
// Alpha: 0.08→20, 0.07→18, 0.544→139, 0.06→15, 0.084→21, 0.033→8,
// 0.05→13, 0.55→140 (computed as f32 * 255.0).

pub fn fg1() -> egui::Color32 { egui::Color32::WHITE }
pub fn fg2() -> egui::Color32 { egui::Color32::from_rgb(200, 200, 200) }
pub fn fg3() -> egui::Color32 { egui::Color32::from_rgb(139, 139, 139) }
pub fn fg_disabled() -> egui::Color32 { egui::Color32::from_rgb(93, 93, 93) }

pub fn stroke() -> egui::Color32 { egui::Color32::from_rgba_unmultiplied(255, 255, 255, 20) }
pub fn stroke_control() -> egui::Color32 { egui::Color32::from_rgba_unmultiplied(255, 255, 255, 18) }
pub fn stroke_strong() -> egui::Color32 { egui::Color32::from_rgba_unmultiplied(255, 255, 255, 139) }

pub fn control() -> egui::Color32 { egui::Color32::from_rgba_unmultiplied(255, 255, 255, 15) }
pub fn control_hover() -> egui::Color32 { egui::Color32::from_rgba_unmultiplied(255, 255, 255, 21) }
pub fn control_press() -> egui::Color32 { egui::Color32::from_rgba_unmultiplied(255, 255, 255, 8) }

pub fn chip() -> egui::Color32 { egui::Color32::from_rgba_unmultiplied(255, 255, 255, 15) }
pub fn chip_hover() -> egui::Color32 { egui::Color32::from_rgba_unmultiplied(255, 255, 255, 21) }

pub fn card() -> egui::Color32 { egui::Color32::from_rgba_unmultiplied(255, 255, 255, 13) }
pub fn card_hover() -> egui::Color32 { egui::Color32::from_rgba_unmultiplied(255, 255, 255, 20) }
pub fn subtle_hover() -> egui::Color32 { egui::Color32::from_rgba_unmultiplied(255, 255, 255, 15) }
pub fn subtle_press() -> egui::Color32 { egui::Color32::from_rgba_unmultiplied(255, 255, 255, 10) }

pub fn flyout() -> egui::Color32 { egui::Color32::from_rgb(44, 44, 44) }
pub fn dialog() -> egui::Color32 { egui::Color32::from_rgb(43, 43, 43) }
pub fn layer() -> egui::Color32 { egui::Color32::from_rgba_unmultiplied(44, 44, 44, 140) }
pub fn layer_solid() -> egui::Color32 { egui::Color32::from_rgb(37, 37, 37) }

pub fn green() -> egui::Color32 { egui::Color32::from_rgb(0xC8, 0xC6, 0xC6) }
pub fn green_hover() -> egui::Color32 { egui::Color32::from_rgb(0xD6, 0xD4, 0xD4) }
pub fn green_press() -> egui::Color32 { egui::Color32::from_rgb(0xBA, 0xB8, 0xB8) }
pub fn on_green() -> egui::Color32 { egui::Color32::from_rgb(0x1B, 0x1C, 0x1C) }

pub fn danger() -> egui::Color32 { egui::Color32::from_rgb(0xE3, 0x7D, 0x80) }
pub fn success() -> egui::Color32 { egui::Color32::from_rgb(0x54, 0xB0, 0x54) }
pub fn warning() -> egui::Color32 { egui::Color32::from_rgb(0xFA, 0xA0, 0x6B) }

pub fn frame() -> egui::Color32 { egui::Color32::TRANSPARENT }
pub fn panel() -> egui::Color32 { egui::Color32::from_rgba_unmultiplied(44, 44, 44, 140) }
pub fn raised() -> egui::Color32 { card() }
pub fn raised_2() -> egui::Color32 { card_hover() }
pub fn raised_3() -> egui::Color32 { control_hover() }

pub fn solid_base() -> egui::Color32 { egui::Color32::from_rgb(0x20, 0x20, 0x20) }
pub fn mica_base() -> egui::Color32 { egui::Color32::from_rgb(0x1C, 0x1C, 0x1C) }

pub fn focus_outer() -> egui::Color32 { egui::Color32::WHITE }
pub fn focus_inner() -> egui::Color32 { egui::Color32::BLACK }

// ── egui style helpers ────────────────────────────────────────────────────

pub fn style(ctx: &egui::Context) {
    let mut style = (*ctx.style_of(egui::Theme::Dark)).clone();
    style.spacing.item_spacing = egui::vec2(SP2, SP2);
    style.spacing.button_padding = egui::vec2(8.0, 4.0);
    style.visuals.window_fill = layer_solid();
    style.visuals.panel_fill = layer();
    style.visuals.widgets.noninteractive.bg_fill = control();
    style.visuals.widgets.inactive.bg_fill = control();
    style.visuals.widgets.hovered.bg_fill = control_hover();
    style.visuals.widgets.active.bg_fill = control_press();
    style.visuals.widgets.open.bg_fill = card_hover();
    style.visuals.selection.bg_fill = green();
    style.visuals.selection.stroke = egui::Stroke::new(RULE, on_green());
    style.visuals.extreme_bg_color = raised();
    style.visuals.faint_bg_color = layer();
    style.visuals.hyperlink_color = green();
    style.visuals.window_stroke = egui::Stroke::new(RULE, stroke());
    style.visuals.window_corner_radius = R_PANEL.into();
    style.visuals.widgets.noninteractive.corner_radius = R_CONTROL.into();
    style.visuals.widgets.inactive.corner_radius = R_CONTROL.into();
    style.visuals.widgets.hovered.corner_radius = R_CONTROL.into();
    style.visuals.widgets.active.corner_radius = R_CONTROL.into();
    style.visuals.widgets.open.corner_radius = R_CONTROL.into();
    ctx.set_style_of(egui::Theme::Dark, style);
}
