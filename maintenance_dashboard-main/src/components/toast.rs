use std::time::Duration;

use leptos::prelude::*;

use super::icons::{Icon, IconKind};

#[derive(Clone, PartialEq)]
pub struct ToastItem {
    pub id: u32,
    pub ok: bool,
    pub text: String,
}

/// Thông báo nổi. Lấy bằng `expect_context::<Toasts>()` rồi gọi `.push(true, "Đã lưu")`.
#[derive(Clone, Copy)]
pub struct Toasts {
    items: RwSignal<Vec<ToastItem>>,
    next_id: RwSignal<u32>,
}

impl Toasts {
    pub fn new() -> Self {
        Self {
            items: RwSignal::new(Vec::new()),
            next_id: RwSignal::new(1),
        }
    }

    /// Hiện một thông báo (tự tắt sau 5 giây). Chỉ gọi từ phía trình duyệt (sự kiện bấm...).
    pub fn push(&self, ok: bool, text: impl Into<String>) {
        let id = self.next_id.get_untracked();
        self.next_id.set(id + 1);
        let text = text.into();
        self.items.update(|v| v.push(ToastItem { id, ok, text }));

        let items = self.items;
        set_timeout(
            move || items.update(|v| v.retain(|t| t.id != id)),
            Duration::from_secs(5),
        );
    }
}

#[component]
pub fn ToastHost() -> impl IntoView {
    let toasts = expect_context::<Toasts>();

    view! {
        <div class="pointer-events-none fixed bottom-24 right-4 z-[70] flex w-80 max-w-[calc(100vw-2rem)] flex-col gap-2 lg:bottom-6">
            <For
                each=move || toasts.items.get()
                key=|t| t.id
                children=move |t| {
                    let class = if t.ok {
                        "pointer-events-auto flex animate-fade-up items-start gap-3 rounded-2xl border border-emerald-400/30 bg-slate-900/95 px-4 py-3 text-sm text-emerald-100 shadow-2xl backdrop-blur-xl"
                    } else {
                        "pointer-events-auto flex animate-fade-up items-start gap-3 rounded-2xl border border-rose-400/30 bg-slate-900/95 px-4 py-3 text-sm text-rose-100 shadow-2xl backdrop-blur-xl"
                    };
                    let kind = if t.ok { IconKind::Check } else { IconKind::Alert };
                    view! {
                        <div class=class role="status">
                            <Icon kind=kind class="mt-0.5 size-4 shrink-0" />
                            <p>{t.text}</p>
                        </div>
                    }
                }
            />
        </div>
    }
}