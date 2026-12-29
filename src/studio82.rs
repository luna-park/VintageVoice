//! Studio 82: colours and controls shared by the editor and preset dialogs.
use eframe::egui::{
    self, Align2, Color32 as Color, FontId, Rect, RichText, Stroke, Ui, pos2, vec2,
};
pub const CASE: Color = Color::from_rgb(214, 206, 185);
pub const PANEL: Color = Color::from_rgb(193, 185, 165);
pub const INK: Color = Color::from_rgb(35, 44, 48);
pub const KEY: Color = Color::from_rgb(56, 65, 70);
pub const LIGHT: Color = Color::from_rgb(251, 244, 222);
pub const ORANGE: Color = Color::from_rgb(245, 98, 43);
pub const AMBER: Color = Color::from_rgb(255, 194, 96);
pub const GLASS: Color = Color::from_rgb(18, 28, 29);
pub const GRID: Color = Color::from_rgb(36, 50, 48);
pub const MUTED: Color = Color::from_rgb(76, 74, 63);
pub const ERROR: Color = Color::from_rgb(143, 31, 16);
const RUST: Color = Color::from_rgb(198, 65, 20);

pub fn install(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::light();
    visuals.window_fill = CASE;
    visuals.panel_fill = CASE;
    visuals.extreme_bg_color = LIGHT;
    visuals.faint_bg_color = PANEL;
    visuals.selection.bg_fill = ORANGE;
    visuals.selection.stroke.color = INK;
    visuals.widgets.noninteractive.fg_stroke.color = INK;
    visuals.widgets.noninteractive.bg_stroke.color = MUTED;
    visuals.widgets.inactive.weak_bg_fill = Color::from_rgb(230, 223, 204);
    visuals.widgets.inactive.fg_stroke.color = INK;
    visuals.widgets.hovered.weak_bg_fill = LIGHT;
    visuals.widgets.hovered.bg_stroke.color = RUST;
    visuals.widgets.active.bg_stroke.color = RUST;
    visuals.widgets.active.weak_bg_fill = ORANGE;
    visuals.widgets.open.weak_bg_fill = PANEL;
    visuals.hyperlink_color = RUST;
    ctx.set_visuals(visuals);

    // Keep the built-in fallback fonts on systems without these Windows faces.
    if let Some(dir) = std::env::var_os("WINDIR") {
        let dir = std::path::PathBuf::from(dir).join("Fonts");
        let mut fonts = egui::FontDefinitions::default();
        for (name, file, family) in [
            ("logo", "ariblk.ttf", egui::FontFamily::Name("logo".into())),
            ("panel", "seguisb.ttf", egui::FontFamily::Proportional),
        ] {
            if let Ok(data) = std::fs::read(dir.join(file)) {
                fonts
                    .font_data
                    .insert(name.into(), egui::FontData::from_owned(data).into());
                fonts
                    .families
                    .entry(family)
                    .or_default()
                    .insert(0, name.into());
            }
        }
        ctx.set_fonts(fonts);
    }
}

pub fn header(ui: &mut Ui, pitch: f32) {
    let p = ui.painter().clone();
    let bounds = ui.max_rect().expand(13.);
    for corner in [
        bounds.left_top(),
        bounds.right_top(),
        bounds.left_bottom(),
        bounds.right_bottom(),
    ] {
        p.circle_filled(corner, 5., Color::from_rgb(165, 156, 135));
        p.circle_filled(corner, 3.8, Color::from_gray(113));
        p.line_segment(
            [corner + vec2(-2.2, 2.2), corner + vec2(2.2, -2.2)],
            (1.3, INK),
        );
    }
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 54.), egui::Sense::hover());
    let logo = egui::FontFamily::Name("logo".into());
    let family = if ui.fonts(|f| f.families().contains(&logo)) {
        logo
    } else {
        egui::FontFamily::Proportional
    };
    let mut x = r.left();
    for (part, color) in [("Vintage", INK), ("Voice", RUST)] {
        let text = RichText::new(part)
            .font(FontId::new(31., family.clone()))
            .italics()
            .extra_letter_spacing(-1.5)
            .color(color);
        let galley = egui::WidgetText::from(text).into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            egui::TextStyle::Heading,
        );
        let width = galley.size().x;
        p.galley(pos2(x, r.top() - 4.), galley, color);
        x += width;
    }
    p.text(
        r.left_bottom(),
        Align2::LEFT_BOTTOM,
        "luna-park discoteque",
        FontId::monospace(13.),
        INK,
    );
    let lcd = Rect::from_center_size(r.right_center() - vec2(61., 0.), vec2(122., 45.));
    p.rect_filled(lcd, 5., GLASS);
    p.rect_stroke(
        lcd,
        5.,
        (2., Color::from_gray(16)),
        egui::StrokeKind::Inside,
    );
    p.text(
        lcd.center() - vec2(12., 0.),
        Align2::CENTER_CENTER,
        format!("{pitch:.0}"),
        FontId::monospace(28.),
        AMBER,
    );
    p.text(
        lcd.right_bottom() - vec2(13., 10.),
        Align2::RIGHT_BOTTOM,
        "Гц",
        FontId::monospace(14.),
        AMBER,
    );
    let mut slot = x + 34.;
    while slot < lcd.left() - 26. {
        let top = pos2(slot, r.center().y - 12.);
        p.line_segment(
            [top, top + vec2(-9., 24.)],
            (3., Color::from_rgb(142, 141, 127)),
        );
        slot += 8.;
    }
}

pub enum Key {
    Preset(bool),
    Transport(bool),
    Save,
}

pub fn key(ui: &mut Ui, text: &str, size: egui::Vec2, kind: Key) -> egui::Response {
    let selected = matches!(kind, Key::Preset(true));
    let accent = selected || matches!(kind, Key::Transport(_));
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, ui.is_enabled(), selected, text)
    });
    let down = selected || response.is_pointer_button_down_on();
    let color = if accent { ORANGE } else { KEY };
    let color = if response.hovered() {
        color.gamma_multiply(1.16)
    } else {
        color
    };
    let p = ui.painter();
    p.rect_filled(rect, 5., Color::from_rgb(63, 57, 47));
    let mut face = rect;
    if down {
        face.min.y += 2.;
    }
    face.max.y -= if down { 1. } else { 3. };
    p.rect_filled(face, 5., color);
    p.hline(
        face.left() + 4.0..=face.right() - 4.,
        face.top() + 1.,
        (1., Color::from_white_alpha(48)),
    );
    let label_color = if accent {
        Color::from_rgb(35, 29, 23)
    } else {
        LIGHT
    };
    let mut job = egui::text::LayoutJob::simple(
        text.into(),
        FontId::proportional(13.),
        label_color,
        f32::INFINITY,
    );
    job.halign = egui::Align::Center;
    let galley = p.layout_job(job);
    let mut at = pos2(face.center().x, face.center().y - galley.size().y * 0.5);
    if !matches!(kind, Key::Preset(_)) {
        at.x += 9.;
        let center = face.center() - vec2(galley.size().x / 2. + 8., 0.);
        if matches!(kind, Key::Save) {
            p.circle_filled(center, 7., GLASS);
            p.circle_filled(center, 5.8, Color::from_rgb(255, 66, 55));
        } else if matches!(kind, Key::Transport(true)) {
            p.rect_filled(
                Rect::from_center_size(center, vec2(10., 10.)),
                1.,
                label_color,
            );
        } else {
            p.add(egui::Shape::convex_polygon(
                vec![
                    center + vec2(-4., -6.),
                    center + vec2(6., 0.),
                    center + vec2(-4., 6.),
                ],
                label_color,
                Stroke::NONE,
            ));
        }
    }
    p.galley(at, galley, label_color);
    if response.has_focus() {
        ui.painter().rect_stroke(
            response.rect.expand(1.),
            5.,
            (1.5, RUST),
            egui::StrokeKind::Outside,
        );
    }
    response
}

pub fn fader(
    ui: &mut Ui,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    digits: usize,
) -> egui::Response {
    let step = if digits == 0 { 1. } else { 0.01 };
    let response = ui
        .scope(|ui| {
            // Keep egui's slider hit testing and keyboard navigation.
            ui.set_opacity(0.);
            ui.spacing_mut().interact_size.y = 26.;
            ui.add(
                egui::Slider::new(value, range.clone())
                    .show_value(false)
                    .step_by(step)
                    .fixed_decimals(digits)
                    .handle_shape(egui::style::HandleShape::Rect { aspect_ratio: 1.25 }),
            )
        })
        .inner;
    let r = response.rect;
    let p = ui.painter();
    let rail = Rect::from_center_size(r.center(), vec2(r.width(), 5.));
    p.rect_filled(rail, 2., GLASS);
    let axis = r.x_range().shrink(r.height() * 0.5);
    for n in 0..=20 {
        let x = egui::lerp(axis.min..=axis.max, n as f32 / 20.);
        let y = rail.top() - 2.;
        p.vline(x, y - if n % 5 == 0 { 6. } else { 3. }..=y, (1., MUTED));
    }
    let t = egui::remap_clamp(*value, range.clone(), 0.0..=1.);
    let cap = Rect::from_center_size(
        pos2(egui::lerp(axis.min..=axis.max, t), rail.center().y),
        vec2(26., 20.),
    );
    p.rect_filled(cap.translate(vec2(0., 2.)), 3., Color::from_black_alpha(95));
    p.rect_filled(
        cap,
        3.,
        if response.hovered() || response.dragged() {
            KEY
        } else {
            INK
        },
    );
    p.hline(
        cap.left() + 2.0..=cap.right() - 2.,
        cap.top() + 2.,
        (1., Color::from_white_alpha(58)),
    );
    p.rect_filled(
        Rect::from_center_size(cap.center(), vec2(3., 20.)),
        0.,
        ORANGE,
    );
    if response.has_focus() {
        p.rect_stroke(
            cap.expand(1.),
            4.,
            Stroke::new(1.5, RUST),
            egui::StrokeKind::Outside,
        );
    }
    let num = ui.add_sized(
        [48., 24.],
        egui::DragValue::new(value)
            .speed(step)
            .fixed_decimals(digits)
            .range(range),
    );
    response.union(num)
}
