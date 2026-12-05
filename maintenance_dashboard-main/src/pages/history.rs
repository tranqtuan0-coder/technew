use std::collections::HashMap;

use leptos::prelude::*;

use crate::api::equipment::equipment_filter_options;
use crate::api::execution::{
    encode_bulk_items, list_assignees, list_executions, status_label, BulkItem, ExecutionFilter, ExecutionItem,
    ExecutionRows, STATUS_FILTERS,
};
use crate::components::equipment_table::{ErrorNotice, TableSkeleton};
use crate::components::execution_forms::{BulkExecutionModal, ExecutionEditModal};
use crate::components::execution_table::ExecutionTable;
use crate::components::form::FilterSelect;
use crate::components::icons::{Icon, IconKind};
use crate::components::page::PageHeader;
use crate::state::{AppState, UserContext};
use crate::api::export::executions_query;
use crate::components::export_links::ExportLinks;
fn chip_class(active: bool) -> &'static str {
    if active {
        "rounded-full bg-white px-3.5 py-1.5 text-xs font-medium text-slate-900 transition"
    } else {
        "rounded-full border border-white/10 px-3.5 py-1.5 text-xs text-slate-300 transition hover:bg-white/5 hover:text-white"
    }
}

/// Các nút lọc theo trạng thái, kèm số lượng.
#[component]
fn StatusChips(data: ExecutionRows, filter: RwSignal<ExecutionFilter>) -> impl IntoView {
    let counts: HashMap<String, i64> = data.counts.iter().map(|c| (c.status.clone(), c.count)).collect();
    let all: i64 = counts.values().sum();

    let all_chip = view! {
        <button
            type="button"
            class=move || chip_class(filter.with(|f| f.status.is_empty()))
            on:click=move |_| filter.update(|f| {
                f.status = String::new();
                f.page = 1;
            })
        >
            {format!("Tất cả ({all})")}
        </button>
    };

    let chips = STATUS_FILTERS
        .iter()
        .map(|&code| {
            let n = counts.get(code).copied().unwrap_or(0);
            view! {
                <button
                    type="button"
                    class=move || chip_class(filter.with(|f| f.status == code))
                    on:click=move |_| filter.update(|f| {
                        f.status = code.to_string();
                        f.page = 1;
                    })
                >
                    {format!("{} ({n})", status_label(code))}
                </button>
            }
        })
        .collect_view();

    view! { <div class="mb-4 flex flex-wrap gap-2">{all_chip}{chips}</div> }
}

#[component]
pub fn HistoryPage() -> impl IntoView {
    let state = expect_context::<AppState>();
    let user = expect_context::<UserContext>();

    // Chỉ để ẩn/hiện nút; server vẫn kiểm tra quyền thật ở mỗi thao tác ghi
    let can_edit = move || {
        user.0
            .get()
            .and_then(|r| r.ok())
            .flatten()
            .map(|u| u.can_edit())
            .unwrap_or(false)
    };

    let filter = RwSignal::new(ExecutionFilter::default());
    // Các lịch đang được chọn: mã lịch -> phiên bản kết quả lúc chọn. Giữ nguyên khi chuyển trang.
    let selected = RwSignal::new(HashMap::<String, i64>::new());
    let refresh = RwSignal::new(0u32);

    let rows = Resource::new(
        move || (state.year.get(), filter.get(), refresh.get()),
        |(year, f, _)| list_executions(year, f),
    );
    let assignees = Resource::new(
        move || can_edit(),
        |editor| async move {
            if editor {
                list_assignees().await
            } else {
                Ok(Vec::new())
            }
        },
    );
    let options = Resource::new(|| (), |_| equipment_filter_options());

    // Đổi năm hoặc bộ lọc thì bỏ chọn (tránh cập nhật nhầm những dòng không còn hiển thị)
    Effect::new(move |previous: Option<(i32, i32, String, String, String)>| {
        let key = (
            state.year.get(),
            filter.with(|f| f.month),
            filter.with(|f| f.status.clone()),
            filter.with(|f| f.group.clone()),
            filter.with(|f| f.search.clone()),
        );
        if let Some(prev) = &previous {
            if prev != &key {
                selected.set(HashMap::new());
            }
        }
        key
    });

    // ---- Tìm kiếm và lọc ----
    let draft = RwSignal::new(String::new());
    let on_search = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let text = draft.get();
        filter.update(|f| {
            f.search = text;
            f.page = 1;
        });
    };
    let groups = Signal::derive(move || {
        options.get().and_then(|r| r.ok()).map(|o| o.groups).unwrap_or_default()
    });
    let month_options = (0..=12)
        .map(|m| {
            let label = if m == 0 { "Cả năm".to_string() } else { format!("Tháng {m}") };
            view! {
                <option class="bg-slate-900" value=m.to_string() selected=move || filter.with(|f| f.month == m)>
                    {label}
                </option>
            }
        })
        .collect_view();
    let on_month_change = move |ev: leptos::ev::Event| {
        if let Ok(m) = event_target_value(&ev).parse::<i32>() {
            filter.update(|f| {
                f.month = m;
                f.page = 1;
            });
        }
    };

    // ---- Cập nhật từng lịch và hàng loạt ----
    let editing = RwSignal::new(None::<ExecutionItem>);
    let bulk_open = RwSignal::new(false);

    view! {
        <PageHeader
            title="Thực hiện bảo trì"
            description="Lịch tuần là kế hoạch. Kết quả thực hiện (hoàn thành, đang làm, hủy) được ghi nhận riêng ở đây."
        >
            <ExportLinks dataset="executions" query=Signal::derive(move || executions_query(state.year.get(), &filter.get())) />
        </PageHeader>
        <div class="space-y-3 rounded-2xl border border-white/10 bg-slate-900/60 p-4">
            <form class="flex gap-2" on:submit=on_search>
                <div class="relative flex-1">
                    <span class="pointer-events-none absolute left-3.5 top-1/2 -translate-y-1/2 text-slate-400">
                        <Icon kind=IconKind::Search class="size-4" />
                    </span>
                    <input
                        type="search"
                        placeholder="Tìm theo ID, tên hoặc vị trí..."
                        class="h-11 w-full rounded-xl border border-white/10 bg-slate-900/70 pl-10 pr-3 text-sm text-white placeholder:text-slate-500 focus:border-cyan-400 focus:outline-none focus:ring-2 focus:ring-cyan-400/30"
                        prop:value=move || draft.get()
                        on:input=move |ev| draft.set(event_target_value(&ev))
                    />
                </div>
                <button
                    type="submit"
                    class="h-11 rounded-xl bg-cyan-400 px-5 text-sm font-semibold text-slate-950 transition hover:bg-cyan-300"
                >
                    "Tìm"
                </button>
            </form>
            <div class="grid grid-cols-1 gap-3 sm:grid-cols-3">
                <label class="block">
                    <span class="mb-1 block text-[11px] font-medium uppercase tracking-wide text-slate-400">"Tháng"</span>
                    <select
                        class="h-10 w-full rounded-xl border border-white/10 bg-slate-900/70 px-3 text-sm text-slate-100 focus:border-cyan-400 focus:outline-none focus:ring-2 focus:ring-cyan-400/30"
                        on:change=on_month_change
                    >
                        {month_options}
                    </select>
                </label>
                <FilterSelect
                    label="Nhóm thiết bị"
                    all_label="Tất cả nhóm"
                    value=Signal::derive(move || filter.with(|f| f.group.clone()))
                    options=groups
                    on_change=Callback::new(move |v: String| {
                        filter.update(|f| {
                            f.group = v;
                            f.page = 1;
                        })
                    })
                />
                <div class="flex items-end">
                    <button
                        type="button"
                        class="h-10 w-full rounded-xl border border-white/10 text-sm text-slate-300 transition hover:bg-white/5 hover:text-white"
                        on:click=move |_| {
                            draft.set(String::new());
                            filter.set(ExecutionFilter::default());
                        }
                    >
                        "Xóa bộ lọc"
                    </button>
                </div>
            </div>
        </div>

        <div class="mt-4">
            <Transition fallback=|| view! { <TableSkeleton /> }>
                {move || {
                    rows.get().map(|result| match result {
                        Ok(data) => {
                            let chips_data = data.clone();
                            let on_edit = Callback::new(move |item: ExecutionItem| editing.set(Some(item)));
                            view! {
                                <StatusChips data=chips_data filter=filter />
                                <ExecutionTable
                                    data=data
                                    filter=filter
                                    selected=selected
                                    can_edit=can_edit()
                                    on_edit=on_edit
                                />
                            }
                            .into_any()
                        }
                        Err(e) => view! {
                            <ErrorNotice title="Không tải được danh sách thực hiện." message=e.to_string() />
                        }
                        .into_any(),
                    })
                }}
            </Transition>
        </div>

        // Thanh cập nhật hàng loạt: chỉ hiện khi có lịch được chọn
        {move || {
            let count = selected.with(|s| s.len());
            (can_edit() && count > 0).then(|| view! {
                <div class="fixed inset-x-4 bottom-24 z-50 mx-auto flex max-w-2xl flex-wrap items-center justify-between gap-3 rounded-2xl border border-cyan-400/30 bg-slate-900/95 px-5 py-3 shadow-2xl backdrop-blur-xl">
                    <p class="text-sm text-cyan-100">{format!("Đã chọn {count} lịch")}</p>
                    <div class="flex gap-2">
                        <button
                            type="button"
                            class="h-9 rounded-xl border border-white/10 px-4 text-sm text-slate-300 transition hover:bg-white/5 hover:text-white"
                            on:click=move |_| selected.set(HashMap::new())
                        >
                            "Bỏ chọn"
                        </button>
                        <button
                            type="button"
                            class="h-9 rounded-xl bg-cyan-400 px-4 text-sm font-semibold text-slate-950 transition hover:bg-cyan-300"
                            on:click=move |_| bulk_open.set(true)
                        >
                            "Cập nhật kết quả"
                        </button>
                    </div>
                </div>
            })
        }}

        {move || {
            editing.get().map(|item| {
                let people = assignees.get_untracked().and_then(|r| r.ok()).unwrap_or_default();
                let today = rows.get_untracked().and_then(|r| r.ok()).map(|d| d.today).unwrap_or_default();
                view! {
                    <ExecutionEditModal
                        item=item
                        today=today
                        assignees=people
                        on_close=Callback::new(move |_| editing.set(None))
                        on_saved=Callback::new(move |_| {
                            editing.set(None);
                            refresh.update(|n| *n += 1);
                        })
                    />
                }
            })
        }}

        {move || {
            bulk_open.get().then(|| {
                let list: Vec<BulkItem> = selected.with_untracked(|s| {
                    let mut v: Vec<BulkItem> = s
                        .iter()
                        .map(|(id, version)| BulkItem { schedule_id: id.clone(), version: *version })
                        .collect();
                    v.sort_by(|a, b| a.schedule_id.cmp(&b.schedule_id));
                    v
                });
                let count = list.len();
                let encoded = encode_bulk_items(&list);
                let people = assignees.get_untracked().and_then(|r| r.ok()).unwrap_or_default();
                let today = rows.get_untracked().and_then(|r| r.ok()).map(|d| d.today).unwrap_or_default();
                view! {
                    <BulkExecutionModal
                        count=count
                        items=encoded
                        today=today
                        assignees=people
                        on_close=Callback::new(move |_| bulk_open.set(false))
                        on_saved=Callback::new(move |_| {
                            bulk_open.set(false);
                            selected.set(HashMap::new());
                            refresh.update(|n| *n += 1);
                        })
                    />
                }
            })
        }}
    }
}