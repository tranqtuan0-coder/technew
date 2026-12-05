# 1 số hướng dẫn 
## Deploy lên Render
- Đẩy mã nguồn lên GitHub.
- Trong Render: chọn **New > Blueprint**, trỏ tới repository và bấm **Apply**.
- Render sẽ tạo PostgreSQL và web service từ `render.yaml`.
- Migration trong thư mục `migrations` được tự chạy khi ứng dụng khởi động.
- Ứng dụng tự bind vào `0.0.0.0` và dùng cổng Render truyền qua biến `PORT`.

## Lệnh
- có 3 role: ADMIN, VIEWER, EDITOR
### Tạo tài khoản quản trị
```bash 
cargo run --features ssr --example users -- create --username admin --name "Quản trị viên" --role ADMIN
```
### Xem danh sách và đặt lại mật khẩu
```bash
cargo run --features ssr --example users -- list
cargo run --features ssr --example users -- reset --username admin
```