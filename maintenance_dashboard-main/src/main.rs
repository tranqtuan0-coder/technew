#[cfg(feature = "ssr")]
#[tokio::main]
async fn main() {
    use axum::routing::get;
    use axum::{middleware, Router};
    use leptos::logging::log;
    use leptos::prelude::*;
    use leptos_axum::{generate_route_list, LeptosRoutes};
    use maintenance_dashboard::app::*;
    use maintenance_dashboard::server::auth::middleware::require_login;
    use maintenance_dashboard::server::auth::{session, throttle};
    use maintenance_dashboard::server::db;
    use maintenance_dashboard::server::export::http as export;
    use maintenance_dashboard::server::security::{self, security_layer};
    use tower_http::services::{ServeDir, ServeFile};

    // Kiểm tra sức khỏe cho nơi chạy (Render). KHÔNG chạm database, để mỗi lần kiểm tra
    // không đánh thức Neon và không tốn giờ tính toán của gói miễn phí.
    async fn healthz() -> &'static str {
        "ok"
    }

    // Đọc file .env (nếu có) để lấy DATABASE_URL và các biến cấu hình.
    // Biến môi trường đã đặt sẵn không bị file .env ghi đè.
    dotenvy::dotenv().ok();
    let _ = tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .try_init();

    // Kết nối database và thử một câu truy vấn đơn giản
    let pool = match db::connect().await {
        Ok(pool) => pool,
        Err(e) => {
            eprintln!("Không kết nối được database: {e}");
            std::process::exit(1);
        }
    };
    if let Err(e) = db::run_migrations(&pool).await {
        eprintln!("Chạy migration thất bại: {e}");
        std::process::exit(1);
    }
    let version: String = sqlx::query_scalar("SELECT version()")
        .fetch_one(&pool)
        .await
        .expect("Kết nối được nhưng chạy truy vấn thử bị lỗi");
    log!("Kết nối database thành công: {version}");

    // Chia sẻ pool cho server function, middleware và các đường dẫn xuất file
    db::init_pool(pool.clone());
    if let Err(e) = maintenance_dashboard::server::auth::users::seed_admin(&pool).await {
        eprintln!("Không thể khởi tạo ADMIN: {e}");
        std::process::exit(1);
    }

    // Dọn các phiên đăng nhập hết hạn và nhật ký đăng nhập quá cũ
    if let Ok(n) = session::purge_expired(&pool).await {
        if n > 0 {
            log!("Đã dọn {n} phiên đăng nhập hết hạn");
        }
    }
    if let Ok(n) = throttle::purge_old(&pool).await {
        if n > 0 {
            log!("Đã dọn {n} bản ghi đăng nhập quá cũ");
        }
    }
    log!("Cấu hình bảo mật: {:?}", security::config());

    let conf = get_configuration(None).unwrap();
    // Render (và các nơi chạy container khác) cho biết cổng qua biến PORT; phải lắng nghe trên mọi địa chỉ mạng.
    // Không có PORT (chạy trên máy bạn) thì dùng địa chỉ trong Cargo.toml.
    let addr = match std::env::var("PORT").ok().and_then(|p| p.parse::<u16>().ok()) {
        Some(port) => std::net::SocketAddr::from(([0, 0, 0, 0], port)),
        None => conf.leptos_options.site_addr,
    };
    let leptos_options = conf.leptos_options;
    let site_root = leptos_options.site_root.to_string();
    let routes = generate_route_list(App);

    let app = Router::new()
        // File tĩnh được phục vụ trực tiếp, ưu tiên hơn mọi route của ứng dụng
        .nest_service("/pkg", ServeDir::new(format!("{site_root}/pkg")))
        .route_service(
            "/favicon.ico",
            ServeFile::new(format!("{site_root}/favicon.ico")),
        )
        .route_service(
            "/event-visual.css",
            ServeFile::new(format!("{site_root}/event-visual.css")),
        )
        .route("/healthz", get(healthz))
        // Tải dữ liệu ra CSV/Excel (nằm trong vùng yêu cầu đăng nhập vì ở trước lớp middleware bên dưới)
        .route("/export/equipment", get(export::equipment))
        .route("/export/annual", get(export::annual))
        .route("/export/monthly", get(export::monthly))
        .route("/export/executions", get(export::executions))
        .route(
            "/events/{id}/pdf",
            get(maintenance_dashboard::event_visual::server::events::pdf_handler).with_state(pool.clone()),
        )
        .leptos_routes(&leptos_options, routes, {
            let leptos_options = leptos_options.clone();
            move || shell(leptos_options.clone())
        })
        .fallback(leptos_axum::file_and_error_handler(shell))
        // Chưa đăng nhập thì mọi trang (trừ /login, /healthz và file tĩnh) đều bị chuyển về /login
        .layer(middleware::from_fn(require_login))
        // Lớp ngoài cùng: chặn yêu cầu ghi từ trang khác (CSRF) và gắn tiêu đề bảo mật cho mọi phản hồi
        .layer(middleware::from_fn(security_layer))
        .with_state(leptos_options);

    log!("listening on http://{}", &addr);
    let listener = tokio::net::TcpListener::bind(&addr).await.unwrap();
    // Cần ConnectInfo để biết địa chỉ IP của kết nối (dùng cho giới hạn đăng nhập theo IP)
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .await
    .unwrap();
}

#[cfg(not(feature = "ssr"))]
pub fn main() {
    // no client-side main function
    // unless we want this to work with e.g., Trunk for pure client-side testing
    // see lib.rs for hydration function instead
}