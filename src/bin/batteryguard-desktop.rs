#![cfg_attr(windows, windows_subsystem = "windows")]
#[path = "../simulator.rs"]
mod simulator;
use eframe::egui::*;
use simulator::Sim;
use std::time::{Duration, Instant};
const BG: Color32 = Color32::from_rgb(13, 20, 32);
const CARD: Color32 = Color32::from_rgb(24, 35, 51);
const MUTED: Color32 = Color32::from_rgb(164, 182, 204);
const INK: Color32 = Color32::from_rgb(240, 247, 255);
const MINT: Color32 = Color32::from_rgb(88, 227, 186);
const BLUE: Color32 = Color32::from_rgb(125, 182, 255);
const LINE: Color32 = Color32::from_rgb(48, 65, 87);
#[path = "../live.rs"]
mod live;
struct App {
    real: bool,
    monitor: live::Monitor,
    sim: Sim,
    last: Instant,
    speed: u32,
    running: bool,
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
fn clock(sec: f64) -> String {
    let n = sec as u64;
    format!("{:02}:{:02}:{:02}", n / 3600, n / 60 % 60, n % 60)
}
fn graph(ui: &mut Ui, s: &Sim) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 186.), Sense::hover());
    let p = ui.painter();
    let a = r.left() + 40.;
    let b = r.right() - 6.;
    let end = s.elapsed.max(1800.);
    let x = |t: f64| b - ((end - t) / 1800.) as f32 * (b - a);
    let y = |v: f64| r.top() + 10. + (100. - v) as f32 * 1.42;
    let at = |t: f64, v: f64| pos2(x(t), y(v));
    p.rect_filled(
        Rect::from_min_max(pos2(a, y(s.high.into())), pos2(b, y(s.low.into()))),
        0.,
        Color32::from_rgba_unmultiplied(88, 227, 186, 14),
    );
    for i in [0, 25, 50, 75, 100] {
        let h = y(i as f64);
        p.line_segment([pos2(a, h), pos2(b, h)], Stroke::new(1.0_f32, LINE));
        p.text(
            pos2(a - 8., h),
            Align2::RIGHT_CENTER,
            format!("{i}%"),
            font(12., false),
            MUTED,
        );
    }
    for i in [s.low, s.high] {
        let h = y(i.into());
        p.extend(Shape::dashed_line(
            &[pos2(a, h), pos2(b, h)],
            Stroke::new(1.0_f32, BLUE),
            5.,
            5.,
        ));
    }
    for i in 0..=3 {
        let t = end - 1800. + i as f64 * 600.;
        p.text(
            pos2(x(t), r.bottom()),
            [
                Align2::LEFT_BOTTOM,
                Align2::CENTER_BOTTOM,
                Align2::CENTER_BOTTOM,
                Align2::RIGHT_BOTTOM,
            ][i],
            clock(t),
            font(12., false),
            MUTED,
        );
    }
    let mut points = vec![];
    for &(t, v) in &s.history {
        points.push(pos2(x(t).max(a), y(v)))
    }
    let now = at(s.elapsed, s.soc);
    points.push(now);
    p.add(Shape::line(points, Stroke::new(2.8_f32, MINT)));
    p.circle_filled(now, 4., MINT);
}
fn overview(ui: &mut Ui, s: &Sim) {
    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(label("PIN ẢO    /    60 Wh", 14., MUTED, true));
        ui.horizontal(|ui| {
            ui.label(label(format!("{:.1}%", s.soc), 48., INK, true));
            ui.add_space(10.);
            ui.label(label(s.state(), 19., if s.ac { MINT } else { BLUE }, true));
        });
        ui.add_space(7.);
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 16.), Sense::hover());
        let p = ui.painter();
        p.rect_filled(r, 6., LINE);
        let mut fill = r;
        fill.max.x = r.left() + r.width() * s.soc as f32 / 100.;
        p.rect_filled(fill, 6., if s.ac { MINT } else { BLUE });
        for v in [s.low, s.high] {
            let x = r.left() + v as f32 * r.width() / 100.;
            p.line_segment(
                [pos2(x, r.top() - 3.), pos2(x, r.bottom() + 3.)],
                Stroke::new(2.0_f32, INK),
            );
        }
        ui.add_space(17.);
        ui.columns(3, |cols| {
            for (col, (name, val)) in cols.iter_mut().zip([
                ("Công suất", format!("{:+.0} W", s.power())),
                ("Còn lại", format!("{:.1} Wh", s.soc * s.capacity / 100.)),
                ("Chu kỳ EFC", format!("{:.3}", s.discharged / s.capacity)),
            ]) {
                col.label(label(name, 14., MUTED, false));
                col.label(label(val, 21., INK, true));
            }
        });
    });
    ui.add_space(12.);
    card().show(ui, |ui| {
        ui.label(label("Lịch sử mức pin", 20., INK, true));
        ui.add_space(4.);
        ui.label(label(
            format!("30 phút mô phỏng   •   Ngưỡng {}% – {}%", s.low, s.high),
            14.,
            MUTED,
            false,
        ));
        ui.add_space(8.);
        graph(ui, s);
    });
}
fn controls(ui: &mut Ui, app: &mut App) {
    card().show(ui, |ui| {
        let w = ui.available_width();
        ui.set_width(w);
        let s = &mut app.sim;
        ui.label(label("Điều khiển sạc", 21., INK, true));
        ui.add_space(12.);
        ui.label(label(
            if s.ac {
                "Đang cắm nguồn AC"
            } else {
                "Đang dùng pin"
            },
            15.,
            MUTED,
            false,
        ));
        ui.add_space(4.);
        ui.horizontal(|ui| {
            let half = (w - 8.) / 2.;
            if button(
                ui,
                if s.ac {
                    "Rút nguồn"
                } else {
                    "Cắm nguồn"
                },
                half,
                true,
            ) {
                s.ac = !s.ac;
                s.sync()
            }
            ui.add_enabled_ui(s.ac, |ui| {
                if button(
                    ui,
                    if s.paused {
                        "Cho phép sạc"
                    } else {
                        "Tạm dừng sạc"
                    },
                    half,
                    false,
                ) {
                    s.pause()
                }
            });
        });
        ui.add_space(16.);
        ui.spacing_mut().slider_width = w - 84.;
        ui.label("Bắt đầu sạc khi pin bằng hoặc dưới");
        ui.add(Slider::new(&mut s.low, 5..=s.high - 5).suffix("%"));
        ui.add_space(8.);
        ui.label("Dừng sạc khi pin đạt");
        ui.add(Slider::new(&mut s.high, s.low + 5..=100).suffix("%"));
        ui.add_space(8.);
        ui.label("Công suất tiêu thụ khi rút nguồn");
        ui.add(
            Slider::new(&mut s.load, 5.0..=60.0)
                .step_by(1.)
                .suffix(" W"),
        );
        s.sync();
        ui.add_space(12.);
        ui.separator();
        ui.add_space(12.);
        ui.horizontal(|ui| {
            ui.label(label("Thời gian ảo", 18., INK, true));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(label(clock(s.elapsed), 18., MINT, true));
            });
        });
        ui.add_space(8.);
        ui.horizontal(|ui| {
            for speed in [1, 30, 120, 600] {
                if button(ui, &format!("{speed}×"), (w - 24.) / 4., app.speed == speed) {
                    app.speed = speed
                }
            }
        });
        ui.add_space(10.);
        ui.horizontal(|ui| {
            if button(
                ui,
                if app.running {
                    "Dừng thời gian"
                } else {
                    "Chạy tiếp"
                },
                (w - 8.) / 2.,
                false,
            ) {
                app.running = !app.running
            }
            if button(ui, "Đặt lại", (w - 8.) / 2., false) {
                *app = App::default()
            }
        });
        ui.add_space(14.);
        ui.label(label(
            "Khi cắm lại giữa hai ngưỡng, pin sẽ chờ. Chọn Đặt lại để bắt đầu phiên mới.",
            15.,
            MUTED,
            false,
        ));
    });
}
impl App {
    fn select(&mut self, real: bool) {
        if self.real != real {
            self.real = real;
            self.last = Instant::now();
            self.monitor.clear();
        }
    }
}
impl Default for App {
    fn default() -> Self {
        Self {
            real: false,
            monitor: Default::default(),
            sim: Sim::default(),
            last: Instant::now(),
            speed: 30,
            running: true,
        }
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        let now = Instant::now();
        let delta = now.duration_since(self.last).as_secs_f64().min(1.);
        self.last = now;
        if !self.real && self.running {
            self.sim.advance(delta * self.speed as f64);
            ctx.request_repaint_after(Duration::from_millis(100));
        }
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
                    ui.add_space(10.);
                    if button(ui, "Mô phỏng", 116., !self.real) {
                        self.select(false);
                    }
                    if button(ui, "Pin thật", 106., self.real) {
                        self.select(true);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(label(
                            if self.real {
                                "Đọc từ hệ điều hành"
                            } else {
                                "Không tác động đến phần cứng"
                            },
                            15.,
                            MUTED,
                            false,
                        ));
                    });
                });
                ui.add_space(18.);
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if self.real {
                            if self.monitor.show(ui) {
                                self.select(false);
                            }
                            return;
                        }
                        let w = ui.available_width();
                        ui.horizontal_top(|ui| {
                            ui.allocate_ui_with_layout(
                                vec2(w - 386., 0.),
                                Layout::top_down(Align::Min),
                                |ui| overview(ui, &self.sim),
                            );
                            ui.add_space(10.);
                            ui.allocate_ui_with_layout(
                                vec2(360., 0.),
                                Layout::top_down(Align::Min),
                                |ui| controls(ui, self),
                            );
                        });
                    });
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
            let mut app = App::default();
            app.select(std::env::args_os().any(|a| a == "--real"));
            Ok(Box::new(app))
        }),
    )
}
