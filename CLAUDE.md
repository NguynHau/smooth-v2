# Smooth_v2

Bản phát triển riêng (từ v1.0, kho `NguynHau/Smooth_v2`), dựng trên 0.7.0 của [Smooth](https://github.com/fursonek/smooth) (Rust, GPL-3.0): thanh taskbar và Start menu thay thế cho Windows 11.
Trả lời người dùng bằng tiếng Việt, tránh thuật ngữ Git khi không cần.

@RULES.md

## Phạm vi

- Chỉ sửa trong thư mục này. `D:\Project_github\smooth` (0.6.0) và `D:\Project_github\my_smooth` (bản trước) để đối chiếu, không sửa.
- Làm đúng việc được yêu cầu, không tự tạo thêm file, nhánh hay tính năng.
- Hỏi trước khi: chạy `--install` hoặc `--uninstall`, xóa thư mục, cài phần mềm, thêm dependency, push lên GitHub.

## Lệnh

```
.\dev.ps1          dừng bản dev, build, chạy lại với --try
.\dev.ps1 check    cargo fmt --check, clippy, test
.\dev.ps1 stop     dừng bản dev
```

- Chạy thử luôn dùng `--try` để giữ taskbar Windows. Nếu taskbar bị mất: `.\target\fast\smooth.exe --restore`.
- Bản dev lưu dữ liệu ở `target\smooth-home` (biến `SMOOTH_HOME`), tách khỏi `%LOCALAPPDATA%\Smooth`. `cargo clean` xóa luôn dữ liệu này.
- Mục "Start with Windows" trong cài đặt ghi vào registry chung, không tách theo `SMOOTH_HOME`. Không bật/tắt ở bản dev.
- Xem giao diện mà không mở app: `.\target\fast\smooth.exe --render home out\home.png` (thêm `light`, `vi`, `de`...). Tạo thư mục `out` trước; Git đã bỏ qua thư mục này. Lệnh này dùng dữ liệu mẫu và không áp dụng font trong cài đặt.

## Quy trình sửa mã

Claude sửa mã, người dùng duyệt. Mỗi thay đổi đi qua đủ các bước:

1. Nói ngắn gọn sẽ đổi gì, ở file nào. Yêu cầu chưa rõ thì hỏi trước khi sửa.
2. Sửa, rồi chạy `.\dev.ps1 check`.
3. Review toàn bộ phần vừa đổi bằng skill `code-review`, sửa các lỗi thật tìm được, rồi chạy lại bước kiểm tra.
4. Chạy `.\dev.ps1` để người dùng xem trên app thật.
5. Báo lại bằng lời dễ hiểu: đã đổi gì, review thấy gì, còn gì chưa kiểm tra.
6. Chờ người dùng đồng ý rồi mới commit.

## Mã nguồn

Đọc `docs/DESIGN.md` trước khi sửa phần lớn; `CONTRIBUTING.md` có quy tắc viết mã.

| Crate | Nội dung |
|---|---|
| `crates/core` | cài đặt (`config.rs`), logic, ngôn ngữ (`lang/`); không phụ thuộc Windows |
| `crates/shapes`, `crates/motion` | màu, bảng màu, hình khối; chuyển động lò xo |
| `crates/compose` | hiệu ứng kính, chữ, các phần chuyển động nhỏ |
| `crates/platform` | cửa sổ, phím, âm thanh, mạng, taskbar, khay hệ thống |
| `crates/shell` | app chính; giao diện nằm ở `src/views/` (`bar.rs`, `start.rs`, `home.rs`, `quick.rs`, `settings.rs`...) |

## Quy tắc phải giữ

- Taskbar Windows luôn khôi phục được, kể cả khi app bị `taskkill /F`.
- Không có gì chạy khi không có gì xảy ra: không thêm vòng lặp kiểm tra liên tục hay timer thừa.
- Logic đặt trong `core` kèm test. `unsafe` chỉ ở `platform`, `compose` và vài file cửa sổ của `shell`.
- Chữ trên giao diện đi qua `tr("...")` với khóa tiếng Anh; thêm chữ mới thì thêm dòng ở mọi file trong `crates/core/src/lang/`.
- Trước khi báo xong: chạy `.\dev.ps1 check`; nếu đổi giao diện thì xem ảnh `--render` cả nền tối và sáng.
