use leptos::prelude::*;

use crate::components::page::PageHeader;

#[component]
pub fn NotFoundPage() -> impl IntoView {
    view! {
        <PageHeader title="Không tìm thấy trang" description="Đường dẫn này không tồn tại." />
        <a
            href="/dashboard"
            class="inline-flex h-9 items-center rounded-lg bg-cyan-500 px-4 text-sm font-medium text-slate-950 hover:bg-cyan-400"
        >
            "Về trang tổng quan"
        </a>
    }
}