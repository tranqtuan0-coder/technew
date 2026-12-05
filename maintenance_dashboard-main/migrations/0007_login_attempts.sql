-- Mỗi lần thử đăng nhập (thành công hoặc sai), để khóa tạm khi sai nhiều lần và để Admin xem lại.
-- "username" là chuỗi người dùng gõ (đã chuẩn hóa), kể cả khi tài khoản không tồn tại.
CREATE TABLE login_attempts (
    id         BIGSERIAL   PRIMARY KEY,
    username   TEXT        NOT NULL,
    ip         TEXT        NOT NULL,
    success    BOOLEAN     NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX login_attempts_user_idx    ON login_attempts (username, created_at DESC);
CREATE INDEX login_attempts_ip_idx      ON login_attempts (ip, created_at DESC);
CREATE INDEX login_attempts_created_idx ON login_attempts (created_at DESC);