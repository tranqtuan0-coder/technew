use leptos::prelude::*;

/// Ô nhập có nhãn, gắn với một signal.
#[component]
pub fn TextField(
    label: &'static str,
    value: RwSignal<String>,
    #[prop(default = "text")] kind: &'static str,
    #[prop(default = "off")] autocomplete: &'static str,
) -> impl IntoView {
    view! {
        <label class="block">
            <span class="mb-1.5 block text-xs font-medium text-slate-300">{label}</span>
            <input
                type=kind
                autocomplete=autocomplete
                class="h-11 w-full rounded-xl border border-white/10 bg-slate-900/70 px-3.5 text-sm text-white placeholder:text-slate-500 focus:border-cyan-400 focus:outline-none focus:ring-2 focus:ring-cyan-400/30"
                prop:value=move || value.get()
                on:input=move |ev| value.set(event_target_value(&ev))
            />
        </label>
    }
}

/// Ô chọn lọc có nhãn. Lựa chọn đầu tiên luôn là "Tất cả".
#[component]
pub fn FilterSelect(
    label: &'static str,
    all_label: &'static str,
    value: Signal<String>,
    options: Signal<Vec<String>>,
    on_change: Callback<String>,
) -> impl IntoView {
    view! {
        <label class="block">
            <span class="mb-1 block text-[11px] font-medium uppercase tracking-wide text-slate-400">{label}</span>
            <select
                class="h-10 w-full rounded-xl border border-white/10 bg-slate-900/70 px-3 text-sm text-slate-100 focus:border-cyan-400 focus:outline-none focus:ring-2 focus:ring-cyan-400/30"
                prop:value=move || value.get()
                on:change=move |ev| on_change.run(event_target_value(&ev))
            >
                <option value="">{all_label}</option>
                {move || {
                    options
                        .get()
                        .into_iter()
                        .map(|o| view! { <option class="bg-slate-900" value=o.clone()>{o.clone()}</option> })
                        .collect_view()
                }}
            </select>
        </label>
    }
}