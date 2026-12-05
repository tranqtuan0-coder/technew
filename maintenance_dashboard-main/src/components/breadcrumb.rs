use leptos::prelude::*;
use leptos_router::hooks::use_location;

use super::icons::{Icon, IconKind};
use super::nav::breadcrumb;

#[component]
pub fn Breadcrumb() -> impl IntoView {
    let location = use_location();

    let crumbs = move || {
        let items = breadcrumb(&location.pathname.get());
        let last = items.len().saturating_sub(1);
        items
            .into_iter()
            .enumerate()
            .map(|(i, label)| {
                let is_last = i == last;
                let class = if is_last { "font-medium text-slate-200" } else { "text-slate-500" };
                view! {
                    <span class=class>{label}</span>
                    {(!is_last).then(|| view! { <Icon kind=IconKind::ChevronRight class="size-3.5 text-slate-600" /> })}
                }
            })
            .collect_view()
    };

    view! {
        <nav class="mb-3 flex items-center gap-1 text-xs" aria-label="Breadcrumb">
            {crumbs}
        </nav>
    }
}