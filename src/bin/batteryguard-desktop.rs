#![cfg_attr(windows, windows_subsystem = "windows")]
use eframe::egui::*;
use std::time::{Duration, Instant};
const BG: Color32 = Color32::from_rgb(13, 20, 32);
const CARD: Color32 = Color32::from_rgb(24, 35, 51);
const MUTED: Color32 = Color32::from_rgb(164, 182, 204);
const INK: Color32 = Color32::from_rgb(240, 247, 255);
const MINT: Color32 = Color32::from_rgb(88, 227, 186);
const LINE: Color32 = Color32::from_rgb(48, 65, 87);
#[path = "../live.rs"]
mod live;
#[derive(Default)]
struct App {
    monitor: live::Monitor,
}
fn font(size: f32, bold: bool) -> FontId {
    FontId::new(
        size,
        if bold {
            FontFamily::Name("bold".into())
        } else {
            FontFamily::Proportional
        },
    )
}
fn label(s: impl Into<String>, size: f32, color: Color32, b: bool) -> RichText {
    RichText::new(s).font(font(size, b)).color(color)
}
fn card() -> Frame {
    Frame::none().fill(CARD).rounding(16.).inner_margin(22.)
}
fn button(ui: &mut Ui, s: &str, w: f32, active: bool) -> bool {
    ui.add_sized(
        [w, 36.],
        Button::new(label(s, 15., if active { BG } else { INK }, true))
            .fill(if active { MINT } else { LINE })
            .rounding(8.),
    )
    .clicked()
}
impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        CentralPanel::default()
            .frame(Frame::none().fill(BG).inner_margin(24.))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(35., 35.), Sense::hover());
                    let p = ui.painter();
                    p.rect_filled(r, 10., MINT);
                    p.add(Shape::convex_polygon(
                        vec![
                            r.min + vec2(21., 5.),
                            r.min + vec2(9., 20.),
                            r.min + vec2(18., 20.),
                        ],
                        BG,
                        Stroke::NONE,
                    ));
                    p.add(Shape::convex_polygon(
                        vec![
                            r.min + vec2(14., 30.),
                            r.min + vec2(26., 15.),
                            r.min + vec2(17., 15.),
                        ],
                        BG,
                        Stroke::NONE,
                    ));
                    ui.label(label("BatteryGuard", 26., INK, true));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(label("Theo dõi pin hệ thống", 15., MUTED, false));
                    });
                });
                ui.add_space(18.);
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.monitor.show(ui));
            });
    }
}
fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([1024., 680.])
            .with_min_inner_size([880., 540.]),
        ..Default::default()
    };
    eframe::run_native(
        "BatteryGuard",
        options,
        Box::new(|cc| {
            let mut fonts = FontDefinitions::default();
            fonts.font_data.insert(
                "lato".into(),
                FontData::from_static(include_bytes!("../../assets/Lato-Regular.ttf")),
            );
            fonts.font_data.insert(
                "bold".into(),
                FontData::from_static(include_bytes!("../../assets/Lato-Bold.ttf")),
            );
            fonts
                .families
                .get_mut(&FontFamily::Proportional)
                .unwrap()
                .insert(0, "lato".into());
            fonts
                .families
                .insert(FontFamily::Name("bold".into()), vec!["bold".into()]);
            cc.egui_ctx.set_fonts(fonts);
            cc.egui_ctx.style_mut(|st| {
                st.visuals = Visuals::dark();
                st.visuals.override_text_color = Some(INK);
                st.visuals.selection.bg_fill = MINT;
                st.visuals.widgets.active.bg_fill = MINT;
                st.text_styles.insert(TextStyle::Body, font(15., false));
                st.spacing.interact_size.y = 26.;
                st.spacing.item_spacing = vec2(8., 4.);
            });
            Ok(Box::new(App::default()))
        }),
    )
}
