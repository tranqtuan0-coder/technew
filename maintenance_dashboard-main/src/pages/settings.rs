use leptos::prelude::*;

use crate::api::auth::CurrentUser;
use crate::api::settings::{role_badge_class, role_label};
use crate::components::equipment_table::TableSkeleton;
use crate::components::page::PageHeader;
use crate::components::segmented::Segmented;
use crate::components::settings_accounts::AccountsPanel;
use crate::components::settings_logs::{AuditPanel, ExportLogPanel, LoginLogPanel};
use crate::state::UserContext;

static ADMIN_TABS: &[&str] = &[
    "Tài khoản của tôi",
    "Người dùng",
    "Nhật ký thay đổi",
    "Nhật ký tải dữ liệu",
    "Nhật ký đăng nhập",
];

#[component]
pub fn SettingsPage() -> impl IntoView {
    let user = expect_context::<UserContext>();

    view! {
        <PageHeader
            title="Cài đặt"
            description="Thông tin tài khoản của bạn. Quản trị viên còn quản lý người dùng và xem nhật ký."
        />
        {move || match user.0.get() {
            None => view! { <TableSkeleton /> }.into_any(),
            Some(Ok(Some(u))) => {
                if u.is_admin() {
                    view! { <AdminSettings user=u /> }.into_any()
                } else {
                    view! { <MyAccount user=u /> }.into_any()
                }
            }
            _ => view! {
                <div class="rounded-2xl border border-rose-400/30 bg-rose-400/10 p-5 text-sm text-rose-200" role="alert">
                    "Không tải được thông tin tài khoản. Hãy tải lại trang."
                </div>
            }
            .into_any(),
        }}
    }
}

/// Thẻ thông tin tài khoản của chính người đang xem (mọi vai trò).
#[component]
fn MyAccount(user: CurrentUser) -> impl IntoView {
    let role_text = role_label(&user.role);
    let role_class = role_badge_class(&user.role);
    view! {
        <div class="max-w-xl rounded-2xl border border-white/10 bg-slate-900/60 p-6">
            <div class="flex items-center gap-4">
                <div class="flex size-14 items-center justify-center rounded-full bg-cyan-400 text-lg font-semibold text-slate-950">
                    {user.initials()}
                </div>
                <div>
                    <p class="text-lg font-semibold text-white">{user.full_name.clone()}</p>
                    <p class="font-mono text-xs text-slate-400">{format!("@{}", user.username)}</p>
                </div>
            </div>
            <dl class="mt-5 divide-y divide-white/5">
                <div class="flex items-center justify-between py-3">
                    <dt class="text-xs text-slate-400">"Vai trò"</dt>
                    <dd><span class=role_class>{role_text}</span></dd>
                </div>
            </dl>
            <a
                href="/change-password"
                class="mt-4 inline-flex h-10 items-center rounded-xl bg-cyan-400 px-5 text-sm font-semibold text-slate-950 transition hover:bg-cyan-300"
            >
                "Đổi mật khẩu"
            </a>
            <p class="mt-4 text-xs text-slate-500">
                "Quên mật khẩu hoặc cần đổi vai trò? Liên hệ quản trị viên."
            </p>
        </div>
    }
}

/// Quản trị viên: bốn thẻ. Mỗi thẻ chỉ được dựng (và chỉ gọi server) khi đang chọn.
#[component]
fn AdminSettings(user: CurrentUser) -> impl IntoView {
    let tab = RwSignal::new(1usize);
    let user_for_account = user.clone();

    view! {
        <div class="mb-4">
            <Segmented options=ADMIN_TABS selected=tab />
        </div>
                {move || match tab.get() {
            0 => view! { <MyAccount user=user_for_account.clone() /> }.into_any(),
            1 => view! { <AccountsPanel /> }.into_any(),
            2 => view! { <AuditPanel /> }.into_any(),
            3 => view! { <ExportLogPanel /> }.into_any(),
            _ => view! { <LoginLogPanel /> }.into_any(),
        }}
    }
}