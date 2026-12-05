use leptos::prelude::*;

use crate::api::annual::{change_counts, DeviceEdit, Edits};
use crate::api::equipment::equipment_filter_options;
use crate::api::monthly::{
    current_month, describe_week_edit, encode_week_changes, list_monthly_grid, month_calendar, reconcile_month,
    save_monthly_schedule, to_week_changes, DeviceRef, MonthlyFilter,
};
use crate::components::equipment_table::{ErrorNotice, TableSkeleton};
use crate::components::form::FilterSelect;
use crate::components::icons::{Icon, IconKind};
use crate::components::modal::Modal;
use crate::components::monthly_grid::{CalendarBoard, MonthlyGridTable};
use crate::components::page::PageHeader;
use crate::components::segmented::Segmented;
use crate::components::toast::Toasts;
use crate::state::{AppState, UserContext, YEARS};
use crate::api::export::monthly_query;
use crate::components::export_links::ExportLinks;
static MODES: &[&str] = &["Bảng", "Lịch"];
const ALL_OPTION: &str = "Tất cả thiết bị";

#[component]
pub fn MonthlyPage() -> impl IntoView {
    let state = expect_context::<AppState>();
    let user = expect_context::<UserContext>();
    let toasts = expect_context::<Toasts>();

    // Chỉ để ẩn/hiện nút; server vẫn kiểm tra quyền thật ở mỗi thao tác ghi
    let can_edit = move || {
        user.0
            .get()
            .and_then(|r| r.ok())
            .flatten()
            .map(|u| u.can_edit())
            .unwrap_or(false)
    };

    // Tháng: người dùng đã chọn, hoặc tháng hiện tại (giờ Việt Nam) do server cho biết
    let today = Resource::new(|| (), |_| current_month());
    let month_sel = RwSignal::new(None::<i32>);
    let shown_month = move || month_sel.get().or_else(|| today.get().and_then(|r| r.ok()));

    let filter = RwSignal::new(MonthlyFilter::default());
    // Thay đổi chưa lưu (ở đây các "tháng" của Edits chính là số tuần)
    let edits = RwSignal::new(Edits::new());
    let refresh = RwSignal::new(0u32);
    let mode = RwSignal::new(0usize);
    let options = Resource::new(|| (), |_| equipment_filter_options());

    // Đổi năm hoặc tháng: bỏ các thay đổi chưa lưu (chúng thuộc về tháng cũ) và về trang đầu
    Effect::new(move |previous: Option<(i32, i32)>| {
        let key = (state.year.get(), shown_month().unwrap_or(0));
        if let Some(prev) = previous {
            if prev != key && prev.1 != 0 {
                filter.update(|f| f.page = 1);
                if !edits.with_untracked(|e| e.is_empty()) {
                    edits.set(Edits::new());
                    toasts.push(false, "Đã bỏ các thay đổi chưa lưu vì bạn đổi sang tháng khác.");
                }
            }
        }
        key
    });

    // ---- Chuyển tháng (ranh giới theo danh sách năm của ứng dụng) ----
    let min_year = YEARS[0];
    let max_year = YEARS[YEARS.len() - 1];
    let go = move |delta: i32| {
        let Some(m) = shown_month() else { return };
        let total = state.year.get_untracked() * 12 + (m - 1) + delta;
        let (year, month) = (total.div_euclid(12), total.rem_euclid(12) + 1);
        if year < min_year || year > max_year {
            return;
        }
        state.year.set(year);
        month_sel.set(Some(month));
    };
    let at_start = move || {
        shown_month()
            .map(|m| state.year.get() == min_year && m == 1)
            .unwrap_or(true)
    };
    let at_end = move || {
        shown_month()
            .map(|m| state.year.get() == max_year && m == 12)
            .unwrap_or(true)
    };
    let month_label = move || match shown_month() {
        Some(m) => format!("Tháng {m}/{}", state.year.get()),
        None => "…".to_string(),
    };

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
    let scope_options = Signal::derive(move || vec![ALL_OPTION.to_string()]);

    // ---- Lưu ----
    let confirm_open = RwSignal::new(false);
    let save_error = RwSignal::new(None::<String>);
    let save_action = Action::new(move |encoded: &String| {
        let encoded = encoded.clone();
        let year = state.year.get_untracked();
        let month = shown_month().unwrap_or(0);
        async move { save_monthly_schedule(year, month, encoded).await }
    });
    let saving = save_action.pending();

    Effect::new(move |_| match save_action.value().get() {
        Some(Ok(r)) if r.ok => {
            toasts.push(true, r.message.clone());
            confirm_open.set(false);
            edits.set(Edits::new());
            refresh.update(|n| *n += 1);
        }
        Some(Ok(r)) => save_error.set(Some(r.message)),
        Some(Err(_)) => save_error.set(Some("Không kết nối được máy chủ. Vui lòng thử lại.".to_string())),
        None => {}
    });

    // ---- Đối soát ----
    let recon_open = RwSignal::new(false);

    view! {
        <PageHeader
            title="Lịch bảo trì tháng"
            description="Tuần theo chuẩn ISO 8601: bắt đầu từ thứ Hai, tính vào tháng chứa ngày thứ Năm của tuần đó."
        >
            <div class="inline-flex items-center gap-1 rounded-full border border-white/10 bg-slate-900/60 p-1">
                <button
                    type="button"
                    aria-label="Tháng trước"
                    class="flex size-8 items-center justify-center rounded-full text-slate-300 transition enabled:hover:bg-white/10 enabled:hover:text-white disabled:opacity-30"
                    disabled=move || at_start()
                    on:click=move |_| go(-1)
                >
                    <Icon kind=IconKind::ChevronRight class="size-4 rotate-180" />
                </button>
                <span class="min-w-28 px-2 text-center text-xs font-medium text-white">{move || month_label()}</span>
                <button
                    type="button"
                    aria-label="Tháng sau"
                    class="flex size-8 items-center justify-center rounded-full text-slate-300 transition enabled:hover:bg-white/10 enabled:hover:text-white disabled:opacity-30"
                    disabled=move || at_end()
                    on:click=move |_| go(1)
                >
                    <Icon kind=IconKind::ChevronRight class="size-4" />
                </button>
            </div>
            <Segmented options=MODES selected=mode />
            <button
                type="button"
                class="inline-flex h-9 items-center gap-2 rounded-full border border-white/10 px-4 text-xs font-medium text-slate-200 transition hover:bg-white/5"
                on:click=move |_| {
                    if shown_month().is_some() {
                        recon_open.set(true);
                    }
                }
            >
                <Icon kind=IconKind::Check class="size-4" />
                            <ExportLinks
                dataset="monthly"
                query=Signal::derive(move || {
                    monthly_query(state.year.get(), shown_month().unwrap_or(1), &filter.get())
                })
            />
                "Đối soát"
            </button>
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
                <FilterSelect
                    label="Phạm vi"
                    all_label="Chỉ thiết bị có lịch tháng này"
                    value=Signal::derive(move || {
                        if filter.with(|f| f.scope_all) { ALL_OPTION.to_string() } else { String::new() }
                    })
                    options=scope_options
                    on_change=Callback::new(move |v: String| {
                        filter.update(|f| {
                            f.scope_all = !v.is_empty();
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
                            filter.set(MonthlyFilter::default());
                        }
                    >
                        "Xóa bộ lọc"
                    </button>
                </div>
            </div>
            <p class="text-xs text-slate-500">
                "Muốn thêm lịch cho thiết bị khác: chọn \"Tất cả thiết bị\" ở ô Phạm vi, tìm thiết bị rồi bấm vào ô tuần."
            </p>
        </div>

        <div class="mt-4">
            {move || match shown_month() {
                None => view! { <TableSkeleton /> }.into_any(),
                Some(month) => {
                    let year = state.year.get();
                    if mode.get() == 0 {
                        view! {
                            <TableView year=year month=month filter=filter edits=edits refresh=refresh can_edit=can_edit() />
                        }
                        .into_any()
                    } else {
                        view! { <CalendarView year=year month=month filter=filter refresh=refresh /> }.into_any()
                    }
                }
            }}
        </div>

        // Thanh lưu: chỉ hiện khi có thay đổi chưa lưu
        {move || {
            let (devices, added, removed) = edits.with(change_counts);
            (devices > 0).then(|| view! {
                <div class="fixed inset-x-4 bottom-24 z-50 mx-auto flex max-w-2xl flex-wrap items-center justify-between gap-3 rounded-2xl border border-amber-400/30 bg-slate-900/95 px-5 py-3 shadow-2xl backdrop-blur-xl">
                    <p class="text-sm text-amber-100">
                        {format!("{devices} thiết bị có thay đổi chưa lưu · thêm {added}, bỏ {removed} lịch tuần")}
                    </p>
                    <div class="flex gap-2">
                        <button
                            type="button"
                            class="h-9 rounded-xl border border-white/10 px-4 text-sm text-slate-300 transition hover:bg-white/5 hover:text-white"
                            on:click=move |_| edits.set(Edits::new())
                        >
                            "Hủy thay đổi"
                        </button>
                        <button
                            type="button"
                            class="h-9 rounded-xl bg-amber-400 px-4 text-sm font-semibold text-slate-950 transition hover:bg-amber-300"
                            on:click=move |_| {
                                save_error.set(None);
                                confirm_open.set(true);
                            }
                        >
                            "Lưu thay đổi"
                        </button>
                    </div>
                </div>
            })
        }}

        // Hộp thoại xác nhận trước khi ghi
        {move || {
            confirm_open.get().then(|| {
                let (devices, added, removed) = edits.with(change_counts);
                let year = state.year.get_untracked();
                let month = shown_month().unwrap_or(0);
                let mut lines: Vec<String> = edits.with(|e| {
                    let mut list: Vec<&DeviceEdit> = e.values().collect();
                    list.sort_by(|a, b| a.code.cmp(&b.code));
                    list.into_iter().map(describe_week_edit).collect()
                });
                let hidden = lines.len().saturating_sub(10);
                lines.truncate(10);
                let items = lines
                    .into_iter()
                    .map(|l| view! { <li class="py-1.5 font-mono text-xs text-slate-300">{l}</li> })
                    .collect_view();

                view! {
                    <Modal
                        title=format!("Lưu lịch tuần tháng {month}/{year}?")
                        on_close=Callback::new(move |_| confirm_open.set(false))
                    >
                        <p class="text-sm text-slate-300">
                            {format!("Sẽ lưu thay đổi của {devices} thiết bị: thêm {added} và bỏ {removed} lịch tuần.")}
                        </p>
                        <ul class="mt-3 max-h-56 divide-y divide-white/5 overflow-y-auto rounded-xl border border-white/10 bg-white/[0.02] px-3">
                            {items}
                        </ul>
                        {(hidden > 0).then(|| view! {
                            <p class="mt-2 text-xs text-slate-500">{format!("… và {hidden} thiết bị khác")}</p>
                        })}
                        <p
                            class="mt-4 rounded-xl border border-rose-400/30 bg-rose-400/10 px-3.5 py-2.5 text-sm text-rose-200"
                            class:hidden=move || save_error.get().is_none()
                            role="alert"
                        >
                            {move || save_error.get()}
                        </p>
                        <div class="mt-6 flex justify-end gap-2">
                            <button
                                type="button"
                                class="h-10 rounded-xl border border-white/10 px-4 text-sm text-slate-300 transition hover:bg-white/5 hover:text-white"
                                on:click=move |_| confirm_open.set(false)
                            >
                                "Quay lại"
                            </button>
                            <button
                                type="button"
                                class="h-10 rounded-xl bg-cyan-400 px-5 text-sm font-semibold text-slate-950 transition hover:bg-cyan-300 disabled:cursor-not-allowed disabled:opacity-60"
                                disabled=move || saving.get()
                                on:click=move |_| {
                                    let encoded = edits.with_untracked(|e| encode_week_changes(&to_week_changes(e)));
                                    save_action.dispatch(encoded);
                                }
                            >
                                {move || if saving.get() { "Đang lưu..." } else { "Xác nhận lưu" }}
                            </button>
                        </div>
                    </Modal>
                }
            })
        }}

        {move || {
            recon_open.get().then(|| {
                let year = state.year.get_untracked();
                let month = shown_month().unwrap_or(1);
                view! {
                    <ReconcileModal year=year month=month on_close=Callback::new(move |_| recon_open.set(false)) />
                }
            })
        }}
    }
}

/// Chế độ Bảng: chỉ dựng khi được chọn, nên chỉ chế độ đang xem mới gọi server.
#[component]
fn TableView(
    year: i32,
    month: i32,
    filter: RwSignal<MonthlyFilter>,
    edits: RwSignal<Edits>,
    refresh: RwSignal<u32>,
    can_edit: bool,
) -> impl IntoView {
    let grid = Resource::new(
        move || (filter.get(), refresh.get()),
        move |(f, _)| list_monthly_grid(year, month, f),
    );

    view! {
        <Transition fallback=|| view! { <TableSkeleton /> }>
            {move || {
                grid.get().map(|result| match result {
                    Ok(data) => view! {
                        <MonthlyGridTable data=data edits=edits can_edit=can_edit filter=filter />
                    }
                    .into_any(),
                    Err(e) => view! {
                        <ErrorNotice title="Không tải được lịch tháng." message=e.to_string() />
                    }
                    .into_any(),
                })
            }}
        </Transition>
    }
}

/// Chế độ Lịch (chỉ xem): chỉ phụ thuộc vào ô tìm kiếm và nhóm, không phụ thuộc phân trang.
#[component]
fn CalendarView(
    year: i32,
    month: i32,
    filter: RwSignal<MonthlyFilter>,
    refresh: RwSignal<u32>,
) -> impl IntoView {
    let calendar = Resource::new(
        move || (filter.with(|f| (f.search.clone(), f.group.clone())), refresh.get()),
        move |((search, group), _)| month_calendar(year, month, search, group),
    );

    view! {
        <Transition fallback=|| view! { <TableSkeleton /> }>
            {move || {
                calendar.get().map(|result| match result {
                    Ok(data) => view! { <CalendarBoard data=data /> }.into_any(),
                    Err(e) => view! {
                        <ErrorNotice title="Không tải được lịch tháng." message=e.to_string() />
                    }
                    .into_any(),
                })
            }}
        </Transition>
    }
}

#[component]
fn DeviceList(title: &'static str, total: i64, list: Vec<DeviceRef>) -> impl IntoView {
    let shown = list.len() as i64;
    let more = total - shown;
    let rows = list
        .into_iter()
        .map(|d| {
            view! {
                <li class="flex gap-3 py-1.5 text-xs">
                    <span class="w-20 shrink-0 font-mono text-cyan-300">{d.code}</span>
                    <span class="truncate text-slate-300">{d.name}</span>
                </li>
            }
        })
        .collect_view();

    view! {
        <div>
            <p class="mb-1.5 text-sm font-medium text-white">{format!("{title} ({total})")}</p>
            {if total == 0 {
                view! { <p class="text-xs text-emerald-300">"Không có thiết bị nào."</p> }.into_any()
            } else {
                view! {
                    <ul class="max-h-40 divide-y divide-white/5 overflow-y-auto rounded-xl border border-white/10 bg-white/[0.02] px-3">
                        {rows}
                    </ul>
                }
                .into_any()
            }}
            {(more > 0).then(|| view! {
                <p class="mt-1 text-xs text-slate-500">{format!("… và {more} thiết bị khác")}</p>
            })}
        </div>
    }
}

/// Đối soát kế hoạch năm với lịch tuần của tháng đang xem. Chỉ báo chênh lệch, không sửa dữ liệu.
#[component]
fn ReconcileModal(year: i32, month: i32, on_close: Callback<()>) -> impl IntoView {
    let result = Resource::new(|| (), move |_| reconcile_month(year, month));

    view! {
        <Modal title=format!("Đối soát tháng {month}/{year}") on_close=on_close>
            <Suspense fallback=|| view! { <p class="text-sm text-slate-400">"Đang đối soát..."</p> }>
                {move || {
                    result.get().map(|outcome| match outcome {
                        Err(e) => view! {
                            <p class="text-sm text-rose-300">{format!("Không đối soát được: {e}")}</p>
                        }
                        .into_any(),
                        Ok(r) => {
                            if !r.annual_exists {
                                view! {
                                    <p class="text-sm text-amber-300">
                                        {format!("Năm {year} chưa có kế hoạch năm nên chưa có gì để đối chiếu.")}
                                    </p>
                                }
                                .into_any()
                            } else if r.weekly_in_month == 0 {
                                view! {
                                    <div class="space-y-2 text-sm text-slate-300">
                                        <p>"Tháng này chưa có lịch tuần nào, nên chưa có gì để đối chiếu."</p>
                                        <p>{format!(
                                            "Kế hoạch năm có {} thiết bị cần bảo trì trong tháng {month}.",
                                            r.annual_in_month
                                        )}</p>
                                    </div>
                                }
                                .into_any()
                            } else {
                                let matched = r.annual_in_month - r.missing_in_weekly;
                                view! {
                                    <div class="space-y-4">
                                        <div class="grid grid-cols-3 gap-2 text-center">
                                            <div class="rounded-xl bg-white/5 p-3">
                                                <p class="text-lg font-semibold text-white">{r.annual_in_month}</p>
                                                <p class="text-[11px] text-slate-400">"theo kế hoạch năm"</p>
                                            </div>
                                            <div class="rounded-xl bg-white/5 p-3">
                                                <p class="text-lg font-semibold text-white">{r.weekly_in_month}</p>
                                                <p class="text-[11px] text-slate-400">"theo lịch tuần"</p>
                                            </div>
                                            <div class="rounded-xl bg-emerald-400/10 p-3">
                                                <p class="text-lg font-semibold text-emerald-300">{matched}</p>
                                                <p class="text-[11px] text-slate-400">"khớp nhau"</p>
                                            </div>
                                        </div>
                                        <DeviceList
                                            title="Có trong kế hoạch năm nhưng chưa có lịch tuần"
                                            total=r.missing_in_weekly
                                            list=r.missing_list
                                        />
                                        <DeviceList
                                            title="Có lịch tuần nhưng kế hoạch năm không có"
                                            total=r.extra_in_weekly
                                            list=r.extra_list
                                        />
                                        <p class="text-xs text-slate-500">
                                            "Đối soát chỉ báo chênh lệch, không tự sửa dữ liệu. Hai nguồn có thể khác nhau có chủ đích."
                                        </p>
                                    </div>
                                }
                                .into_any()
                            }
                        }
                    })
                }}
            </Suspense>
        </Modal>
    }
}