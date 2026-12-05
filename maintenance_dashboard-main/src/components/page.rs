use leptos::prelude::*;

/// Tiêu đề trang. Nội dung bên trong thẻ (nếu có) hiện ở góc phải: bộ lọc, nút hành động.
#[component]
pub fn PageHeader(
    title: &'static str,
    description: &'static str,
    #[prop(optional)] children: Option<Children>,
) -> impl IntoView {
    view! {
        <div class="mb-6 flex flex-wrap items-end justify-between gap-4">
            <div>
                <h1 class="text-3xl font-semibold tracking-tight text-white">{title}</h1>
                <p class="mt-1 text-sm text-slate-400">{description}</p>
            </div>
            <div class="flex flex-wrap items-center gap-3">{children.map(|c| c())}</div>
        </div>
    }
}

#[component]
pub fn PlaceholderCard(phase: &'static str) -> impl IntoView {
    view! {
        <div class="flex min-h-64 flex-col items-center justify-center rounded-2xl border border-dashed border-white/15 bg-white/[0.02] p-8 text-center">
            <p class="text-sm font-medium text-slate-200">"Trang này chưa có nội dung"</p>
            <p class="mt-1 text-sm text-slate-400">"Sẽ được xây dựng ở " {phase}</p>
        </div>
    }
}

/// Trang tạm: tiêu đề + khung báo "chưa xây dựng".
#[component]
pub fn PlaceholderPage(
    title: &'static str,
    description: &'static str,
    phase: &'static str,
) -> impl IntoView {
    view! {
        <PageHeader title=title description=description />
        <PlaceholderCard phase=phase />
    }
}