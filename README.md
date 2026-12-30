<h1 align="center">Smooth_v2</h1>

<p align="center">Thanh taskbar và Start menu thay thế cho Windows 11, viết bằng Rust.<br>
Mỗi phần trên thanh là một viên thuốc bằng kính, bấm vào thì phóng to thành bảng.</p>

<p align="center">
<a href="#số-liệu-nhanh">Số liệu</a> ·
<a href="#tính-năng">Tính năng</a> ·
<a href="#vì-sao-là-rust">Rust</a> ·
<a href="#cài-đặt">Cài đặt</a> ·
<a href="#phím-tắt">Phím tắt</a> ·
<a href="CHANGELOG.md">Thay đổi</a>
</p>

![Lịch cả tháng có ngày âm, ngày lễ và sự kiện](docs/images/lich-lon.webp)

## Số liệu nhanh

| Chỉ số | Giá trị |
|---|---:|
| Phiên bản | 1.0 |
| Kích thước chương trình | 4,1 MB, một file `.exe` |
| CPU khi rảnh | dưới 0,2% của một nhân |
| RAM dùng riêng khi rảnh | khoảng 19 MB |
| Bài kiểm tra tự động | 807 |
| Ngôn ngữ giao diện | 40 |
| Mã nguồn Rust | khoảng 64.800 dòng |

<sub>CPU và RAM đo ngày 30/12/2026 trên bản 1.0 đã cài: Intel Core i5-12500H, RAM 8 GB, năm lần liên tiếp, mỗi lần 9 giây, cộng cả tiến trình
canh giữ taskbar. RAM là phần bộ nhớ riêng đang nằm trong RAM; tính cả phần dùng chung với Windows thì khoảng 86 MB. Máy khác, màn hình khác và lúc đang dùng sẽ cho số khác.</sub>

## Tính năng

| Phần | Làm được gì |
|---|---|
| **Thanh viên thuốc** | Đặt ở cả bốn cạnh màn hình, tự ẩn, kéo để đổi thứ tự, hiện trên nhiều màn hình |
| **Viên nhạc** | Bay sang mép đối diện, lời bài hát năm hàng, bấm một câu để nhảy tới đoạn đó, hát lại một bài |
| **Start và tìm kiếm** | Ứng dụng đã ghim; tìm ứng dụng, tệp, cài đặt, phép tính và web |
| **Lịch** | Xem cả tháng, ngày âm Việt Nam, ngày lễ, sinh nhật các nhà toán học, sự kiện của bạn |
| **Hiệu ứng thần đèn** | Cửa sổ chảy vào và chảy ra khỏi biểu tượng, ở cả bốn cạnh |
| **Cài đặt nhanh** | Wi-Fi, Bluetooth, âm lượng từng ứng dụng, độ sáng, nguồn điện, ánh sáng đêm |
| **Lịch sử sao chép** | Văn bản, liên kết, màu, tệp và hình; tìm kiếm, ghim lại |
| **Alt+Tab** | Hình trực tiếp của cửa sổ, gõ để lọc |
| **Giao diện** | Nền tối, nền sáng, màu theo hình nền, dùng được bằng bàn phím và trình đọc màn hình |

### Viên nhạc

| Nền tối | Nền sáng |
|:---:|:---:|
| ![Viên nhạc nền tối với năm hàng lời](docs/images/nhac-toi.webp) | ![Viên nhạc nền sáng với năm hàng lời](docs/images/nhac-sang.webp) |

### Start

![Start với các ứng dụng đã ghim, nút Cài đặt và Tắt ở góc phải](docs/images/start.webp)

### Các bảng mở ra từ viên thuốc

| Cài đặt nhanh | Lịch | Thời tiết |
|:---:|:---:|:---:|
| ![Bảng cài đặt nhanh](docs/images/cai-dat-nhanh.webp) | ![Bảng lịch có ngày âm](docs/images/lich.webp) | ![Bảng thời tiết](docs/images/thoi-tiet.webp) |

<sub>Hình do chính chương trình vẽ ra bằng dữ liệu mẫu.</sub>

## Vì sao là Rust

[Rust](https://www.rust-lang.org/) là ngôn ngữ biên dịch thẳng ra mã máy, nhanh ngang C++ nhưng trình biên dịch chặn sẵn nhiều lỗi bộ nhớ.

| Đặc điểm của Rust | Smooth_v2 được gì |
|---|---|
| Không có bộ dọn rác | Không bị khựng giữa chừng để dọn bộ nhớ |
| Kiểm tra bộ nhớ và luồng lúc biên dịch | Ít lỗi làm sập một chương trình phải chạy cả ngày |
| Biên dịch thành một file | Nhỏ gọn, không cần cài thêm môi trường chạy |
| Gọi thẳng API của Windows | Không cần trình duyệt nhúng hay lớp trung gian |

Rust không tự làm giao diện mượt. Chuyển động được giao cho bộ dựng hình của Windows, chạy trên luồng riêng theo tần số quét của màn hình.

### Cấu trúc mã nguồn

| Phần | Nhiệm vụ | Số dòng | Bài kiểm tra |
|---|---|---:|---:|
| `core` | Cài đặt, logic, ngôn ngữ; không phụ thuộc Windows | 16.063 | 415 |
| `shapes` | Màu, bảng màu, hình khối | 604 | 14 |
| `motion` | Chuyển động lò xo | 414 | 10 |
| `compose` | Kính, chữ, các phần chuyển động nhỏ | 3.028 | 7 |
| `platform` | Cửa sổ, phím, âm thanh, mạng, taskbar | 13.856 | 177 |
| `shell` | Chương trình chính và giao diện | 30.814 | 184 |

Thiết kế chi tiết nằm ở [docs/DESIGN.md](docs/DESIGN.md) (tiếng Anh).

## Cài đặt

| Yêu cầu | |
|---|---|
| Hệ điều hành | Windows 11 |
| Để tự build | [Rust](https://rustup.rs) 1.90 trở lên và Visual Studio C++ Build Tools |

Bản dựng sẵn, khi được phát hành, nằm ở trang [Releases](https://github.com/NguynHau/Smooth_v2/releases). Tự build từ mã nguồn:

```powershell
git clone https://github.com/NguynHau/Smooth_v2.git
cd Smooth_v2
cargo build --release -p smooth-shell
.\target\release\smooth.exe --try
```

| Lệnh | Tác dụng |
|---|---|
| `smooth.exe --try` | Chạy thử bên cạnh taskbar của Windows, không ẩn gì và không chiếm phím |
| `smooth.exe --install` | Cài vào máy, thêm lối tắt trong Start |
| `smooth.exe --uninstall` | Gỡ khỏi máy |
| `smooth.exe --restore` | Đưa taskbar của Windows trở lại |

## Phím tắt

| Phím | Tác dụng |
|---|---|
| <kbd>Win</kbd> | Start và tìm kiếm |
| <kbd>Win</kbd>+<kbd>1</kbd>…<kbd>9</kbd> | Ứng dụng thứ 1 đến 9 trên thanh |
| <kbd>Win</kbd>+<kbd>A</kbd> | Cài đặt nhanh |
| <kbd>Win</kbd>+<kbd>N</kbd> | Thông báo |
| <kbd>Win</kbd>+<kbd>V</kbd> | Lịch sử sao chép |
| <kbd>Win</kbd>+<kbd>X</kbd> | Công cụ của Windows |
| <kbd>Alt</kbd>+<kbd>Tab</kbd> | Chuyển cửa sổ |

Mỗi phím đều có thể trả lại cho Windows trong phần cài đặt.

## Nguồn gốc và giấy phép

Smooth_v2 là bản phát triển riêng, dựa trên [Smooth](https://github.com/fursonek/smooth) 0.7.0 của fursonek và những người đóng góp.

| Phần | Giấy phép |
|---|---|
| Toàn bộ dự án | [GPL-3.0](LICENSE) |
| `motion`, `shapes`, `compose` | MIT hoặc Apache-2.0, như bản gốc |

Đây là dự án độc lập, không liên quan đến Microsoft.
