use leptos::prelude::*;

use super::format::{fmt_int, fmt_percent};
use crate::api::dashboard::GroupCount;

fn f(v: f64) -> String {
    format!("{v:.1}")
}

/// Bước chia của trục tung: chọn số "tròn" nhỏ nhất sao cho 4 vạch phủ hết giá trị lớn nhất.
pub fn nice_step(max: i64) -> i64 {
    const STEPS: [i64; 15] = [1, 2, 5, 10, 20, 25, 50, 100, 200, 250, 500, 1000, 2000, 5000, 10000];
    STEPS
        .iter()
        .copied()
        .find(|s| s * 4 >= max)
        .unwrap_or(((max + 3) / 4).max(1))
}

/// Biểu đồ cột 12 tháng, vẽ bằng SVG. Cột của tháng đang chọn có màu nổi bật.
#[component]
pub fn BarChart(
    counts: Vec<i64>,
    selected: i32,
    #[prop(optional, into)] empty_message: String,
) -> impl IntoView {
    const WIDTH: f64 = 600.0;
    const HEIGHT: f64 = 240.0;
    const LEFT: f64 = 40.0;
    const TOP: f64 = 16.0;
    const BOTTOM: f64 = 28.0;

    let max = counts.iter().copied().max().unwrap_or(0);
    let step = nice_step(max);
    let axis_max = (step * 4) as f64;
    let plot_h = HEIGHT - TOP - BOTTOM;
    let slot = (WIDTH - LEFT) / 12.0;
    let bar_w = slot * 0.6;
    let y_of = move |v: f64| TOP + plot_h * (1.0 - v / axis_max);

    let grid = (0..=4)
        .map(|i| {
            let value = step * i;
            let y = y_of(value as f64);
            view! {
                <line x1=f(LEFT) y1=f(y) x2=f(WIDTH) y2=f(y) stroke="currentColor" stroke-width="1" stroke-dasharray="4 6" class="text-white/10" />
                <text x=f(LEFT - 8.0) y=f(y + 3.5) text-anchor="end" font-size="10" class="fill-slate-500">
                    {fmt_int(value)}
                </text>
            }
        })
        .collect_view();

    let bars = counts
        .iter()
        .enumerate()
        .map(|(i, &v)| {
            let month = (i + 1) as i32;
            let x = LEFT + slot * i as f64 + (slot - bar_w) / 2.0;
            let min_h = if v > 0 { 2.0 } else { 0.0 };
            let h = (plot_h * v as f64 / axis_max).max(min_h);
            let y = TOP + plot_h - h;
            let is_selected = month == selected;
            let bar_class = if is_selected { "fill-cyan-400" } else { "fill-blue-500/60" };
            let label_class = if is_selected { "fill-cyan-300" } else { "fill-slate-500" };
            view! {
                <g>
                    <rect x=f(x) y=f(y) width=f(bar_w) height=f(h) rx="5" class=bar_class />
                    {(v > 0).then(|| view! {
                        <text x=f(x + bar_w / 2.0) y=f(y - 5.0) text-anchor="middle" font-size="10" class="fill-slate-300">
                            {v}
                        </text>
                    })}
                    <text x=f(x + bar_w / 2.0) y=f(HEIGHT - 8.0) text-anchor="middle" font-size="10" class=label_class>
                        {format!("T{month}")}
                    </text>
                </g>
            }
        })
        .collect_view();

        // Chuỗi rỗng = không có thông báo
    let message = (!empty_message.is_empty()).then(|| {
        view! {
            <div class="absolute inset-0 flex items-center justify-center">
                <p class="rounded-full border border-white/10 bg-slate-900/90 px-4 py-1.5 text-xs text-slate-300">
                    {empty_message}
                </p>
            </div>
        }
    });

    view! {
        <div class="relative">
            <svg viewBox="0 0 600 240" class="w-full" role="img" aria-label="Số thiết bị cần bảo trì theo tháng">
                {grid}
                {bars}
            </svg>
            {message}
        </div>
    }
}

/// (màu vòng, màu chấm chú thích). Viết trọn chuỗi class để Tailwind nhận ra.
const PALETTE: [(&str, &str); 7] = [
    ("stroke-cyan-400", "bg-cyan-400"),
    ("stroke-blue-500", "bg-blue-500"),
    ("stroke-violet-400", "bg-violet-400"),
    ("stroke-emerald-400", "bg-emerald-400"),
    ("stroke-amber-400", "bg-amber-400"),
    ("stroke-rose-400", "bg-rose-400"),
    ("stroke-slate-400", "bg-slate-400"),
];

/// Chu vi vòng tròn bán kính 48: 2 × π × 48.
const CIRCUMFERENCE: f64 = 301.5929;

/// Biểu đồ vành khuyên theo nhóm thiết bị, kèm chú thích.
#[component]
pub fn GroupDonut(groups: Vec<GroupCount>) -> impl IntoView {
    let total: i64 = groups.iter().map(|g| g.count).sum();
    let many = groups.len() > 1;

    // (độ dài cung, vị trí bắt đầu) của từng nhóm; chừa khe nhỏ giữa các cung
    let mut segments: Vec<(f64, f64)> = Vec::new();
    let mut offset = 0.0;
    for g in &groups {
        let len = if total > 0 {
            g.count as f64 / total as f64 * CIRCUMFERENCE
        } else {
            0.0
        };
        let gap = if many { 2.0 } else { 0.0 };
        segments.push(((len - gap).max(0.5), offset));
        offset += len;
    }

    let rings = segments
        .iter()
        .enumerate()
        .map(|(i, &(dash, start))| {
            let (stroke, _) = PALETTE[i % PALETTE.len()];
            view! {
                <circle
                    cx="60"
                    cy="60"
                    r="48"
                    fill="none"
                    stroke-width="14"
                    stroke-dasharray=format!("{} {}", f(dash), f(CIRCUMFERENCE - dash))
                    stroke-dashoffset=f(-start)
                    class=stroke
                />
            }
        })
        .collect_view();

    let legend = groups
        .iter()
        .enumerate()
        .map(|(i, g)| {
            let (_, dot) = PALETTE[i % PALETTE.len()];
            let name = g.name.clone();
            let value = format!("{} · {}", fmt_int(g.count), fmt_percent(g.count, total));
            view! {
                <li class="flex items-center justify-between gap-3 text-sm">
                    <span class="flex min-w-0 items-center gap-2 text-slate-300">
                        <span class=format!("size-2.5 shrink-0 rounded-full {dot}")></span>
                        <span class="truncate">{name}</span>
                    </span>
                    <span class="shrink-0 text-xs text-slate-400">{value}</span>
                </li>
            }
        })
        .collect_view();

    view! {
        <div class="relative mx-auto flex size-44 items-center justify-center">
            <svg viewBox="0 0 120 120" class="size-full -rotate-90" aria-hidden="true">
                <circle cx="60" cy="60" r="48" fill="none" stroke-width="14" class="stroke-white/10" />
                {rings}
            </svg>
            <div class="absolute text-center">
                <p class="text-2xl font-semibold text-white">{fmt_int(total)}</p>
                <p class="text-xs text-slate-400">"thiết bị"</p>
            </div>
        </div>
        <ul class="mt-5 space-y-2">{legend}</ul>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn axis_step_covers_maximum() {
        assert_eq!(nice_step(0), 1);
        assert_eq!(nice_step(4), 1);
        assert_eq!(nice_step(9), 5);
        assert_eq!(nice_step(100), 25);
        assert_eq!(nice_step(161), 50); // dữ liệu thật: tháng cao nhất có 161 thiết bị
        assert!(nice_step(1_000_000) * 4 >= 1_000_000);
    }
}