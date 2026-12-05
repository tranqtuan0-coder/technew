use leptos::prelude::*;

use crate::api::equipment::{EquipmentFilter, EquipmentRows};

/// Khung chờ khi đang tải dữ liệu.
#[component]
pub fn TableSkeleton() -> impl IntoView {
    let rows = (0..8)
        .map(|_| view! { <div class="h-11 animate-pulse rounded-lg bg-white/5"></div> })
        .collect_view();
    view! {
        <div class="space-y-2 rounded-2xl border border-white/10 bg-slate-900/60 p-4" aria-busy="true">
            {rows}
        </div>
    }
}

#[component]
pub fn ErrorNotice(
    message: String,
    #[prop(default = "Không tải được dữ liệu.")] title: &'static str,
) -> impl IntoView {
    view! {
        <div class="rounded-2xl border border-rose-400/30 bg-rose-400/10 p-5" role="alert">
            <p class="text-sm font-medium text-rose-200">{title}</p>
            <p class="mt-1 text-xs text-rose-200/80">{message}</p>
        </div>
    }
}
/// Tiêu đề cột bấm để sắp xếp; bấm lại để đảo chiều.
#[component]
fn SortHeader(
    label: &'static str,
    key: &'static str,
    filter: RwSignal<EquipmentFilter>,
) -> impl IntoView {
    let on_click = move |_| {
        filter.update(|f| {
            if f.sort == key {
                f.desc = !f.desc;
            } else {
                f.sort = key.to_string();
                f.desc = false;
            }
            f.page = 1;
        });
    };

    view! {
        <th class="px-4 py-3 text-left font-medium">
            <button type="button" class="inline-flex items-center gap-1.5 transition hover:text-white" on:click=on_click>
                {label}
                <span class="w-3 text-[10px] text-cyan-300">
                    {move || {
                        filter.with(|f| {
                            if f.sort != key {
                                ""
                            } else if f.desc {
                                "▼"
                            } else {
                                "▲"
                            }
                        })
                    }}
                </span>
            </button>
        </th>
    }
}

#[component]
pub fn EquipmentTable(data: EquipmentRows, filter: RwSignal<EquipmentFilter>) -> impl IntoView {
    let total_pages = data.total_pages();
    let page = data.page;
    // let total = data.total;
    // let (first, last) = data.range();
    let empty = data.items.is_empty();
    let at_first = page <= 1;
    let at_last = page >= total_pages;
    let rows = data
        .items
        .into_iter()
        .map(|item| {
            let href = format!("/equipment/{}", item.code);
            view! {
                <tr class="border-t border-white/5 transition hover:bg-white/[0.04]">
                    <td class="whitespace-nowrap px-4 py-3 font-mono text-xs">
                        <a href=href class="text-cyan-300 hover:text-cyan-200">{item.code}</a>
                    </td>
                    <td class="px-4 py-3 text-slate-100">{item.name}</td>
                    <td class="whitespace-nowrap px-4 py-3">
                        <span class="rounded-full bg-white/5 px-2.5 py-1 text-xs text-slate-300">{item.group_name}</span>
                    </td>
                    <td class="px-4 py-3 text-slate-300">
                        {item.location.unwrap_or_else(|| "—".to_string())}
                    </td>
                    <td class="whitespace-nowrap px-4 py-3 font-mono text-xs text-slate-400">
                        {item.model_code.unwrap_or_else(|| "—".to_string())}
                    </td>
                    <td class="whitespace-nowrap px-4 py-3 text-slate-300">{item.frequency_label}</td>
                </tr>
            }
        })
        .collect_view();

    view! {
        <div class="overflow-hidden rounded-2xl border border-white/10 bg-slate-900/60">
            <div class="overflow-x-auto">
                <table class="w-full min-w-[56rem] text-sm">
                    <thead class="bg-white/[0.03] text-xs uppercase tracking-wide text-slate-400">
                        <tr>
                            <SortHeader label="ID" key="code" filter=filter />
                            <SortHeader label="Tên thiết bị" key="name" filter=filter />
                            <SortHeader label="Nhóm" key="group" filter=filter />
                            <SortHeader label="Vị trí" key="location" filter=filter />
                            <th class="px-4 py-3 text-left font-medium">"Mã thiết bị"</th>
                            <SortHeader label="Tần suất" key="frequency" filter=filter />
                        </tr>
                    </thead>
                    <tbody>{rows}</tbody>
                </table>
            </div>

            {empty.then(|| view! {
                <div class="flex flex-col items-center gap-3 px-4 py-14 text-center">
                    <p class="text-sm text-slate-300">"Không có thiết bị nào phù hợp với bộ lọc."</p>
                    <button
                        type="button"
                        class="rounded-full bg-white px-4 py-1.5 text-xs font-medium text-slate-900 transition hover:bg-slate-200"
                        on:click=move |_| filter.set(EquipmentFilter::default())
                    >
                        "Xóa bộ lọc"
                    </button>
                </div>
            })}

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
    }
}