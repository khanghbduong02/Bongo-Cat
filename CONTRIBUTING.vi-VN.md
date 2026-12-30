# Hướng dẫn đóng góp cho BongoCat

[English](CONTRIBUTING.md) | Tiếng Việt

Cảm ơn bạn đã giúp cải thiện BongoCat. Vui lòng giữ đóng góp tập trung, dễ hiểu và có kết quả kiểm chứng lặp lại được.

## Trước khi bắt đầu

- Hãy tìm các issue và pull request hiện có trước khi mở issue hoặc pull request mới.
- Với thay đổi hành vi lớn, hãy thảo luận về nhu cầu người dùng và kết quả mong muốn trước khi triển khai.
- Không đưa việc dọn dẹp hoặc định dạng không liên quan vào cùng một thay đổi.
- Khi sửa tài liệu dành cho người dùng hoặc người đóng góp, hãy cập nhật cả bản tiếng Anh và bản tiếng Việt trong cùng một thay đổi.
- Giữ tài liệu công khai tập trung vào hành vi sản phẩm và quy trình sử dụng. Nhãn nội bộ của dự án, câu chuyện di chuyển, nhấn mạnh cấu trúc công nghệ và tên tệp nguồn không thuộc tài liệu công khai trừ khi thật cần thiết cho công việc.

## Thiết lập phát triển

BongoCat được phát triển trên Windows và macOS. Linux không phải nền tảng phát hành và không cần cho kiểm tra thường ngày.

Cài đặt `rustup` (kho đã ghim phiên bản công cụ cần thiết), `just` và Python 3. Chạy mọi lệnh từ thư mục gốc của kho:

```text
just dev
just check
just build
just schema
```

Mã nguồn plugin chính thức, SDK và công cụ phát hành plugin là thành viên workspace. `just dev` và `just dev-smoke` dựng gói plugin cho nền tảng máy hiện tại từ `plugins/` vào `target/plugin-dev`; dùng `just plugin-tests` cho các bài kiểm thử workspace có chạy tệp nhị phân plugin thật.

### Thay đổi và phát hành plugin

Thay đổi hành vi plugin, giao diện, SDK hoặc giao thức tiến trình trong kho này và kèm theo bài kiểm thử tích hợp máy chủ tương ứng. Plugin vẫn chạy trong tiến trình riêng, nên bản dựng ứng dụng không liên kết mã plugin và không đóng gói tài nguyên plugin.

Bản phát hành plugin dùng thẻ `plugins-v*` và độc lập với bản phát hành ứng dụng `v*`. Chúng vẫn bất biến và được phát hành rõ ràng ở trạng thái không phải Latest. `plugins-v1.0.0` được dựng hoàn toàn từ kho này. Mọi bản phát hành sau dùng cùng các kiểm tra lịch sử và yêu cầu tăng phiên bản khi mã nguồn plugin thay đổi. Catalog đã ký chỉ được đưa lên nhánh `plugin-catalog` sau khi tài nguyên phát hành đã được tải xuống và kiểm tra lại.

Khi dựng trên Windows, hãy dùng chuỗi công cụ MSVC (dạng `stable-x86_64-pc-windows-**msvc**`, không phải `stable-x86_64-pc-windows-**gnu**`). Dự án này phụ thuộc Live2D Cubism Core, mà bản Windows của thư viện này chỉ có định dạng MSVC (`.lib`), nên bắt buộc dùng MSVC trên Windows. Dùng `rustup show` để xem chuỗi công cụ đang dùng. Nếu không phải MSVC, chuyển bằng `rustup override set`.

Dựng trên macOS cũng cần chuỗi công cụ Swift của Xcode, vì luồng Input Monitoring có hướng dẫn liên kết một thư viện tĩnh Swift (ADR-0078). SwiftPM từ chối tải gói có manifest khai báo phiên bản tools mới hơn chuỗi công cụ đã cài, và gói đó yêu cầu 6.1. Tệp chuỗi công cụ Rust không bao gồm nó, nên hãy cập nhật Xcode — nếu không, lỗi sẽ hiện ra dưới dạng lỗi `swift build` trong build script của `permission-flow`.

Dùng `just dev-smoke` để kiểm tra vòng đời cửa sổ cài đặt. Chạy `just schema` sau khi thay đổi kiểu cấu hình hoặc trạng thái cửa sổ; lệnh này tạo lại các hợp đồng JSON Schema đã lưu trong kho. Thay đổi theo nền tảng cũng phải được kiểm tra trên từng hệ điều hành bị ảnh hưởng; dựng hoặc kiểm thử trên máy khác không thay thế được kiểm tra smoke trên nền tảng đích.

## Kiểm tra

Trước khi mở pull request:

- Chạy `just check` cho thay đổi mã.
- Chạy các bài kiểm thử tập trung khi đang làm, rồi chạy kiểm tra đầy đủ trước khi gửi.
- Thêm hoặc cập nhật bài kiểm thử tự động cho hành vi đã thay đổi khi có thể.
- Kèm ảnh chụp cho thay đổi giao diện nhìn thấy được, và ghi rõ kích thước cửa sổ, tỉ lệ hiển thị, chủ đề và nền tảng dùng để chụp.
- Cập nhật cả hai ngôn ngữ khi văn bản hiển thị cho người dùng thay đổi.

Không được tuyên bố tính năng nền tảng đã hoàn tất chỉ dựa vào việc biên dịch. Ghi lại các kiểm tra nền tảng chưa chạy và rủi ro còn lại trong pull request.

## Dựng và đóng gói

`just build` là điểm vào dựng và đóng gói duy nhất được hỗ trợ. Không thêm đường đóng gói song song vào công cụ, quy trình hay script khác. Không commit sản phẩm dựng, dữ liệu người dùng, tệp môi trường cục bộ hoặc khóa ký.

## Commit và pull request

Dùng [Conventional Commits](https://www.conventionalcommits.org/) cho thông điệp commit, ví dụ `feat: add model import validation`.

Pull request nên trình bày:

- vấn đề người dùng thấy và hành vi mong muốn;
- phạm vi thay đổi;
- các lệnh kiểm tra và kết quả;
- các nền tảng, quyền bị ảnh hưởng và những kiểm tra không thể chạy;
- ảnh chụp hoặc bản ghi khi hành vi thay đổi có tính hình ảnh.

Nếu thay đổi ảnh hưởng hành vi người dùng, giá trị mặc định, khả năng tương thích, nền tảng hỗ trợ hoặc hướng dẫn nâng cấp, hãy cập nhật cả `CHANGELOG.md` và `CHANGELOG.vi-VN.md` trừ khi người duy trì quyết định khác.

## Quyền riêng tư và bảo mật

Không bao giờ đưa đường dẫn người dùng thật, chuỗi phím, nội dung clipboard, dữ liệu mô hình riêng tư, thông tin xác thực hoặc khóa ký vào issue, pull request, nhật ký, ảnh chụp hay dữ liệu kiểm thử.
