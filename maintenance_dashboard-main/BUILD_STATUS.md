# Trạng thái kiểm chứng bản hợp nhất

## Đã tích hợp ở cấp mã nguồn

- Một package Rust/Leptos/Axum duy nhất, lấy Maintenance Dashboard làm ứng dụng gốc.
- Event Visual được đưa thành module con và dùng chung Router tại `/events`.
- Event Visual dùng chung cookie `md_session`, bảng `users`, bảng `sessions` và quyền `ADMIN/EDITOR/VIEWER` của Maintenance Dashboard.
- Đã bỏ luồng đăng nhập và quản lý tài khoản riêng của Event Visual; quản lý tài khoản tập trung tại `/settings`.
- Đã hợp nhất schema nghiệp vụ Event Visual vào migration `0008_event_visual.sql`.
- Đã thêm route tải PDF, CSS riêng có scope `.event-visual`, cấu hình Render, biến môi trường và hướng dẫn Neon.
- Đã thêm tạo ADMIN ban đầu bằng `ADMIN_USERNAME` / `ADMIN_PASSWORD` khi bảng users còn trống.
- Đã sửa thứ tự bind của câu lệnh upsert sự kiện để khớp 16 tham số SQL.

## Kiểm tra thực hiện được trong môi trường đóng gói

- Cargo.toml parse TOML thành công.
- render.yaml parse YAML thành công.
- CSS Event Visual parse không có lỗi cú pháp cấp stylesheet.
- Kiểm tra tĩnh xác nhận routes, auth wrapper, migration tables và số lượng bind của upsert (16/16).

## Chưa thể xác nhận

Môi trường đóng gói không cài `rustc`, `cargo`, `rustfmt` hoặc Docker. Vì vậy chưa chạy được:

```bash
cargo check --features ssr
cargo test --features ssr
cargo leptos build --release
```

Không coi bản này là đã build/test thành công cho đến khi chạy các lệnh trên bằng Rust nightly và cargo-leptos 0.3.12.

## Lưu ý database

Dùng database Neon mới, trống cho bản hợp nhất. Hai dự án gốc có lịch sử SQLx migration khác nhau và Event Visual cũ có bảng users/sessions kiểu BIGINT, trong khi Maintenance Dashboard dùng UUID. Không chạy bản hợp nhất trực tiếp trên database Event Visual cũ nếu chưa sao lưu và lập kế hoạch chuyển dữ liệu.
