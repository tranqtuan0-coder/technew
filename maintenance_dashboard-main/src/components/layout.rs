use leptos::prelude::*;
use leptos_router::components::Outlet;
use leptos_router::hooks::use_location;

use super::breadcrumb::Breadcrumb;
use super::dock::Dock;
use super::nav::is_maintenance;
use super::tabbar::TabBar;
use super::topbar::Topbar;
use crate::browser::hard_navigate;
use crate::state::UserContext;
use super::toast::ToastHost;
/// Khung giao diện chung: nền, thanh trên, dock, tab dưới và vùng nội dung.
#[component]
pub fn Frame(children: Children) -> impl IntoView {
    let location = use_location();
    let user = expect_context::<UserContext>();

    // Lớp bảo vệ chính nằm ở server. Đây chỉ là lớp phụ cho trường hợp phiên hết hạn
    // trong lúc trình duyệt đang mở sẵn.
    Effect::new(move |_| {
        if let Some(Ok(None)) = user.0.get() {
            hard_navigate("/login");
        }
    });

    view! {
        <div class="relative min-h-screen overflow-x-hidden bg-[#0a0f1c] text-slate-100">
            // Hai vệt sáng mờ phía sau để nền không bị phẳng
            <div class="pointer-events-none fixed -top-40 left-1/3 size-[40rem] rounded-full bg-cyan-500/10 blur-3xl"></div>
            <div class="pointer-events-none fixed -bottom-40 right-0 size-[36rem] rounded-full bg-blue-600/10 blur-3xl"></div>

            <Topbar />
            <Dock />
            <ToastHost />
            {move || is_maintenance(&location.pathname.get()).then(|| view! { <TabBar /> })}

            <main class="relative px-4 pb-28 pt-24 lg:pl-24 lg:pr-6">
                <div class="mx-auto max-w-7xl animate-fade-up rounded-[2rem] border border-white/10 bg-white/[0.03] p-5 shadow-[0_20px_80px_rgba(0,0,0,0.45)] backdrop-blur-sm lg:p-8">
                    <Breadcrumb />
                    {children()}
                </div>
            </main>
        </div>
    }
}

/// Khung dùng cho các trang có route; nội dung từng trang chèn vào Outlet.
#[component]
pub fn AppLayout() -> impl IntoView {
    view! {
        <Frame>
            <Outlet />
        </Frame>
    }
}