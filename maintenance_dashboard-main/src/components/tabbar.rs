use leptos::prelude::*;
use leptos_router::hooks::use_location;

use super::icons::{Icon, IconKind};
use super::nav::{is_active, MAINTENANCE_TABS};

fn tab_class(active: bool) -> &'static str {
    if active {
        "rounded-full bg-white px-4 py-2 text-sm font-medium text-slate-900 transition"
    } else {
        "rounded-full px-4 py-2 text-sm text-slate-300 transition hover:text-white"
    }
}

#[component]
pub fn TabBar() -> impl IntoView {
    let location = use_location();

    let tabs = MAINTENANCE_TABS
        .iter()
        .map(|tab| {
            let href = tab.href;
            let label = tab.label;
            let active = move || is_active(&location.pathname.get(), href);
            view! {
                <a href=href class=move || tab_class(active())>
                    {label}
                </a>
            }
        })
        .collect_view();

    view! {
        <div class="fixed bottom-4 left-1/2 z-40 hidden -translate-x-1/2 items-center gap-1 rounded-full border border-white/10 bg-slate-900/80 p-1.5 shadow-2xl backdrop-blur-xl lg:flex">
            {tabs}
            // Nút thêm mới (sẽ mở hộp thoại thêm kế hoạch ở Phase 6)
            <button
                type="button"
                aria-label="Thêm mới"
                class="ml-1 flex size-10 items-center justify-center rounded-full bg-cyan-400 text-slate-950 transition hover:bg-cyan-300"
            >
                <Icon kind=IconKind::Plus />
            </button>
        </div>
    }
}