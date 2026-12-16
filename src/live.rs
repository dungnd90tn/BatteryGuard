//! Desktop hardware view. Only an explicit confirmation can call a hardware writer.
use super::*;
use serde_json::Value;
use std::sync::mpsc::{self, Receiver, TryRecvError};
type Sample = Result<Value, String>;
#[derive(Default)]
pub(super) struct Monitor {
    trends: Vec<Trend>,
    #[cfg(windows)]
    win: WinEdit,
    pending: Option<Receiver<Sample>>,
    last: Option<Instant>,
    sample: Option<Sample>,
    #[cfg(target_os = "linux")]
    edits: std::collections::HashMap<String, Edit>,
}
#[derive(Default)]
struct Trend {
    key: String,
    points: std::collections::VecDeque<(Instant, f32)>,
    limits: Option<(u8, u8)>,
}
impl Trend {
    fn record(&mut self, now: Instant, b: &Value) {
        let key = format!("{}:{}:{}", b["id"], b["Name"], b["model"]);
        if self.key != key {
            self.points.clear();
            self.key = key;
        }
        while self
            .points
            .front()
            .is_some_and(|(t, _)| now.duration_since(*t).as_secs() >= 1800)
        {
            self.points.pop_front();
        }
        if let Some(p) = percent(b) {
            self.points.push_back((now, p as f32));
        }
    }
    fn warning(&self, b: &Value) -> Option<&'static str> {
        let (low, high) = self.limits.unwrap_or((20, 80));
        let p = percent(b)?;
        match status(b) {
            "Đang xả" if p <= low as f64 => Some("Pin yếu · Hãy cắm nguồn."),
            "Đang sạc" | "Đã đầy" | "Đang cắm nguồn" if p >= high as f64 => {
                Some("Đã đạt mức pin cao · Có thể rút nguồn.")
            }
            _ => None,
        }
    }
    fn show(&mut self, ui: &mut Ui) {
        ui.label(label("Cảnh báo mức pin", 18., INK, true));
        let (lo, hi) = self.limits.get_or_insert((20, 80));
        ui.add(Slider::new(lo, 1..=(*hi - 1)).suffix("%").text("Khi xả"));
        ui.add(Slider::new(hi, (*lo + 1)..=100).suffix("%").text("Khi sạc"));
        ui.label(label(
            "Chỉ nhắc trong ứng dụng, không tự ngắt sạc.",
            14.,
            MUTED,
            false,
        ));
        ui.add_space(10.);
        ui.label(label("Mức pin · 30 phút gần nhất", 16., INK, true));
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 86.), Sense::hover());
        let paint = ui.painter();
        let plot = Rect::from_min_max(rect.min + vec2(40., 8.), rect.max - vec2(4., 8.));
        let y = |p: f32| plot.bottom() - plot.height() * p / 100.;
        for level in [0, 50, 100] {
            let h = y(level as f32);
            paint.text(
                pos2(rect.left(), h),
                Align2::LEFT_CENTER,
                format!("{level}%"),
                font(12., false),
                MUTED,
            );
            paint.line_segment(
                [pos2(plot.left(), h), pos2(plot.right(), h)],
                Stroke::new(1_f32, LINE),
            );
        }
        let now = Instant::now();
        let mut prev = None;
        for &(t, p) in &self.points {
            let age = now.duration_since(t).as_secs_f32();
            if age > 1800. {
                continue;
            }
            let pt = pos2(plot.right() - plot.width() * age / 1800., y(p));
            if let Some((last, at)) = prev {
                if t.duration_since(at).as_secs() < 30 {
                    paint.line_segment([last, pt], Stroke::new(2_f32, MINT));
                }
            }
            paint.circle_filled(pt, 2., MINT);
            prev = Some((pt, t));
        }
        if prev.is_none() {
            ui.label("Chưa có dữ liệu mức pin.");
        }
    }
}
#[cfg(target_os = "linux")]
#[derive(Default)]
struct Edit {
    low: u8,
    high: u8,
    confirm: Option<Vec<String>>,
    notice: String,
}
fn text(v: &Value) -> &str {
    v.as_str().unwrap_or("—")
}
fn percent(b: &Value) -> Option<f64> {
    b["percent"]
        .as_f64()
        .or_else(|| b["EstimatedChargeRemaining"].as_f64())
        .or_else(|| {
            let full = b["full_mwh"].as_f64()?;
            let now = b["remaining_mwh"].as_f64()?;
            (full > 0. && full < 4294967295. && now < 4294967295.).then_some(100. * now / full)
        })
        .filter(|v| (0.0..=100.).contains(v))
}
fn status(b: &Value) -> &'static str {
    match b["status"].as_str() {
        Some("Charging") => "Đang sạc",
        Some("Discharging") => "Đang xả",
        Some("Full") => "Đã đầy",
        Some("Not charging") => "Không sạc",
        _ if b["charging"] == true => "Đang sạc",
        _ if b["discharging"] == true => "Đang xả",
        _ if b["online"] == true => "Đang cắm nguồn",
        _ => match b["BatteryStatus"].as_u64() {
            Some(3) => "Đã đầy",
            Some(6..=9) => "Đang sạc",
            _ => "Chưa rõ trạng thái",
        },
    }
}
fn batteries(v: &Value) -> Vec<Value> {
    let fallback = v["win32_batteries"].as_array();
    let mut list = v["batteries"].as_array().cloned().unwrap_or_default();
    if let Some(basic) = fallback {
        if list.is_empty() {
            return basic.clone();
        }
        if list.len() == 1 && basic.len() == 1 {
            for name in ["EstimatedChargeRemaining", "Name", "BatteryStatus"] {
                list[0][name] = basic[0][name].clone();
            }
        }
    }
    list
}
fn metric(b: &Value, key: &str, alt: &str, unit: &str) -> String {
    let value = b[key].as_f64().map(|v| v / 1e6).or_else(|| {
        b[alt]
            .as_f64()
            .filter(|v| *v < 4294967295.)
            .map(|v| v / 1e3)
    });
    value.map_or("—".into(), |v| format!("{v:.2} {unit}"))
}
fn number(b: &Value, k: &str, u: &str) -> String {
    b[k].as_f64().map_or("—".into(), |v| format!("{v}{u}"))
}
fn details(ui: &mut Ui, b: &Value) {
    let id = text(&b["id"]);
    let model = if b["model"].is_string() {
        text(&b["model"])
    } else {
        text(&b["Name"])
    };
    let title = if b["id"].is_string() {
        format!("{id}    /    {model}")
    } else {
        model.to_string()
    };
    ui.label(label(title, 16., MUTED, true));
    ui.horizontal(|ui| {
        ui.label(label(
            percent(b).map_or("—".into(), |p| format!("{p:.0}%")),
            42.,
            INK,
            true,
        ));
        ui.label(label(status(b), 18., MINT, true));
    });
    if let Some(p) = percent(b) {
        ui.add(
            ProgressBar::new(p as f32 / 100.)
                .fill(MINT)
                .desired_height(12.),
        );
    }
    ui.add_space(12.);
    for (key, val) in [
        ("Chu kỳ sạc", number(b, "cycle_count", "")),
        (
            "Năng lượng còn lại",
            metric(b, "energy_now_uwh", "remaining_mwh", "Wh"),
        ),
        (
            "Dung lượng sạc đầy hệ thống báo",
            metric(b, "energy_full_uwh", "full_mwh", "Wh"),
        ),
        (
            "Dung lượng thiết kế",
            metric(b, "energy_design_uwh", "design_mwh", "Wh"),
        ),
        ("Điện áp", metric(b, "voltage_uv", "voltage_mv", "V")),
        ("Sạc đầy / thiết kế", number(b, "health_percent", "%")),
        ("Công suất", metric(b, "power_uw", "power_mw", "W")),
        ("Nhiệt độ", number(b, "temperature_c", " °C")),
    ] {
        ui.horizontal(|ui| {
            ui.label(label(key, 15., MUTED, false));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(label(val, 16., INK, true));
            });
        });
    }
    ui.label(label("Tỷ lệ dung lượng có thể thay đổi theo chế độ bảo vệ pin. Chưa đủ dữ liệu để xác định độ chai vật lý.", 14., MUTED, false));
}
impl Monitor {
    fn refresh(&mut self, ctx: &Context) {
        if self.pending.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        self.pending = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(batteryguard::snapshot().map_err(|e| e.to_string()));
            ctx.request_repaint();
        });
    }
    fn poll(&mut self, ctx: &Context) {
        if let Some(rx) = &self.pending {
            let data = match rx.try_recv() {
                Ok(d) => d,
                Err(TryRecvError::Disconnected) => Err("Luồng đọc pin đã dừng".into()),
                Err(TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(250));
                    return;
                }
            };
            if let Ok(report) = &data {
                let list = batteries(report);
                self.trends.resize_with(list.len(), Trend::default);
                for (trend, b) in self.trends.iter_mut().zip(&list) {
                    trend.record(Instant::now(), b);
                }
            }
            self.sample = Some(data);
            self.last = Some(Instant::now());
            self.pending = None;
        }
        if self
            .last
            .is_none_or(|t| t.elapsed() >= Duration::from_secs(5))
        {
            self.refresh(ctx)
        }
        ctx.request_repaint_after(Duration::from_secs(1));
    }
    pub fn show(&mut self, ui: &mut Ui) {
        #[cfg(windows)]
        if self.win.poll(ui.ctx()) {
            self.last = None;
        }
        self.poll(ui.ctx());
        let mut refresh = false;
        let report = self.sample.clone();
        let machine = report
            .as_ref()
            .and_then(|v| v.as_ref().ok())
            .map(|v| {
                format!(
                    "{}  •  {}  •  {}",
                    text(&v["vendor"]),
                    text(&v["model"]),
                    text(&v["platform"])
                )
            })
            .unwrap_or_else(|| "Thiết bị hiện tại".into());
        ui.horizontal(|ui| {
            ui.label(label(machine, 17., INK, true));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_enabled_ui(self.pending.is_none(), |ui| {
                    refresh = button(
                        ui,
                        if self.pending.is_some() {
                            "Đang đọc…"
                        } else {
                            "Quét lại"
                        },
                        110.,
                        false,
                    );
                });
                ui.label(label("Tự cập nhật mỗi 5 giây", 14., MUTED, false));
            });
        });
        ui.add_space(12.);
        let list = report
            .as_ref()
            .and_then(|r| r.as_ref().ok())
            .map(batteries)
            .unwrap_or_default();
        #[cfg(target_os = "linux")]
        self.edits
            .retain(|id, _| list.iter().any(|b| b["id"].as_str() == Some(id)));
        if list.is_empty() {
            card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.vertical_centered(|ui| {
                    ui.add_space(60.);
                    let (r, _) = ui.allocate_exact_size(vec2(74., 38.), Sense::hover());
                    ui.painter().rect_stroke(r, 6., Stroke::new(3.0_f32, MUTED));
                    ui.painter().rect_filled(
                        Rect::from_center_size(r.right_center() + vec2(5., 0.), vec2(5., 16.)),
                        2.,
                        MUTED,
                    );
                    ui.painter().line_segment(
                        [r.left_bottom() + vec2(9., 6.), r.right_top() - vec2(9., 6.)],
                        Stroke::new(3.0_f32, MUTED),
                    );
                    ui.add_space(18.);
                    let (title, desc) = match &report {
                        None => ("Đang tìm pin…", "Đang đọc thông tin từ hệ điều hành."),
                        Some(Err(e)) => ("Không đọc được thông tin pin", e.as_str()),
                        _ => (
                            "Không phát hiện pin hệ thống",
                            "Điều này bình thường trên PC để bàn.",
                        ),
                    };
                    ui.label(label(title, 26., INK, true));
                    ui.label(label(desc, 16., MUTED, false));
                    ui.add_space(18.);
                    ui.add_space(60.);
                });
            });
        }
        for (i, b) in list.iter().enumerate() {
            ui.push_id(i, |ui| {
                if let Some(msg) = self.trends[i].warning(b) {
                    ui.label(label(msg, 18., Color32::from_rgb(255, 193, 97), true));
                    ui.add_space(6.);
                }
                ui.columns(2, |cols| {
                    card().show(&mut cols[0], |ui| {
                        ui.set_width(ui.available_width());
                        details(ui, b);
                    });
                    card().show(&mut cols[1], |ui| {
                        ui.set_width(ui.available_width());
                        self.trends[i].show(ui);
                        ui.add_space(8.);
                        ui.separator();
                        ui.label(label("Điều khiển sạc", 20., INK, true));
                        ui.add_space(12.);
                        #[cfg(target_os = "linux")]
                        if let Some(id) = b["id"].as_str() {
                            let e = self.edits.entry(id.into()).or_insert_with(|| Edit::new(b));
                            ui.add_enabled_ui(self.pending.is_none(), |ui| {
                                refresh |= e.show(ui, id, b)
                            });
                        }
                        #[cfg(windows)]
                        if i == 0 {
                            if let Some(Ok(report)) = &report {
                                ui.add_enabled_ui(self.pending.is_none(), |ui| {
                                    self.win.show(ui, report)
                                });
                            }
                        } else {
                            ui.label(
                                "Cài đặt BIOS áp dụng cho hệ thống. Xem bảng điều khiển đầu tiên.",
                            );
                        }
                    });
                })
            });
            ui.add_space(12.);
        }
        if refresh {
            self.refresh(ui.ctx())
        }
    }
}
#[cfg(target_os = "linux")]
impl Edit {
    fn new(b: &Value) -> Self {
        let low = b["start_percent"].as_u64().unwrap_or(50).clamp(50, 95);
        let high = b["stop_percent"].as_u64().unwrap_or(80).clamp(low + 5, 100);
        Self {
            low: low as u8,
            high: high as u8,
            ..Default::default()
        }
    }
    fn show(&mut self, ui: &mut Ui, id: &str, b: &Value) -> bool {
        let thresholds = b["thresholds_exposed"] == true;
        let pause = b["pause_exposed"] == true;
        if !thresholds && !pause {
            ui.label("Chỉ giám sát. Trình điều khiển không cung cấp tính năng điều khiển sạc tương thích.");
            return false;
        }
        ui.label(label(
            "Thay đổi trên pin thật có thể vẫn có hiệu lực sau khi đóng ứng dụng.",
            15.,
            MUTED,
            false,
        ));
        ui.add_space(10.);
        if let Some(args) = self.confirm.clone() {
            ui.label(label(
                format!("Xác nhận lệnh trên pin thật {}", id),
                17.,
                INK,
                true,
            ));
            ui.label(match args[0].as_str() {
                "thresholds" => format!("Đặt ngưỡng bắt đầu {}% và dừng {}%", args[2], args[3]),
                "pause" => "Tạm dừng sạc".into(),
                _ => "Trở về sạc tự động".into(),
            });
            if button(ui, "Xác nhận thay đổi", 180., true) {
                self.confirm = None;
                let refs = args.iter().map(String::as_str).collect::<Vec<_>>();
                self.notice = match batteryguard::linux::control(
                    std::path::Path::new("/sys/class/power_supply"),
                    id,
                    &refs,
                ) {
                    Ok(()) => "Đã đọc lại và xác nhận cài đặt.".into(),
                    Err(e) => format!(
                        "Không thể xác nhận thay đổi. Kiểm tra quyền ghi và cấu hình hiện tại. {e}"
                    ),
                };
                return true;
            }
            if button(ui, "Hủy", 100., false) {
                self.confirm = None;
            }
            return false;
        }
        if thresholds {
            ui.label(format!(
                "Ngưỡng hiện tại    {} – {}",
                number(b, "start_percent", "%"),
                number(b, "stop_percent", "%")
            ));
            ui.add(
                Slider::new(&mut self.low, 50..=self.high - 5)
                    .suffix("%")
                    .text("Bắt đầu"),
            );
            ui.add(
                Slider::new(&mut self.high, self.low + 5..=100)
                    .suffix("%")
                    .text("Dừng"),
            );
            if button(ui, "Đặt ngưỡng", 160., false) {
                self.confirm = Some(vec![
                    "thresholds".into(),
                    id.into(),
                    self.low.to_string(),
                    self.high.to_string(),
                ]);
            }
        }
        if pause {
            ui.add_space(12.);
            ui.label(label(text(&b["charge_behaviour"]), 14., MUTED, false));
            ui.horizontal(|ui| {
                for (op, name) in [("pause", "Tạm dừng sạc"), ("resume", "Sạc tự động")]
                {
                    if button(ui, name, 148., false) {
                        self.confirm = Some(vec![op.into(), id.into()]);
                    }
                }
            });
        }
        ui.add_space(10.);
        ui.label(&self.notice);
        false
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn alert_boundaries() {
        let mut trend = Trend::default();
        assert!(trend
            .warning(&json!({"percent":20,"discharging":true}))
            .is_some());
        assert!(trend
            .warning(&json!({"percent":80,"charging":true}))
            .is_some());
        assert!(trend
            .warning(&json!({"percent":81,"discharging":true}))
            .is_none());
        assert!(trend.warning(&json!({"charging":true})).is_none());
        trend.limits = Some((10, 90));
        assert!(trend
            .warning(&json!({"percent":80,"charging":true}))
            .is_none());
    }
    #[test]
    fn trend_window_and_device_change() {
        let mut trend = Trend::default();
        let start = Instant::now();
        for sec in [0, 10, 1800] {
            trend.record(
                start + Duration::from_secs(sec),
                &json!({"Name":"A","percent":55}),
            );
        }
        assert_eq!(trend.points.len(), 2);
        trend.record(start + Duration::from_secs(1801), &json!({"Name":"B"}));
        assert!(trend.points.is_empty());
    }
    #[test]
    fn pc() {
        assert!(batteries(&json!({"batteries":[]})).is_empty());
    }
    #[test]
    fn linux() {
        let b = json!({"percent":80,"status":"Discharging","energy_now_uwh":48000000});
        assert_eq!(status(&b), "Đang xả");
        assert_eq!(percent(&b), Some(80.));
        assert_eq!(metric(&b, "energy_now_uwh", "", "Wh"), "48.00 Wh");
    }
    #[test]
    fn win() {
        let b =
            batteries(&json!({"batteries":[],"win32_batteries":[{"EstimatedChargeRemaining":73}]}));
        assert_eq!(percent(&b[0]), Some(73.));
        assert_eq!(
            percent(&json!({"remaining_mwh":32000,"full_mwh":40000})),
            Some(80.)
        );
        assert_eq!(percent(&json!({"full_mwh":0})), None);
    }
}

#[cfg(windows)]
#[derive(Default)]
struct WinEdit {
    base: Value,
    draft: Value,
    confirm: Option<Value>,
    notice: String,
    writing: Option<Receiver<Result<(), String>>>,
}
#[cfg(windows)]
fn describe(c: &Value) -> String {
    if c["kind"] == "Dell" {
        format!("{} · {}% – {}%", text(&c["mode"]), c["low"], c["high"])
    } else {
        text(&c["mode"]).into()
    }
}
#[cfg(windows)]
impl WinEdit {
    fn poll(&mut self, ctx: &Context) -> bool {
        let Some(rx) = &self.writing else {
            return false;
        };
        self.notice = match rx.try_recv() {
            Ok(Ok(())) => {
                "Đã xác nhận cấu hình BIOS. Kiểm tra trạng thái sạc sau khi cập nhật.".into()
            }
            Ok(Err(e)) => {
                format!("Không xác nhận được cài đặt. Kiểm tra quyền quản trị và BIOS. {e}")
            }
            Err(TryRecvError::Disconnected) => "Mất kết nối. Kiểm tra lại BIOS.".into(),
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(250));
                return false;
            }
        };
        self.writing = None;
        true
    }
    fn show(&mut self, ui: &mut Ui, r: &Value) {
        let admin = r["is_admin"] == true;
        let role = if admin {
            "Quyền quản trị"
        } else {
            "Quyền thường"
        };
        ui.label(label(
            format!("BIOS {} · {role}", text(&r["bios_version"])),
            15.,
            MINT,
            true,
        ));
        if let Some(items) = r["hp_adaptive"].as_array() {
            for item in items {
                ui.label(format!(
                    "{} · {}",
                    text(&item["Name"]),
                    text(&item["CurrentValue"])
                ));
            }
        }
        let c = &r["firmware_settings"];
        if let Some(err) = r["control_error"].as_str() {
            self.confirm = None;
            if r["control_denied"] == true && !admin {
                ui.label("Windows từ chối truy cập. Đóng ứng dụng, nhấp phải vào batteryguard-desktop.exe và chọn Run as administrator để thử lại.");
            } else if r["control_denied"] == true {
                ui.label("Quyền quản trị vẫn bị từ chối. Kiểm tra chính sách WMI và quyền truy cập BIOS.");
            } else if err == "HP BIOS does not expose a supported writable battery profile" {
                ui.label("BIOS HP không cung cấp cấu hình giới hạn sạc mà ứng dụng có thể chỉnh.");
            } else {
                ui.label("Chỉ giám sát pin.");
                ui.label(err);
            }
            return;
        }
        if !c.is_object() {
            ui.label("Không tìm thấy cấu hình sạc.");
            return;
        }
        if self.base != *c {
            self.base = c.clone();
            self.draft = c.clone();
            self.confirm = None;
        }
        ui.label(label(format!("BIOS · {}", describe(c)), 16., MINT, true));
        ui.label(label(
            "Cấu hình có hiệu lực toàn máy và có thể cần khởi động lại.",
            14.,
            MUTED,
            false,
        ));
        if self.writing.is_some() {
            ui.label("Đang ghi và đọc lại BIOS…");
            return;
        }
        if let Some(req) = self.confirm.clone() {
            ui.add_space(10.);
            ui.label(label(
                format!("Áp dụng {}?", describe(&req["goal"])),
                17.,
                INK,
                true,
            ));
            ui.label("Thay đổi vẫn có thể tồn tại sau khi đóng ứng dụng. Cần quyền quản trị.");
            if req["action"] == "hold" {
                ui.label("Giới hạn tạm thời theo BIOS. Không đảm bảo dừng ngay. Chọn Tiếp tục để phục hồi cấu hình.");
            }
            if button(ui, "Xác nhận ghi BIOS", 190., true) {
                let (tx, rx) = mpsc::channel();
                self.writing = Some(rx);
                self.confirm = None;
                self.notice.clear();
                let ctx = ui.ctx().clone();
                std::thread::spawn(move || {
                    let _ =
                        tx.send(batteryguard::windows::control(&req).map_err(|e| e.to_string()));
                    ctx.request_repaint();
                });
            }
            if button(ui, "Hủy", 90., false) {
                self.confirm = None;
            }
            return;
        }
        ui.add_space(8.);
        let request = |action: &str, goal: &Value| serde_json::json!({"action":action,"goal":goal,"expected":c});
        if r["restore"].is_object() {
            ui.label(format!("Khôi phục {}", describe(&r["restore"])));
            if button(ui, "Tiếp tục · Khôi phục", 220., true) {
                self.confirm = Some(request("resume", &r["restore"]));
            }
        } else {
            if c["kind"] == "Dell" {
                let mut lo = self.draft["low"].as_u64().unwrap_or(50);
                let mut hi = self.draft["high"].as_u64().unwrap_or(80);
                ui.add(
                    Slider::new(&mut lo, 50..=hi - 5)
                        .suffix("%")
                        .text("Bắt đầu"),
                );
                ui.add(Slider::new(&mut hi, lo + 5..=100).suffix("%").text("Dừng"));
                self.draft["low"] = lo.into();
                self.draft["high"] = hi.into();
                self.draft["mode"] = "Custom".into();
            } else if let Some(items) = c["choices"].as_array() {
                ui.label(text(&c["name"]));
                for v in items {
                    ui.radio_value(&mut self.draft["mode"], v.clone(), text(v));
                }
                ui.label("Maximize My Battery Health giới hạn ở 80% trên máy hỗ trợ.");
            }
            if self.draft != *c && button(ui, "Áp dụng cấu hình", 195., true) {
                self.confirm = Some(request("apply", &self.draft));
            }
            ui.separator();
            if r["hold"].is_object() {
                ui.label(format!("Giới hạn tạm thời · {}", describe(&r["hold"])));
                if button(ui, "Tạm dừng bằng ngưỡng", 224., false) {
                    self.confirm = Some(request("hold", &r["hold"]));
                }
            } else {
                ui.label(label(
                    "Không có ngưỡng tạm dừng phù hợp với mức pin hoặc cấu hình hiện tại.",
                    14.,
                    MUTED,
                    false,
                ));
            }
        }
        if !self.notice.is_empty() {
            ui.add_space(8.);
            ui.label(&self.notice);
        }
    }
}
