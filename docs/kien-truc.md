# Kiến trúc Maski

Maski giữ từng phiên bản của skill, đặt đúng phiên bản đã thử vào đúng ADE, và quay lui được.
ADE là công cụ có agent viết mã, như Claude Code, Codex, Cursor.

## Các phần

```
apps/desktop/src          Giao diện: React, shadcn/ui (Base UI), Tailwind
        │  core(phương thức, tham số JSON)
        ▼
apps/desktop/src-tauri    Vỏ macOS/Windows: một cửa sổ, một lệnh `core`
crates/maski-cli          Lệnh `maski` cho terminal và CI
        │  api::call
        ▼
crates/maski-core         Toàn bộ nghiệp vụ. Không biết gì về giao diện
        │
        ▼
SQLite (hồ sơ) + objects/ (nội dung, đặt tên theo mã băm) + thư mục skill của từng ADE
```

Giao diện không đọc hay ghi file. Muốn thêm một việc: viết hàm trong lõi, thêm một dòng trong
`api.rs`, thêm một dòng trong `Methods` ở `core.ts`. Kiểu dữ liệu TypeScript trong `src/bindings`
sinh từ kiểu Rust khi chạy `cargo test`.

## Từ dùng trong mã

| Từ | Nghĩa |
|---|---|
| skill | Thư mục có file `SKILL.md`, nhận ra bằng tên |
| placement | Một chỗ skill đang nằm trên đĩa |
| digest | Mã băm của toàn bộ nội dung thư mục: tên file, nội dung, quyền chạy, liên kết |
| release | Một nội dung đã được giữ lại. Không bao giờ đổi. Có số thứ tự v1, v2 |
| candidate | Release tải từ Git, chưa ai đọc và nhận. Không triển khai được |
| binding | Hồ sơ: skill này, ở ADE này, phạm vi này, phải là release nào |
| drift | Nội dung trên đĩa khác với binding |
| attestation | Ai đó đã thử một release trên một ADE, đạt hay không |
| scope | Toàn máy (`global`) hoặc một dự án |
| trial | Chạy cùng một yêu cầu với vài release, trong các thư mục tạm riêng |

## Luật không được phá

1. **Không mất chỉnh sửa của người dùng.** Trước khi thay một thư mục, nội dung đang có được giữ lại
   thành release. Thứ gì release không dựng lại được y nguyên (`.git` riêng, thư mục rỗng) thì cả thư
   mục được cất vào `kept/`; việc làm thêm tìm thấy lúc trả lại cũng vậy. Bản xem trước kèm mã xác nhận; đĩa đổi sau lúc xem trước, kể cả đúng lúc
   đang thay, thì lượt triển khai dừng và trả lại.
2. **Đang làm dở vẫn khôi phục được.** Mỗi lượt ghi nhật ký trước, đổi thư mục bằng đổi tên. App tắt
   giữa chừng thì lần mở sau trả lại. Nếu có chương trình khác chen vào nên không trả lại được, lượt đó
   chờ người dùng ở màn Lịch sử; Maski không ghi đè thứ đang vướng.
3. **Skill lạ là dữ liệu.** Maski không chạy gì trong skill. Kho Git được đọc mà không bung ra đĩa.
4. **Bản từ nguồn phải qua mắt người.** Candidate không bao giờ tự thành ready, không triển khai được
   và cũng không chạy thử được.
5. **"Mới hơn" theo dòng dõi.** Một release chỉ mới hơn release khác khi được làm ra từ nó.
6. **Không có mạng ngầm.** Chỉ gọi ra ngoài khi người dùng bấm thêm hoặc kiểm tra nguồn.

## File nào làm gì trong lõi

| File | Việc |
|---|---|
| `scan.rs`, `agents.rs` | Tìm skill trên đĩa; ADE nào đọc thư mục nào |
| `bundle.rs`, `objects.rs` | Tính mã băm; cất và dựng lại nội dung |
| `folders.rs` | Đọc, chép, đổi tên, liên kết thư mục; khác biệt macOS và Windows nằm ở đây |
| `deploy.rs`, `journal.rs` | Xem trước, triển khai, quay lui, khôi phục; nhật ký từng bước |
| `source.rs`, `merge.rs`, `lockfile.rs` | Kho Git, trộn, tệp khoá dự án |
| `trial.rs`, `evidence.rs` | Chạy thử và đọc file kết quả |
| `risk.rs` | Skill làm được gì. Đổi luật thì tăng `RULESET` |
| `views.rs`, `audit.rs` | Số liệu cho từng màn |
| `store.rs` | SQLite |

## Thêm một ADE

Thêm một mục trong `agents.rs`: thư mục toàn máy, thư mục trong dự án, các thư mục nó đọc thêm, luật
chọn khi trùng tên, giới hạn danh sách skill. Kèm địa chỉ tài liệu làm bằng chứng.

## Kiểm thử

| Lệnh | Kiểm gì |
|---|---|
| `cargo test --workspace --exclude maski-desktop` | Lõi trên thư mục tạm thật, kho Git thật |
| `pnpm check` | Kiểu, lint, kiểm thử nhỏ của giao diện |
| `pnpm e2e` | Giao diện với lõi thật trên máy giả; Chromium, WebKit, bề ngang điện thoại, trợ năng |

GitHub chạy các lệnh trên cho macOS và Windows mỗi khi đẩy mã (`.github/workflows/check.yml`), rồi cài và mở
thử bộ cài Windows (`.github/try-installed-app.ps1`). Ảnh chụp và bộ cài nằm ở mục Artifacts của lượt chạy.

`node e2e/show.ts 4418` trong `apps/desktop` mở một máy giả để xem tay, không đụng skill thật.
