use leptos::prelude::*;
use leptos_meta::{provide_meta_context, MetaTags, Stylesheet, Title};
use leptos_router::{
    components::{ParentRoute, Redirect, Route, Router, Routes},
    path,
};

use crate::api::auth::current_user;
use crate::components::layout::{AppLayout, Frame};
use crate::pages::{
    annual::AnnualPage, change_password::ChangePasswordPage, dashboard::DashboardPage,
    equipment::EquipmentPage, equipment_detail::EquipmentDetailPage, history::HistoryPage,
    import_export::ImportExportPage, login::LoginPage, monthly::MonthlyPage,
    not_found::NotFoundPage, settings::SettingsPage,
};
use crate::state::{AppState, UserContext};
use crate::components::toast::Toasts;
pub fn shell(options: LeptosOptions) -> impl IntoView {
    view! {
        <!DOCTYPE html>
        <html lang="vi">
            <head>
                <meta charset="utf-8"/>
                <meta name="viewport" content="width=device-width, initial-scale=1"/>
                <AutoReload options=options.clone() />
                <HydrationScripts options/>
                <MetaTags/>
                <link rel="preconnect" href="https://fonts.googleapis.com"/>
                <link rel="preconnect" href="https://fonts.gstatic.com" crossorigin=""/>
                <link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=Chakra+Petch:wght@400;600;700&family=JetBrains+Mono:wght@400;600&display=swap"/>
                <link rel="stylesheet" href="/event-visual.css"/>
                <script inner_html=crate::event_visual::app::THEME_JS></script>
            </head>
            <body>
                <App/>
            </body>
        </html>
    }
}

#[component]
pub fn App() -> impl IntoView {
    provide_meta_context();
    provide_context(AppState::new());
    provide_context(Toasts::new());
    // Người dùng hiện tại: tải một lần, mọi trang dùng chung qua context
    let user = Resource::new(|| (), |_| current_user());
    provide_context(UserContext(user));

    view! {
        <Stylesheet id="leptos" href="/pkg/maintenance_dashboard.css"/>
        <Title text="Quản lý bảo trì thiết bị"/>

        <Router>
            // Đường dẫn không khớp route nào (và không phải file tĩnh) -> trang 404 trong khung giao diện
            <Routes fallback=|| view! { <Frame><NotFoundPage /></Frame> }>
                // Hai trang này không có sidebar/header
                <Route path=path!("/login") view=LoginPage/>
                <Route path=path!("/change-password") view=ChangePasswordPage/>

                // Mọi trang còn lại nằm trong AppLayout (dock + thanh trên)
                <ParentRoute path=path!("") view=AppLayout>
                    <Route path=path!("/") view=HomeRedirect/>
                    <Route path=path!("/dashboard") view=DashboardPage/>
                    <Route path=path!("/equipment") view=EquipmentPage/>
                    <Route path=path!("/equipment/:id") view=EquipmentDetailPage/>
                    <Route path=path!("/maintenance/annual") view=AnnualPage/>
                    <Route path=path!("/maintenance/monthly") view=MonthlyPage/>
                    <Route path=path!("/maintenance/history") view=HistoryPage/>
                    <Route path=path!("/import-export") view=ImportExportPage/>
                    <Route path=path!("/settings") view=SettingsPage/>
                </ParentRoute>
                // Phân hệ Event Visual dùng chung Router và xác thực, nhưng có bố cục riêng.
                <Route path=path!("/events") view=crate::event_visual::app::HomePage/>
                <Route path=path!("/events/admin") view=crate::event_visual::app::AdminPage/>
                <Route path=path!("/events/banquet") view=crate::event_visual::app::BanquetPage/>
                <Route path=path!("/events/:id/stage") view=crate::event_visual::app::StageScreen/>
                <Route path=path!("/events/:id") view=crate::event_visual::app::EventPage/>
            </Routes>
        </Router>
    }
}

/// Vào "/" thì chuyển sang /dashboard
#[component]
fn HomeRedirect() -> impl IntoView {
    view! { <Redirect path="/dashboard" /> }
}