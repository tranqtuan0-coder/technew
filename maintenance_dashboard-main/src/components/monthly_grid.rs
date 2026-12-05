use leptos::prelude::*;

use super::annual_grid::MonthCell;
use super::format::fmt_int;
use crate::api::annual::Edits;
use crate::api::monthly::{CalendarData, CalendarWeek, MonthlyFilter, MonthlyGrid, MonthlyRow};

const WEEKDAYS: [&str; 7] = ["T2", "T3", "T4", "T5", "T6", "T7", "CN"];

#[component]
fn MonthlyRowView(
    row: MonthlyRow,
    week_nums: Vec<i16>,
    edits: RwSignal<Edits>,
    can_edit: bool,
) -> impl IntoView {
    let MonthlyRow { id, code, name, group_name, weeks } = row;
    let href = format!("/equipment/{code}");
    let name_title = name.clone();

    let cells = week_nums
        .into_iter()
        .map(|w| {
            view! {
                <MonthCell
                    id=id.clone()
                    code=code.clone()
                    version=0
                    original=weeks.clone()
                    month=w
                    edits=edits
                    can_edit=can_edit
                    label="Tuần"
                />
            }
        })
        .collect_view();

    // Hàng đang có thay đổi chưa lưu?
    let edited = {
        let key = id.clone();
        Memo::new(move |_| edits.with(|e| e.contains_key(&key)))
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
            <td class="max-w-[18rem] px-3 py-2">
                <span class="block truncate text-slate-100" title=name_title>{name}</span>
            </td>
            <td class="whitespace-nowrap px-3 py-2">
                <span class="rounded-full bg-white/5 px-2.5 py-1 text-xs text-slate-300">{group_name}</span>
            </td>
            {cells}
        </tr>
    }
}

#[component]
pub fn MonthlyGridTable(
    data: MonthlyGrid,
    edits: RwSignal<Edits>,
    can_edit: bool,
    filter: RwSignal<MonthlyFilter>,
) -> impl IntoView {
    let total_pages = data.total_pages();
    let MonthlyGrid {
        year,
        month,
        weeks,
        items,
        total,
        page,
        page_size,
        entries_total,
        devices_scheduled,
    } = data;

    let first = if items.is_empty() { 0 } else { (page - 1) * page_size + 1 };
    let last = if items.is_empty() { 0 } else { first + items.len() as i64 - 1 };
    let at_first = page <= 1;
    let at_last = page >= total_pages;
    let empty = items.is_empty();
    let scope_all = filter.with_untracked(|f| f.scope_all);

    let summary = format!(
        "Tháng {month}/{year}: {} lịch tuần của {} thiết bị",
        fmt_int(entries_total),
        fmt_int(devices_scheduled)
    );

    let week_nums: Vec<i16> = weeks.iter().map(|w| w.week).collect();
    let headers = weeks
        .iter()
        .map(|w| {
            view! {
                <th class="min-w-[5.5rem] px-1 py-2 text-center font-medium">
                    <div>{format!("Tuần {}", w.week)}</div>
                    <div class="text-[10px] font-normal normal-case tracking-normal text-slate-500">
                        {w.range.clone()}
                    </div>
                </th>
            }
        })
        .collect_view();
    let rows = items
        .into_iter()
        .map(|row| {
            view! { <MonthlyRowView row=row week_nums=week_nums.clone() edits=edits can_edit=can_edit /> }
        })
        .collect_view();

    view! {
        <p class="mb-3 text-sm text-slate-300">{summary}</p>
        <div class="overflow-hidden rounded-2xl border border-white/10 bg-slate-900/60">
            <div class="overflow-x-auto">
                <table class="w-full min-w-[44rem] text-sm">
                    <thead class="bg-white/[0.03] text-xs uppercase tracking-wide text-slate-400">
                        <tr>
                            <th class="sticky left-0 z-10 bg-slate-900 px-3 py-3 text-left font-medium">"ID"</th>
                            <th class="px-3 py-3 text-left font-medium">"Tên thiết bị"</th>
                            <th class="px-3 py-3 text-left font-medium">"Nhóm"</th>
                            {headers}
                        </tr>
                    </thead>
                    <tbody>{rows}</tbody>
                </table>
            </div>

            {empty.then(|| view! {
                <div class="px-4 py-14 text-center">
                    <p class="text-sm text-slate-300">
                        {if scope_all {
                            "Không có thiết bị nào phù hợp với bộ lọc."
                        } else {
                            "Không có thiết bị nào có lịch trong tháng này (hoặc không khớp bộ lọc)."
                        }}
                    </p>
                    {(!scope_all).then(|| view! {
                        <p class="mt-1 text-xs text-slate-500">
                            "Muốn thêm lịch cho thiết bị khác: chọn \"Tất cả thiết bị\" ở bộ lọc rồi tìm thiết bị cần thêm."
                        </p>
                    })}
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

/// Chế độ "Lịch": mỗi tuần một thẻ, liệt kê thiết bị có lịch trong tuần đó (chỉ xem).
#[component]
pub fn CalendarBoard(data: CalendarData) -> impl IntoView {
    let CalendarData { year, month, weeks, truncated } = data;

    let cards = weeks
        .into_iter()
        .map(|cw| {
            let CalendarWeek { week, entries } = cw;
            let count = entries.len();

            let strip = week
                .days
                .iter()
                .zip(WEEKDAYS.iter())
                .map(|(d, weekday)| {
                    let class = if d.in_month {
                        "flex size-7 items-center justify-center rounded-md bg-white/10 text-xs text-white"
                    } else {
                        "flex size-7 items-center justify-center rounded-md text-xs text-slate-600"
                    };
                    view! {
                        <div class="flex flex-col items-center gap-0.5">
                            <span class="text-[9px] text-slate-500">{*weekday}</span>
                            <span class=class>{d.day}</span>
                        </div>
                    }
                })
                .collect_view();

            let body = if entries.is_empty() {
                view! { <p class="py-6 text-center text-sm text-slate-500">"Không có lịch"</p> }.into_any()
            } else {
                let chips = entries
                    .into_iter()
                    .map(|e| {
                        let href = format!("/equipment/{}", e.code);
                        let title = format!("{} · {}", e.name, e.group_name);
                        view! {
                            <a
                                href=href
                                title=title
                                class="flex min-w-0 items-center gap-2 rounded-lg bg-white/5 px-2.5 py-1.5 text-xs transition hover:bg-white/10"
                            >
                                <span class="shrink-0 font-mono text-cyan-300">{e.code}</span>
                                <span class="truncate text-slate-300">{e.name}</span>
                            </a>
                        }
                    })
                    .collect_view();
                view! { <div class="grid grid-cols-1 gap-2 sm:grid-cols-2 xl:grid-cols-3">{chips}</div> }.into_any()
            };

            view! {
                <div class="rounded-2xl border border-white/10 bg-slate-900/60 p-5">
                    <div class="mb-4 flex flex-wrap items-center justify-between gap-3">
                        <div>
                            <p class="text-base font-semibold text-white">{format!("Tuần {}", week.week)}</p>
                            <p class="text-xs text-slate-400">{week.range.clone()}</p>
                        </div>
                        <div class="flex items-center gap-3">
                            <div class="flex gap-1">{strip}</div>
                            <span class="rounded-full bg-cyan-400/15 px-2.5 py-1 text-xs font-medium text-cyan-300">
                                {format!("{count} thiết bị")}
                            </span>
                        </div>
                    </div>
                    {body}
                </div>
            }
        })
        .collect_view();

    view! {
        <div class="space-y-4" aria-label=format!("Lịch tháng {month}/{year}")>{cards}</div>
        {truncated.then(|| view! {
            <p class="mt-3 text-xs text-amber-300">
                "Có nhiều lịch hơn mức hiển thị được. Hãy dùng ô tìm kiếm hoặc bộ lọc nhóm để thu hẹp."
            </p>
        })}
    }
}