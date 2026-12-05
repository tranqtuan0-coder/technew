# syntax=docker/dockerfile:1

############################
# Giai đoạn 1: biên dịch
############################
FROM rustlang/rust:nightly-bookworm AS builder
RUN apt-get update && apt-get install -y --no-install-recommends pkg-config libssl-dev cmake perl \
 && rm -rf /var/lib/apt/lists/*

# cargo-leptos (cùng phiên bản với máy bạn). Tải bản dựng sẵn cho nhanh.
RUN wget -q https://github.com/cargo-bins/cargo-binstall/releases/latest/download/cargo-binstall-x86_64-unknown-linux-musl.tgz \
 && tar -xzf cargo-binstall-x86_64-unknown-linux-musl.tgz \
 && cp cargo-binstall /usr/local/cargo/bin \
 && cargo binstall cargo-leptos@0.3.12 -y

WORKDIR /app
COPY . .

# Mục tiêu WebAssembly cho phần giao diện chạy trên trình duyệt
RUN rustup target add wasm32-unknown-unknown
ENV CARGO_BUILD_JOBS=1 CARGO_INCREMENTAL=0

# Build bản release: file chạy của server + thư mục giao diện (target/site)
RUN cargo leptos build --release -v

############################
# Giai đoạn 2: bản chạy (nhỏ gọn)
############################
FROM debian:bookworm-slim AS runtime

RUN apt-get update -y \
 && apt-get install -y --no-install-recommends ca-certificates libssl3 \
 && apt-get clean -y \
 && rm -rf /var/lib/apt/lists/* \
 && useradd --system --uid 10001 --no-create-home appuser

WORKDIR /app
COPY --from=builder /app/target/release/maintenance_dashboard /app/maintenance_dashboard
COPY --from=builder /app/target/site /app/site
# Leptos đọc cấu hình từ Cargo.toml; các biến LEPTOS_* bên dưới ghi đè khi cần
COPY --from=builder /app/Cargo.toml /app/Cargo.toml

ENV LEPTOS_ENV=PROD \
    LEPTOS_OUTPUT_NAME=maintenance_dashboard \
    LEPTOS_SITE_ROOT=site \
    LEPTOS_SITE_PKG_DIR=pkg \
    LEPTOS_SITE_ADDR=0.0.0.0:10000

# Chạy bằng người dùng thường, không phải root
USER appuser
EXPOSE 10000
CMD ["/app/maintenance_dashboard"]