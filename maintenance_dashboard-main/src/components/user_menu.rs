use leptos::prelude::*;

use crate::api::auth::logout;
use crate::browser::hard_navigate;
use crate::state::UserContext;

#[component]
pub fn UserMenu() -> impl IntoView {
    let user_ctx = expect_context::<UserContext>();
    let open = RwSignal::new(false);

    let logout_action = Action::new(|_: &()| async move { logout().await });
    Effect::new(move |_| {
        if logout_action.value().get().is_some() {
            hard_navigate("/login");
        }
    });

    view! {
        <Suspense fallback=|| view! { <div class="h-12 w-40 rounded-full border border-white/10 bg-slate-900/80"></div> }>
            {move || {
                user_ctx.0.get().and_then(|r| r.ok()).flatten().map(|user| {
                    let initials = user.initials();
                    let role = user.role_label();
                    let full_name = user.full_name.clone();
                    let username = user.username.clone();
                    view! {
                        <div class="relative">
                            <button
                                type="button"
                                class="flex items-center gap-3 rounded-full border border-white/10 bg-slate-900/80 p-1.5 shadow-2xl backdrop-blur-xl transition hover:border-white/20 sm:pr-5"
                                aria-haspopup="menu"
                                on:click=move |_| open.update(|o| *o = !*o)
                            >
                                <span class="flex size-9 items-center justify-center rounded-full bg-cyan-400 text-sm font-semibold text-slate-950">
                                    {initials}
                                </span>
                                <span class="hidden text-sm text-slate-300 sm:block">
                                    "Xin chào, "
                                    <span class="font-medium text-white">{full_name.clone()}</span>
                                </span>
                            </button>

                            // Lớp trong suốt: bấm ra ngoài thì đóng menu
                            <div class="fixed inset-0 z-40" class:hidden=move || !open.get() on:click=move |_| open.set(false)></div>

                            <div
                                class="absolute left-0 top-14 z-50 w-64 rounded-2xl border border-white/10 bg-slate-900/95 p-2 shadow-2xl backdrop-blur-xl"
                                //left-0 top-14 z-50 w-64 rounded-2xl border border-white/10 bg-slate-900/95 p-2 shadow-2xl backdrop-blur-xl lg:left-full lg:top-0 lg:ml-2
                                class:hidden=move || !open.get()
                                role="menu"
                            >
                                <div class="border-b border-white/10 px-3 pb-3 pt-2">
                                    <p class="text-sm font-medium text-white">{full_name.clone()}</p>
                                    <p class="text-xs text-slate-400">"@" {username.clone()}</p>
                                    <span class="mt-2 inline-flex rounded-full bg-cyan-400/15 px-2 py-0.5 text-[11px] font-medium text-cyan-300">
                                        {role}
                                    </span>
                                </div>
                                <a
                                    href="/change-password"
                                    role="menuitem"
                                    class="mt-1 block rounded-xl px-3 py-2 text-sm text-slate-300 transition hover:bg-white/5 hover:text-white"
                                    on:click=move |_| open.set(false)
                                >
                                    "Đổi mật khẩu"
                                </a>
                                <button
                                    type="button"
                                    role="menuitem"
                                    class="block w-full rounded-xl px-3 py-2 text-left text-sm text-rose-300 transition hover:bg-rose-400/10"
                                    on:click=move |_| { logout_action.dispatch(()); }
                                >
                                    "Đăng xuất"
                                </button>
                            </div>
                        </div>
                    }
                })
            }}
        </Suspense>
    }
}