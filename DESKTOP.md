# BatteryGuard Desktop 0.4

Chạy `batteryguard-desktop.exe` trên Windows hoặc `./batteryguard-desktop` trên Linux. Ứng dụng tự đọc pin khi mở, quét lại sau mỗi 5 giây hoặc khi nhấn biểu tượng mũi tên vòng tròn ở góc trên bên phải. Dấu gạch ngang nghĩa là thiếu dữ liệu.

Biểu đồ giữ 30 phút gần nhất của từng pin trong phiên. Chọn khung 5, 15 hoặc 30 phút và di chuột lên đường biểu diễn để xem từng mẫu. Cảnh báo trong cửa sổ mặc định ở mức 20% trở xuống khi xả và 80% trở lên khi sạc hoặc cắm điện. Kéo hai thanh để thay đổi trong phiên. Cảnh báo không ghi BIOS và không tự ngắt sạc. Khi đóng ứng dụng, lịch sử biểu đồ và tùy chỉnh cảnh báo sẽ mất.

Trên Windows với một pin, ứng dụng bổ sung dữ liệu từ Windows.Devices.Power khi WMI thiếu dung lượng. Tỷ lệ sạc đầy / thiết kế dùng dung lượng sạc đầy hệ thống báo, độc lập với mức năng lượng còn lại. Chỉ số này có thể biến động và không xác định được mức hao mòn vật lý.

### Nhiệt độ pin

Di chuột lên dòng **Nhiệt độ pin** để xem nguồn đo. Trên Windows, ứng dụng ưu tiên WMI BatteryTemperature theo từng pin. Với máy một pin, ứng dụng còn thử [cảm biến số HP](https://h20331.www2.hp.com/hpsub/downloads/cmi_whitepaper.pdf#page=10) có tên chỉ rõ nhiệt độ pin và [trình điều khiển pin Windows](https://learn.microsoft.com/en-us/windows/win32/power/battery-query-information-str). Ứng dụng chuyển số đo sang °C. Nếu không lấy được số đo hợp lệ, ứng dụng hiển thị **Chưa có dữ liệu**. Nhiệt độ CPU và vùng nhiệt hệ thống không được dùng thay cho nhiệt độ pin.

### Chu kỳ pin trên Windows

[HP Battery Check](https://support.hp.com/ie-en/document/ish_2268927-1713329-16) hiển thị **Cycle count** trong **Battery Details** hoặc **Advanced Information**. Một lần cắm sạc có thể chỉ bổ sung một phần dung lượng. Nếu HP hiển thị 38/1000 thì số chu kỳ đã dùng là 38.

Với một pin HP, BatteryGuard thử đọc trường đếm chu kỳ được đặt tên rõ ràng trong HP_BIOSSetting hoặc HP_BIOSSensor. Tùy máy và quyền truy cập, HP có thể chỉ cung cấp số này qua công cụ chẩn đoán riêng. Ứng dụng không tự chạy HP Battery Check. Khi không lấy được số của HP, ứng dụng dùng WMI theo từng pin, sau đó thử [báo cáo Windows](https://learn.microsoft.com/en-us/windows-hardware/design/device-experiences/powercfg-command-line-options#batteryreport) cho máy một pin. [Microsoft](https://learn.microsoft.com/en-us/windows/win32/power/battery-information-str) cho biết giá trị 0 cũng có thể xuất hiện khi pin thiếu bộ đếm, nên ứng dụng coi số 0 từ Windows là chưa xác định.

**Chu kỳ xả ước tính (EFC)** chỉ hiện khi thiếu bộ đếm và báo cáo có dữ liệu phù hợp. Ứng dụng cộng năng lượng xả khi hoạt động và chờ kết nối, chia cho dung lượng thiết kế. Đây là ước tính của BatteryGuard trong khoảng lịch sử Windows còn lưu. Dữ liệu có thể thiếu ngày hiện tại hoặc có khoảng trống. Ứng dụng bỏ các kỳ chồng lấn và bắt đầu lại sau kỳ đánh dấu thay pin hoặc khác dung lượng thiết kế. Di chuột vào dòng EFC để xem thời gian. Bản tổng hợp được dùng lại trong cùng giờ và cùng phiên để tránh tạo báo cáo mỗi lần quét.

Desktop không ghi lịch sử pin thật vào SQLite. Dùng `./batteryguard watch battery.db 60` nếu cần lưu mẫu mỗi phút.

Trên Linux, chỉ khi driver cung cấp thuộc tính tương ứng mới có nút đặt ngưỡng hoặc điều khiển sạc. Ghi lại cấu hình cũ trước khi xác nhận thay đổi. Cần quyền ghi sysfs. Ứng dụng không tự nâng quyền. Sạc tự động trả charge_behaviour về auto. Chuyển chế độ hay thoát ứng dụng không hoàn tác thay đổi phần cứng.

Biên dịch bằng `cargo build --release --locked --features desktop`. Kiểm thử bằng `cargo test --release --locked --features desktop`.

## Windows x64 · Bản thử nghiệm

Có thể theo dõi pin bằng quyền thường. Mở bằng **Run as administrator** khi cần quyền cấu hình BIOS. Ứng dụng không tự nâng quyền và không nhận mật khẩu BIOS. Máy bị quản trị khóa có thể từ chối ghi. Đọc và lưu lại cấu hình cũ trước khi thử. Chỉ mở một phiên điều khiển và tránh chỉnh BIOS từ công cụ khác cùng lúc.

- Dell cần [Dell Command | PowerShell Provider](https://dl.dell.com/topicspdf/command-powershell-provider-v22_Users-Guide_en-us.pdf#page=18) trong Windows PowerShell 64-bit và BIOS cho phép đọc các thuộc tính Custom. Chọn ngưỡng bắt đầu từ 50 đến 95%, ngưỡng dừng từ 55 đến 100%, cách nhau ít nhất 5 điểm. Chọn **Áp dụng cấu hình** và xác nhận.
- HP cần giao diện [HP InstrumentedBIOS](https://h20331.www2.hp.com/hpsub/downloads/cmi_whitepaper.pdf). Chọn một giá trị mà máy công bố trong Battery Care Function hoặc Battery Health Manager. [Maximize My Battery Health](https://support.hp.com/us-en/document/ish_2854458-2733239-16) giới hạn ở 80% trên thiết bị tương thích. Một số thay đổi có thể cần khởi động lại. Không có thanh trượt tùy ý trên HP.
- **Tạm dừng bằng ngưỡng** chỉ xuất hiện khi đọc được phần trăm của một pin và có giới hạn phù hợp. Dell đặt tạm ngưỡng bắt đầu 50% và dừng ở mức hiện tại từ 55% trở lên. HP chọn giới hạn 50% hoặc 80% cao nhất máy hỗ trợ mà không vượt mức pin hiện tại. Không có lệnh ngắt sạc tức thì. Máy có thể sạc trở lại khi pin xuống thấp. Phần trăm hiển thị có thể được BIOS quy đổi.
- **Tiếp tục · Khôi phục** phục hồi chính sách trước khi tạm dừng, kể cả sau khi mở lại bằng cùng tài khoản. Firmware quyết định khi nào sạc lại. Nút này không hoàn tác thay đổi thường xuyên bằng **Áp dụng cấu hình**.
- Kiểm tra trạng thái sau khi quét lại. Xác nhận ghi thành công chỉ có nghĩa cấu hình đọc lại trùng yêu cầu. Nếu lỗi, ứng dụng thử trả về cấu hình trước khi ghi. Kiểm tra BIOS thủ công nếu khôi phục thất bại. Tệp %LOCALAPPDATA%\BatteryGuard\hold.json lưu bản sao khi tạm dừng. Nếu cấu hình đã thay đổi bên ngoài, ứng dụng chặn ghi. Đối chiếu với mục before, khôi phục trong BIOS và lưu tệp sang tên khác sau khi xác nhận cấu hình đúng.
- Chưa kiểm thử ghi BIOS trên phần cứng thật. Bộ kiểm thử dùng API giả lập trong tiến trình PowerShell riêng. Chạy từ thư mục dự án bằng `pwsh -NoProfile -File tests/charge.ps1`.

### Quyền truy cập BIOS trên Windows

Nếu ứng dụng báo bị từ chối, đóng ứng dụng và nhấp phải vào tệp chạy, chọn **Run as administrator**. [Microsoft](https://learn.microsoft.com/en-us/windows/win32/wmisdk/access-to-wmi-namespaces) giải thích rằng quyền truy cập phụ thuộc vào từng namespace WMI và quyền của tiến trình. [HP](https://ftp.hp.com/pub/caps-softpaq/cmit/whitepapers/BIOS_Configuration_Utility_User_Guide.pdf) dùng namespace `root\HP\InstrumentedBIOS`. Quyền quản trị Windows không đảm bảo BIOS cho phép ghi.

Trên HP OmniBook 7 Aero 13-bg1xxx BIOS F.12 đã thử, quyền thường bị từ chối khi đọc HP_BIOSEnumeration. Chạy với quyền quản trị đọc được Adaptive Battery Extender và trạng thái của nó. Ứng dụng chỉ hiển thị hai mục này. BIOS máy thử không công bố Battery Care Function hoặc Battery Health Manager qua giao diện trên. [HP mô tả Battery Health Manager](https://support.hp.com/us-en/document/ish_6824662-6824706-16) cho một số dòng máy doanh nghiệp.
