# BatteryGuard Desktop 0.4

Chạy `./batteryguard-desktop` để bắt đầu bằng mô phỏng hoặc `./batteryguard-desktop --real` để mở Pin thật. Hai nút trên thanh đầu chuyển chế độ. Đồng hồ ảo tạm dừng khi xem Pin thật. Trở lại mô phỏng để tiếp tục phiên cũ. Thoát ứng dụng kết thúc phiên.

Pin thật dùng cùng bộ đọc với CLI, cập nhật sau mỗi 5 giây hoặc khi chọn Quét lại. Dấu gạch ngang nghĩa là thiếu dữ liệu. Desktop không ghi lịch sử pin thật vào SQLite. Dùng `./batteryguard watch battery.db 60` nếu cần lưu mẫu mỗi phút.

Trên Linux, chỉ khi driver cung cấp thuộc tính tương ứng mới có nút đặt ngưỡng hoặc điều khiển sạc. Ghi lại cấu hình cũ trước khi xác nhận thay đổi. Cần quyền ghi sysfs. Ứng dụng không tự nâng quyền. Sạc tự động trả charge_behaviour về auto. Chuyển chế độ hay thoát ứng dụng không hoàn tác thay đổi phần cứng.

Biên dịch bằng `cargo build --release --locked --features desktop`. Kiểm thử bằng `cargo test --release --locked --features desktop`.

## Windows x64 · Bản thử nghiệm

Giải nén rồi chạy batteryguard-desktop.exe. Chọn **Pin thật**. Mở bằng **Run as administrator** khi cần quyền cấu hình BIOS. Ứng dụng không tự nâng quyền và không nhận mật khẩu BIOS. Máy bị quản trị khóa có thể từ chối ghi. Đọc và lưu lại cấu hình cũ trước khi thử. Chỉ mở một phiên điều khiển và tránh chỉnh BIOS từ công cụ khác cùng lúc.

- Dell cần [Dell Command | PowerShell Provider](https://dl.dell.com/topicspdf/command-powershell-provider-v22_Users-Guide_en-us.pdf#page=18) trong Windows PowerShell 64-bit và BIOS cho phép đọc các thuộc tính Custom. Chọn ngưỡng bắt đầu từ 50 đến 95%, ngưỡng dừng từ 55 đến 100%, cách nhau ít nhất 5 điểm. Chọn **Áp dụng cấu hình** và xác nhận.
- HP cần giao diện [HP InstrumentedBIOS](https://h20331.www2.hp.com/hpsub/downloads/cmi_whitepaper.pdf). Chọn một giá trị mà máy công bố trong Battery Care Function hoặc Battery Health Manager. [Maximize My Battery Health](https://support.hp.com/us-en/document/ish_2854458-2733239-16) giới hạn ở 80% trên thiết bị tương thích. Một số thay đổi có thể cần khởi động lại. Không có thanh trượt tùy ý trên HP.
- **Tạm dừng bằng ngưỡng** chỉ xuất hiện khi đọc được phần trăm của một pin và có giới hạn phù hợp. Dell đặt tạm ngưỡng bắt đầu 50% và dừng ở mức hiện tại từ 55% trở lên. HP chọn giới hạn 50% hoặc 80% cao nhất máy hỗ trợ mà không vượt mức pin hiện tại. Không có lệnh ngắt sạc tức thì. Máy có thể sạc trở lại khi pin xuống thấp. Phần trăm hiển thị có thể được BIOS quy đổi.
- **Tiếp tục · Khôi phục** phục hồi chính sách trước khi tạm dừng, kể cả sau khi mở lại bằng cùng tài khoản. Firmware quyết định khi nào sạc lại. Nút này không hoàn tác thay đổi thường xuyên bằng **Áp dụng cấu hình**.
- Kiểm tra trạng thái sau khi quét lại. Xác nhận ghi thành công chỉ có nghĩa cấu hình đọc lại trùng yêu cầu. Nếu lỗi, ứng dụng thử trả về cấu hình trước khi ghi. Kiểm tra BIOS thủ công nếu khôi phục thất bại. Tệp %LOCALAPPDATA%\BatteryGuard\hold.json lưu bản sao khi tạm dừng. Nếu cấu hình đã thay đổi bên ngoài, ứng dụng chặn ghi. Đối chiếu với mục before, khôi phục trong BIOS và lưu tệp sang tên khác sau khi xác nhận cấu hình đúng.
- Bản này biên dịch chéo trên Linux, chưa ký số, chưa thử với firmware Dell/HP thật. Bộ kiểm thử dùng API giả lập trong tiến trình PowerShell riêng. Chạy từ thư mục dự án bằng `pwsh -NoProfile -File tests/charge.ps1`.
