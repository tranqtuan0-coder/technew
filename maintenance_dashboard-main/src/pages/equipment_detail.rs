use leptos::prelude::*;
use leptos_router::hooks::{use_navigate, use_params_map};

use crate::api::equipment::{
    equipment_filter_options, get_equipment_detail, hide_equipment, source_label, EquipmentDetail,
    EquipmentInput, FilterOptions,
};
use crate::components::cards::ChartCard;
use crate::components::equipment_form::{EquipmentFormModal, FormMode};
use crate::components::equipment_table::{ErrorNotice, TableSkeleton};
use crate::components::icons::{Icon, IconKind};
use crate::components::modal::Modal;
use crate::components::toast::Toasts;
use crate::state::UserContext;

fn action_label(action: &str) -> &'static str {
    match action {
        "CREATE" => "Thêm",
        "UPDATE" => "Sửa",
        "DELETE" => "Ẩn",
        "IMPORT" => "Nhập",
        _ => "Khác",
    }
}

#[component]
fn InfoRow(label: &'static str, value: String) -> impl IntoView {
    view! {
        <div class="flex items-start justify-between gap-4 py-2.5">
            <dt class="text-xs text-slate-400">{label}</dt>
            <dd class="text-right text-sm text-slate-100">{value}</dd>
        </div>
    }
}

#[component]
pub fn EquipmentDetailPage() -> impl IntoView {
    // Tham số :id trong đường dẫn chính là mã thiết bị
    let params = use_params_map();
    let code = move || params.with(|p| p.get("id").unwrap_or_default());
    let user = expect_context::<UserContext>();

    let can_edit = move || {
        user.0
            .get()
            .and_then(|r| r.ok())
            .flatten()
            .map(|u| u.can_edit())
            .unwrap_or(false)
    };

    // Tăng số này để tải lại dữ liệu (sau khi sửa)
    let refresh = RwSignal::new(0u32);
    let detail = Resource::new(
        move || (code(), refresh.get()),
        |(code, _)| get_equipment_detail(code),
    );
    let options = Resource::new(|| (), |_| equipment_filter_options());

    view! {
        <Transition fallback=|| view! { <TableSkeleton /> }>
            {move || {
                detail.get().map(|result| match result {
                    Ok(Some(d)) => view! {
                        <DetailBody detail=d can_edit=can_edit() options=options refresh=refresh />
                    }
                    .into_any(),
                    Ok(None) => view! {
                        <div class="rounded-2xl border border-dashed border-white/15 bg-white/[0.02] p-10 text-center">
                            <p class="text-sm font-medium text-slate-200">"Không tìm thấy thiết bị"</p>
                            <p class="mt-1 text-sm text-slate-400">"Mã thiết bị không tồn tại, hoặc thiết bị đã bị ẩn."</p>
                            <a
                                href="/equipment"
                                class="mt-5 inline-flex h-9 items-center rounded-full bg-cyan-400 px-4 text-xs font-semibold text-slate-950 hover:bg-cyan-300"
                            >
                                "Về danh sách thiết bị"
                            </a>
                        </div>
                    }
                    .into_any(),
                    Err(e) => view! {
                        <ErrorNotice title="Không tải được thiết bị." message=e.to_string() />
                    }
                    .into_any(),
                })
            }}
        </Transition>
    }
}

#[component]
fn DetailBody(
    detail: EquipmentDetail,
    can_edit: bool,
    options: Resource<Result<FilterOptions, ServerFnError>>,
    refresh: RwSignal<u32>,
) -> impl IntoView {
    let toasts = expect_context::<Toasts>();
    let navigate = use_navigate();

    let EquipmentDetail {
        id,
        version,
        code,
        name,
        group_name,
        location,
        model_code,
        type_label,
        frequency_label,
        plans,
        weeks,
        history,
    } = detail;

    // ---- Sửa ----
    let edit_open = RwSignal::new(false);
    let edit_id = id.clone();
    let edit_initial = EquipmentInput {
        code: code.clone(),
        name: name.clone(),
        group: group_name.clone(),
        location: location.clone().unwrap_or_default(),
        model_code: model_code.clone().unwrap_or_default(),
        frequency_label: frequency_label.clone(),
    };

    // ---- Ẩn ----
    let hide_open = RwSignal::new(false);
    let hide_error = RwSignal::new(None::<String>);
    let left = RwSignal::new(false);
    let hide_action = Action::new(move |_: &()| {
        let id = id.clone();
        async move { hide_equipment(id, version).await }
    });
    let hide_pending = hide_action.pending();

    Effect::new(move |_| match hide_action.value().get() {
        Some(Ok(r)) if r.ok => {
            toasts.push(true, r.message.clone());
            hide_open.set(false);
            left.set(true);
        }
        Some(Ok(r)) => hide_error.set(Some(r.message)),
        Some(Err(_)) => hide_error.set(Some("Không kết nối được máy chủ. Vui lòng thử lại.".to_string())),
        None => {}
    });
    // Ẩn xong thì quay về danh sách
    Effect::new(move |_| {
        if left.get() {
            navigate("/equipment", Default::default());
        }
    });

    // ---- Kế hoạch năm ----
    let plans_view = if plans.is_empty() {
        view! { <p class="py-6 text-center text-sm text-slate-500">"Chưa có kế hoạch năm nào cho thiết bị này."</p> }
            .into_any()
    } else {
        let blocks = plans
            .into_iter()
            .map(|plan| {
                let chips = (1..=12i16)
                    .map(|m| {
                        let class = if plan.months.contains(&m) {
                            "flex h-9 items-center justify-center rounded-lg bg-cyan-400 text-xs font-semibold text-slate-950"
                        } else {
                            "flex h-9 items-center justify-center rounded-lg bg-white/5 text-xs text-slate-500"
                        };
                        view! { <span class=class>{format!("T{m}")}</span> }
                    })
                    .collect_view();
                let title = format!("Năm {}", plan.year);
                let meta = format!("{} · {} lượt bảo trì", source_label(&plan.source), plan.months.len());
                view! {
                    <div class="py-4 first:pt-0 last:pb-0">
                        <div class="mb-3 flex items-baseline justify-between gap-3">
                            <p class="text-sm font-semibold text-white">{title}</p>
                            <p class="text-xs text-slate-500">{meta}</p>
                        </div>
                        <div class="grid grid-cols-6 gap-2 sm:grid-cols-12">{chips}</div>
                    </div>
                }
            })
            .collect_view();
        view! { <div class="divide-y divide-white/5">{blocks}</div> }.into_any()
    };

    // ---- Lịch tuần ----
    let weeks_view = if weeks.is_empty() {
        view! { <p class="py-6 text-center text-sm text-slate-500">"Chưa có lịch tuần nào cho thiết bị này."</p> }
            .into_any()
    } else {
        let rows = weeks
            .into_iter()
            .map(|w| {
                let meta = match &w.form {
                    Some(form) => format!("{} · {form}", source_label(&w.source)),
                    None => source_label(&w.source).to_string(),
                };
                view! {
                    <li class="flex items-center justify-between gap-3 py-3">
                        <span class="text-sm text-slate-100">{w.label}</span>
                        <span class="text-xs text-slate-500">{meta}</span>
                    </li>
                }
            })
            .collect_view();
        view! { <ul class="divide-y divide-white/5">{rows}</ul> }.into_any()
    };

    // ---- Lịch sử thay đổi ----
    let history_view = if history.is_empty() {
        view! { <p class="py-6 text-center text-sm text-slate-500">"Chưa có thay đổi nào được ghi lại."</p> }
            .into_any()
    } else {
        let rows = history
            .into_iter()
            .map(|h| {
                let badge = action_label(&h.action);
                let meta = format!("{} · {}", h.when, h.who.unwrap_or_else(|| "Hệ thống".to_string()));
                view! {
                    <li class="py-3">
                        <div class="flex items-start justify-between gap-3">
                            <p class="text-sm text-slate-100">{h.summary.unwrap_or_default()}</p>
                            <span class="shrink-0 rounded-full bg-white/5 px-2 py-0.5 text-[11px] text-slate-400">{badge}</span>
                        </div>
                        <p class="mt-0.5 text-xs text-slate-500">{meta}</p>
                    </li>
                }
            })
            .collect_view();
        view! { <ul class="divide-y divide-white/5">{rows}</ul> }.into_any()
    };

    let actions = can_edit.then(|| {
        view! {
            <div class="flex gap-2">
                <button
                    type="button"
                    class="inline-flex h-9 items-center gap-2 rounded-full bg-white px-4 text-xs font-medium text-slate-900 transition hover:bg-slate-200"
                    on:click=move |_| edit_open.set(true)
                >
                    <Icon kind=IconKind::Edit class="size-4" />
                    "Sửa"
                </button>
                <button
                    type="button"
                    class="inline-flex h-9 items-center gap-2 rounded-full border border-rose-400/30 px-4 text-xs font-medium text-rose-300 transition hover:bg-rose-400/10"
                    on:click=move |_| {
                        hide_error.set(None);
                        hide_open.set(true);
                    }
                >
                    <Icon kind=IconKind::Trash class="size-4" />
                    "Ẩn thiết bị"
                </button>
            </div>
        }
    });

    view! {
        <div class="mb-6 flex flex-wrap items-start justify-between gap-4">
            <div class="min-w-0">
                <a href="/equipment" class="text-xs text-cyan-300 hover:text-cyan-200">"← Danh sách thiết bị"</a>
                <p class="mt-3 font-mono text-sm text-cyan-300">{code.clone()}</p>
                <h1 class="mt-1 text-2xl font-semibold tracking-tight text-white">{name.clone()}</h1>
                <span class="mt-2 inline-block rounded-full bg-white/5 px-2.5 py-1 text-xs text-slate-300">
                    {group_name.clone()}
                </span>
            </div>
            {actions}
        </div>

        <div class="grid grid-cols-1 gap-4 lg:grid-cols-3">
            <ChartCard title="Thông tin" subtitle="Dữ liệu gốc của thiết bị">
                <dl class="divide-y divide-white/5">
                    <InfoRow label="Nhóm" value=group_name />
                    <InfoRow label="Vị trí" value=location.unwrap_or_else(|| "—".to_string()) />
                    <InfoRow label="Mã thiết bị" value=model_code.unwrap_or_else(|| "—".to_string()) />
                    <InfoRow label="Loại thiết bị" value=type_label.unwrap_or_else(|| "—".to_string()) />
                    <InfoRow label="Tần suất" value=frequency_label />
                </dl>
            </ChartCard>
            <div class="lg:col-span-2">
                <ChartCard title="Kế hoạch năm" subtitle="Các tháng có bảo trì theo từng năm">
                    {plans_view}
                </ChartCard>
            </div>
        </div>

        <div class="mt-4 grid grid-cols-1 gap-4 lg:grid-cols-2">
            <ChartCard title="Lịch tuần" subtitle="Tuần theo chuẩn ISO 8601">
                {weeks_view}
            </ChartCard>
            <ChartCard title="Lịch sử thay đổi" subtitle="20 thay đổi gần nhất của thiết bị này">
                {history_view}
            </ChartCard>
        </div>

        {move || {
            edit_open.get().then(|| {
                let groups = options.get().and_then(|r| r.ok()).map(|o| o.groups).unwrap_or_default();
                let mode = FormMode::Edit { id: edit_id.clone(), version };
                let initial = edit_initial.clone();
                view! {
                    <EquipmentFormModal
                        mode=mode
                        initial=initial
                        groups=groups
                        on_close=Callback::new(move |_| edit_open.set(false))
                        on_saved=Callback::new(move |_code: String| {
                            edit_open.set(false);
                            refresh.update(|n| *n += 1);
                        })
                    />
                }
            })
        }}

        {move || {
            hide_open.get().then(|| {
                view! {
                    <Modal title="Ẩn thiết bị này?" on_close=Callback::new(move |_| hide_open.set(false))>
                        <p class="text-sm leading-relaxed text-slate-300">
                            "Thiết bị sẽ không còn hiện trong danh sách và các thống kê. Kế hoạch, lịch và lịch sử của thiết bị vẫn được giữ lại trong hệ thống."
                        </p>
                        <p
                            class="mt-4 rounded-xl border border-rose-400/30 bg-rose-400/10 px-3.5 py-2.5 text-sm text-rose-200"
                            class:hidden=move || hide_error.get().is_none()
                            role="alert"
                        >
                            {move || hide_error.get()}
                        </p>
                        <div class="mt-6 flex justify-end gap-2">
                            <button
                                type="button"
                                class="h-10 rounded-xl border border-white/10 px-4 text-sm text-slate-300 transition hover:bg-white/5 hover:text-white"
                                on:click=move |_| hide_open.set(false)
                            >
                                "Hủy"
                            </button>
                            <button
                                type="button"
                                class="h-10 rounded-xl bg-rose-500 px-5 text-sm font-semibold text-white transition hover:bg-rose-400 disabled:cursor-not-allowed disabled:opacity-60"
                                disabled=move || hide_pending.get()
                                on:click=move |_| { hide_action.dispatch(()); }
                            >
                                {move || if hide_pending.get() { "Đang ẩn..." } else { "Ẩn thiết bị" }}
                            </button>
                        </div>
                    </Modal>
                }
            })
        }}
    }
}