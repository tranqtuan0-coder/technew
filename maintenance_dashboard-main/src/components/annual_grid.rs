use leptos::prelude::*;

use super::format::fmt_int;
use crate::api::annual::{
    cell_state, current_count, frequency_warning, toggle_month, AnnualFilter, AnnualItem, AnnualRows, Edits,
};

/// Giao diện của một ô theo trạng thái (đang bật, đã thay đổi chưa lưu).
fn cell_class(on: bool, dirty: bool) -> &'static str {
    match (on, dirty) {
        (true, false) => "h-7 w-9 rounded-md bg-cyan-400 text-[11px] font-semibold text-slate-950 transition enabled:hover:bg-cyan-300 disabled:cursor-default",
        (true, true) => "h-7 w-9 rounded-md bg-amber-400 text-[11px] font-semibold text-slate-950 ring-2 ring-amber-200/60 transition enabled:hover:bg-amber-300",
        (false, true) => "h-7 w-9 rounded-md border border-dashed border-amber-400 text-[11px] text-amber-300 transition enabled:hover:bg-amber-400/10",
        (false, false) => "h-7 w-9 rounded-md bg-white/5 text-[11px] transition enabled:hover:bg-white/15 disabled:cursor-default",
    }
}

#[component]
pub fn MonthCell(
    id: String,
    code: String,
    version: i64,
    original: Vec<i16>,
    month: i16,
    edits: RwSignal<Edits>,
    can_edit: bool,
    /// Dùng cho trình đọc màn hình: "Tháng" hoặc "Tuần".
    #[prop(default = "Tháng")] label: &'static str,
) -> impl IntoView {
    let key = id.clone();
    let orig = original.clone();
    let state = Memo::new(move |_| edits.with(|e| cell_state(e, &key, &orig, month)));
    let read_only = !can_edit;

    let on_click = move |_| {
        if can_edit {
            edits.update(|e| toggle_month(e, &id, &code, version, &original, month));
        }
    };

    view! {
        <td class="px-0.5 py-1.5 text-center">
            <button
                type="button"
                class=move || {
                    let (on, dirty) = state.get();
                    cell_class(on, dirty)
                }
                disabled=read_only
                aria-label=format!("{label} {month}")
                aria-pressed=move || state.get().0.to_string()
                on:click=on_click
            >
                {move || {
                    let (on, dirty) = state.get();
                    if on {
                        "X"
                    } else if dirty {
                        "–"
                    } else {
                        ""
                    }
                }}
            </button>
        </td>
    }
}

#[component]
fn PlanRow(item: AnnualItem, edits: RwSignal<Edits>, can_edit: bool) -> impl IntoView {
    let AnnualItem {
        id,
        code,
        name,
        group_name,
        frequency_label,
        frequency_months,
        has_plan,
        plan_version,
        months,
    } = item;

    let href = format!("/equipment/{code}");
    let name_title = name.clone();

    let cells = (1..=12i16)
        .map(|m| {
            view! {
                <MonthCell
                    id=id.clone()
                    code=code.clone()
                    version=plan_version
                    original=months.clone()
                    month=m
                    edits=edits
                    can_edit=can_edit
                />
            }
        })
        .collect_view();

    // Hàng đang có thay đổi chưa lưu?
    let edited = {
        let key = id.clone();
        Memo::new(move |_| edits.with(|e| e.contains_key(&key)))
    };
    // Cảnh báo khi số tháng không khớp tần suất (tính cả thay đổi chưa lưu)
    let warning = {
        let key = id.clone();
        let original = months.clone();
        let label = frequency_label.clone();
        Memo::new(move |_| {
            edits.with(|e| frequency_warning(&label, frequency_months, current_count(e, &key, &original)))
        })
    };

    view! {
        <tr class=move || {
            if edited.get() {
                "border-t border-white/5 bg-amber-400/[0.05]"
            } else {
                "border-t border-white/5 transition hover:bg-white/[0.03]"
            }
        }>
            <td class="sticky left-0 z-10 whitespace-nowrap bg-slate-900 px-3 py-2 font-mono text-xs">
                <a href=href class="text-cyan-300 hover:text-cyan-200">{code}</a>
            </td>
            <td class="max-w-[16rem] px-3 py-2">
                <div class="flex items-center gap-2">
                    <span class="truncate text-slate-100" title=name_title>{name}</span>
                    {move || {
                        warning.get().map(|text| view! {
                            <span
                                title=text
                                class="flex size-4 shrink-0 items-center justify-center rounded-full bg-amber-400/20 text-[10px] font-bold text-amber-300"
                            >
                                "!"
                            </span>
                        })
                    }}
                </div>
                {(!has_plan).then(|| view! {
                    <p class="mt-0.5 text-[11px] italic text-slate-500">
                        {move || if edited.get() { "Sẽ tạo kế hoạch mới" } else { "Chưa có kế hoạch" }}
                    </p>
                })}
            </td>
            <td class="whitespace-nowrap px-3 py-2">
                <span class="rounded-full bg-white/5 px-2.5 py-1 text-xs text-slate-300">{group_name}</span>
            </td>
            <td class="whitespace-nowrap px-3 py-2 text-xs text-slate-300">{frequency_label}</td>
            {cells}
        </tr>
    }
}

#[component]
pub fn AnnualGrid(
    data: AnnualRows,
    edits: RwSignal<Edits>,
    can_edit: bool,
    filter: RwSignal<AnnualFilter>,
) -> impl IntoView {
    let total_pages = data.total_pages();
    let page = data.page;
    let total = data.total;
    let (first, last) = data.range();
    let at_first = page <= 1;
    let at_last = page >= total_pages;
    let empty = data.items.is_empty();
    let summary = format!(
        "Năm {}: {} / {} thiết bị đã có kế hoạch",
        data.year,
        fmt_int(data.planned_devices),
        fmt_int(data.total_devices)
    );

    let month_headers = (1..=12)
        .map(|m| view! { <th class="px-0.5 py-3 text-center font-medium">{format!("T{m}")}</th> })
        .collect_view();
    let rows = data
        .items
        .into_iter()
        .map(|item| view! { <PlanRow item=item edits=edits can_edit=can_edit /> })
        .collect_view();

    view! {
        <p class="mb-3 text-sm text-slate-300">{summary}</p>
        <div class="overflow-hidden rounded-2xl border border-white/10 bg-slate-900/60">
            <div class="overflow-x-auto">
                <table class="w-full min-w-[68rem] text-sm">
                    <thead class="bg-white/[0.03] text-xs uppercase tracking-wide text-slate-400">
                        <tr>
                            <th class="sticky left-0 z-10 bg-slate-900 px-3 py-3 text-left font-medium">"ID"</th>
                            <th class="px-3 py-3 text-left font-medium">"Tên thiết bị"</th>
                            <th class="px-3 py-3 text-left font-medium">"Nhóm"</th>
                            <th class="px-3 py-3 text-left font-medium">"Tần suất"</th>
                            {month_headers}
                        </tr>
                    </thead>
                    <tbody>{rows}</tbody>
                </table>
            </div>

            {empty.then(|| view! {
                <div class="px-4 py-14 text-center">
                    <p class="text-sm text-slate-300">"Không có thiết bị nào phù hợp với bộ lọc."</p>
                </div>
            })}

            <div class="flex flex-wrap items-center justify-between gap-3 border-t border-white/10 px-4 py-3 text-xs text-slate-400">
                <p>{format!("Hiển thị {first}–{last} trên {total} thiết bị")}</p>
                <div class="flex items-center gap-2">
                    <button
                        type="button"
                        class="rounded-full border border-white/10 px-3 py-1.5 transition enabled:hover:bg-white/5 enabled:hover:text-white disabled:opacity-40"
                        disabled=at_first
                        on:click=move |_| filter.update(|f| f.page = (page - 1).max(1))
                    >
                        "Trước"
                    </button>
                    <span class="px-1">{format!("Trang {page} / {total_pages}")}</span>
                    <button
                        type="button"
                        class="rounded-full border border-white/10 px-3 py-1.5 transition enabled:hover:bg-white/5 enabled:hover:text-white disabled:opacity-40"
                        disabled=at_last
                        on:click=move |_| filter.update(|f| f.page = page + 1)
                    >
                        "Sau"
                    </button>
                </div>
            </div>
        </div>
    }
}