# BatteryGuard 0.4

## Desktop

Chạy `target\release\batteryguard-desktop.exe` trên Windows hoặc `./target/release/batteryguard-desktop` trên Linux. Ứng dụng đọc pin hệ thống, vẽ biểu đồ trong 30 phút gần nhất và hiển thị cảnh báo theo mức pin. Xem [hướng dẫn Desktop](DESKTOP.md) về quyền BIOS và giới hạn sạc.

```sh
cargo build --release --locked --features desktop
cargo test --release --locked --features desktop
```

## CLI

CLI Rust theo dõi pin trên Linux và Windows. Biên dịch bằng Rust stable và trình biên dịch C cho SQLite. Trên Windows dùng MSVC Build Tools và Windows PowerShell có CIM.

```sh
cargo test --locked
cargo build --release --locked
cargo run --release -- discover
cargo run --release -- record battery.db
cargo run --release -- watch battery.db 60
```

Dùng Ctrl+C để dừng theo dõi. Mỗi mẫu nằm trong bảng SQLite snapshots với thời gian Unix UTC và báo cáo JSON. Dữ liệu chỉ lưu cục bộ, chưa tự xoá. PC không có pin vẫn chạy được discover. Giá trị null nghĩa là không đọc được. `health_percent` là tỷ lệ dung lượng sạc đầy hệ thống báo trên dung lượng thiết kế.

## Linux

Bản Linux biên dịch sẵn trong thư mục dự án chạy bằng `./batteryguard discover`. Bản tự biên dịch nằm ở target/release/batteryguard. Kiểm tra id pin và lưu lại ngưỡng hiện tại trước khi thay đổi. Chỉ dùng lệnh sau khi driver cung cấp thuộc tính tương ứng và tài khoản có quyền ghi sysfs.

```sh
./batteryguard thresholds BAT0 50 80
./batteryguard pause BAT0
./batteryguard resume BAT0
```

Ứng dụng giới hạn ngưỡng bắt đầu 50–95, kết thúc tối đa 100, cách nhau ít nhất 5 điểm. Firmware có thể giới hạn thêm. Pause yêu cầu inhibit-charge, resume trả về auto. Chế độ tạm dừng có thể tồn tại sau khi thoát. Lệnh chỉ xác nhận giá trị đọc lại từ driver. Nếu ghi ngưỡng lỗi, chương trình thử khôi phục, hãy kiểm tra lại bằng discover. Không chạy song song với công cụ khác đang chỉnh ngưỡng.

## Windows

Chạy target\\release\\batteryguard.exe discover. Xem win32_batteries và batteries để đối chiếu dữ liệu WMI. firmware_settings lấy từ DellBIOSProvider nếu đã cài hoặc HP InstrumentedBIOS nếu có. CLI Windows chỉ đọc. Desktop hỗ trợ cấu hình theo BIOS, xem [DESKTOP.md](DESKTOP.md).

Trên Windows, `cycle_count` chỉ chứa số chu kỳ đọc được hoặc `null`. Nguồn `cycle_source` gồm `hp_bios`, `wmi`, `powercfg`, `energy_history` hoặc `unknown`. Khi dùng lịch sử, `cycle_efc` là ước tính riêng và `cycle_history` chứa thời gian, năng lượng, dung lượng thiết kế và số kỳ bỏ qua vì chồng lấn hoặc không hợp lệ. Xem [cách tính và giới hạn](DESKTOP.md#chu-kỳ-pin-trên-windows).
