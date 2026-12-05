use leptos::prelude::*;

use crate::api::auth::login;
use crate::browser::hard_navigate;
use crate::components::auth_shell::AuthShell;
use crate::components::form::TextField;

#[component]
pub fn LoginPage() -> impl IntoView {
    let username = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let error = RwSignal::new(None::<String>);

    let login_action = Action::new(|input: &(String, String)| {
        let (username, password) = input.clone();
        async move { login(username, password).await }
    });
    let pending = login_action.pending();

    // Phản ứng với kết quả đăng nhập (chỉ chạy phía trình duyệt)
    Effect::new(move |_| match login_action.value().get() {
        Some(Ok(r)) if r.ok => {
            hard_navigate(if r.must_change_password { "/change-password" } else { "/dashboard" });
        }
        Some(Ok(r)) => error.set(Some(r.message)),
        Some(Err(_)) => error.set(Some("Không kết nối được máy chủ. Vui lòng thử lại.".to_string())),
        None => {}
    });

    let on_submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        error.set(None);
        if username.get().trim().is_empty() || password.get().is_empty() {
            error.set(Some("Vui lòng nhập tên đăng nhập và mật khẩu.".to_string()));
            return;
        }
        login_action.dispatch((username.get(), password.get()));
    };

    view! {
        <AuthShell title="Đăng nhập" subtitle="Dùng tài khoản do quản trị viên cấp.">
            <form class="space-y-4" on:submit=on_submit>
                <TextField label="Tên đăng nhập" value=username autocomplete="username" />
                <TextField label="Mật khẩu" value=password kind="password" autocomplete="current-password" />

                <p
                    class="rounded-xl border border-rose-400/30 bg-rose-400/10 px-3.5 py-2.5 text-sm text-rose-200"
                    class:hidden=move || error.get().is_none()
                    role="alert"
                >
                    {move || error.get()}
                </p>

                <button
                    type="submit"
                    class="h-11 w-full rounded-xl bg-cyan-400 text-sm font-semibold text-slate-950 transition hover:bg-cyan-300 disabled:cursor-not-allowed disabled:opacity-60"
                    disabled=move || pending.get()
                >
                    {move || if pending.get() { "Đang đăng nhập..." } else { "Đăng nhập" }}
                </button>
            </form>
            <p class="mt-5 text-center text-xs text-slate-500">
                "Quên mật khẩu? Liên hệ quản trị viên để được đặt lại."
            </p>
        </AuthShell>
    }
}