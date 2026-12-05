use leptos::prelude::*;

use super::modal::Modal;
use super::toast::Toasts;
use crate::api::execution::{
    bulk_update_execution, save_execution, status_label, AssigneeOption, ExecutionItem,
};

const SELECT_CLASS: &str = "h-11 w-full rounded-xl border border-white/10 bg-slate-900/70 px-3 text-sm text-white focus:border-cyan-400 focus:outline-none focus:ring-2 focus:ring-cyan-400/30";
const INPUT_CLASS: &str = "h-11 w-full rounded-xl border border-white/10 bg-slate-900/70 px-3.5 text-sm text-white focus:border-cyan-400 focus:outline-none focus:ring-2 focus:ring-cyan-400/30";
const TEXTAREA_CLASS: &str = "w-full rounded-xl border border-white/10 bg-slate-900/70 px-3.5 py-2.5 text-sm text-white placeholder:text-slate-500 focus:border-cyan-400 focus:outline-none focus:ring-2 focus:ring-cyan-400/30";
const LABEL_CLASS: &str = "mb-1.5 block text-xs font-medium text-slate-300";
const ERROR_CLASS: &str = "rounded-xl border border-rose-400/30 bg-rose-400/10 px-3.5 py-2.5 text-sm text-rose-200";
const CANCEL_CLASS: &str = "h-10 rounded-xl border border-white/10 px-4 text-sm text-slate-300 transition hover:bg-white/5 hover:text-white";
const SUBMIT_CLASS: &str = "h-10 rounded-xl bg-cyan-400 px-5 text-sm font-semibold text-slate-950 transition hover:bg-cyan-300 disabled:cursor-not-allowed disabled:opacity-60";

fn assignee_options(assignees: Vec<AssigneeOption>, selected: RwSignal<String>) -> impl IntoView {
    assignees
        .into_iter()
        .map(|a| {
            let value = a.id.clone();
            let current = a.id.clone();
            view! {
                <option class="bg-slate-900" value=value selected=move || selected.get() == current>
                    {a.label}
                </option>
            }
        })
        .collect_view()
}

/// Cập nhật kết quả của MỘT lịch tuần.
#[component]
pub fn ExecutionEditModal(
    item: ExecutionItem,
    /// Hôm nay, dạng YYYY-MM-DD (để giới hạn ngày thực tế)
    today: String,
    assignees: Vec<AssigneeOption>,
    on_close: Callback<()>,
    on_saved: Callback<()>,
) -> impl IntoView {
    let toasts = expect_context::<Toasts>();

    // Lịch đã qua hạn mà chưa có kết quả thì gợi ý sẵn "Hoàn thành" (vẫn phải bấm Lưu mới ghi)
    let initial_status = if !item.raw_status.is_empty() {
        item.raw_status.clone()
    } else if item.status == "UNRECORDED" {
        "COMPLETED".to_string()
    } else {
        "PLANNED".to_string()
    };
    let initial_date = if !item.actual_iso.is_empty() {
        item.actual_iso.clone()
    } else if !today.is_empty() && item.due_iso <= today {
        item.due_iso.clone()
    } else {
        today.clone()
    };

    let status = RwSignal::new(initial_status);
    let date = RwSignal::new(initial_date);
    let assignee = RwSignal::new(item.assignee_id.clone());
    let note = RwSignal::new(item.note.clone());
    let error = RwSignal::new(None::<String>);

    let schedule_id = item.schedule_id.clone();
    let version = item.version;
    let action = Action::new(move |input: &(String, String, String, String)| {
        let (status, date, assignee, note) = input.clone();
        let schedule_id = schedule_id.clone();
        async move { save_execution(schedule_id, version, status, date, assignee, note).await }
    });
    let pending = action.pending();

    Effect::new(move |_| match action.value().get() {
        Some(Ok(r)) if r.ok => {
            toasts.push(true, r.message.clone());
            on_saved.run(());
        }
        Some(Ok(r)) => error.set(Some(r.message)),
        Some(Err(_)) => error.set(Some("Không kết nối được máy chủ. Vui lòng thử lại.".to_string())),
        None => {}
    });

    let show_date = move || matches!(status.get().as_str(), "COMPLETED" | "IN_PROGRESS");

    let on_submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        error.set(None);
        let current = status.get();
        if current == "COMPLETED" && date.get().trim().is_empty() {
            error.set(Some("Hãy nhập ngày thực tế khi đánh dấu hoàn thành.".to_string()));
            return;
        }
        let date_value = if show_date() { date.get() } else { String::new() };
        action.dispatch((current, date_value, assignee.get(), note.get()));
    };

    let status_options = ["PLANNED", "IN_PROGRESS", "COMPLETED", "CANCELLED"]
        .into_iter()
        .map(|code| {
            view! {
                <option class="bg-slate-900" value=code selected=move || status.get() == code>
                    {status_label(code)}
                </option>
            }
        })
        .collect_view();
    let people = assignee_options(assignees, assignee);

    let context = format!("{} · {} · Hạn {}", item.week_label, item.week_range, item.due_label);

    view! {
        <Modal title="Cập nhật kết quả bảo trì" on_close=on_close>
            <form class="space-y-4" on:submit=on_submit>
                <div class="rounded-xl border border-white/10 bg-white/[0.03] px-3.5 py-3">
                    <p class="font-mono text-sm text-cyan-300">{item.code.clone()}</p>
                    <p class="text-sm text-white">{item.name.clone()}</p>
                    <p class="mt-1 text-xs text-slate-400">{context}</p>
                </div>

                <label class="block">
                    <span class=LABEL_CLASS>"Trạng thái"</span>
                    <select class=SELECT_CLASS on:change=move |ev| status.set(event_target_value(&ev))>
                        {status_options}
                    </select>
                </label>

                <label class="block" class:hidden=move || !show_date()>
                    <span class=LABEL_CLASS>"Ngày thực tế"</span>
                    <input
                        type="date"
                        class=INPUT_CLASS
                        max=today
                        prop:value=move || date.get()
                        on:input=move |ev| date.set(event_target_value(&ev))
                    />
                </label>

                <label class="block">
                    <span class=LABEL_CLASS>"Người phụ trách"</span>
                    <select class=SELECT_CLASS on:change=move |ev| assignee.set(event_target_value(&ev))>
                        <option class="bg-slate-900" value="" selected=move || assignee.get().is_empty()>
                            "— Chưa phân công —"
                        </option>
                        {people}
                    </select>
                </label>

                <label class="block">
                    <span class=LABEL_CLASS>"Ghi chú"</span>
                    <textarea
                        rows="3"
                        class=TEXTAREA_CLASS
                        placeholder="Kết quả, vật tư thay thế, lưu ý..."
                        prop:value=move || note.get()
                        on:input=move |ev| note.set(event_target_value(&ev))
                    ></textarea>
                </label>

                <p class=ERROR_CLASS class:hidden=move || error.get().is_none() role="alert">
                    {move || error.get()}
                </p>

                <div class="flex justify-end gap-2 pt-2">
                    <button type="button" class=CANCEL_CLASS on:click=move |_| on_close.run(())>"Hủy"</button>
                    <button type="submit" class=SUBMIT_CLASS disabled=move || pending.get()>
                        {move || if pending.get() { "Đang lưu..." } else { "Lưu kết quả" }}
                    </button>
                </div>
            </form>
        </Modal>
    }
}

/// Cập nhật kết quả của NHIỀU lịch tuần đã chọn.
#[component]
pub fn BulkExecutionModal(
    count: usize,
    /// Danh sách lịch đã chọn, đã mã hóa bằng `encode_bulk_items`
    items: String,
    today: String,
    assignees: Vec<AssigneeOption>,
    on_close: Callback<()>,
    on_saved: Callback<()>,
) -> impl IntoView {
    let toasts = expect_context::<Toasts>();

    let status = RwSignal::new("COMPLETED".to_string());
    let date_mode = RwSignal::new("due".to_string());
    let fixed_date = RwSignal::new(today.clone());
    let assignee = RwSignal::new(String::new());
    let note = RwSignal::new(String::new());
    let error = RwSignal::new(None::<String>);

    let action = Action::new(move |input: &(String, String, String, String, String, String)| {
        let (items, status, mode, fixed, assignee, note) = input.clone();
        async move { bulk_update_execution(items, status, mode, fixed, assignee, note).await }
    });
    let pending = action.pending();

    Effect::new(move |_| match action.value().get() {
        Some(Ok(r)) if r.ok => {
            toasts.push(true, r.message.clone());
            on_saved.run(());
        }
        Some(Ok(r)) => error.set(Some(r.message)),
        Some(Err(_)) => error.set(Some("Không kết nối được máy chủ. Vui lòng thử lại.".to_string())),
        None => {}
    });

    let is_completed = move || status.get() == "COMPLETED";
    let show_fixed = move || status.get() == "COMPLETED" && date_mode.get() == "fixed";

    let on_submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        error.set(None);
        if show_fixed() && fixed_date.get().trim().is_empty() {
            error.set(Some("Hãy nhập ngày thực tế.".to_string()));
            return;
        }
        action.dispatch((
            items.clone(),
            status.get(),
            date_mode.get(),
            fixed_date.get(),
            assignee.get(),
            note.get(),
        ));
    };

    let status_options = ["COMPLETED", "IN_PROGRESS", "CANCELLED"]
        .into_iter()
        .map(|code| {
            view! {
                <option class="bg-slate-900" value=code selected=move || status.get() == code>
                    {status_label(code)}
                </option>
            }
        })
        .collect_view();
    let people = assignee_options(assignees, assignee);

    view! {
        <Modal title=format!("Cập nhật {count} lịch đã chọn") on_close=on_close>
            <form class="space-y-4" on:submit=on_submit>
                <label class="block">
                    <span class=LABEL_CLASS>"Trạng thái mới"</span>
                    <select class=SELECT_CLASS on:change=move |ev| status.set(event_target_value(&ev))>
                        {status_options}
                    </select>
                </label>

                <label class="block" class:hidden=move || !is_completed()>
                    <span class=LABEL_CLASS>"Ngày thực tế"</span>
                    <select class=SELECT_CLASS on:change=move |ev| date_mode.set(event_target_value(&ev))>
                        <option class="bg-slate-900" value="due" selected=move || date_mode.get() == "due">
                            "Ngày cuối tuần của từng lịch (không quá hôm nay)"
                        </option>
                        <option class="bg-slate-900" value="fixed" selected=move || date_mode.get() == "fixed">
                            "Một ngày cụ thể cho tất cả"
                        </option>
                    </select>
                </label>

                <label class="block" class:hidden=move || !show_fixed()>
                    <span class=LABEL_CLASS>"Chọn ngày"</span>
                    <input
                        type="date"
                        class=INPUT_CLASS
                        max=today
                        prop:value=move || fixed_date.get()
                        on:input=move |ev| fixed_date.set(event_target_value(&ev))
                    />
                </label>

                <label class="block">
                    <span class=LABEL_CLASS>"Người phụ trách (để trống = giữ nguyên)"</span>
                    <select class=SELECT_CLASS on:change=move |ev| assignee.set(event_target_value(&ev))>
                        <option class="bg-slate-900" value="" selected=move || assignee.get().is_empty()>
                            "— Không thay đổi —"
                        </option>
                        {people}
                    </select>
                </label>

                <label class="block">
                    <span class=LABEL_CLASS>"Ghi chú (để trống = giữ nguyên)"</span>
                    <textarea
                        rows="2"
                        class=TEXTAREA_CLASS
                        prop:value=move || note.get()
                        on:input=move |ev| note.set(event_target_value(&ev))
                    ></textarea>
                </label>

                <p class="text-xs text-slate-500">
                    "Lịch đã ở đúng trạng thái này sẽ được bỏ qua. Nếu có lịch vừa bị người khác thay đổi, toàn bộ lượt cập nhật sẽ bị từ chối để không ghi đè."
                </p>

                <p class=ERROR_CLASS class:hidden=move || error.get().is_none() role="alert">
                    {move || error.get()}
                </p>

                <div class="flex justify-end gap-2 pt-2">
                    <button type="button" class=CANCEL_CLASS on:click=move |_| on_close.run(())>"Hủy"</button>
                    <button type="submit" class=SUBMIT_CLASS disabled=move || pending.get()>
                        {move || if pending.get() { "Đang lưu..." } else { "Cập nhật" }}
                    </button>
                </div>
            </form>
        </Modal>
    }
}