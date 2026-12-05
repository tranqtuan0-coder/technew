use leptos::prelude::*;

use crate::api::annual::{
    change_counts, copy_annual_plan, describe_edit, encode_changes, list_annual_plan, preview_copy_plan,
    save_annual_plan, to_changes, AnnualFilter, DeviceEdit, Edits,
};
use crate::api::equipment::equipment_filter_options;
use crate::components::annual_grid::AnnualGrid;
use crate::components::equipment_table::{ErrorNotice, TableSkeleton};
use crate::components::form::FilterSelect;
use crate::components::icons::{Icon, IconKind};
use crate::components::modal::Modal;
use crate::components::page::PageHeader;
use crate::components::toast::Toasts;
use crate::state::{AppState, UserContext};
use crate::api::export::annual_query;
use crate::components::export_links::ExportLinks;
const MISSING_OPTION: &str = "Chưa có kế hoạch năm này";

#[component]
pub fn AnnualPage() -> impl IntoView {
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

    let filter = RwSignal::new(AnnualFilter::default());
    // Thay đổi chưa lưu: giữ nguyên khi chuyển trang hoặc đổi bộ lọc
    let edits = RwSignal::new(Edits::new());
    let refresh = RwSignal::new(0u32);
    let rows = Resource::new(
        move || (state.year.get(), filter.get(), refresh.get()),
        |(year, f, _)| list_annual_plan(year, f),
    );
    let options = Resource::new(|| (), |_| equipment_filter_options());

    // Đổi năm: bỏ các thay đổi chưa lưu (chúng thuộc về năm cũ) và về trang đầu
    Effect::new(move |previous: Option<i32>| {
        let year = state.year.get();
        if let Some(prev) = previous {
            if prev != year {
                filter.update(|f| f.page = 1);
                if !edits.with_untracked(|e| e.is_empty()) {
                    edits.set(Edits::new());
                    toasts.push(false, "Đã bỏ các thay đổi chưa lưu vì bạn đổi sang năm khác.");
                }
            }
        }
        year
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
    let missing_options = Signal::derive(move || vec![MISSING_OPTION.to_string()]);

    // ---- Lưu ----
    let confirm_open = RwSignal::new(false);
    let save_error = RwSignal::new(None::<String>);
    let save_action = Action::new(move |encoded: &String| {
        let encoded = encoded.clone();
        let year = state.year.get_untracked();
        async move { save_annual_plan(year, encoded).await }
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

    // ---- Sao chép từ năm trước ----
    let copy_open = RwSignal::new(false);

    view! {
        <PageHeader
            title="Kế hoạch bảo trì năm"
            description="Bấm vào ô tháng để bật hoặc tắt. Thay đổi chỉ được ghi khi bạn bấm Lưu."
        >
        <ExportLinks dataset="annual" query=Signal::derive(move || annual_query(state.year.get(), &filter.get())) />
            {move || {
                can_edit().then(|| view! {
                    <button
                        type="button"
                        class="inline-flex h-9 items-center gap-2 rounded-full border border-white/10 px-4 text-xs font-medium text-slate-200 transition hover:bg-white/5"
                        on:click=move |_| {
                            if edits.with_untracked(|e| !e.is_empty()) {
                                toasts.push(false, "Hãy lưu hoặc hủy các thay đổi hiện tại trước khi tạo kế hoạch từ năm trước.");
                            } else {
                                copy_open.set(true);
                            }
                        }
                    >
                        <Icon kind=IconKind::CalendarYear class="size-4" />
                        {move || format!("Tạo từ năm {}", state.year.get() - 1)}
                    </button>
                })
            }}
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
                    label="Trạng thái kế hoạch"
                    all_label="Tất cả thiết bị"
                    value=Signal::derive(move || {
                        if filter.with(|f| f.missing_only) { MISSING_OPTION.to_string() } else { String::new() }
                    })
                    options=missing_options
                    on_change=Callback::new(move |v: String| {
                        filter.update(|f| {
                            f.missing_only = !v.is_empty();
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
                            filter.set(AnnualFilter::default());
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
                        Ok(data) => view! {
                            <AnnualGrid data=data edits=edits can_edit=can_edit() filter=filter />
                        }
                        .into_any(),
                        Err(e) => view! {
                            <ErrorNotice title="Không tải được kế hoạch năm." message=e.to_string() />
                        }
                        .into_any(),
                    })
                }}
            </Transition>
        </div>

        // Thanh lưu: chỉ hiện khi có thay đổi chưa lưu
        {move || {
            let (devices, added, removed) = edits.with(change_counts);
            (devices > 0).then(|| view! {
                <div class="fixed inset-x-4 bottom-24 z-50 mx-auto flex max-w-2xl flex-wrap items-center justify-between gap-3 rounded-2xl border border-amber-400/30 bg-slate-900/95 px-5 py-3 shadow-2xl backdrop-blur-xl">
                    <p class="text-sm text-amber-100">
                        {format!("{devices} thiết bị có thay đổi chưa lưu · thêm {added}, bỏ {removed} lượt bảo trì")}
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
                let mut lines: Vec<String> = edits.with(|e| {
                    let mut list: Vec<&DeviceEdit> = e.values().collect();
                    list.sort_by(|a, b| a.code.cmp(&b.code));
                    list.into_iter().map(describe_edit).collect()
                });
                let hidden = lines.len().saturating_sub(10);
                lines.truncate(10);
                let items = lines
                    .into_iter()
                    .map(|l| view! { <li class="py-1.5 font-mono text-xs text-slate-300">{l}</li> })
                    .collect_view();

                view! {
                    <Modal title=format!("Lưu kế hoạch năm {year}?") on_close=Callback::new(move |_| confirm_open.set(false))>
                        <p class="text-sm text-slate-300">
                            {format!("Sẽ lưu thay đổi của {devices} thiết bị: thêm {added} và bỏ {removed} lượt bảo trì.")}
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
                                    let encoded = edits.with_untracked(|e| encode_changes(&to_changes(e)));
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
            copy_open.get().then(|| {
                let year = state.year.get_untracked();
                view! {
                    <CopyPlanModal
                        year=year
                        on_close=Callback::new(move |_| copy_open.set(false))
                        on_done=Callback::new(move |_| {
                            copy_open.set(false);
                            refresh.update(|n| *n += 1);
                        })
                    />
                }
            })
        }}
    }
}

/// Hộp thoại sao chép kế hoạch từ năm trước: xem trước số lượng rồi mới xác nhận.
#[component]
fn CopyPlanModal(year: i32, on_close: Callback<()>, on_done: Callback<()>) -> impl IntoView {
    let toasts = expect_context::<Toasts>();
    let from = year - 1;
    let preview = Resource::new(|| (), move |_| preview_copy_plan(from, year));
    let error = RwSignal::new(None::<String>);

    let action = Action::new(move |_: &()| async move { copy_annual_plan(from, year).await });
    let pending = action.pending();

    Effect::new(move |_| match action.value().get() {
        Some(Ok(r)) if r.ok => {
            toasts.push(true, r.message.clone());
            on_done.run(());
        }
        Some(Ok(r)) => error.set(Some(r.message)),
        Some(Err(_)) => error.set(Some("Không kết nối được máy chủ. Vui lòng thử lại.".to_string())),
        None => {}
    });

    view! {
        <Modal title=format!("Tạo kế hoạch năm {year} từ năm {from}") on_close=on_close>
            <Suspense fallback=|| view! { <p class="text-sm text-slate-400">"Đang tính..."</p> }>
                {move || {
                    preview.get().map(|result| match result {
                        Err(e) => view! {
                            <p class="text-sm text-rose-300">{format!("Không xem trước được: {e}")}</p>
                        }
                        .into_any(),
                        Ok(p) => {
                            let can_copy = p.will_copy_devices > 0;
                            view! {
                                <div class="space-y-2 text-sm text-slate-300">
                                    <p>{format!("Năm {} có kế hoạch cho {} thiết bị.", p.from_year, p.source_plans)}</p>
                                    <p class="text-white">
                                        {format!(
                                            "Sẽ tạo kế hoạch năm {} cho {} thiết bị ({} lượt bảo trì).",
                                            p.to_year, p.will_copy_devices, p.will_copy_marks
                                        )}
                                    </p>
                                    <p class="text-slate-400">
                                        {format!(
                                            "{} thiết bị đã có kế hoạch năm {} sẽ được giữ nguyên, không bị ghi đè.",
                                            p.already_in_target, p.to_year
                                        )}
                                    </p>
                                    {(!can_copy).then(|| view! {
                                        <p class="text-amber-300">"Không có gì để sao chép."</p>
                                    })}
                                </div>
                                <p
                                    class="mt-4 rounded-xl border border-rose-400/30 bg-rose-400/10 px-3.5 py-2.5 text-sm text-rose-200"
                                    class:hidden=move || error.get().is_none()
                                    role="alert"
                                >
                                    {move || error.get()}
                                </p>
                                <div class="mt-6 flex justify-end gap-2">
                                    <button
                                        type="button"
                                        class="h-10 rounded-xl border border-white/10 px-4 text-sm text-slate-300 transition hover:bg-white/5 hover:text-white"
                                        on:click=move |_| on_close.run(())
                                    >
                                        "Hủy"
                                    </button>
                                    <button
                                        type="button"
                                        class="h-10 rounded-xl bg-cyan-400 px-5 text-sm font-semibold text-slate-950 transition hover:bg-cyan-300 disabled:cursor-not-allowed disabled:opacity-60"
                                        disabled=move || pending.get() || !can_copy
                                        on:click=move |_| { action.dispatch(()); }
                                    >
                                        {move || if pending.get() { "Đang tạo..." } else { "Tạo kế hoạch" }}
                                    </button>
                                </div>
                            }
                            .into_any()
                        }
                    })
                }}
            </Suspense>
        </Modal>
    }
}