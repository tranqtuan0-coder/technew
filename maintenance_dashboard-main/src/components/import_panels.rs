use leptos::prelude::*;

use super::format::fmt_int;
use crate::api::import::{kind_label, ImportLogItem, ImportPreview};

/// Ô số liệu nhỏ.
#[component]
fn Tile(
    label: &'static str,
    #[prop(into)] value: String,
    #[prop(default = "text-white")] tone: &'static str,
) -> impl IntoView {
    view! {
        <div class="rounded-xl bg-white/5 p-3">
            <p class=format!("text-lg font-semibold {tone}")>{value}</p>
            <p class="text-[11px] text-slate-400">{label}</p>
        </div>
    }
}

/// Câu tóm tắt những gì sẽ được ghi, dùng trong hộp thoại xác nhận.
pub fn summary_text(p: &ImportPreview) -> String {
    if p.kind == "ANNUAL" {
        format!(
            "Kế hoạch năm {}: thêm {} thiết bị mới ({} nhóm mới), tạo {} kế hoạch năm với {} lượt bảo trì. \
             {} thiết bị và {} kế hoạch đã có sẽ được giữ nguyên, không bị ghi đè.",
            p.year,
            fmt_int(p.new_devices as i64),
            p.new_groups,
            fmt_int(p.plans_to_create as i64),
            fmt_int(p.months_to_create as i64),
            fmt_int(p.existing_devices as i64),
            fmt_int(p.plans_existing as i64),
        )
    } else {
        let remap_note = if p.remaps.is_empty() {
            String::new()
        } else {
            format!(" {} dòng được ghép theo tên thiết bị.", p.remaps.len())
        };
        format!(
            "Lịch tuần ISO năm {}: thêm {} lịch tuần mới; {} lịch đã có sẽ được giữ nguyên.{remap_note}",
            p.year,
            fmt_int(p.schedules_to_add),
            fmt_int(p.schedules_existing),
        )
    }
}

fn severity_badge(severity: &str) -> (&'static str, &'static str) {
    match severity {
        "ERROR" => (
            "shrink-0 rounded-full bg-rose-400/15 px-2 py-0.5 text-[11px] font-medium text-rose-300",
            "Lỗi",
        ),
        "WARNING" => (
            "shrink-0 rounded-full bg-amber-400/15 px-2 py-0.5 text-[11px] font-medium text-amber-300",
            "Cảnh báo",
        ),
        _ => (
            "shrink-0 rounded-full bg-slate-400/15 px-2 py-0.5 text-[11px] font-medium text-slate-300",
            "Ghi chú",
        ),
    }
}

/// Kết quả xem trước: số liệu, các dòng cần duyệt, báo cáo lỗi theo dòng, và nút nhập.
#[component]
pub fn PreviewPanel(
    preview: ImportPreview,
    /// Đã tích ô đồng ý ghép theo tên?
    accept: RwSignal<bool>,
    on_commit: Callback<()>,
) -> impl IntoView {
    let ImportPreview {
        kind,
        file_name,
        year,
        year_from_file,
        total_rows,
        blank_rows,
        errors,
        warnings,
        issues,
        issues_truncated,
        groups,
        weeks,
        remaps,
        new_groups,
        new_devices,
        existing_devices,
        plans_to_create,
        plans_existing,
        months_to_create,
        schedules_to_add,
        schedules_existing,
        blocked,
    } = preview;

    let is_annual = kind == "ANNUAL";
    let has_remaps = !remaps.is_empty();
    let can_commit = blocked.is_none();
    let year_text = if year == 0 {
        "—".to_string()
    } else if year_from_file {
        format!("{year} (từ file)")
    } else {
        year.to_string()
    };
    let error_tone = if errors > 0 { "text-rose-300" } else { "text-emerald-300" };
    let warning_tone = if warnings > 0 { "text-amber-300" } else { "text-white" };

    let banner = blocked.map(|message| {
        view! {
            <div class="rounded-xl border border-rose-400/30 bg-rose-400/10 px-4 py-3" role="alert">
                <p class="text-sm font-medium text-rose-200">"Chưa thể nhập file này"</p>
                <p class="mt-1 text-sm text-rose-200/90">{message}</p>
            </div>
        }
    });

    let outcome = can_commit.then(|| {
        if is_annual {
            view! {
                <div class="grid grid-cols-2 gap-2 sm:grid-cols-4">
                    <Tile label="Thiết bị sẽ thêm" value=fmt_int(new_devices as i64) tone="text-emerald-300" />
                    <Tile label="Thiết bị đã có (giữ nguyên)" value=fmt_int(existing_devices as i64) />
                    <Tile label="Kế hoạch năm sẽ tạo" value=fmt_int(plans_to_create as i64) tone="text-emerald-300" />
                    <Tile label="Kế hoạch đã có (giữ nguyên)" value=fmt_int(plans_existing as i64) />
                    <Tile label="Lượt bảo trì sẽ thêm" value=fmt_int(months_to_create as i64) />
                    <Tile label="Nhóm thiết bị mới" value=new_groups.to_string() />
                </div>
            }
            .into_any()
        } else {
            view! {
                <div class="grid grid-cols-2 gap-2 sm:grid-cols-4">
                    <Tile label="Lịch tuần sẽ thêm" value=fmt_int(schedules_to_add) tone="text-emerald-300" />
                    <Tile label="Lịch đã có (giữ nguyên)" value=fmt_int(schedules_existing) />
                    <Tile label="Dòng ghép theo tên" value=remaps.len().to_string() />
                </div>
            }
            .into_any()
        }
    });

    let group_list = (is_annual && !groups.is_empty()).then(|| {
        let rows = groups
            .into_iter()
            .map(|g| {
                view! {
                    <li class="flex items-center justify-between gap-3 py-1.5 text-xs">
                        <span class="text-slate-300">{g.name}</span>
                        <span class="text-slate-400">{fmt_int(g.count)}</span>
                    </li>
                }
            })
            .collect_view();
        view! {
            <div>
                <p class="mb-1.5 text-sm font-medium text-white">"Thiết bị theo nhóm trong file"</p>
                <ul class="divide-y divide-white/5 rounded-xl border border-white/10 bg-white/[0.02] px-3">{rows}</ul>
            </div>
        }
    });

    let week_list = (!is_annual && !weeks.is_empty()).then(|| {
        let rows = weeks
            .into_iter()
            .map(|w| {
                view! {
                    <li class="flex items-center justify-between gap-3 py-1.5 text-xs">
                        <span class="text-slate-300">{format!("Tuần {} ({})", w.week, w.range)}</span>
                        <span class="text-slate-400">{format!("{} thiết bị", w.devices)}</span>
                    </li>
                }
            })
            .collect_view();
        view! {
            <div>
                <p class="mb-1.5 text-sm font-medium text-white">"Lịch trong file theo tuần ISO"</p>
                <ul class="divide-y divide-white/5 rounded-xl border border-white/10 bg-white/[0.02] px-3">{rows}</ul>
            </div>
        }
    });

    let remap_section = has_remaps.then(|| {
        let count = remaps.len();
        let rows = remaps
            .into_iter()
            .map(|r| {
                view! {
                    <li class="flex gap-3 py-1.5 text-xs">
                        <span class="w-14 shrink-0 text-slate-500">{format!("Dòng {}", r.line)}</span>
                        <span class="w-36 shrink-0 font-mono text-slate-300">
                            {r.csv_id}
                            " → "
                            <span class="text-cyan-300">{r.mapped_to}</span>
                        </span>
                        <span class="truncate text-slate-400">{r.name}</span>
                    </li>
                }
            })
            .collect_view();
        view! {
            <div class="rounded-xl border border-amber-400/30 bg-amber-400/[0.06] p-4">
                <p class="text-sm font-medium text-amber-200">
                    {format!("{count} dòng có ID không khớp, được ghép theo tên thiết bị")}
                </p>
                <p class="mt-1 text-xs text-amber-100/80">
                    "ID ở cột trái (trong file) khác ID của thiết bị cùng tên trong hệ thống (cột phải). Hãy kiểm tra trước khi đồng ý."
                </p>
                <ul class="mt-3 max-h-56 divide-y divide-white/5 overflow-y-auto rounded-xl border border-white/10 bg-slate-900/60 px-3">
                    {rows}
                </ul>
                <label class="mt-3 flex items-start gap-2 text-sm text-slate-200">
                    <input
                        type="checkbox"
                        class="mt-0.5 size-4 accent-cyan-400"
                        prop:checked=move || accept.get()
                        on:change=move |ev| accept.set(event_target_checked(&ev))
                    />
                    "Tôi đã xem danh sách trên và đồng ý ghép các dòng này theo tên thiết bị."
                </label>
            </div>
        }
    });

    let issue_section = (!issues.is_empty()).then(|| {
        let rows = issues
            .into_iter()
            .map(|i| {
                let (badge_class, label) = severity_badge(&i.severity);
                let place = if i.line == 0 { "Cả file".to_string() } else { format!("Dòng {}", i.line) };
                view! {
                    <li class="flex items-start gap-3 py-2 text-xs">
                        <span class="w-16 shrink-0 text-slate-500">{place}</span>
                        <span class=badge_class>{label}</span>
                        <span class="text-slate-300">{i.message}</span>
                    </li>
                }
            })
            .collect_view();
        view! {
            <div>
                <p class="mb-1.5 text-sm font-medium text-white">
                    {format!("Báo cáo theo dòng · {errors} lỗi · {warnings} cảnh báo")}
                </p>
                <ul class="max-h-72 divide-y divide-white/5 overflow-y-auto rounded-xl border border-white/10 bg-white/[0.02] px-3">
                    {rows}
                </ul>
                {issues_truncated.then(|| view! {
                    <p class="mt-1 text-xs text-slate-500">"Chỉ hiển thị 200 mục đầu tiên."</p>
                })}
            </div>
        }
    });

    view! {
        <div class="space-y-4 rounded-2xl border border-white/10 bg-slate-900/60 p-5">
            <div class="flex flex-wrap items-center justify-between gap-2">
                <div>
                    <p class="text-sm font-semibold text-white">"Kết quả kiểm tra"</p>
                    <p class="text-xs text-slate-400">{format!("{} · {file_name}", kind_label(&kind))}</p>
                </div>
                <span class="rounded-full bg-cyan-400/15 px-3 py-1 text-xs font-medium text-cyan-300">
                    "Chưa ghi gì vào hệ thống"
                </span>
            </div>

            <div class="grid grid-cols-2 gap-2 sm:grid-cols-4">
                <Tile label="Năm" value=year_text />
                <Tile label="Số dòng thiết bị trong file" value=fmt_int(total_rows as i64) />
                <Tile label="Lỗi" value=errors.to_string() tone=error_tone />
                <Tile label="Cảnh báo" value=warnings.to_string() tone=warning_tone />
            </div>
            {(blank_rows > 0).then(|| view! {
                <p class="text-xs text-slate-500">{format!("Đã bỏ qua {blank_rows} dòng trống.")}</p>
            })}

            {banner}
            {outcome}
            {remap_section}
            {group_list}
            {week_list}
            {issue_section}

            <div class="flex justify-end border-t border-white/10 pt-4">
                <button
                    type="button"
                    class="h-10 rounded-xl bg-cyan-400 px-5 text-sm font-semibold text-slate-950 transition hover:bg-cyan-300 disabled:cursor-not-allowed disabled:opacity-50"
                    disabled=move || !can_commit || (has_remaps && !accept.get())
                    on:click=move |_| on_commit.run(())
                >
                    "Nhập dữ liệu"
                </button>
            </div>
        </div>
    }
}

/// Bảng các lần nhập gần đây.
#[component]
pub fn RecentImportsTable(items: Vec<ImportLogItem>) -> impl IntoView {
    if items.is_empty() {
        return view! { <p class="py-8 text-center text-sm text-slate-500">"Chưa có lần nhập nào."</p> }.into_any();
    }
    let rows = items
        .into_iter()
        .map(|i| {
            let year = i.year.map(|y| y.to_string()).unwrap_or_else(|| "—".to_string());
            let who = i.who.unwrap_or_else(|| "Dòng lệnh".to_string());
            let status = if i.status == "COMMITTED" { "Đã nhập" } else { "Lỗi" };
            view! {
                <tr class="border-t border-white/5">
                    <td class="whitespace-nowrap px-3 py-2 text-xs text-slate-300">{i.when}</td>
                    <td class="whitespace-nowrap px-3 py-2 text-xs text-slate-200">{kind_label(&i.kind)}</td>
                    <td class="max-w-[14rem] px-3 py-2"><span class="block truncate text-xs text-slate-400">{i.file_name}</span></td>
                    <td class="px-3 py-2 text-xs text-slate-300">{year}</td>
                    <td class="px-3 py-2 text-right text-xs text-slate-300">{i.total_rows}</td>
                    <td class="px-3 py-2 text-right text-xs text-emerald-300">{i.inserted_rows}</td>
                    <td class="px-3 py-2 text-right text-xs text-slate-400">{i.skipped_rows}</td>
                    <td class="whitespace-nowrap px-3 py-2 text-xs text-slate-300">{who}</td>
                    <td class="whitespace-nowrap px-3 py-2 text-xs text-slate-300">{status}</td>
                </tr>
            }
        })
        .collect_view();

    view! {
        <div class="overflow-x-auto">
            <table class="w-full min-w-[48rem] text-sm">
                <thead class="text-[11px] uppercase tracking-wide text-slate-500">
                    <tr>
                        <th class="px-3 py-2 text-left font-medium">"Thời gian"</th>
                        <th class="px-3 py-2 text-left font-medium">"Loại"</th>
                        <th class="px-3 py-2 text-left font-medium">"File"</th>
                        <th class="px-3 py-2 text-left font-medium">"Năm"</th>
                        <th class="px-3 py-2 text-right font-medium">"Dòng"</th>
                        <th class="px-3 py-2 text-right font-medium">"Thêm"</th>
                        <th class="px-3 py-2 text-right font-medium">"Bỏ qua"</th>
                        <th class="px-3 py-2 text-left font-medium">"Người nhập"</th>
                        <th class="px-3 py-2 text-left font-medium">"Kết quả"</th>
                    </tr>
                </thead>
                <tbody>{rows}</tbody>
            </table>
        </div>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::import::RemapDto;

    #[test]
    fn annual_summary_mentions_counts_and_keeps_existing() {
        let p = ImportPreview {
            kind: "ANNUAL".into(),
            year: 2027,
            new_devices: 3,
            new_groups: 1,
            plans_to_create: 3,
            months_to_create: 6,
            existing_devices: 494,
            plans_existing: 494,
            ..Default::default()
        };
        let text = summary_text(&p);
        assert!(text.contains("năm 2027"));
        assert!(text.contains("thêm 3 thiết bị mới"));
        assert!(text.contains("494 thiết bị và 494 kế hoạch đã có sẽ được giữ nguyên"));
    }

    #[test]
    fn weekly_summary_mentions_remaps() {
        let mut p = ImportPreview {
            kind: "WEEKLY".into(),
            year: 2026,
            schedules_to_add: 40,
            schedules_existing: 0,
            ..Default::default()
        };
        assert!(!summary_text(&p).contains("ghép theo tên"));
        p.remaps = vec![RemapDto { line: 10, csv_id: "A".into(), mapped_to: "B".into(), name: "n".into() }];
        let text = summary_text(&p);
        assert!(text.contains("ISO năm 2026"));
        assert!(text.contains("1 dòng được ghép theo tên"));
    }

    #[test]
    fn severity_badges() {
        assert_eq!(severity_badge("ERROR").1, "Lỗi");
        assert_eq!(severity_badge("WARNING").1, "Cảnh báo");
        assert_eq!(severity_badge("INFO").1, "Ghi chú");
    }
}