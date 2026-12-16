# BatteryGuard 0.4

## Desktop mô phỏng

Chạy `./batteryguard-desktop` trên Linux. Biên dịch bằng `cargo build --release --locked --features desktop`. Chạy từ mã nguồn bằng `cargo run --release --features desktop --bin batteryguard-desktop`. Kiểm thử bằng `cargo test --release --features desktop`. Windows dùng cùng lệnh Cargo, bản Windows chưa được xác minh.

Desktop dùng egui/eframe và pin ảo, không truy cập driver pin. Phiên bắt đầu ở 62%, đang sạc 36 W, dung lượng 60 Wh, thời gian nhanh gấp 30. Chọn 120× để đạt ngưỡng 80% sau khoảng 9 giây từ lúc bắt đầu. Rút nguồn, chọn 600× với tải 18 W. Sau hơn 6 giây, cắm lại dưới 50% để tự sạc. Cắm giữa hai ngưỡng sẽ chờ. Cho phép sạc sau tạm dừng là thao tác thủ công có thể bắt đầu sạc dưới ngưỡng trên.

Dừng thời gian đóng băng mô phỏng. Tạm dừng sạc chỉ chặn sạc. Biểu đồ giữ tối đa 30 phút ảo và hiển thị ngưỡng hiện tại. Chu kỳ EFC bằng tổng Wh đã xả chia 60 Wh. Mô hình tuyến tính chưa tính nhiệt độ, hao mòn hay giảm dòng khi gần đầy. Đặt lại hoặc đóng cửa sổ sẽ xoá phiên. Không ghi dữ liệu mô phỏng vào SQLite của CLI.

## CLI

CLI Rust theo dõi pin trên Linux và Windows. Biên dịch bằng Rust stable và trình biên dịch C cho SQLite. Trên Windows dùng MSVC Build Tools và Windows PowerShell có CIM.

```sh
cargo test --locked
cargo build --release --locked
cargo run --release -- discover
cargo run --release -- record battery.db
cargo run --release -- watch battery.db 60
```

Dùng Ctrl+C để dừng theo dõi. Mỗi mẫu nằm trong bảng SQLite snapshots với thời gian Unix UTC và báo cáo JSON. Dữ liệu chỉ lưu cục bộ, chưa tự xoá. PC không có pin vẫn chạy được discover. Giá trị null nghĩa là không đọc được. Health tính theo dung lượng đầy chia dung lượng thiết kế.

## Linux

Bản Linux biên dịch sẵn trong thư mục dự án chạy bằng `./batteryguard discover`. Bản tự biên dịch nằm ở target/release/batteryguard. Kiểm tra id pin và lưu lại ngưỡng hiện tại trước khi thay đổi. Chỉ dùng lệnh sau khi driver cung cấp thuộc tính tương ứng và tài khoản có quyền ghi sysfs.

```sh
./batteryguard thresholds BAT0 50 80
./batteryguard pause BAT0
./batteryguard resume BAT0
```

Ứng dụng giới hạn ngưỡng bắt đầu 50–95, kết thúc tối đa 100, cách nhau ít nhất 5 điểm. Firmware có thể giới hạn thêm. Pause yêu cầu inhibit-charge, resume trả về auto. Chế độ tạm dừng có thể tồn tại sau khi thoát. Lệnh chỉ xác nhận giá trị đọc lại từ driver. Nếu ghi ngưỡng lỗi, chương trình thử khôi phục, hãy kiểm tra lại bằng discover. Không chạy song song với công cụ khác đang chỉnh ngưỡng.

## Windows

Chạy target\\release\\batteryguard.exe discover. Xem win32_batteries và batteries để đối chiếu dữ liệu WMI. firmware_settings lấy từ DellBIOSProvider nếu đã cài hoặc HP InstrumentedBIOS nếu có. CLI Windows chỉ đọc. Desktop hỗ trợ cấu hình theo BIOS, xem [DESKTOP.md](DESKTOP.md). Cần kiểm thử trên laptop thật.
