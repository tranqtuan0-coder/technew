use leptos::prelude::*;
use leptos_router::hooks::use_location;

use super::icons::Icon;
use super::nav::{is_active, NAV_ITEMS};

fn item_class(active: bool) -> &'static str {
    if active {
        "group relative flex size-10 items-center justify-center rounded-full bg-white text-slate-900 shadow-lg transition"
    } else {
        "group relative flex size-10 items-center justify-center rounded-full text-slate-400 transition hover:bg-white/10 hover:text-white"
    }
}

#[component]
pub fn Dock() -> impl IntoView {
    let location = use_location();

    let items = NAV_ITEMS
        .iter()
        .map(|item| {
            let href = item.href;
            let label = item.label;
            let icon = item.icon;
            let active = move || is_active(&location.pathname.get(), href);
            view! {
                <a href=href class=move || item_class(active()) aria-label=label>
                    <Icon kind=icon />
                    // Nhãn hiện khi rê chuột (chỉ trên màn hình lớn)
                    <span class="pointer-events-none absolute left-full ml-3 hidden whitespace-nowrap rounded-lg bg-slate-800 px-2.5 py-1 text-xs font-medium text-white opacity-0 shadow-xl transition group-hover:opacity-100 lg:block">
                        {label}
                    </span>
                </a>
            }
        })
        .collect_view();

    view! {
        // Điện thoại: thanh ngang ở đáy. Màn hình lớn: thanh dọc bên trái
        <nav
            class="fixed bottom-4 left-1/2 z-40 flex -translate-x-1/2 flex-row gap-1 rounded-full border border-white/10 bg-slate-900/80 p-1.5 shadow-2xl backdrop-blur-xl lg:bottom-auto lg:left-4 lg:top-1/2 lg:translate-x-0 lg:-translate-y-1/2 lg:flex-col lg:gap-2 lg:p-2"
            aria-label="Điều hướng chính"
        >
            {items}
        </nav>
    }
}