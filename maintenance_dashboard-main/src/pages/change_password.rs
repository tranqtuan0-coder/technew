use leptos::prelude::*;

use crate::api::auth::change_password;
use crate::browser::hard_navigate;
use crate::components::auth_shell::AuthShell;
use crate::components::form::TextField;
use crate::state::UserContext;

#[component]
pub fn ChangePasswordPage() -> impl IntoView {
    let user = expect_context::<UserContext>();
    let current = RwSignal::new(String::new());
    let new_password = RwSignal::new(String::new());
    let confirm = RwSignal::new(String::new());
    let error = RwSignal::new(None::<String>);

    let action = Action::new(|input: &(String, String, String)| {
        let (current, new_password, confirm) = input.clone();
        async move { change_password(current, new_password, confirm).await }
    });
    let pending = action.pending();

    Effect::new(move |_| match action.value().get() {
        Some(Ok(r)) if r.ok => hard_navigate("/dashboard"),
        Some(Ok(r)) => error.set(Some(r.message)),
        Some(Err(_)) => error.set(Some("Không kết nối được máy chủ. Vui lòng thử lại.".to_string())),
        None => {}
    });

    let on_submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        error.set(None);
        if current.get().is_empty() || new_password.get().is_empty() {
            error.set(Some("Vui lòng nhập đầy đủ các ô.".to_string()));
            return;
        }
        if new_password.get() != confirm.get() {
            error.set(Some("Mật khẩu xác nhận không khớp.".to_string()));
            return;
        }
        action.dispatch((current.get(), new_password.get(), confirm.get()));
    };

    // Đang bị buộc đổi (mật khẩu tạm) hay tự nguyện đổi?
    let forced = move || user.0.get().and_then(|r| r.ok()).flatten().map(|u| u.must_change_password);

    view! {
        <AuthShell title="Đổi mật khẩu" subtitle="Mật khẩu mới cần ít nhất 10 ký tự, không chứa tên đăng nhập và không dùng mẫu dễ đoán.">
            <Suspense fallback=|| ()>
                {move || match forced() {
                    Some(true) => view! {
                        <p class="mb-4 rounded-xl border border-amber-400/30 bg-amber-400/10 px-3.5 py-2.5 text-sm text-amber-200">
                            "Bạn đang dùng mật khẩu tạm. Hãy đặt mật khẩu mới để tiếp tục."
                        </p>
                    }
                    .into_any(),
                    Some(false) => view! {
                        <a href="/dashboard" class="mb-4 inline-block text-sm text-cyan-300 hover:text-cyan-200">
                            "← Quay lại"
                        </a>
                    }
                    .into_any(),
                    None => ().into_any(),
                }}
            </Suspense>

            <form class="space-y-4" on:submit=on_submit>
                <TextField label="Mật khẩu hiện tại" value=current kind="password" autocomplete="current-password" />
                <TextField label="Mật khẩu mới" value=new_password kind="password" autocomplete="new-password" />
                <TextField label="Nhập lại mật khẩu mới" value=confirm kind="password" autocomplete="new-password" />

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
                    {move || if pending.get() { "Đang lưu..." } else { "Lưu mật khẩu mới" }}
                </button>
            </form>
        </AuthShell>
    }
}