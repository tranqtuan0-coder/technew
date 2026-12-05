use leptos::prelude::*;

use super::format::fmt_int;
use super::icons::{Icon, IconKind};

/// Thẻ KPI: tiêu đề + biểu tượng, nội dung là một hay nhiều `SourceLine`.
#[component]
pub fn StatCard(
    #[prop(into)] label: String,
    icon: IconKind,
    tile_class: &'static str,
    children: Children,
) -> impl IntoView {
    view! {
        <div class="rounded-2xl border border-white/10 bg-slate-900/60 p-5 transition duration-200 hover:-translate-y-0.5 hover:border-white/20 hover:bg-slate-900/80">
            <div class="flex items-center gap-3">
                <div class=format!("flex size-9 shrink-0 items-center justify-center rounded-xl {tile_class}")>
                    <Icon kind=icon class="size-4" />
                </div>
                <p class="text-sm text-slate-300">{label}</p>
            </div>
            <div class="mt-4 space-y-2">{children()}</div>
        </div>
    }
}

/// Một dòng số liệu: nguồn dữ liệu + giá trị.
/// Không có dữ liệu (`None`) thì hiện chữ giải thích, KHÔNG hiện số 0 để khỏi bị hiểu nhầm.
#[component]
pub fn SourceLine(
    #[prop(into)] source: String,
    value: Option<i64>,
    #[prop(into)] empty: String,
    #[prop(optional, into)] unit: String,
) -> impl IntoView {
    view! {
        <div class="flex items-baseline justify-between gap-3">
            <span class="text-xs text-slate-400">{source}</span>
            {match value {
                Some(v) => view! {
                    <span class="text-right text-2xl font-semibold tracking-tight text-white">
                        {fmt_int(v)}
                        " "
                        <span class="text-xs font-normal text-slate-400">{unit}</span>
                    </span>
                }
                .into_any(),
                None => view! {
                    <span class="text-right text-sm italic text-slate-500">{empty}</span>
                }
                .into_any(),
            }}
        </div>
    }
}

/// Dòng ghi chú nhỏ dưới các số liệu.
#[component]
pub fn CardNote(#[prop(into)] text: String) -> impl IntoView {
    view! { <p class="pt-1 text-[11px] leading-snug text-slate-500">{text}</p> }
}

/// Khung chứa biểu đồ hoặc danh sách: tiêu đề + nội dung bên trong.
#[component]
pub fn ChartCard(
    #[prop(into)] title: String,
    #[prop(into)] subtitle: String,
    children: Children,
) -> impl IntoView {
    view! {
        <div class="h-full rounded-2xl border border-white/10 bg-slate-900/60 p-5">
            <h2 class="text-base font-semibold text-white">{title}</h2>
            <p class="mb-4 mt-0.5 text-xs text-slate-400">{subtitle}</p>
            {children()}
        </div>
    }
}