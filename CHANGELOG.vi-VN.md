# Lịch sử thay đổi

## Unreleased

### ✨ Tính năng

- Thêm mục "Cài đặt → Bộ ảnh" để nhập thư mục bộ ảnh hoặc tệp nén `.bckit`, xem trước các dáng trong khung thử, hiển thị bộ ảnh đã nhập trong cửa sổ mô hình, chỉnh kiểu dáng, màu sắc, bố cục bàn phím, vị trí và đường chia bàn chân, chọn ảnh PNG riêng cho lớp bàn phím hoặc chuột (hoặc xóa nó), xuất thành tệp `.bckit`, và xóa để quay lại mô hình Live2D. Bộ ảnh đang dùng được lưu tự động và khôi phục ở lần khởi động sau.
- Thêm mục "Nguồn trình duyệt cho OBS" trên trang Bộ ảnh để bật một trang trong suốt cục bộ cho OBS Studio, sao chép địa chỉ chỉ với một cú nhấp, và tắt khi xong.
- Thêm trang tải xuống tĩnh trong `website/`, hiển thị hoạt hình Bongo Cat thật (thở, chớp mắt, gõ tên tài khoản `khanghbduong02` sau tiền tố cố định `github.com/` bằng chính các ảnh phím của mô hình, di chuyển chuột qua lại và nhấp Open GitHub, được kết xuất từ mô hình Live2D đi kèm), cùng bản tải xuống di động Windows x64 có kiểm tra phiên bản.

### 🔧 Bảo trì

- Đổi liên kết mã nguồn, phản hồi, cập nhật, catalog plugin và phát hành để trỏ đến kho này thay vì dự án gốc; xóa liên kết Homebrew tap và thư viện mô hình khỏi ghi chú phát hành được tạo.
- Tài liệu dự án, biểu mẫu issue, thông tin phát hành plugin và chữ giao diện plugin giờ có tiếng Anh và tiếng Việt.

## 2.4.1 - 2026-10-28

### 🎨 Giao diện

- Đổi nút xóa trong thư viện mô hình sang màu đỏ để dễ nhận biết hơn.

### 🌍 Bản địa hóa

- Thêm bản địa hóa tiếng Nga.

## 2.4.0 - 2026-10-26

### ✨ Tính năng

- Thêm "Cài đặt → Trung tâm plugin" để quản lý và dùng plugin.
- Thêm ba plugin: Đồng hồ Pomodoro, Âm thanh bàn phím và Nguồn nhập.

### 🐛 Sửa lỗi

- Sửa lỗi khởi động cùng hệ thống không hoạt động đúng trên Windows khi ứng dụng chạy với quyền quản trị viên.
- Sửa lỗi cửa sổ mô hình trên Windows đôi khi bị cửa sổ luôn nổi khác che khi bật tính năng luôn nổi.

### 🎨 Giao diện

- Thêm thanh menu ứng dụng chuẩn cho macOS với phím tắt để đóng cửa sổ, thoát ứng dụng, mở cài đặt, thu nhỏ cửa sổ và ẩn ứng dụng.

## 2.3.1 - 2026-10-13

### 🐛 Sửa lỗi

- Sửa lỗi "Ẩn khi rê chuột" chỉ hoạt động trong một số trường hợp khi bật "Buộc di chuyển chuột".
- Sửa lỗi cửa sổ cài đặt bị ẩn bất ngờ trên macOS sau khi tắt biểu tượng Dock.
- Sửa lỗi cửa sổ mô hình không thể di chuyển lên trên thanh menu trên macOS.

### 🎨 Giao diện

- Đổi tên "Hiện biểu tượng Dock" thành "Luôn hiện biểu tượng Dock".
- Cải thiện phần mô tả trên trang Giới thiệu.

## 2.3.0 - 2026-10-12

### ✨ Tính năng

- Có thể nhập thư mục mô hình chứa nhiều cấp thư mục lồng nhau.
- Trình cài đặt Windows giờ hỏi ngôn ngữ sử dụng.
- Thêm mục "Hành vi mô hình → Cho phép chồng chuyển động".
- Thêm mục "Cửa sổ mô hình → Hành vi cửa sổ → Chế độ cửa sổ" trên Windows.
- Thêm mục "Cửa sổ mô hình → Ngoại hình cửa sổ → Màu nền cửa sổ" trên Windows.
- Chế độ cửa sổ và màu nền cửa sổ có thể dùng cùng nhau, để OBS bắt được cửa sổ mô hình đúng cách trên Windows.

### 🐛 Sửa lỗi

- Sửa lỗi cửa sổ mèo không xuất hiện trong danh sách cửa sổ mặc định của OBS trên macOS.
- Sửa lỗi cửa sổ mô hình mất tỉ lệ khung hình trong một số trường hợp.
- Sửa lỗi hiển thị "Không thể kích hoạt mô hình đã chọn" khi chuyển sang một số mô hình.

### 🌍 Bản địa hóa

- Thêm tiếng Pháp.

## 2.2.0 - 2026-10-07

### ✨ Tính năng

- Thêm mục "Cửa sổ mô hình → Hành vi cửa sổ → Ẩn khi không hoạt động".
- Thêm mục "Cửa sổ mô hình → Hành vi cửa sổ → Độ trễ ẩn khi không hoạt động".
- Thêm mục "Cửa sổ mô hình → Hành vi cửa sổ → Giữ phím bổ trợ để tương tác".
- Thêm mục "Nhập & tương tác → Chuột → Buộc di chuyển chuột".
- Thêm mục "Hành vi mô hình → Tắt biểu cảm khi kích hoạt lại".
- Thêm khả năng đổi tên trong "Phím tắt → Phím tắt hành vi mô hình".

### 🐛 Sửa lỗi

- Sửa lỗi viền mờ rõ rệt quanh mép kết cấu mô hình.
- Sửa lỗi ảnh phím bị lệch trong một số mô hình Bongo-Cat-Mver đã chuyển đổi.

### 🎨 Giao diện

- Đổi tên "Ứng dụng & hệ thống → Khởi động & màn hình nền → Mở khi đăng nhập" thành "Chạy khi khởi động".

## 2.1.1 - 2026-10-03

### 🐛 Sửa lỗi

- Sửa lỗi ứng dụng bị treo trên macOS khi mở Cài đặt hệ thống từ lời nhắc quyền.

## 2.1.0 - 2026-10-03

### ✨ Tính năng

- Thêm mục "Hiện mọi phím đang được giữ" trong Nhập & tương tác → Bàn phím.
- Cải thiện luồng cấp quyền Input Monitoring trên macOS với bảng hướng dẫn từng bước.

### 🐛 Sửa lỗi

- Sửa lỗi một số mô hình BongoCat Mver không nhập được với thông báo "gói mô hình không hợp lệ".
- Sửa lỗi BongoCat bị treo và thoát trên Windows sau khi nhấp "Báo cáo sự cố".
- Sửa lỗi biểu tượng thanh menu trên macOS biến mất sau khi cập nhật phiên bản mới và khởi động lại.
- Sửa lỗi tay cầm ở chế độ Xbox không phản hồi trên Windows khi cửa sổ khác giành tiêu điểm.
- Sửa lỗi nhấp nháy trên Windows khi mô hình dùng chế độ tay cầm.
- Sửa lỗi menu thả xuống trong Cài đặt quá hẹp để hiện các tùy chọn.

### 🌍 Bản địa hóa

- Thêm tiếng Hàn.

## 2.0.1 - 2026-09-29

### 🐛 Sửa lỗi

- Sửa lỗi một số mô hình không nhập được với thông báo "gói mô hình không hợp lệ".

### 🌍 Bản địa hóa

- Đã có tiếng Ả Rập, tiếng Việt, tiếng Trung phồn thể và tiếng Bồ Đào Nha.

## 2.0.0 - 2026-09-29

### ⚠️ Thông báo nâng cấp

- BongoCat 2.0.0 dùng kiến trúc Rust gốc mới.
- Hãy gỡ phiên bản trước, sau đó tải và cài phiên bản mới thủ công.
- BongoCat giờ dùng Giấy phép Apache 2.0 thay vì MIT.

### ✨ Tính năng

- Có thể bỏ qua riêng từng loại nhập chuột, bàn phím và tay cầm, mỗi loại có phím tắt toàn cục riêng.
- Có thể điều chỉnh vùng chết của cần và cò tay cầm.
- Mô hình có thể tự chuyển khi tay cầm kết nối hoặc ngắt kết nối, hoặc bạn có thể ghim việc chuyển sang một mô hình cụ thể.
- Nhập mô hình tự động chụp ảnh bìa.
- Có thể nhập và tự động chuyển đổi ứng dụng BongoCat Mver.
- Có thể đổi tên và đặt ảnh bìa mới cho mô hình có sẵn và mô hình đã nhập.
- Có thể phát ngẫu nhiên chuyển động hoặc biểu cảm: chỉ biểu cảm, chỉ chuyển động, hoặc cả hai.
- Mỗi mô hình ghi nhớ biểu cảm bạn dùng gần nhất và khôi phục khi khởi động lần sau hoặc khi quay lại mô hình đó.
- Có thể lật dọc dõi chuột.
- Nhật ký có mức và thời hạn lưu tùy chỉnh, và nhật ký cũ được tự động dọn.
- Phím tắt cửa sổ và phím tắt hành vi mô hình có công tắc riêng.

### 🐛 Sửa lỗi

- Phím và nút tay cầm đang giữ không còn bị kẹt sau khi thiết bị, khóa màn hình, ngủ hoặc quyền thay đổi.
- Chuyển mô hình hoặc đổi kích thước cửa sổ không còn khiến cửa sổ mô hình bị đen, trong suốt hoặc nhấp nháy.

### 🗑️ Loại bỏ

- Đã xóa mục "Thời gian chờ nhả phím".
- Không còn tiếng Trung phồn thể, tiếng Bồ Đào Nha và tiếng Việt.

### 💻 Thay đổi hỗ trợ

- Nền tảng được hỗ trợ là Windows 10 1903+ (x64) và macOS 12+ (Intel/Apple Silicon).
- Windows ARM chạy bản x64 qua giả lập.
- **Không cung cấp bản dựng Windows x86, Windows ARM64 và Linux.**
