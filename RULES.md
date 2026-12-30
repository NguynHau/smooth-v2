# Rule phát triển smooth-v2

Áp dụng cho mọi thay đổi. Khi hai rule mâu thuẫn, rule có số nhỏ hơn thắng.
Nếu yêu cầu mới buộc phải phá một rule: dừng lại, nói rõ rule nào và hậu quả, chờ người dùng quyết định.

## 1. Mượt là ưu tiên số 1

Rust giúp app nhanh và không bị khựng vì dọn bộ nhớ, nhưng tự nó không làm app mượt. Smooth mượt vì chuyển động do
bộ dựng hình của Windows (compositor) chạy trên luồng riêng, theo tần số quét của từng màn hình. Mã Rust vẫn có thể gây giật nếu viết sai.

Bắt buộc:

- **Chuyển động giao cho compositor.** Chỉ báo điểm đến, không tự tính và vẽ lại từng khung hình bằng timer hay vòng lặp.
- **Không chặn luồng giao diện.** Đọc file, mạng, icon, âm thanh, media và lời gọi có thể phải chờ Explorer đều chạy ở luồng khác rồi gửi kết quả về.
- **Thời lượng và lò xo lấy từ `Motion`** (`crates/motion/src/lib.rs`), không viết số riêng trong giao diện. Nhờ vậy tốc độ, kiểu chuyển động
  và lựa chọn tắt hiệu ứng của Windows luôn có tác dụng.
- **Ngắt giữa chừng phải liền mạch.** Chuyển động mới bắt đầu từ vị trí và vận tốc hiện tại, không nhảy về đầu.
- **Chỉ vẽ lại phần thay đổi.** Dùng đúng topic; danh sách dài chỉ vẽ phần gần vùng đang nhìn thấy.
- **Rảnh thì đứng yên.** Không thêm vòng lặp kiểm tra liên tục. Thứ buộc phải hỏi định kỳ chỉ chạy khi đang hiện trên màn hình.
- **Hook bàn phím không làm thêm việc gì.** Chậm quá thời hạn, Windows sẽ gỡ hook mà không báo.

Kiểm tra khi thay đổi đụng tới chuyển động, timer, luồng hoặc cách vẽ:

- So CPU lúc rảnh và RAM của bản mới với bản trước khi sửa, cùng điều kiện. Tăng rõ rệt thì phải tìm nguyên nhân, không bỏ qua.
- Mở và đóng nhanh liên tục phần vừa sửa, gồm cả đổi ý giữa chừng.
- Phần cảm nhận độ mượt do người dùng xem trên app thật. Claude không tự nhận là "mượt" khi chưa có số đo hoặc chưa ai xem.

## 2. Giữ nguyên bo tròn các viên thuốc

"Viên thuốc" là mọi khối nằm trên thanh bar (`Island`), gồm cả viên ở giữa (`Pill`). Đơn vị là đơn vị giao diện, tự nhân theo tỉ lệ màn hình.

Công thức gốc, không đổi: **bán kính = min(chiều cao / 2, 24)**, tại hàm `radius` trong `crates/shell/src/views/mod.rs`.

| Khối | Chiều cao | Bo tròn |
|---|---|---|
| Khối thường (`bar::H`) | 40 | 20 |
| Viên giữa (`bar::PILL_H`) | 46 | 23 |
| Viên giữa khi có thông báo | 62 | 24 |

Chiều cao trong bảng cũng giữ nguyên, vì đổi chiều cao là đổi độ bo.

Các bề mặt khác trong cùng hàm cũng giữ số gốc để cả app đồng bộ:

| Bề mặt | Bo tròn |
|---|---|
| Bảng lớn (Home, Start, Cài đặt, bảng nhanh...) | 28 |
| Widget, thời tiết, xem trước cửa sổ | 24 |
| Menu chuột phải | 18 |
| Thẻ cửa sổ đang kéo | 15 |
| Chú thích khi rê chuột | 11 |

- Phần tử mới dùng lại số có sẵn của loại gần nhất, không tự nghĩ ra số mới.
- Vùng bấm, viền sáng khi rê chuột và hiệu ứng khi bấm phải khớp độ bo của khối chứa nó.
- Được tự do đổi màu, độ trong, nội dung và thứ tự các viên, miễn là không đụng các số trên.
- Các số này chỉ đổi khi người dùng yêu cầu đích danh; khi đó cập nhật luôn bảng này.

## 3. Taskbar Windows luôn khôi phục được

- App bị tắt đột ngột ở bất kỳ thời điểm nào thì taskbar gốc vẫn phải trở lại.
- Chạy thử luôn dùng `--try`.

## 4. Thay đổi nhỏ, đúng yêu cầu

- Chỉ sửa phần được yêu cầu, không tiện tay sửa chỗ khác.
- Không thêm thư viện mới khi chưa hỏi.
- Mọi thay đổi đi qua quy trình review trong `CLAUDE.md`.

## 5. Không ảnh hưởng Smooth thật

- Smooth thật (`C:\Users\ASUS\Downloads\smooth.exe`) là bản dùng hằng ngày: không ghi đè, không sửa cài đặt và dữ liệu của nó.
- Chỉ tắt Smooth thật khi người dùng đồng ý, và mở lại khi thử xong.
- Bản dev nằm mép trên, dữ liệu riêng ở `target\smooth-home`.
- Không bấm cập nhật trong bản dev: bản phát hành trên `NguynHau/smooth-v2` sẽ thay file exe vừa build.

## 6. Có preview trước khi duyệt

- Đổi giao diện thì gửi ảnh trước và sau của cùng một phần, nền tối và sáng, ngôn ngữ tiếng Việt.
- Sau ảnh là app thật: mở bản dev để người dùng bấm thử.
- Nói rõ điều ảnh không thể hiện: ảnh dùng dữ liệu mẫu, không có font K2D và không có chuyển động.

## 7. Chữ dễ đọc, không bị cắt

- Tiếng Việt có dấu hiển thị đủ. Lệnh `--render` báo chữ nào bị cắt thì phải sửa.
- Kiểm tra trên app thật với font K2D, vì độ rộng chữ khác font mặc định.
- Chữ và biểu tượng phải rõ trên cả nền tối, nền sáng và hình nền rực rỡ.

## 8. Dùng được bằng bàn phím và trình đọc màn hình

- Nút mới có tên đọc được, bấm được bằng bàn phím và có trạng thái khi rê chuột, khi bấm.
- Tôn trọng lựa chọn tắt hiệu ứng và tắt trong suốt của Windows.

## 9. Riêng tư

- Không thêm kết nối mạng, thu thập hay gửi dữ liệu ra ngoài khi chưa hỏi.
- Không đưa mật khẩu, khóa API hay dữ liệu cá nhân vào mã nguồn, ảnh mẫu hoặc commit.

## 10. Luôn quay lại được

- Mỗi thay đổi là một mốc lưu riêng, mô tả ngắn gọn bằng tiếng Việt. Không gộp nhiều việc.
- Chỉ lưu mốc khi đã build được, kiểm tra đạt và người dùng đồng ý.
- Tính năng mới không được làm hỏng cài đặt cũ: file `config.toml` hiện có vẫn phải đọc được.
- Giữ nguyên `LICENSE` và ghi công tác giả gốc. Nếu phát hành bản này cho người khác thì phải kèm mã nguồn theo GPL-3.0.

## Danh sách kiểm khi review

- [ ] Có việc nào chờ lâu nằm trên luồng giao diện không?
- [ ] Có timer, vòng lặp hay lần vẽ lại nào thừa không?
- [ ] Có số thời lượng hoặc lò xo nào viết ngoài `Motion` không?
- [ ] Bo tròn và chiều cao các viên có còn đúng bảng ở rule 2 không?
- [ ] Taskbar gốc có trở lại khi app bị tắt đột ngột không (nếu có đụng tới taskbar)?
- [ ] Có chữ nào bị cắt hoặc khó đọc không?
- [ ] Nút mới có dùng được bằng bàn phím không?
- [ ] Có kết nối mạng, thư viện hay dữ liệu cá nhân nào mới không?
- [ ] Cài đặt cũ có còn đọc được không?
- [ ] Smooth thật có còn nguyên không?
- [ ] `.\dev.ps1 check` có đạt không?
