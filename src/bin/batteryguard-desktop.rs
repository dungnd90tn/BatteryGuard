#![cfg_attr(windows, windows_subsystem = "windows")]
use eframe::egui::*;
use std::time::{Duration, Instant};
const BG: Color32 = Color32::from_rgb(10, 16, 26);
const CARD: Color32 = Color32::from_rgb(19, 30, 45);
const MUTED: Color32 = Color32::from_rgb(164, 182, 204);
const INK: Color32 = Color32::from_rgb(240, 247, 255);
const MINT: Color32 = Color32::from_rgb(83, 231, 189);
const LINE: Color32 = Color32::from_rgb(41, 57, 77);
#[path = "../live.rs"]
mod live;
#[path = "../visual.rs"]
mod visual;
const CYAN: Color32 = Color32::from_rgb(99, 202, 255);
const AMBER: Color32 = Color32::from_rgb(255, 193, 97);
fn heading(ui: &mut Ui, title: &str, accent: Color32) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(4., 16.), Sense::hover());
        ui.painter().rect_filled(r, 2., accent);
        ui.label(label(title, 18., INK, true));
    });
}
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
    Frame::none()
        .fill(CARD)
        .stroke(Stroke::new(1_f32, LINE))
        .rounding(14.)
        .inner_margin(18.)
}
fn button(ui: &mut Ui, s: &str, w: f32, active: bool) -> bool {
    ui.add_sized(
        [w, 36.],
        Button::new(label(s, 15., if active { BG } else { INK }, true))
            .fill(if active { MINT } else { LINE })
            .stroke(Stroke::NONE)
            .rounding(8.),
    )
    .clicked()
}
impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        CentralPanel::default()
            .frame(Frame::none().fill(BG).inner_margin(24.))
            .show(ctx, |ui| {
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.monitor.show(ui));
            });
    }
}
fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([1080., 700.])
            .with_min_inner_size([860., 520.]),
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
            cc.egui_ctx.set_theme(Theme::Dark);
            cc.egui_ctx.style_mut(|st| {
                st.visuals = Visuals::dark();
                st.visuals.override_text_color = Some(INK);
                st.visuals.selection.bg_fill = MINT;
                st.visuals.widgets.active.bg_fill = LINE;

                st.visuals.widgets.hovered.bg_fill = Color32::from_rgb(50, 74, 96);
                st.visuals.widgets.inactive.fg_stroke.color = MINT;
                st.visuals.widgets.hovered.fg_stroke.color = INK;
                st.visuals.widgets.active.fg_stroke.color = MINT;
                st.visuals.selection.stroke.color = BG;
                st.visuals.extreme_bg_color = BG;
                st.visuals.widgets.inactive.bg_fill = Color32::from_rgb(49, 68, 88);
                st.text_styles.insert(TextStyle::Body, font(15., false));
                st.spacing.interact_size.y = 26.;
                st.spacing.item_spacing = vec2(8., 4.);
            });
            Ok(Box::new(App::default()))
        }),
    )
}
