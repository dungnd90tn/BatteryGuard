//! Resolution-independent artwork for the native desktop dashboard.
use super::*;

pub(super) fn refresh_button(ui: &mut Ui, pending: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(36., 36.), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, !pending, "Làm mới"));
    let highlighted = response.hovered() || response.has_focus();
    let ink = if highlighted { MINT } else { INK };
    let paint = ui.painter();
    paint.rect_filled(rect, 9., if highlighted { LINE } else { CARD });
    paint.rect_stroke(
        rect,
        9.,
        Stroke::new(1_f32, if highlighted { CYAN } else { LINE }),
    );
    let center = rect.center();
    let arc = (0..=36)
        .map(|i| {
            let angle = (10. + 308. * i as f32 / 36.).to_radians();
            center + Vec2::angled(angle) * 8.
        })
        .collect();
    paint.add(Shape::line(arc, Stroke::new(2_f32, ink)));
    paint.add(Shape::convex_polygon(
        vec![
            center + vec2(7.6, -9.),
            center + vec2(7.6, -3.),
            center + vec2(1.6, -3.),
        ],
        ink,
        Stroke::NONE,
    ));
    let response = response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(if pending {
            "Đang đọc dữ liệu pin…"
        } else {
            "Làm mới dữ liệu pin"
        });
    !pending && response.clicked()
}

pub(super) fn brand(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(40., 40.), Sense::hover());
    let p = ui.painter();
    let at = |x, y| r.min + vec2(x, y);
    p.rect_filled(r, 12., MINT);
    p.rect_filled(Rect::from_min_max(at(10., 9.), at(30., 34.)), 5., BG);
    p.rect_filled(Rect::from_min_max(at(16., 5.), at(24., 8.)), 1.5, BG);

    // Two overlapping wedges form a single lightning cutout.
    for points in [
        [at(23., 11.), at(13., 23.), at(20., 23.)],
        [at(17., 32.), at(27., 20.), at(20., 20.)],
    ] {
        p.add(Shape::convex_polygon(points.to_vec(), MINT, Stroke::NONE));
    }
}

pub(super) fn gauge(ui: &mut Ui, level: Option<f64>, state: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 188.), Sense::hover());
    if !ui.is_rect_visible(r) {
        return;
    }
    let paint = ui.painter_at(r);
    let center = pos2(r.center().x, r.top() + 104.);
    let level = level.filter(|v| (0.0..=100.).contains(v));
    let fraction = level.unwrap_or_default() as f32 / 100.;
    let at = |t: f32, radius: f32| center + Vec2::angled((140. + t * 260.).to_radians()) * radius;
    let arc = |end: f32, width: f32, color: Color32| {
        let count = (end * 144.).ceil() as usize;
        if count > 0 {
            let points = (0..=count)
                .map(|i| at(end * i as f32 / count as f32, 84.))
                .collect();
            paint.add(Shape::line(points, Stroke::new(width, color)));
            for t in [0., end] {
                paint.circle_filled(at(t, 84.), width * 0.5, color);
            }
        }
    };
    arc(1., 10., LINE);
    let cyan = Color32::from_rgb(72, 183, 245);
    for i in 0..=50 {
        let t = i as f32 / 50.;
        let major = i % 5 == 0;
        let color = if level.is_some() && t <= fraction {
            cyan.lerp_to_gamma(MINT, t)
        } else if major {
            MUTED
        } else {
            LINE
        };
        paint.line_segment(
            [at(t, 94.), at(t, if major { 101. } else { 97. })],
            Stroke::new(if major { 1.8_f32 } else { 1_f32 }, color),
        );
    }

    if fraction > 0. {
        arc(fraction, 18., MINT.gamma_multiply(0.06));
        arc(fraction, 10., cyan);
        // One continuous strip avoids seams between adjacent color stops.
        let mut band = Mesh::default();
        let steps = (fraction * 128.).ceil() as u32;
        for i in 0..=steps {
            let t = fraction * i as f32 / steps as f32;
            let tint = cyan.lerp_to_gamma(MINT, t / fraction);
            band.colored_vertex(at(t, 79.), tint);
            band.colored_vertex(at(t, 89.), tint);
            let k = i * 2;
            if i > 0 {
                band.add_triangle(k - 2, k - 1, k);
                band.add_triangle(k, k - 1, k + 1);
            }
        }
        paint.add(Shape::mesh(band));
        let tip = at(fraction, 84.);
        paint.circle_filled(tip, 10., MINT.gamma_multiply(0.17));
        paint.circle_filled(tip, 6.5, MINT);
        paint.circle_filled(tip, 3., BG);
    }

    let number = level.map_or_else(|| "—".to_owned(), |v| format!("{v:.0}"));
    let digits = paint.layout_no_wrap(number, font(56., true), INK);
    let unit = paint.layout_no_wrap("%".to_owned(), font(24., true), MUTED);
    let width = digits.size().x
        + if level.is_some() {
            3. + unit.size().x
        } else {
            0.
        };
    let origin = center - vec2(width * 0.5, 12. + digits.size().y * 0.5);
    if level.is_some() {
        paint.galley(origin + vec2(digits.size().x + 3., 29.), unit, MUTED);
    }
    paint.galley(origin, digits, INK);
    paint.text(
        center + vec2(0., 30.),
        Align2::CENTER_CENTER,
        state,
        font(16., true),
        if level.is_some() { MINT } else { MUTED },
    );
    for (t, label) in [(0., "0"), (1., "100")] {
        paint.text(
            at(t, 84.) + vec2(0., 19.),
            Align2::CENTER_CENTER,
            label,
            font(12., false),
            MUTED,
        );
    }
}
