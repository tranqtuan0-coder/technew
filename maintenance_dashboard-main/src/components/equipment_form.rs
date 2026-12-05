use leptos::prelude::*;

use super::form::TextField;
use super::modal::Modal;
use super::toast::Toasts;
use crate::api::equipment::{create_equipment, update_equipment, EquipmentInput};
use crate::api::validate::{check_code, check_name};

#[derive(Clone, Debug, PartialEq)]
pub enum FormMode {
    Create,
    /// `version` là phiên bản bản ghi lúc mở form, để server phát hiện có người khác vừa sửa.
    Edit { id: String, version: i64 },
}

const FREQUENCIES: [&str; 4] = ["1 tháng", "3 tháng", "6 tháng", "1 năm"];

#[component]
pub fn EquipmentFormModal(
    mode: FormMode,
    initial: EquipmentInput,
    groups: Vec<String>,
    on_close: Callback<()>,
    /// Gọi khi lưu thành công, kèm mã thiết bị.
    on_saved: Callback<String>,
) -> impl IntoView {
    let toasts = expect_context::<Toasts>();
    let editing = matches!(mode, FormMode::Edit { .. });

    let code = RwSignal::new(initial.code.clone());
    let name = RwSignal::new(initial.name.clone());
    let group = RwSignal::new(initial.group.clone());
    let location = RwSignal::new(initial.location.clone());
    let model_code = RwSignal::new(initial.model_code.clone());
    let frequency = RwSignal::new(initial.frequency_label.clone());
    let error = RwSignal::new(None::<String>);

    let action = Action::new(move |input: &EquipmentInput| {
        let input = input.clone();
        let mode = mode.clone();
        async move {
            match mode {
                FormMode::Create => create_equipment(input).await,
                FormMode::Edit { id, version } => update_equipment(id, version, input).await,
            }
        }
    });
    let pending = action.pending();

    Effect::new(move |_| match action.value().get() {
        Some(Ok(r)) if r.ok => {
            toasts.push(true, r.message.clone());
            on_saved.run(r.code.clone());
        }
        Some(Ok(r)) => error.set(Some(r.message)),
        Some(Err(_)) => error.set(Some("Không kết nối được máy chủ. Vui lòng thử lại.".to_string())),
        None => {}
    });

    let on_submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        error.set(None);

        if !editing {
            if let Err(m) = check_code(&code.get().trim().to_uppercase()) {
                error.set(Some(m));
                return;
            }
        }
        if let Err(m) = check_name(&name.get()) {
            error.set(Some(m));
            return;
        }
        if group.get().is_empty() {
            error.set(Some("Hãy chọn nhóm thiết bị.".to_string()));
            return;
        }
        action.dispatch(EquipmentInput {
            code: code.get(),
            name: name.get(),
            group: group.get(),
            location: location.get(),
            model_code: model_code.get(),
            frequency_label: frequency.get(),
        });
    };

    let group_options = groups
        .into_iter()
        .map(|g| {
            let value = g.clone();
            let current = g.clone();
            view! {
                <option class="bg-slate-900" value=value selected=move || group.get() == current>
                    {g}
                </option>
            }
        })
        .collect_view();

    // Danh sách tần suất chuẩn; nếu thiết bị đang có tần suất khác thì giữ lại để không mất
    let mut frequency_values: Vec<String> = FREQUENCIES.iter().map(|s| s.to_string()).collect();
    if !initial.frequency_label.is_empty() && !frequency_values.contains(&initial.frequency_label) {
        frequency_values.push(initial.frequency_label.clone());
    }
    let frequency_options = frequency_values
        .into_iter()
        .map(|f| {
            let value = f.clone();
            let current = f.clone();
            view! {
                <option class="bg-slate-900" value=value selected=move || frequency.get() == current>
                    {f}
                </option>
            }
        })
        .collect_view();

    let title = if editing { "Sửa thiết bị" } else { "Thêm thiết bị" };
    let submit_label = if editing { "Lưu thay đổi" } else { "Thêm thiết bị" };
    let fixed_code = code.get_untracked();

    view! {
        <Modal title=title on_close=on_close>
            <form class="space-y-4" on:submit=on_submit>
                {editing.then(|| view! {
                    <p class="rounded-xl border border-white/10 bg-white/[0.03] px-3.5 py-2.5 text-sm text-slate-300">
                        "Mã thiết bị: " <span class="font-mono text-white">{fixed_code}</span>
                    </p>
                })}
                {(!editing).then(|| view! { <TextField label="Mã thiết bị (ID)" value=code /> })}

                <TextField label="Tên thiết bị" value=name />

                <label class="block">
                    <span class="mb-1.5 block text-xs font-medium text-slate-300">"Nhóm thiết bị"</span>
                    <select
                        class="h-11 w-full rounded-xl border border-white/10 bg-slate-900/70 px-3 text-sm text-white focus:border-cyan-400 focus:outline-none focus:ring-2 focus:ring-cyan-400/30"
                        on:change=move |ev| group.set(event_target_value(&ev))
                    >
                        <option class="bg-slate-900" value="" selected=move || group.get().is_empty()>
                            "— Chọn nhóm —"
                        </option>
                        {group_options}
                    </select>
                </label>

                <TextField label="Vị trí (không bắt buộc)" value=location />
                <TextField label="Mã thiết bị / model (không bắt buộc)" value=model_code />

                <label class="block">
                    <span class="mb-1.5 block text-xs font-medium text-slate-300">"Tần suất bảo trì"</span>
                    <select
                        class="h-11 w-full rounded-xl border border-white/10 bg-slate-900/70 px-3 text-sm text-white focus:border-cyan-400 focus:outline-none focus:ring-2 focus:ring-cyan-400/30"
                        on:change=move |ev| frequency.set(event_target_value(&ev))
                    >
                        {frequency_options}
                    </select>
                </label>

                <p
                    class="rounded-xl border border-rose-400/30 bg-rose-400/10 px-3.5 py-2.5 text-sm text-rose-200"
                    class:hidden=move || error.get().is_none()
                    role="alert"
                >
                    {move || error.get()}
                </p>

                <div class="flex justify-end gap-2 pt-2">
                    <button
                        type="button"
                        class="h-10 rounded-xl border border-white/10 px-4 text-sm text-slate-300 transition hover:bg-white/5 hover:text-white"
                        on:click=move |_| on_close.run(())
                    >
                        "Hủy"
                    </button>
                    <button
                        type="submit"
                        class="h-10 rounded-xl bg-cyan-400 px-5 text-sm font-semibold text-slate-950 transition hover:bg-cyan-300 disabled:cursor-not-allowed disabled:opacity-60"
                        disabled=move || pending.get()
                    >
                        {move || if pending.get() { "Đang lưu..." } else { submit_label }}
                    </button>
                </div>
            </form>
        </Modal>
    }
}