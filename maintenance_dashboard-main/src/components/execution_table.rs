use std::collections::HashMap;

use leptos::prelude::*;

use crate::api::execution::{status_badge_class, status_label, ExecutionFilter, ExecutionItem, ExecutionRows};

#[component]
fn ExecutionRowView(
    item: ExecutionItem,
    selected: RwSignal<HashMap<String, i64>>,
    can_edit: bool,
    on_edit: Callback<ExecutionItem>,
) -> impl IntoView {
    let for_edit = item.clone();
    let href = format!("/equipment/{}", item.code);

    // let is_selected = {
    //     let id = item.schedule_id.clone();
    //     move || selected.with(|s| s.contains_key(&id))
    // };
    // let is_selected_for_row = is_selected.clone();
    let toggle = {
        let id = item.schedule_id.clone();
        let version = item.version;
        move |_| {
            selected.update(|s| {
                if s.remove(&id).is_none() {
                    s.insert(id.clone(), version);
                }
            })
        }
    };

    let badge_class = status_badge_class(&item.status);
    let badge_text = status_label(&item.status);
    let actual = if item.actual_label.is_empty() { "—".to_string() } else { item.actual_label.clone() };
    let assignee = if item.assignee_name.is_empty() { "—".to_string() } else { item.assignee_name.clone() };
    let note_title = item.note.clone();
    let note = if item.note.is_empty() { "—".to_string() } else { item.note.clone() };
    let is_selected = {
        let id = item.schedule_id.clone();
        Memo::new(move |_| selected.with(|s| s.contains_key(&id)))
    };
    view! {
        <tr class=move || {
            if is_selected() {
                "border-t border-white/5 bg-cyan-400/[0.06]"
            } else {
                "border-t border-white/5 transition hover:bg-white/[0.03]"
            }
        }>
            {can_edit.then(|| view! {
                <td class="w-10 px-3 py-2">
                    <input
                        type="checkbox"
                        class="size-4 accent-cyan-400"
                        aria-label="Chọn lịch này"
                        prop:checked=move || is_selected.get()
                        on:change=toggle
                    />
                </td>
            })}
            <td class="whitespace-nowrap px-3 py-2 font-mono text-xs">
                <a href=href class="text-cyan-300 hover:text-cyan-200">{item.code.clone()}</a>
            </td>
            <td class="max-w-[16rem] px-3 py-2">
                <span class="block truncate text-slate-100" title=item.name.clone()>{item.name.clone()}</span>
            </td>
            <td class="whitespace-nowrap px-3 py-2">
                <p class="text-sm text-slate-200">{item.week_label.clone()}</p>
                <p class="text-[11px] text-slate-500">{format!("{} · Hạn {}", item.week_range, item.due_label)}</p>
            </td>
            <td class="whitespace-nowrap px-3 py-2"><span class=badge_class>{badge_text}</span></td>
            <td class="whitespace-nowrap px-3 py-2 text-xs text-slate-300">{actual}</td>
            <td class="whitespace-nowrap px-3 py-2 text-xs text-slate-300">{assignee}</td>
            <td class="max-w-[14rem] px-3 py-2">
                <span class="block truncate text-xs text-slate-400" title=note_title>{note}</span>
            </td>
            {can_edit.then(|| view! {
                <td class="whitespace-nowrap px-3 py-2 text-right">
                    <button
                        type="button"
                        class="rounded-full border border-white/10 px-3 py-1.5 text-xs text-slate-200 transition hover:bg-white/10 hover:text-white"
                        on:click=move |_| on_edit.run(for_edit.clone())
                    >
                        "Cập nhật"
                    </button>
                </td>
            })}
        </tr>
    }
}

#[component]
pub fn ExecutionTable(
    data: ExecutionRows,
    filter: RwSignal<ExecutionFilter>,
    selected: RwSignal<HashMap<String, i64>>,
    can_edit: bool,
    on_edit: Callback<ExecutionItem>,
) -> impl IntoView {
    let total_pages = data.total_pages();
    let ExecutionRows { items, total, page, page_size, .. } = data;

    let empty = items.is_empty();
    let first = if empty { 0 } else { (page - 1) * page_size + 1 };
    let last = if empty { 0 } else { first + items.len() as i64 - 1 };
    let at_first = page <= 1;
    let at_last = page >= total_pages;

    // Ô chọn tất cả: áp dụng cho các dòng đang hiển thị trên trang này
    let page_rows: Vec<(String, i64)> = items.iter().map(|i| (i.schedule_id.clone(), i.version)).collect();
    let all_ids = page_rows.clone();
    let all_on_page = move || {
        !all_ids.is_empty() && selected.with(|s| all_ids.iter().all(|(id, _)| s.contains_key(id)))
    };
    let toggle_all = {
        let all_on_page = all_on_page.clone();
        move |_| {
            let everything = all_on_page();
            selected.update(|s| {
                for (id, version) in &page_rows {
                    if everything {
                        s.remove(id);
                    } else {
                        s.insert(id.clone(), *version);
                    }
                }
            })
        }
    };

    let rows = items
        .into_iter()
        .map(|item| view! { <ExecutionRowView item=item selected=selected can_edit=can_edit on_edit=on_edit /> })
        .collect_view();

    view! {
        <div class="overflow-hidden rounded-2xl border border-white/10 bg-slate-900/60">
            <div class="overflow-x-auto">
                <table class="w-full min-w-[60rem] text-sm">
                    <thead class="bg-white/[0.03] text-xs uppercase tracking-wide text-slate-400">
                        <tr>
                            {can_edit.then(|| view! {
                                <th class="w-10 px-3 py-3 text-left">
                                    <input
                                        type="checkbox"
                                        class="size-4 accent-cyan-400"
                                        aria-label="Chọn tất cả các dòng trên trang này"
                                        prop:checked=move || all_on_page()
                                        on:change=toggle_all
                                    />
                                </th>
                            })}
                            <th class="px-3 py-3 text-left font-medium">"ID"</th>
                            <th class="px-3 py-3 text-left font-medium">"Tên thiết bị"</th>
                            <th class="px-3 py-3 text-left font-medium">"Lịch tuần"</th>
                            <th class="px-3 py-3 text-left font-medium">"Trạng thái"</th>
                            <th class="px-3 py-3 text-left font-medium">"Ngày thực tế"</th>
                            <th class="px-3 py-3 text-left font-medium">"Phụ trách"</th>
                            <th class="px-3 py-3 text-left font-medium">"Ghi chú"</th>
                            {can_edit.then(|| view! { <th class="px-3 py-3"></th> })}
                        </tr>
                    </thead>
                    <tbody>{rows}</tbody>
                </table>
            </div>

            {empty.then(|| view! {
                <div class="px-4 py-14 text-center">
                    <p class="text-sm text-slate-300">"Không có lịch tuần nào phù hợp."</p>
                    <p class="mt-1 text-xs text-slate-500">
                        "Lịch tuần được tạo ở trang Lịch tháng, hoặc nhập từ file CSV. Hãy chọn đúng năm ở thanh trên."
                    </p>
                </div>
            })}

            <div class="flex flex-wrap items-center justify-between gap-3 border-t border-white/10 px-4 py-3 text-xs text-slate-400">
                <p>{format!("Hiển thị {first}–{last} trên {total} lịch")}</p>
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