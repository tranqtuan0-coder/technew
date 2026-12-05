use leptos::prelude::*;

use super::icons::{Icon, IconKind};

/// Hộp thoại. Bên ngoài tự quyết định lúc nào hiển thị bằng cách chỉ dựng component này khi cần
/// (`{move || open.get().then(|| view! { <Modal ...> })}`), nên mỗi lần mở là một form mới tinh.
#[component]
pub fn Modal(
    #[prop(into)] title: String,
    on_close: Callback<()>,
    children: Children,
) -> impl IntoView {
    view! {
        <div class="fixed inset-0 z-[60] flex items-end justify-center p-4 sm:items-center" role="dialog" aria-modal="true">
            // Lớp nền: bấm vào để đóng
            <div class="absolute inset-0 bg-slate-950/70 backdrop-blur-sm" on:click=move |_| on_close.run(())></div>
            <div class="relative max-h-[90vh] w-full max-w-lg animate-fade-up overflow-y-auto rounded-3xl border border-white/10 bg-slate-900 p-6 shadow-2xl">
                <div class="mb-5 flex items-start justify-between gap-4">
                    <h2 class="text-lg font-semibold text-white">{title}</h2>
                    <button
                        type="button"
                        aria-label="Đóng"
                        class="rounded-full p-1.5 text-slate-400 transition hover:bg-white/10 hover:text-white"
                        on:click=move |_| on_close.run(())
                    >
                        <Icon kind=IconKind::Close class="size-5" />
                    </button>
                </div>
                {children()}
            </div>
        </div>
    }
}