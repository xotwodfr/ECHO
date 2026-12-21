//! Primitive UI components ported from `src/client/ui/ui.tsx` and `ui.css`.
//! Buttons, icon buttons, sliders, fields, toggles, chips, menus, sheets, toasts.

use eframe::egui;

use super::theme;

/// A Fluent button: primary (accent), secondary (subtle), or tertiary (transparent).
pub fn button(ui: &mut egui::Ui, text: &str, kind: ButtonKind) -> egui::Response {
    let fill = match kind {
        ButtonKind::Primary => theme::green(),
        ButtonKind::Secondary => theme::card(),
        ButtonKind::Tertiary => egui::Color32::TRANSPARENT,
    };
    let mut btn = egui::Button::new(text)
        .fill(fill)
        .min_size(egui::vec2(theme::CONTROL_H, theme::CONTROL_H));
    if matches!(kind, ButtonKind::Tertiary) {
        btn = btn.stroke(egui::Stroke::new(theme::RULE, theme::stroke_control()));
    }
    let resp = ui.add(btn);
    if resp.hovered() {
        let hovered_fill = match kind {
            ButtonKind::Primary => theme::green_hover(),
            ButtonKind::Secondary => theme::card_hover(),
            ButtonKind::Tertiary => theme::subtle_hover(),
        };
        ui.painter().rect_filled(resp.rect, 0.0, hovered_fill);
    }
    resp
}

pub enum ButtonKind {
    Primary,
    Secondary,
    Tertiary,
}

/// An icon button (round, 32px). Returns true when clicked.
pub fn icon_button(ui: &mut egui::Ui, icon: &str, pressed: bool) -> bool {
    let fill = if pressed { theme::green() } else { egui::Color32::TRANSPARENT };
    let btn = egui::Button::new(icon)
        .fill(fill)
        .min_size(egui::vec2(theme::HIT_LG, theme::HIT_LG));
    let resp = ui.add(btn);
    if resp.hovered() && !pressed {
        ui.painter().rect_filled(resp.rect, theme::R_PILL, theme::subtle_hover());
    }
    resp.clicked()
}

/// A play/pause toggle button (round disc, 40px).
pub fn play_button(ui: &mut egui::Ui, glyph: &str, _playing: bool) -> bool {
    let fill = theme::green();
    let btn = egui::Button::new(glyph)
        .fill(fill)
        .min_size(egui::vec2(theme::PLAY, theme::PLAY));
    let resp = ui.add(btn);
    if resp.hovered() {
        ui.painter().rect_filled(resp.rect, theme::R_PILL, theme::green_hover());
    }
    resp.clicked()
}

/// A Fluent slider: scrubber or volume. Returns the dragged value.
pub fn slider(ui: &mut egui::Ui, value: &mut f32, range: std::ops::RangeInclusive<f32>) -> bool {
    let rect = ui.available_rect_before_wrap();
    let height = theme::SCRUB_HIT;
    let (id, rect) = ui.allocate_space(egui::vec2(rect.width(), height));
    let resp = ui.interact(rect, id, egui::Sense::drag());
    let hovered = resp.hovered();
    let dragging = resp.dragged();
    let track_rect = egui::Rect::from_min_max(
        rect.min,
        rect.max - egui::vec2(0.0, height - theme::SCRUB_TRACK),
    );
    ui.painter().rect_filled(track_rect, theme::R_PILL, theme::stroke_strong());

    let t = (*value - range.start()) / (range.end() - range.start());
    let t = t.clamp(0.0, 1.0);
    let fill_w = track_rect.width() * t;
    let fill_rect = egui::Rect::from_min_max(
        track_rect.min,
        track_rect.min + egui::vec2(fill_w, theme::SCRUB_TRACK),
    );
    ui.painter().rect_filled(fill_rect, theme::R_PILL, theme::green());

    let thumb_x = track_rect.min.x + fill_w;
    let thumb_rect = egui::Rect::from_center_size(
        egui::pos2(thumb_x, track_rect.center().y),
        egui::vec2(theme::SCRUB_THUMB, theme::SCRUB_THUMB),
    );
    let ring_inset = if hovered || dragging {
        theme::SCRUB_THUMB_RING_HOVER
    } else {
        theme::SCRUB_THUMB_RING
    };
    ui.painter()
        .rect_filled(thumb_rect, theme::R_PILL, theme::flyout());
    ui.painter().rect_stroke(
        thumb_rect.shrink(ring_inset),
        theme::R_PILL,
        egui::Stroke::new(theme::RULE, theme::green()),
        egui::StrokeKind::Inside,
    );

    if dragging {
        if let Some(pointer) = resp.interact_pointer_pos() {
            let new_t = ((pointer.x - track_rect.min.x) / track_rect.width()).clamp(0.0, 1.0);
            *value = range.start() + new_t * (range.end() - range.start());
        }
    }
    resp.drag_stopped()
}

pub const SCRUB_TRACK: f32 = 4.0;
pub const SCRUB_THUMB: f32 = 20.0;
pub const SCRUB_THUMB_RING: f32 = 5.0;
pub const SCRUB_THUMB_RING_HOVER: f32 = 4.0;
pub const SCRUB_HIT: f32 = 24.0;

/// A text field (Fluent). Returns true when changed.
pub fn text_field(ui: &mut egui::Ui, text: &mut String, hint: &str) -> bool {
    let resp = ui.add(
        egui::TextEdit::singleline(text)
            .hint_text(hint)
            .desired_width(f32::INFINITY)
            .frame(egui::Frame::new()),
    );
    if resp.changed() {
        return true;
    }
    if resp.has_focus() {
        let rect = resp.rect;
        ui.painter().rect_stroke(
            rect,
            theme::R_CONTROL,
            egui::Stroke::new(theme::RULE * 2.0, theme::green()),
            egui::StrokeKind::Inside,
        );
    }
    false
}

/// A toggle switch (Fluent). Returns true when toggled.
pub fn toggle(ui: &mut egui::Ui, on: &mut bool) -> bool {
    let track_w = theme::FL_SWITCH_W;
    let track_h = theme::FL_SWITCH_TRACK_H;
    let knob_d = theme::FL_SWITCH_HANDLE_OFF;
    let rect = egui::Rect::from_min_size(
        ui.cursor().min,
        egui::vec2(track_w, theme::FL_SWITCH_H),
    );
    let (_id, _resp) = ui.allocate_space(rect.size());
    let resp = ui.interact(rect, egui::Id::unique(0), egui::Sense::click());
    let track_center_y = rect.center().y;
    let track_rect = egui::Rect::from_min_max(
        rect.min,
        rect.max - egui::vec2(0.0, theme::FL_SWITCH_H - track_h),
    );
    let track_bg = if *on { theme::green() } else { egui::Color32::TRANSPARENT };
    let track_edge = if *on {
        theme::green()
    } else {
        theme::stroke_strong()
    };
    let knob_color = if *on { theme::on_green() } else { theme::fg3() };
    ui.painter().rect_stroke(track_rect, theme::R_PILL, egui::Stroke::new(theme::RULE, track_edge), egui::StrokeKind::Inside);
    ui.painter().rect_filled(track_rect, theme::R_PILL, track_bg);

    let knob_x = if *on {
        rect.max.x - knob_d / 2.0
    } else {
        rect.min.x + knob_d / 2.0
    };
    let knob_rect = egui::Rect::from_center_size(
        egui::pos2(knob_x, track_center_y),
        egui::vec2(knob_d, knob_d),
    );
    ui.painter().rect_filled(knob_rect, theme::R_PILL, knob_color);

    if resp.clicked() {
        *on = !*on;
        return true;
    }
    false
}

/// A chip (pill, 32px tall). Returns true when clicked.
pub fn chip(ui: &mut egui::Ui, label: &str, pressed: bool) -> bool {
    let fill = if pressed { theme::green() } else { theme::chip() };
    let btn = egui::Button::new(label)
        .fill(fill)
        .min_size(egui::vec2(theme::CHIP_H, theme::CHIP_H));
    let resp = ui.add(btn);
    if resp.hovered() && !pressed {
        ui.painter().rect_filled(resp.rect, theme::R_PILL, theme::chip_hover());
    }
    resp.clicked()
}

pub struct Menu {
    label: String,
    items: Vec<MenuItem>,
    open: bool,
}

pub struct MenuItem {
    label: String,
    icon: Option<String>,
    checked: Option<bool>,
    destructive: bool,
}

impl Menu {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            items: Vec::new(),
            open: false,
        }
    }

    pub fn item(mut self, label: impl Into<String>) -> Self {
        self.items.push(MenuItem {
            label: label.into(),
            icon: None,
            checked: None,
            destructive: false,
        });
        self
    }

    pub fn icon_item(mut self, icon: impl Into<String>, label: impl Into<String>) -> Self {
        self.items.push(MenuItem {
            label: label.into(),
            icon: Some(icon.into()),
            checked: None,
            destructive: false,
        });
        self
    }

    pub fn check_item(mut self, label: impl Into<String>, checked: bool) -> Self {
        self.items.push(MenuItem {
            label: label.into(),
            icon: None,
            checked: Some(checked),
            destructive: false,
        });
        self
    }

    pub fn destructive(mut self, label: impl Into<String>) -> Self {
        self.items.push(MenuItem {
            label: label.into(),
            icon: None,
            checked: None,
            destructive: true,
        });
        self
    }

    /// Show the button and return the index of the clicked item, if any.
    pub fn show(&mut self, ui: &mut egui::Ui) -> Option<usize> {
        let clicked = icon_button(ui, &self.label, false);
        if clicked {
            self.open = !self.open;
        }
        if !self.open {
            return None;
        }

        let pointer = ui.input(|i| i.pointer.hover_pos());
        let rect = ui.cursor().min;
        let width = 200.0;
        let height = (self.items.len() as f32) * theme::MENU_ITEM_H + 2.0 * theme::SP1;
        let menu_rect = egui::Rect::from_min_max(
            rect,
            rect + egui::vec2(width, height),
        );

        let painter = ui.painter();
        painter.rect_filled(menu_rect, theme::R_PANEL, theme::flyout());
        painter.rect_stroke(menu_rect, theme::R_PANEL, egui::Stroke::new(theme::RULE, theme::stroke()), egui::StrokeKind::Inside);

        let mut result = None;
        for (i, item) in self.items.iter().enumerate() {
            let item_rect = egui::Rect::from_min_max(
                menu_rect.min + egui::vec2(0.0, i as f32 * theme::MENU_ITEM_H + theme::SP1),
                menu_rect.min + egui::vec2(width, (i as f32 + 1.0) * theme::MENU_ITEM_H + theme::SP1),
            );
            let hovered = pointer.map_or(false, |p| item_rect.contains(p));
            if hovered {
                painter.rect_filled(item_rect, theme::R_CONTROL, theme::subtle_hover());
            }
            let text_color = if item.destructive { theme::danger() } else { theme::fg1() };
            painter.text(
                item_rect.min + egui::vec2(theme::SP3, 0.0),
                egui::Align2::LEFT_CENTER,
                &item.label,
                egui::FontId::new(14.0, egui::FontFamily::Proportional),
                text_color,
            );
            if hovered && ui.input(|i| i.pointer.primary_clicked()) {
                result = Some(i);
                self.open = false;
            }
        }
        result
    }
}

/// A toast notification (shown via ToastStore).
pub fn toast(ui: &mut egui::Ui, message: &str, kind: ToastKind) {
    let (fill, _ink) = match kind {
        ToastKind::Info => (theme::flyout(), theme::fg1()),
        ToastKind::Success => (theme::success(), theme::on_green()),
        ToastKind::Warning => (theme::warning(), theme::fg1()),
        ToastKind::Error => (theme::danger(), theme::fg1()),
    };
    ui.painter().rect_filled(ui.available_rect_before_wrap(), theme::R_PANEL, fill);
    ui.label(message);
}

pub enum ToastKind {
    Info,
    Success,
    Warning,
    Error,
}

/// A sheet (side panel) drawn on the right edge.
pub struct Sheet {
    pub open: bool,
    pub title: String,
    pub content: Box<dyn FnMut(&mut egui::Ui)>,
}

impl Sheet {
    pub fn new(title: impl Into<String>, content: impl FnMut(&mut egui::Ui) + 'static) -> Self {
        Self {
            open: false,
            title: title.into(),
            content: Box::new(content),
        }
    }

    pub fn show(&mut self, ctx: &egui::Context, rect: egui::Rect) {
        if !self.open {
            return;
        }
        egui::Area::new(egui::Id::new("sheet"))
            .fixed_pos(rect.min)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                ui.set_width(theme::SHEET_W);
                ui.painter().rect_filled(
                    ui.available_rect_before_wrap(),
                    theme::R_PANEL,
                    theme::dialog(),
                );
                ui.painter().rect_stroke(
                    ui.available_rect_before_wrap(),
                    theme::R_PANEL,
                    egui::Stroke::new(theme::RULE, theme::stroke()),
                    egui::StrokeKind::Inside,
                );
                ui.heading(&self.title);
                ui.separator();
                (self.content)(ui);
            });
    }
}
