//! Custom UI widgets and badge chips matching OxyBrush.

use egui::{Color32, CornerRadius, Margin, Response, RichText, Stroke, Ui, pos2, vec2};

/// Accent clay color used in OxyBrush
pub const OXY_CLAY_ACCENT: Color32 = Color32::from_rgb(0xE0, 0x7A, 0x4F);

/// Render a badge chip with background color and text.
pub fn badge_chip(ui: &mut Ui, text: &str, bg: Color32, fg: Color32) {
    let padding = vec2(6.0, 2.0);
    let galley =
        ui.painter()
            .layout_no_wrap(text.to_string(), egui::FontId::proportional(11.0), fg);
    let size = galley.size() + padding * 2.0;
    let (rect, _response) = ui.allocate_exact_size(size, egui::Sense::hover());

    ui.painter().rect_filled(rect, CornerRadius::same(7), bg);
    ui.painter().galley(rect.min + padding, galley, fg);
}

/// A button styled as an OxyBrush primary action button.
pub fn primary_button(ui: &mut Ui, label: &str, accent: Color32) -> Response {
    let fill = accent.lerp_to_gamma(Color32::WHITE, 0.08);
    let [r, g, b, _] = egui::Rgba::from(fill).to_array();
    let luminance = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let ink = if luminance > 0.179 {
        Color32::BLACK
    } else {
        Color32::WHITE
    };
    let button = egui::Button::new(RichText::new(label).strong().color(ink))
        .fill(fill)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(8))
        .min_size(vec2(76.0, 27.0));

    ui.add(button)
}

/// A workspace tab with a soft accent for the selected output.
pub(crate) fn workspace_tab(ui: &mut Ui, label: &str, active: bool) -> Response {
    let accent = ui.visuals().selection.stroke.color;
    let text = if active {
        RichText::new(label)
            .strong()
            .color(accent.lerp_to_gamma(ui.visuals().text_color(), 0.38))
    } else {
        RichText::new(label).weak()
    };
    let mut button = egui::Button::new(text)
        .frame(active)
        .corner_radius(8)
        .min_size(vec2(0.0, 27.0));
    if active {
        button = button
            .fill(accent.linear_multiply(0.16))
            .stroke(Stroke::NONE);
    }
    let response = ui.add(button);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, active, label));
    response
}

pub(crate) fn workbench_pane(ui: &Ui) -> egui::Frame {
    egui::Frame::new()
        .fill(ui.visuals().extreme_bg_color)
        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
        .corner_radius(13)
        .inner_margin(Margin::same(12))
}

pub(crate) fn code_pane(
    ui: &mut Ui,
    id: &str,
    text: &mut String,
    editable: bool,
    hint: &str,
    jump_to_line: Option<usize>,
) -> Response {
    let height = ui.available_height().max(20.0);
    egui::ScrollArea::vertical()
        .id_salt(id)
        .max_height(height)
        .show(ui, |ui| {
            let line_range = jump_to_line.and_then(|line| {
                let mut rows = text.split_inclusive('\n');
                let start: usize = rows
                    .by_ref()
                    .take(line.saturating_sub(1))
                    .map(|row| row.chars().count())
                    .sum();
                let length = rows.next()?.trim_end_matches(['\r', '\n']).chars().count();
                Some((start, length))
            });
            let mut output = egui::TextEdit::multiline(text)
                .code_editor()
                .frame(egui::Frame::NONE)
                .margin(Margin::symmetric(1, 5))
                .desired_width(f32::INFINITY)
                .min_size(vec2(0.0, height))
                .desired_rows(1)
                .hint_text(hint)
                .interactive(editable)
                .show(ui);
            if let Some((start, length)) = line_range {
                let cursor = egui::text::CCursor::new(start);
                let target = output
                    .galley
                    .pos_from_cursor(cursor)
                    .translate(output.galley_pos.to_vec2());
                ui.scroll_to_rect(target, Some(egui::Align::Center));
                if editable {
                    output
                        .state
                        .cursor
                        .set_char_range(Some(egui::text::CCursorRange::two(
                            cursor,
                            egui::text::CCursor::new(start + length),
                        )));
                    output.state.store(ui.ctx(), output.response.id);
                    output.response.request_focus();
                }
            }
            output.response.response
        })
        .inner
}

/// Draw a subtle horizontal separator with title.
pub fn section_header(ui: &mut Ui, title: &str, accent: Color32) {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).strong().color(accent));
        let rect = ui.available_rect_before_wrap();
        let y = rect.center().y;
        ui.painter().line_segment(
            [pos2(rect.min.x + 8.0, y), pos2(rect.max.x - 4.0, y)],
            Stroke::new(1.0, Color32::from_gray(50)),
        );
    });
    ui.add_space(2.0);
}

/// Alert / notification banner.
pub fn alert_box(ui: &mut Ui, text: &str, is_error: bool) {
    let (bg, border, fg) = if is_error {
        (
            Color32::from_rgb(50, 18, 18),
            Color32::from_rgb(180, 50, 50),
            Color32::from_rgb(255, 180, 180),
        )
    } else {
        (
            Color32::from_rgb(18, 40, 24),
            Color32::from_rgb(50, 150, 80),
            Color32::from_rgb(180, 240, 200),
        )
    };

    egui::Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0, border))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(if is_error { "⚠" } else { "✔" })
                        .color(fg)
                        .strong(),
                );
                ui.label(RichText::new(text).color(fg));
            });
        });
}
