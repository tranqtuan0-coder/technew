use leptos::prelude::*;

use super::icons::{Icon, IconKind};
use crate::api::annual::AnnualFilter;
use crate::api::equipment::EquipmentFilter;
use crate::api::execution::ExecutionFilter;
use crate::api::export::{annual_query, equipment_query, executions_query, export_href, monthly_query, DATASETS};
use crate::api::monthly::{current_month, MonthlyFilter};
use crate::state::{AppState, YEARS};

/// Hai nút tải xuống. `large = false` là dạng gọn đặt cạnh tiêu đề trang.
///
/// Dùng thẻ `<a download rel="external">` để bộ định tuyến của ứng dụng KHÔNG chặn lại như một
/// lần chuyển trang: trình duyệt tải file trực tiếp từ đường dẫn `/export/...`.
#[component]
pub fn DownloadButtons(
    #[prop(into)] csv: Signal<String>,
    #[prop(into)] xlsx: Signal<String>,
    #[prop(default = false)] large: bool,
) -> impl IntoView {
    let wrap = if large {
        "flex flex-wrap gap-3"
    } else {
        "inline-flex items-center gap-1 rounded-full border border-white/10 bg-slate-900/60 p-1"
    };
    let xlsx_class = if large {
        "inline-flex h-11 items-center gap-2 rounded-xl bg-cyan-400 px-5 text-sm font-semibold text-slate-950 transition hover:bg-cyan-300"
    } else {
        "rounded-full bg-white px-3.5 py-1.5 text-xs font-medium text-slate-900 transition hover:bg-slate-200"
    };
    let csv_class = if large {
        "inline-flex h-11 items-center gap-2 rounded-xl border border-white/10 px-5 text-sm text-slate-200 transition hover:bg-white/5"
    } else {
        "rounded-full px-3.5 py-1.5 text-xs text-slate-300 transition hover:bg-white/10 hover:text-white"
    };
    let xlsx_label = if large { "Tải Excel (.xlsx)" } else { "Excel" };
    let csv_label = if large { "Tải CSV (UTF-8)" } else { "CSV" };

    view! {
        <div class=wrap role="group" aria-label="Tải xuống">
            {(!large).then(|| view! {
                <span class="flex items-center gap-1.5 pl-3 pr-1 text-xs text-slate-400">
                    <Icon kind=IconKind::Download class="size-4" />
                    "Xuất"
                </span>
            })}
            <a href=move || xlsx.get() download="" rel="external" class=xlsx_class>
                {xlsx_label}
            </a>
            <a href=move || csv.get() download="" rel="external" class=csv_class>
                {csv_label}
            </a>
        </div>
    }
}

/// Nút tải xuống theo một bộ dữ liệu cố định; `query` đổi theo bộ lọc của trang.
#[component]
pub fn ExportLinks(dataset: &'static str, #[prop(into)] query: Signal<String>) -> impl IntoView {
    let csv = Signal::derive(move || export_href(dataset, "csv", &query.get()));
    let xlsx = Signal::derive(move || export_href(dataset, "xlsx", &query.get()));
    view! { <DownloadButtons csv=csv xlsx=xlsx /> }
}

/// Bảng xuất dữ liệu ở trang Nhập / Xuất: chọn bộ dữ liệu, năm, tháng rồi tải.
#[component]
pub fn ExportPanel() -> impl IntoView {
    let state = expect_context::<AppState>();

    let dataset = RwSignal::new(0usize);
    let year = RwSignal::new(state.year.get_untracked());
    // None = chưa chọn: lịch tuần dùng tháng hiện tại, thực hiện bảo trì dùng "cả năm"
    let month_sel = RwSignal::new(None::<i32>);
    let today = Resource::new(|| (), |_| current_month());

    let monthly_month = move || {
        month_sel
            .get()
            .filter(|m| *m > 0)
            .or_else(|| today.get().and_then(|r| r.ok()))
            .unwrap_or(1)
    };
    let exec_month = move || month_sel.get().unwrap_or(0);
    let shown_month = move || if dataset.get() == 2 { monthly_month() } else { exec_month() };

    let query = Signal::derive(move || match dataset.get() {
        0 => equipment_query(&EquipmentFilter::default()),
        1 => annual_query(year.get(), &AnnualFilter::default()),
        2 => monthly_query(year.get(), monthly_month(), &MonthlyFilter::default()),
        _ => executions_query(
            year.get(),
            &ExecutionFilter { month: exec_month(), ..Default::default() },
        ),
    });
    let code = move || DATASETS[dataset.get().min(DATASETS.len() - 1)].0;
    let csv = Signal::derive(move || export_href(code(), "csv", &query.get()));
    let xlsx = Signal::derive(move || export_href(code(), "xlsx", &query.get()));

    let dataset_options = DATASETS
        .iter()
        .enumerate()
        .map(|(i, d)| {
            view! {
                <option class="bg-slate-900" value=i.to_string() selected=move || dataset.get() == i>
                    {d.1}
                </option>
            }
        })
        .collect_view();
    let year_options = YEARS
        .iter()
        .map(|&y| {
            view! {
                <option class="bg-slate-900" value=y.to_string() selected=move || year.get() == y>
                    {format!("Năm {y}")}
                </option>
            }
        })
        .collect_view();
    let month_options = move || {
        let whole_year = (dataset.get() == 3).then(|| {
            view! {
                <option class="bg-slate-900" value="0" selected=move || shown_month() == 0>
                    "Cả năm"
                </option>
            }
        });
        let months = (1..=12)
            .map(|m| {
                view! {
                    <option class="bg-slate-900" value=m.to_string() selected=move || shown_month() == m>
                        {format!("Tháng {m}")}
                    </option>
                }
            })
            .collect_view();
        view! { {whole_year} {months} }
    };

    let select_class = "h-10 rounded-xl border border-white/10 bg-slate-900/70 px-3 text-sm text-slate-100 focus:border-cyan-400 focus:outline-none focus:ring-2 focus:ring-cyan-400/30";
    let label_class = "mb-1.5 block text-[11px] font-medium uppercase tracking-wide text-slate-400";

    view! {
        <div class="rounded-2xl border border-white/10 bg-slate-900/60 p-5">
            <p class="mb-4 text-sm font-semibold text-white">"Xuất dữ liệu"</p>
            <div class="flex flex-wrap items-end gap-4">
                <label class="block">
                    <span class=label_class>"Bộ dữ liệu"</span>
                    <select
                        class=select_class
                        on:change=move |ev| {
                            if let Ok(i) = event_target_value(&ev).parse::<usize>() {
                                dataset.set(i);
                            }
                        }
                    >
                        {dataset_options}
                    </select>
                </label>
                <label class="block" class:hidden=move || dataset.get() == 0>
                    <span class=label_class>"Năm"</span>
                    <select
                        class=select_class
                        on:change=move |ev| {
                            if let Ok(y) = event_target_value(&ev).parse::<i32>() {
                                year.set(y);
                            }
                        }
                    >
                        {year_options}
                    </select>
                </label>
                <label class="block" class:hidden=move || dataset.get() < 2>
                    <span class=label_class>"Tháng"</span>
                    <select
                        class=select_class
                        on:change=move |ev| {
                            if let Ok(m) = event_target_value(&ev).parse::<i32>() {
                                month_sel.set(Some(m));
                            }
                        }
                    >
                        {month_options}
                    </select>
                </label>
            </div>
            <p class="mt-3 text-xs text-slate-400">{move || DATASETS[dataset.get().min(DATASETS.len() - 1)].2}</p>
            <div class="mt-4">
                <DownloadButtons csv=csv xlsx=xlsx large=true />
            </div>
            <p class="mt-3 text-xs text-slate-500">
                "Khuyến nghị dùng Excel (.xlsx). Bản CSV là UTF-8 có BOM; nếu Excel mở CSV mà dồn tất cả vào một cột, hãy mở bằng Data → From Text/CSV. Mỗi trang dữ liệu (Thiết bị, Kế hoạch năm, Lịch tháng, Thực hiện) cũng có nút xuất theo đúng bộ lọc bạn đang chọn."
            </p>
        </div>
    }
}