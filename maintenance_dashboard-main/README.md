# Maintenance + Event Visual (một WebApp)

Ứng dụng Rust full-stack dùng **Leptos 0.8 + Axum + SQLx + PostgreSQL (Neon)**. Hai phân hệ chạy trong cùng một server, cùng một Router, cùng một database và cùng một hệ thống đăng nhập.

## Phân hệ

- **Bảo trì:** dashboard, thiết bị, kế hoạch năm/tháng, lịch sử, nhập/xuất và quản trị tài khoản.
- **Sự kiện:** lịch tiệc theo tuần, chi tiết sự kiện, lưu/xem PDF gốc, mô phỏng sân khấu, quét mail POP3 và đồng bộ BANQUET từ Google Sheets.

## Đăng nhập và phân quyền

- Một bảng `users`, một bảng `sessions`, cookie `md_session` và cơ chế xác thực của Maintenance Dashboard.
- Vai trò chung: `ADMIN`, `EDITOR`, `VIEWER`. Event Visual dùng chung tài khoản; thao tác quản trị Event Visual yêu cầu `ADMIN`.
- Khi database chưa có người dùng, server tạo tài khoản ADMIN đầu tiên từ `ADMIN_USERNAME` và `ADMIN_PASSWORD`. Mật khẩu phải đáp ứng chính sách tối thiểu 10 ký tự và các quy tắc trong mã nguồn.
- Đổi mật khẩu tạm theo luồng của phân hệ Bảo trì trước khi truy cập chức năng nghiệp vụ.

## Cấu trúc URL

| URL | Nội dung |
|---|---|
| `/login` | Đăng nhập chung |
| `/dashboard` | Tổng quan bảo trì |
| `/equipment` | Thiết bị |
| `/maintenance/annual` | Kế hoạch bảo trì năm |
| `/maintenance/monthly` | Lịch bảo trì tháng |
| `/maintenance/history` | Lịch sử bảo trì |
| `/settings` | Quản trị tài khoản chung |
| `/events` | Lịch sự kiện |
| `/events/:id` | Chi tiết sự kiện |
| `/events/:id/stage` | Mô phỏng sân khấu |
| `/events/banquet` | Lịch BANQUET |
| `/events/admin` | Quản trị quét mail |

## Chạy cục bộ

Yêu cầu: Rust nightly (theo `rust-toolchain.toml`), target `wasm32-unknown-unknown`, `cargo-leptos` 0.3.12.

```bash
rustup target add wasm32-unknown-unknown
cargo install cargo-leptos --version 0.3.12
cp .env.example .env
# Điền DATABASE_URL, ADMIN_USERNAME, ADMIN_PASSWORD.
cargo leptos watch
```

Khi khởi động, ứng dụng tự chạy các migration trong `migrations/`. Migration `0008_event_visual.sql` chỉ tạo các bảng nghiệp vụ Event Visual; không tạo bảng tài khoản/phiên đăng nhập thứ hai.

## Neon + Render

**Khuyến nghị tạo database Neon mới, trống, dành riêng cho bản hợp nhất.** Hai dự án gốc có lịch sử SQLx migration và bảng `users/sessions` khác cấu trúc. Không trỏ bản hợp nhất vào database Event Visual cũ hoặc database đang có migration history chưa đối chiếu; làm vậy có thể gây xung đột migration. Dữ liệu cũ cần được sao lưu và chuyển riêng sau khi đối chiếu schema.

1. Tạo PostgreSQL project/database mới trên Neon và lấy connection string từ mục **Connect**.
2. Tạo một Web Service trên Render từ repository này, runtime Docker.
3. Render đọc `render.yaml`. Đặt `DATABASE_URL`, `ADMIN_USERNAME`, `ADMIN_PASSWORD` trong Environment.
4. Nếu dùng quét mail, điền `MAIL_HOST`, `MAIL_PORT`, `MAIL_TLS`, `MAIL_USER`, `MAIL_PASSWORD`.
5. Nếu dùng đồng bộ BANQUET, điền `GOOGLE_SHEET_ID`, `GOOGLE_SHEET_RANGE`, `GOOGLE_SA_KEY_JSON`.
6. Đặt `COOKIE_SECURE=true` trên Render HTTPS.

**Bảo mật:** không commit `.env`, không đưa Google Service Account JSON/private key vào frontend, không gửi `DATABASE_URL` hoặc mật khẩu mail cho người khác. `GOOGLE_SA_KEY_JSON` chỉ được cấu hình trong biến môi trường backend của Render.

## Kiểm thử

```bash
cargo test --features ssr
cargo leptos build --release
```

Kiểm thử tích hợp cần Neon/PostgreSQL và các biến môi trường tương ứng. Các chức năng POP3 và Google Sheets cần máy chủ mail/Google Service Account hợp lệ để kiểm thử đầu-cuối.

## Trạng thái xác minh của gói mã nguồn

Mã nguồn đã được ghép ở cấp cấu trúc, routes, server modules, schema migration và cấu hình triển khai. Môi trường tạo gói hiện tại không có `rustc`/`cargo`, vì vậy **chưa thể xác nhận biên dịch hoặc chạy test Rust** tại đây. Cần chạy hai lệnh trong mục Kiểm thử hoặc build Docker trên Render trước khi đưa vào vận hành.
