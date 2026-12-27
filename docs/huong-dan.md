# Dùng Maski

## Mở lần đầu

Maski quét các thư mục skill trên máy và cho thấy ngay skill nào đang có nhiều bản khác nhau.
Bấm **Ghi nhận**: từng bản đang có được giữ vào kho. Thư mục của ADE không bị đụng tới.
Mặt nạ mộc là chưa ghi nhận; mặt nạ có màu là đã ghi nhận. Cùng một mặt nạ là cùng một nội dung.

## Việc hằng ngày

- **Đặt một bản vào ADE:** mở skill, bấm Triển khai, chọn bản, phạm vi và ADE. Maski liệt kê từng thư
  mục sẽ đổi. Bản chưa thử trên ADE đó thì cần một dòng lý do.
- **Quay lui:** Lịch sử, chọn lượt, Quay lui. Vị trí vừa quay lui không bị giục nâng cấp lại.
- **Lượt bị ngắt giữa chừng:** Lịch sử ghi thư mục nào đang vướng và bản cũ cất ở đâu. Dời thư mục đang
  vướng đi rồi bấm Thử trả lại. Nếu bạn đã làm thêm gì trong thư mục đó, Maski cất riêng và chỉ chỗ.
- **Bị sửa tại chỗ:** Xem chỗ sửa, rồi giữ thành bản mới, trả về bản cũ, hoặc bỏ qua lần này.
- **Thử:** tab Thử, viết yêu cầu thật, chọn vài bản. Mỗi bản là một lần gọi ADE thật và tính vào hạn mức.
- **Lấy skill từ Git:** Cập nhật, Thêm từ Git. Bản mới dừng ở hàng chờ tới khi bạn đọc và nhận.
- **Giữ dự án cùng bản với đồng đội:** Cài đặt, Ghi tệp khoá. Máy khác bấm Đọc tệp khoá.

## Dòng lệnh

```bash
cargo run -p maski-cli -- status
```

`status` trả mã 1 khi có thư mục bị sửa hoặc mất, nên dùng được trong CI. Thêm `--json` để lấy dữ liệu.

## Dữ liệu nằm ở đâu

macOS: `~/Library/Application Support/Maski/v1`. Windows: `%APPDATA%\Maski\v1`.
Đặt biến `MASKI_DATA` để dùng chỗ khác. Xoá thư mục này là mất lịch sử, không mất skill đang cài.

## Đóng gói

```bash
pnpm package
```

Bản chưa ký: macOS chặn lần mở đầu trên máy khác, Windows hiện cảnh báo SmartScreen.
