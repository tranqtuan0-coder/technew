use leptos::prelude::*;

use crate::api::dashboard::{dashboard_data, DashboardData};
use crate::components::cards::{CardNote, ChartCard, SourceLine, StatCard};
use crate::components::charts::{BarChart, GroupDonut};
use crate::components::equipment_table::{ErrorNotice, TableSkeleton};
use crate::components::format::fmt_int;
use crate::components::icons::{Icon, IconKind};
use crate::components::page::PageHeader;
use crate::state::AppState;

#[component]
pub fn DashboardPage() -> impl IntoView {
    let state = expect_context::<AppState>();
    // None = chưa chọn: server dùng tháng hiện tại (giờ Việt Nam)
    let month = RwSignal::new(None::<i32>);
    let data = Resource::new(
        move || (state.year.get(), month.get()),
        |(year, month)| dashboard_data(year, month),
    );

    // Tháng đang hiển thị: người dùng đã chọn, hoặc tháng hiện tại do server trả về
    let shown_month = move || {
        month
            .get()
            .or_else(|| data.get().and_then(|r| r.ok()).map(|d| d.month))
            .unwrap_or(0)
    };

    let month_options = (1..=12)
        .map(|m| {
            view! {
                <option class="bg-slate-900" value=m.to_string() selected=move || shown_month() == m>
                    {format!("Tháng {m}")}
                </option>
            }
        })
        .collect_view();

    let on_month_change = move |ev: leptos::ev::Event| {
        if let Ok(m) = event_target_value(&ev).parse::<i32>() {
            month.set(Some(m));
        }
    };

    view! {
        <PageHeader
            title="Tổng quan"
            description="Tình trạng bảo trì thiết bị theo năm và tháng được chọn"
        >
            <select
                class="h-9 rounded-full border border-white/10 bg-slate-900/60 px-4 text-xs font-medium text-slate-100 focus:outline-none focus:ring-2 focus:ring-cyan-400/40"
                aria-label="Chọn tháng"
                on:change=on_month_change
            >
                {month_options}
            </select>
            <a
                href="/import-export"
                class="inline-flex h-9 items-center gap-2 rounded-full bg-white px-4 text-xs font-medium text-slate-900 transition hover:bg-slate-200"
            >
                <Icon kind=IconKind::Download class="size-4" />
                "Xuất dữ liệu"
            </a>
        </PageHeader>

        <Transition fallback=|| view! { <TableSkeleton /> }>
            {move || {
                data.get().map(|result| match result {
                    Ok(d) => view! { <DashboardBody data=d /> }.into_any(),
                    Err(e) => view! {
                        <ErrorNotice title="Không tải được số liệu tổng quan." message=e.to_string() />
                    }
                    .into_any(),
                })
            }}
        </Transition>
    }
}

#[component]
fn DashboardBody(data: DashboardData) -> impl IntoView {
    let year = data.year;
    let month = data.month;
    let a = data.annual.clone();
    let w = data.weekly.clone();
    let e = data.executions.clone();

    // Ba thẻ thực hiện chỉ có số khi đã có ít nhất một bản ghi thực hiện trong năm
    let has_exec = e.total > 0;
    let exec_empty = "Chưa có dữ liệu thực hiện";

    let stale_note = (data.stale_schedules > 0).then(|| {
        view! {
            <CardNote text=format!(
                "{} lịch tuần đã qua chưa được cập nhật kết quả",
                fmt_int(data.stale_schedules)
            ) />
        }
    });
    let marks_note = a.has_plan.then(|| {
        view! { <CardNote text=format!("Kế hoạch năm: {} lượt bảo trì", fmt_int(a.year_marks)) /> }
    });

    let upcoming = if data.upcoming.is_empty() {
        view! { <p class="py-10 text-center text-sm text-slate-500">"Không có lịch tuần nào sắp tới."</p> }
            .into_any()
    } else {
        let rows = data
            .upcoming
            .into_iter()
            .map(|item| {
                let href = format!("/equipment/{}", item.code);
                view! {
                    <li class="flex items-start justify-between gap-3 py-3">
                        <div class="min-w-0">
                            <a href=href class="font-mono text-xs text-cyan-300 hover:text-cyan-200">{item.code}</a>
                            <p class="truncate text-sm text-slate-100">{item.name}</p>
                        </div>
                        <div class="shrink-0 text-right">
                            <p class="text-xs text-slate-300">{item.week_label}</p>
                            <span class="mt-1 inline-block rounded-full bg-white/5 px-2 py-0.5 text-[11px] text-slate-400">
                                {item.group_name}
                            </span>
                        </div>
                    </li>
                }
            })
            .collect_view();
        view! { <ul class="divide-y divide-white/5">{rows}</ul> }.into_any()
    };

    let recent = if data.recent.is_empty() {
        view! { <p class="py-10 text-center text-sm text-slate-500">"Chưa có hoạt động nào."</p> }.into_any()
    } else {
        let rows = data
            .recent
            .into_iter()
            .map(|item| {
                let meta = format!(
                    "{} · {}",
                    item.when,
                    item.who.unwrap_or_else(|| "Hệ thống".to_string())
                );
                view! {
                    <li class="py-3">
                        <p class="text-sm text-slate-100">{item.summary.unwrap_or_default()}</p>
                        <p class="mt-0.5 text-xs text-slate-500">{meta}</p>
                    </li>
                }
            })
            .collect_view();
        view! { <ul class="divide-y divide-white/5">{rows}</ul> }.into_any()
    };
        // Biểu đồ cột chỉ hiện thông báo khi năm đó chưa có kế hoạch năm
    let chart_message = if a.has_plan {
        String::new()
    } else {
        format!("Chưa có kế hoạch năm {year}")
    };
        // Lấy sẵn các giá trị dùng trong nhiều thẻ, vì nội dung mỗi thẻ là một hàm `move`
    let equipment_total = data.equipment_total;
    let group_count = data.groups.len();
    let groups = data.groups;
    let monthly_plan = data.monthly_plan;
    view! {
        <div class="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-3">
            <StatCard label="Tổng số thiết bị" icon=IconKind::Equipment tile_class="bg-cyan-400/15 text-cyan-300">
                                <SourceLine source="Đang quản lý" value=Some(equipment_total) empty="" unit="thiết bị" />
                <CardNote text=format!("{group_count} nhóm thiết bị") />
            </StatCard>

            <StatCard
                label=format!("Cần bảo trì trong năm {year}")
                icon=IconKind::CalendarYear
                tile_class="bg-blue-400/15 text-blue-300"
            >
                <SourceLine
                    source="Theo kế hoạch năm"
                    value=a.has_plan.then_some(a.year_devices)
                    empty=format!("Chưa có kế hoạch năm {year}")
                    unit="thiết bị"
                />
                <SourceLine
                    source="Theo lịch tuần"
                    value=(w.year_entries > 0).then_some(w.year_devices)
                    empty=format!("Chưa có lịch tuần năm {year}")
                    unit="thiết bị"
                />
                {marks_note}
            </StatCard>

            <StatCard
                label=format!("Cần bảo trì trong tháng {month}/{year}")
                icon=IconKind::CalendarMonth
                tile_class="bg-violet-400/15 text-violet-300"
            >
                <SourceLine
                    source="Theo kế hoạch năm"
                    value=a.has_plan.then_some(a.month_devices)
                    empty=format!("Chưa có kế hoạch năm {year}")
                    unit="thiết bị"
                />
                <SourceLine
                    source="Theo lịch tuần"
                    value=(w.month_entries > 0).then_some(w.month_devices)
                    empty="Chưa có lịch tuần trong tháng này"
                    unit="thiết bị"
                />
            </StatCard>

            <StatCard label="Công việc đã hoàn thành" icon=IconKind::Check tile_class="bg-emerald-400/15 text-emerald-300">
                <SourceLine source=format!("Năm {year}") value=has_exec.then_some(e.completed) empty=exec_empty unit="việc" />
            </StatCard>

            <StatCard label="Công việc chưa hoàn thành" icon=IconKind::History tile_class="bg-amber-400/15 text-amber-300">
                <SourceLine source=format!("Năm {year}") value=has_exec.then_some(e.open) empty=exec_empty unit="việc" />
            </StatCard>

            <StatCard label="Công việc quá hạn" icon=IconKind::Alert tile_class="bg-rose-400/15 text-rose-300">
                <SourceLine source=format!("Năm {year}") value=has_exec.then_some(e.overdue) empty=exec_empty unit="việc" />
                {stale_note}
            </StatCard>
        </div>

        <div class="mt-4 grid grid-cols-1 gap-4 lg:grid-cols-3">
            <div class="lg:col-span-2">
                <ChartCard
                    title="Kế hoạch bảo trì theo tháng"
                    subtitle=format!("Số thiết bị cần bảo trì mỗi tháng · theo kế hoạch năm {year}")
                >
                                                            <BarChart
                        counts=monthly_plan
                        selected=month
                        empty_message=chart_message
                    />
                </ChartCard>
            </div>
            <ChartCard title="Phân bổ theo nhóm thiết bị" subtitle="Tỷ trọng số thiết bị của từng nhóm">
                                <GroupDonut groups=groups />
            </ChartCard>
        </div>

        <div class="mt-4 grid grid-cols-1 gap-4 lg:grid-cols-2">
            <ChartCard title="Sắp đến hạn" subtitle="Lịch tuần chưa kết thúc, tính từ hôm nay">
                {upcoming}
            </ChartCard>
            <ChartCard title="Hoạt động gần đây" subtitle="Nhập dữ liệu và thay đổi dữ liệu mới nhất">
                {recent}
            </ChartCard>
        </div>
    }
}