# Smooth_v2

Smooth_v2 là thanh taskbar và Start menu thay thế cho Windows 11: một thanh nổi gồm các viên thuốc bằng kính, mỗi viên tự phóng to
thành bảng khi cần. Ứng dụng viết bằng Rust, chuyển động do chính bộ dựng hình của Windows thực hiện nên mượt và nhẹ khi rảnh.
Không cần tài khoản, không quảng cáo, không thu thập dữ liệu.

## Có gì trong đó

- **Thanh viên thuốc:** ứng dụng, thời tiết, cài đặt nhanh, đồng hồ, hạn mức AI và nhiều viên khác. Đặt được ở cả bốn cạnh màn hình,
  tự ẩn khi muốn. Bấm vào viên nào thì viên đó mở thành bảng, bấm chỗ trống để thu lại.
- **Viên nhạc:** đẩy viên nhạc ra khỏi thanh, nó bay sang mép đối diện và mở thành thẻ nhạc trên nền ảnh bìa. Kéo góc thẻ để xem
  năm câu hát, bấm vào một câu để nhảy tới đoạn đó, hoặc cho hát lại một bài.
- **Hiệu ứng thần đèn:** cửa sổ chảy vào và chảy ra khỏi biểu tượng của nó, kể cả khi thanh nằm bên trái hay bên phải.
- **Start gọn:** ứng dụng đã ghim, ô tìm kiếm, Cài đặt và Tắt máy cùng một chỗ. Tìm được ứng dụng, tệp, cài đặt, phép tính và web.
- **Lịch:** xem cả tháng, có ngày âm Việt Nam, ngày lễ và sinh nhật các nhà toán học, thêm sự kiện ngay trên lịch.
- **Những thứ dùng hằng ngày:** Alt+Tab có hình trực tiếp, lịch sử sao chép, thông báo, hẹn giờ, việc cần làm, âm lượng từng ứng dụng.

Giao diện có nền tối, nền sáng, màu theo hình nền và 40 ngôn ngữ. Taskbar gốc của Windows trở lại ngay khi tắt Smooth_v2.

## Nguồn gốc và giấy phép

Smooth_v2 là bản phát triển riêng, dựa trên [Smooth](https://github.com/fursonek/smooth) 0.7.0 của fursonek và những người đóng góp.
Mã nguồn phát hành theo giấy phép [GPL-3.0](LICENSE); các phần `motion`, `shapes` và `compose` theo MIT hoặc Apache-2.0 như bản gốc.
Đây là dự án độc lập, không liên quan đến Microsoft.
