use leptos::prelude::*;

use super::icons::{Icon, IconKind};

#[component]
pub fn AuthShell(
    title: &'static str,
    subtitle: &'static str,
    children: Children,
) -> impl IntoView {
    view! {
        <div class="relative flex min-h-screen items-center justify-center overflow-hidden bg-[#0a0f1c] px-4 py-10 text-slate-100">
            <div class="pointer-events-none fixed -top-40 left-1/3 size-[40rem] rounded-full bg-cyan-500/10 blur-3xl"></div>
            <div class="pointer-events-none fixed -bottom-40 right-0 size-[36rem] rounded-full bg-blue-600/10 blur-3xl"></div>

            <div class="relative w-full max-w-md animate-fade-up rounded-[2rem] border border-white/10 bg-white/[0.03] p-8 shadow-[0_20px_80px_rgba(0,0,0,0.45)] backdrop-blur-sm">
                <div class="mb-6 flex items-center gap-3">
                    <div class="flex size-11 items-center justify-center rounded-2xl bg-cyan-400 text-slate-950">
                        <Icon kind=IconKind::Equipment />
                    </div>
                    <div class="leading-tight">
                        <p class="text-sm font-semibold text-white">"Bảo trì thiết bị"</p>
                        <p class="text-xs text-slate-400">"Maintenance Dashboard"</p>
                    </div>
                </div>
                <h1 class="text-2xl font-semibold tracking-tight text-white">{title}</h1>
                <p class="mb-6 mt-1 text-sm text-slate-400">{subtitle}</p>
                {children()}
            </div>
        </div>
    }
}