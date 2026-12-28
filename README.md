<p align="center">
  <img src="apps/desktop/src-tauri/icons/128x128@2x.png" width="112" alt="Biểu tượng Maski">
</p>

<h1 align="center">Maski</h1>

<p align="center">Đúng bản skill đã thử, cho đúng ADE, quay lui được.</p>

<p align="center">
  <a href="https://github.com/olbboy/maski/releases/latest"><b>Tải bản mới nhất</b></a> ·
  <a href="docs/huong-dan.md">Hướng dẫn dùng</a> ·
  <a href="docs/kien-truc.md">Kiến trúc</a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/tong-quan-dark.png">
  <img src="docs/images/tong-quan-light.png" alt="Màn Tổng quan: mỗi skill là một mặt nạ, bên dưới là những việc cần xử lý trước">
</picture>

## Maski giải quyết việc gì

Skill là một thư mục chỉ dẫn cho agent, có file `SKILL.md`. ADE là công cụ có agent viết mã, như Claude Code, Codex hay Cursor.

Khi dùng nhiều ADE, cùng một skill thường nằm ở nhiều thư mục và dần khác nhau. Ví dụ, bạn sửa skill `viet-commit` trong Claude Code, còn Codex vẫn chạy bản cũ mà không báo gì.

Maski cho thấy chỗ lệch đó, giữ lại từng bản, và chỉ thay thư mục của ADE sau khi bạn đã xem trước.

## Làm được gì

- **Thấy chỗ lệch.** Mỗi nội dung skill có một mặt nạ riêng. Cùng mặt nạ là cùng nội dung.
- **Giữ từng phiên bản.** Bản đã lưu không bao giờ đổi và so sánh được từng file.
- **Triển khai có xem trước.** Bạn thấy từng thư mục sẽ đổi. Nội dung cũ luôn được giữ lại và quay lui được.
- **Thử đối chiếu.** Chạy cùng một yêu cầu trên tối đa 4 bản rồi đọc kết quả cạnh nhau. Mỗi bản là một lần gọi ADE thật và tính vào hạn mức của bạn.
- **Nhận skill từ Git.** Bản mới dừng ở hàng chờ tới khi bạn đọc và nhận.
- **Kiểm tra nội dung.** Cảnh báo lệnh đáng ngờ, sai định dạng và những skill dễ bị gọi nhầm.
- **Giữ dự án cùng bản.** Tệp khoá `maski.lock.json` đi cùng mã nguồn để cả nhóm dùng đúng một bản.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/ma-tran-dark.png">
  <img src="docs/images/ma-tran-light.png" alt="Ma trận: mỗi hàng là một skill, mỗi cột là một ADE, mỗi ô là bản ADE đó đang dùng">
</picture>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/trien-khai-dark.png">
  <img src="docs/images/trien-khai-light.png" alt="Tấm Triển khai: chọn bản và ADE, xem thư mục sẽ thay đổi, ghi lý do khi bản chưa được thử">
</picture>

**ADE được hỗ trợ:** Claude Code, Codex, Cursor, Grok CLI, Gemini CLI, Antigravity, OpenCode, GitHub Copilot, Devin (Windsurf) và thư mục dùng chung `.agents`. Riêng Devin chưa chạy thử đối chiếu được.

## Cài đặt

Tải từ [trang phát hành](https://github.com/olbboy/maski/releases/latest):

| Hệ điều hành | File | Yêu cầu |
|---|---|---|
| macOS | `Maski_<phiên bản>_aarch64.dmg` | macOS 14 trở lên, máy Mac dùng chip Apple |
| Windows | `Maski_<phiên bản>_x64-setup.exe` | Windows 11 64-bit (x64) |

Bộ cài chưa có chữ ký của nhà phát hành, nên hệ điều hành có thể chặn lần mở đầu:

- **macOS:** vào **System Settings → Privacy & Security**, kéo xuống và bấm **Open Anyway**.
- **Windows:** ở cảnh báo SmartScreen, bấm **More info → Run anyway**.

## Bắt đầu

1. Mở Maski. App quét các thư mục skill và nêu việc cần xử lý trước.
2. Bấm **Ghi nhận** để giữ lại những bản đang có. Bước này không sửa thư mục nào của ADE.
3. Mở một skill, bấm **Triển khai**, chọn bản và ADE, xem trước rồi xác nhận.
4. Nếu cần trở lại, vào **Lịch sử** và bấm **Quay lui**.

Các việc khác có trong [hướng dẫn dùng](docs/huong-dan.md).

## Dữ liệu và riêng tư

Dữ liệu nằm trên máy bạn: `~/Library/Application Support/Maski/v1` trên macOS, `%APPDATA%\Maski\v1` trên Windows. Maski không gửi số liệu sử dụng và chỉ tải từ Git khi bạn bấm.

Khi quét, đọc hay triển khai, Maski không chạy mã trong skill. Khi bạn chạy thử, ADE có thể chạy mã đó bằng quyền của bạn.

## Phát triển

Cần Node.js 24, pnpm 9, Rust 1.89 trở lên và Git, cùng [phần phụ thuộc của Tauri](https://v2.tauri.app/start/prerequisites/) cho hệ điều hành của bạn.

```bash
pnpm install
pnpm app
```

> [!WARNING]
> `pnpm app` đọc thư mục skill và dữ liệu Maski thật trên máy bạn. Để thử mà không đụng tới chúng, hãy dùng máy giả dưới đây.

Mở máy giả ở một cửa sổ terminal (hiện chỉ dùng được trên macOS):

```bash
cd apps/desktop && node e2e/show.ts 4418
```

Khi thấy chữ `ready`, chạy giao diện ở cửa sổ khác rồi mở `http://127.0.0.1:1420`:

```bash
MASKI_CORE=http://127.0.0.1:4418 pnpm dev
```

| Lệnh | Việc |
|---|---|
| `cargo test --workspace --exclude maski-desktop` | Kiểm thử lõi |
| `pnpm check` | Kiểm kiểu, lint và kiểm thử nhỏ của giao diện |
| `pnpm e2e` | Kiểm thử giao diện với lõi thật trên máy giả |
| `pnpm package` | Đóng gói bộ cài cho hệ điều hành đang dùng |
| `cargo run -p maski-cli -- status` | Xem tình trạng skill trong terminal |

Trước lần chạy `pnpm e2e` đầu tiên, cài trình duyệt cho kiểm thử:

```bash
pnpm --filter @maski/desktop exec playwright install chromium webkit
```

Mỗi lần đẩy mã lên `main`, GitHub kiểm thử và đóng gói trên cả macOS lẫn Windows.

| Thư mục | Nội dung |
|---|---|
| `crates/maski-core` | Toàn bộ nghiệp vụ, viết bằng Rust |
| `crates/maski-cli` | Lệnh `maski` cho terminal và CI |
| `apps/desktop` | Giao diện React và vỏ Tauri |
| `docs` | [Hướng dẫn](docs/huong-dan.md), [kiến trúc](docs/kien-truc.md) và [sổ quyết định](docs/decisions.csv) |

## Giới hạn đã biết

- Chưa hỗ trợ máy Mac dùng chip Intel và chưa có bản riêng cho Windows ARM.
- Bản Windows đã qua kiểm tự động, nhưng chưa được thử bằng tay trên máy Windows 11.
- Chưa có tự cập nhật.
- Giao diện chỉ có tiếng Việt.

## Giấy phép

Chưa chọn giấy phép. Mọi quyền được giữ lại cho chủ sở hữu.
