use leptos::prelude::*;

use super::equipment_table::{ErrorNotice, TableSkeleton};
use super::icons::{Icon, IconKind};
use crate::api::settings::{
    action_badge_class, action_label, entity_label, list_audit_actors, list_audit_log, list_export_log, AuditFilter,
    AuditItem, AuditPage, AUDIT_ACTIONS, AUDIT_ENTITIES,list_login_log,
};

const SELECT_CLASS: &str = "h-10 w-full rounded-xl border border-white/10 bg-slate-900/70 px-3 text-sm text-slate-100 focus:border-cyan-400 focus:outline-none focus:ring-2 focus:ring-cyan-400/30";
const LABEL_CLASS: &str = "mb-1 block text-[11px] font-medium uppercase tracking-wide text-slate-400";

#[component]
fn AuditRow(item: AuditItem) -> impl IntoView {
    let AuditItem { time, who, entity, action, summary, before, after } = item;
    let badge_class = action_badge_class(&action);
    let badge_text = action_label(&action);
    let entity_text = entity_label(&entity);
    let has_details = !before.is_empty() || !after.is_empty();

    let details = has_details.then(|| {
        let before_text = if before.is_empty() { "—".to_string() } else { before };
        let after_text = if after.is_empty() { "—".to_string() } else { after };
        view! {
            <details class="mt-1">
                <summary class="cursor-pointer text-[11px] text-cyan-300 hover:text-cyan-200">"Xem chi tiết"</summary>
                <div class="mt-2 grid gap-2 sm:grid-cols-2">
                    <div>
                        <p class="mb-1 text-[11px] text-slate-500">"Trước"</p>
                        <pre class="whitespace-pre-wrap break-all rounded-lg bg-slate-950/60 p-2 text-[11px] text-slate-300">{before_text}</pre>
                    </div>
                    <div>
                        <p class="mb-1 text-[11px] text-slate-500">"Sau"</p>
                        <pre class="whitespace-pre-wrap break-all rounded-lg bg-slate-950/60 p-2 text-[11px] text-slate-300">{after_text}</pre>
                    </div>
                </div>
            </details>
        }
    });

    view! {
        <tr class="border-t border-white/5 align-top">
            <td class="whitespace-nowrap px-3 py-3 text-xs text-slate-400">{time}</td>
            <td class="whitespace-nowrap px-3 py-3 text-xs text-slate-200">{who}</td>
            <td class="whitespace-nowrap px-3 py-3 text-xs text-slate-300">{entity_text}</td>
            <td class="px-3 py-3"><span class=badge_class>{badge_text}</span></td>
            <td class="px-3 py-3">
                <p class="text-sm text-slate-100">{summary}</p>
                {details}
            </td>
        </tr>
    }
}

#[component]
fn AuditTable(data: AuditPage, filter: RwSignal<AuditFilter>) -> impl IntoView {
    let total_pages = data.total_pages();
    let AuditPage { items, total, page, page_size } = data;
    let empty = items.is_empty();
    let first = if empty { 0 } else { (page - 1) * page_size + 1 };
    let last = if empty { 0 } else { first + items.len() as i64 - 1 };
    let at_first = page <= 1;
    let at_last = page >= total_pages;

    let rows = items.into_iter().map(|item| view! { <AuditRow item=item /> }).collect_view();

    view! {
        <div class="overflow-hidden rounded-2xl border border-white/10 bg-slate-900/60">
            <div class="overflow-x-auto">
                <table class="w-full min-w-[52rem] text-sm">
                    <thead class="bg-white/[0.03] text-xs uppercase tracking-wide text-slate-400">
                        <tr>
                            <th class="px-3 py-3 text-left font-medium">"Thời gian"</th>
                            <th class="px-3 py-3 text-left font-medium">"Người thực hiện"</th>
                            <th class="px-3 py-3 text-left font-medium">"Đối tượng"</th>
                            <th class="px-3 py-3 text-left font-medium">"Hành động"</th>
                            <th class="px-3 py-3 text-left font-medium">"Nội dung"</th>
                        </tr>
                    </thead>
                    <tbody>{rows}</tbody>
                </table>
            </div>
            {empty.then(|| view! {
                <div class="px-4 py-14 text-center">
                    <p class="text-sm text-slate-300">"Không có bản ghi nào phù hợp với bộ lọc."</p>
                </div>
            })}
            <div class="flex flex-wrap items-center justify-between gap-3 border-t border-white/10 px-4 py-3 text-xs text-slate-400">
                <p>{format!("Hiển thị {first}–{last} trên {total} bản ghi")}</p>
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

/// Nhật ký thay đổi dữ liệu: ai, lúc nào, làm gì, trước và sau.
#[component]
pub fn AuditPanel() -> impl IntoView {
    let filter = RwSignal::new(AuditFilter::default());
    let actors = Resource::new(|| (), |_| list_audit_actors());
    let page = Resource::new(move || filter.get(), |f| list_audit_log(f));
    let draft = RwSignal::new(String::new());

    let on_search = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let text = draft.get();
        filter.update(|f| {
            f.search = text;
            f.page = 1;
        });
    };

    let actor_options = move || {
        actors
            .get()
            .and_then(|r| r.ok())
            .unwrap_or_default()
            .into_iter()
            .map(|a| {
                let value = a.id.clone();
                let current = a.id.clone();
                view! {
                    <option class="bg-slate-900" value=value selected=move || filter.with(|f| f.user_id == current)>
                        {a.label}
                    </option>
                }
            })
            .collect_view()
    };
    let entity_options = AUDIT_ENTITIES
        .iter()
        .map(|&e| {
            view! {
                <option class="bg-slate-900" value=e selected=move || filter.with(|f| f.entity == e)>
                    {entity_label(e)}
                </option>
            }
        })
        .collect_view();
    let action_options = AUDIT_ACTIONS
        .iter()
        .map(|&a| {
            view! {
                <option class="bg-slate-900" value=a selected=move || filter.with(|f| f.action == a)>
                    {action_label(a)}
                </option>
            }
        })
        .collect_view();

    view! {
        <div class="space-y-3 rounded-2xl border border-white/10 bg-slate-900/60 p-4">
            <form class="flex gap-2" on:submit=on_search>
                <div class="relative flex-1">
                    <span class="pointer-events-none absolute left-3.5 top-1/2 -translate-y-1/2 text-slate-400">
                        <Icon kind=IconKind::Search class="size-4" />
                    </span>
                    <input
                        type="search"
                        placeholder="Tìm trong nội dung (ví dụ mã thiết bị, tên đăng nhập)..."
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
            <div class="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3">
                <label class="block">
                    <span class=LABEL_CLASS>"Người thực hiện"</span>
                    <select
                        class=SELECT_CLASS
                        on:change=move |ev| filter.update(|f| {
                            f.user_id = event_target_value(&ev);
                            f.page = 1;
                        })
                    >
                        <option class="bg-slate-900" value="">"Tất cả"</option>
                        <option class="bg-slate-900" value="SYSTEM" selected=move || filter.with(|f| f.user_id == "SYSTEM")>
                            "Hệ thống / dòng lệnh"
                        </option>
                        {actor_options}
                    </select>
                </label>
                <label class="block">
                    <span class=LABEL_CLASS>"Đối tượng"</span>
                    <select
                        class=SELECT_CLASS
                        on:change=move |ev| filter.update(|f| {
                            f.entity = event_target_value(&ev);
                            f.page = 1;
                        })
                    >
                        <option class="bg-slate-900" value="">"Tất cả"</option>
                        {entity_options}
                    </select>
                </label>
                <label class="block">
                    <span class=LABEL_CLASS>"Hành động"</span>
                    <select
                        class=SELECT_CLASS
                        on:change=move |ev| filter.update(|f| {
                            f.action = event_target_value(&ev);
                            f.page = 1;
                        })
                    >
                        <option class="bg-slate-900" value="">"Tất cả"</option>
                        {action_options}
                    </select>
                </label>
                <label class="block">
                    <span class=LABEL_CLASS>"Từ ngày"</span>
                    <input
                        type="date"
                        class=SELECT_CLASS
                        prop:value=move || filter.with(|f| f.from.clone())
                        on:change=move |ev| filter.update(|f| {
                            f.from = event_target_value(&ev);
                            f.page = 1;
                        })
                    />
                </label>
                <label class="block">
                    <span class=LABEL_CLASS>"Đến ngày"</span>
                    <input
                        type="date"
                        class=SELECT_CLASS
                        prop:value=move || filter.with(|f| f.to.clone())
                        on:change=move |ev| filter.update(|f| {
                            f.to = event_target_value(&ev);
                            f.page = 1;
                        })
                    />
                </label>
                <div class="flex items-end">
                    <button
                        type="button"
                        class="h-10 w-full rounded-xl border border-white/10 text-sm text-slate-300 transition hover:bg-white/5 hover:text-white"
                        on:click=move |_| {
                            draft.set(String::new());
                            filter.set(AuditFilter::default());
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
                    page.get().map(|result| match result {
                        Ok(data) => view! { <AuditTable data=data filter=filter /> }.into_any(),
                        Err(e) => view! {
                            <ErrorNotice title="Không tải được nhật ký." message=e.to_string() />
                        }
                        .into_any(),
                    })
                }}
            </Transition>
        </div>
    }
}

/// Nhật ký tải dữ liệu: ai tải bộ dữ liệu nào, lúc nào, với bộ lọc nào.
#[component]
pub fn ExportLogPanel() -> impl IntoView {
    let logs = Resource::new(|| (), |_| list_export_log());

    view! {
        <Transition fallback=|| view! { <TableSkeleton /> }>
            {move || {
                logs.get().map(|result| match result {
                    Ok(items) => {
                        if items.is_empty() {
                            return view! {
                                <div class="rounded-2xl border border-dashed border-white/15 bg-white/[0.02] p-10 text-center">
                                    <p class="text-sm text-slate-300">"Chưa có lần tải dữ liệu nào được ghi lại."</p>
                                </div>
                            }
                            .into_any();
                        }
                        let rows = items
                            .into_iter()
                            .map(|i| {
                                view! {
                                    <tr class="border-t border-white/5">
                                        <td class="whitespace-nowrap px-3 py-3 text-xs text-slate-400">{i.time}</td>
                                        <td class="whitespace-nowrap px-3 py-3 text-xs text-slate-200">{i.who}</td>
                                        <td class="whitespace-nowrap px-3 py-3 text-xs text-slate-300">{i.dataset}</td>
                                        <td class="px-3 py-3 text-xs text-slate-300">{i.format}</td>
                                        <td class="px-3 py-3 text-right text-xs text-slate-300">{i.rows}</td>
                                        <td class="px-3 py-3 text-xs text-slate-400">{i.detail}</td>
                                    </tr>
                                }
                            })
                            .collect_view();
                        view! {
                            <div class="overflow-hidden rounded-2xl border border-white/10 bg-slate-900/60">
                                <div class="overflow-x-auto">
                                    <table class="w-full min-w-[44rem] text-sm">
                                        <thead class="bg-white/[0.03] text-xs uppercase tracking-wide text-slate-400">
                                            <tr>
                                                <th class="px-3 py-3 text-left font-medium">"Thời gian"</th>
                                                <th class="px-3 py-3 text-left font-medium">"Người tải"</th>
                                                <th class="px-3 py-3 text-left font-medium">"Bộ dữ liệu"</th>
                                                <th class="px-3 py-3 text-left font-medium">"Định dạng"</th>
                                                <th class="px-3 py-3 text-right font-medium">"Số dòng"</th>
                                                <th class="px-3 py-3 text-left font-medium">"Bộ lọc"</th>
                                            </tr>
                                        </thead>
                                        <tbody>{rows}</tbody>
                                    </table>
                                </div>
                                <p class="border-t border-white/10 px-4 py-3 text-xs text-slate-500">
                                    "Hiển thị 100 lần tải gần nhất. Bản ghi được lưu vĩnh viễn trong cơ sở dữ liệu và không thể sửa hay xóa."
                                </p>
                            </div>
                        }
                        .into_any()
                    }
                    Err(e) => view! {
                        <ErrorNotice title="Không tải được nhật ký tải dữ liệu." message=e.to_string() />
                    }
                    .into_any(),
                })
            }}
        </Transition>
    }
}

/// Nhật ký đăng nhập: lần thành công, lần sai, từ địa chỉ IP nào.
#[component]
pub fn LoginLogPanel() -> impl IntoView {
    let logs = Resource::new(|| (), |_| list_login_log());

    view! {
        <Transition fallback=|| view! { <TableSkeleton /> }>
            {move || {
                logs.get().map(|result| match result {
                    Ok(items) => {
                        if items.is_empty() {
                            return view! {
                                <div class="rounded-2xl border border-dashed border-white/15 bg-white/[0.02] p-10 text-center">
                                    <p class="text-sm text-slate-300">"Chưa có lần đăng nhập nào được ghi lại."</p>
                                </div>
                            }
                            .into_any();
                        }
                        let rows = items
                            .into_iter()
                            .map(|i| {
                                let result_class = if i.success {
                                    "inline-flex items-center whitespace-nowrap rounded-full bg-emerald-400/15 px-2.5 py-1 text-xs font-medium text-emerald-300"
                                } else {
                                    "inline-flex items-center whitespace-nowrap rounded-full bg-rose-400/15 px-2.5 py-1 text-xs font-medium text-rose-300"
                                };
                                let result_text = if i.success { "Thành công" } else { "Sai mật khẩu" };
                                let account = if i.account.is_empty() {
                                    "(tên không tồn tại)".to_string()
                                } else {
                                    i.account.clone()
                                };
                                view! {
                                    <tr class="border-t border-white/5">
                                        <td class="whitespace-nowrap px-3 py-3 text-xs text-slate-400">{i.time}</td>
                                        <td class="whitespace-nowrap px-3 py-3 font-mono text-xs text-slate-200">{account}</td>
                                        <td class="whitespace-nowrap px-3 py-3 text-xs text-slate-300">{i.full_name}</td>
                                        <td class="whitespace-nowrap px-3 py-3 font-mono text-xs text-slate-400">{i.ip}</td>
                                        <td class="px-3 py-3"><span class=result_class>{result_text}</span></td>
                                    </tr>
                                }
                            })
                            .collect_view();
                        view! {
                            <div class="overflow-hidden rounded-2xl border border-white/10 bg-slate-900/60">
                                <div class="overflow-x-auto">
                                    <table class="w-full min-w-[40rem] text-sm">
                                        <thead class="bg-white/[0.03] text-xs uppercase tracking-wide text-slate-400">
                                            <tr>
                                                <th class="px-3 py-3 text-left font-medium">"Thời gian"</th>
                                                <th class="px-3 py-3 text-left font-medium">"Tài khoản"</th>
                                                <th class="px-3 py-3 text-left font-medium">"Họ tên"</th>
                                                <th class="px-3 py-3 text-left font-medium">"Địa chỉ IP"</th>
                                                <th class="px-3 py-3 text-left font-medium">"Kết quả"</th>
                                            </tr>
                                        </thead>
                                        <tbody>{rows}</tbody>
                                    </table>
                                </div>
                                <p class="border-t border-white/10 px-4 py-3 text-xs text-slate-500">
                                    "Hiển thị 100 lần gần nhất, lưu 60 ngày. Tên không tồn tại không được hiển thị vì có thể là mật khẩu bị gõ nhầm vào ô tên. Một tài khoản sai 5 lần liên tiếp bị khóa 15 phút; một địa chỉ IP sai 30 lần bị chặn 15 phút."
                                </p>
                            </div>
                        }
                        .into_any()
                    }
                    Err(e) => view! {
                        <ErrorNotice title="Không tải được nhật ký đăng nhập." message=e.to_string() />
                    }
                    .into_any(),
                })
            }}
        </Transition>
    }
}