use leptos::prelude::*;
use leptos_router::components::A;

use super::icons::{Icon, IconKind};
use super::user_menu::UserMenu;
use crate::state::{AppState, YEARS};

#[component]
pub fn Topbar() -> impl IntoView {
    let state = expect_context::<AppState>();

    let year_options = YEARS
        .iter()
        .map(|&year| {
            view! {
                <option
                    class="bg-slate-900 text-slate-100"
                    value=year.to_string()
                    selected=move || state.year.get() == year
                >
                    {format!("Năm {year}")}
                </option>
            }
        })
        .collect_view();

    let on_year_change = move |ev: leptos::ev::Event| {
        if let Ok(year) = event_target_value(&ev).parse::<i32>() {
            state.year.set(year);
        }
    };

    view! {
        <header class="fixed inset-x-0 top-0 z-60 flex items-center justify-between gap-3 px-4 pt-4 lg:px-6">
            // Trái: người dùng và menu tài khoản
            <div class="shrink-0">
                <UserMenu />
            </div>

            // Giữa: thanh tìm kiếm có quả cầu phát sáng
            <div class="flex h-12 w-full max-w-xl items-center gap-3 rounded-full border border-white/10 bg-slate-900/80 px-4 shadow-2xl backdrop-blur-xl">
                <span class="relative flex size-7 shrink-0 items-center justify-center">
                    <span class="absolute inset-0 animate-pulse rounded-full bg-cyan-400/40 blur-md"></span>
                    <span class="relative size-5 rounded-full bg-[radial-gradient(circle_at_30%_30%,#a5f3fc,#3b82f6_55%,#7c3aed)]"></span>
                </span>
                <input
                    type="search"
                    placeholder="Tìm thiết bị theo ID hoặc tên..."
                    class="min-w-0 flex-1 bg-transparent text-sm text-slate-100 placeholder:text-slate-500 focus:outline-none"
                />
                <A href="/events" attr:class="shrink-0 rounded-full border border-cyan-400/30 px-3 py-1.5 text-xs font-semibold text-cyan-200 hover:bg-cyan-400/10">
                    "SỰ KIỆN"
                </A>
                <kbd class="hidden rounded-md border border-white/10 px-1.5 py-0.5 text-[11px] text-slate-400 md:block">
                    "Ctrl K"
                </kbd>
            </div>

            // Phải: chọn năm và thông báo
            <div class="flex shrink-0 items-center gap-2">
                <select
                    class="h-12 rounded-full border border-white/10 bg-slate-900/80 px-3 text-sm text-slate-100 shadow-2xl backdrop-blur-xl focus:outline-none focus:ring-2 focus:ring-cyan-400/40 sm:px-4"
                    aria-label="Chọn năm"
                    on:change=on_year_change
                >
                    {year_options}
                </select>
                <button
                    type="button"
                    class="relative flex size-12 items-center justify-center rounded-full border border-white/10 bg-slate-900/80 text-slate-300 shadow-2xl backdrop-blur-xl transition hover:text-white"
                    aria-label="Thông báo"
                >
                    <Icon kind=IconKind::Bell />
                    <span class="absolute right-3 top-3 size-2 rounded-full bg-cyan-400"></span>
                </button>
            </div>
        </header>
    }
}