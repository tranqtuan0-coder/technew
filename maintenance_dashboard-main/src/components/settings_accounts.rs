use leptos::prelude::*;

use super::equipment_table::{ErrorNotice, TableSkeleton};
use super::form::TextField;
use super::modal::Modal;
use super::toast::Toasts;
use crate::api::settings::{
    create_account, list_accounts, reset_account_password, role_badge_class, role_label, set_account_active,
    update_account, AccountItem, ROLES,unlock_account_login,
};
use crate::api::validate::{check_full_name, check_username};

const SELECT_CLASS: &str = "h-11 w-full rounded-xl border border-white/10 bg-slate-900/70 px-3 text-sm text-white focus:border-cyan-400 focus:outline-none focus:ring-2 focus:ring-cyan-400/30 disabled:opacity-60";
const LABEL_CLASS: &str = "mb-1.5 block text-xs font-medium text-slate-300";
const ERROR_CLASS: &str = "rounded-xl border border-rose-400/30 bg-rose-400/10 px-3.5 py-2.5 text-sm text-rose-200";
const CANCEL_CLASS: &str = "h-10 rounded-xl border border-white/10 px-4 text-sm text-slate-300 transition hover:bg-white/5 hover:text-white";
const SUBMIT_CLASS: &str = "h-10 rounded-xl bg-cyan-400 px-5 text-sm font-semibold text-slate-950 transition hover:bg-cyan-300 disabled:cursor-not-allowed disabled:opacity-60";
const DANGER_CLASS: &str = "h-10 rounded-xl bg-rose-500 px-5 text-sm font-semibold text-white transition hover:bg-rose-400 disabled:cursor-not-allowed disabled:opacity-60";

fn role_options(selected: RwSignal<String>) -> impl IntoView {
    ROLES
        .iter()
        .map(|&code| {
            view! {
                <option class="bg-slate-900" value=code selected=move || selected.get() == code>
                    {role_label(code)}
                </option>
            }
        })
        .collect_view()
}

const NETWORK_ERROR: &str = "Không kết nối được máy chủ. Vui lòng thử lại.";

/// Hộp thoại hiện mật khẩu tạm. Chỉ hiện một lần: đóng lại là không xem được nữa.
#[component]
fn CredentialModal(username: String, password: String, on_close: Callback<()>) -> impl IntoView {
    view! {
        <Modal title="Mật khẩu tạm" on_close=on_close>
            <p class="text-sm text-slate-300">
                "Gửi mật khẩu này cho " <span class="font-mono text-white">{username}</span>
                ". Họ sẽ phải đổi mật khẩu ở lần đăng nhập đầu tiên."
            </p>
            <p class="mt-4 select-all rounded-xl border border-white/10 bg-slate-950/60 px-4 py-3 text-center font-mono text-xl tracking-wider text-cyan-300">
                {password}
            </p>
            <p class="mt-3 rounded-xl border border-amber-400/30 bg-amber-400/10 px-3.5 py-2.5 text-xs text-amber-200">
                "Mật khẩu này chỉ hiện một lần và không được lưu ở đâu cả. Hãy chép lại trước khi đóng. Nếu mất, hãy đặt lại mật khẩu."
            </p>
            <div class="mt-6 flex justify-end">
                <button type="button" class=SUBMIT_CLASS on:click=move |_| on_close.run(())>
                    "Tôi đã ghi lại"
                </button>
            </div>
        </Modal>
    }
}

#[component]
fn CreateAccountModal(on_close: Callback<()>, on_created: Callback<(String, String)>) -> impl IntoView {
    let toasts = expect_context::<Toasts>();
    let username = RwSignal::new(String::new());
    let full_name = RwSignal::new(String::new());
    let role = RwSignal::new("VIEWER".to_string());
    let error = RwSignal::new(None::<String>);

    let action = Action::new(move |input: &(String, String, String)| {
        let (username, full_name, role) = input.clone();
        async move { create_account(username, full_name, role).await }
    });
    let pending = action.pending();

    Effect::new(move |_| match action.value().get() {
        Some(Ok(r)) if r.ok => {
            toasts.push(true, r.message.clone());
            on_created.run((username.get_untracked().trim().to_lowercase(), r.temp_password.clone()));
        }
        Some(Ok(r)) => error.set(Some(r.message)),
        Some(Err(_)) => error.set(Some(NETWORK_ERROR.to_string())),
        None => {}
    });

    let on_submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        error.set(None);
        let name = username.get().trim().to_lowercase();
        if let Err(m) = check_username(&name) {
            error.set(Some(m));
            return;
        }
        if let Err(m) = check_full_name(&full_name.get()) {
            error.set(Some(m));
            return;
        }
        action.dispatch((name, full_name.get(), role.get()));
    };

    let options = role_options(role);

    view! {
        <Modal title="Thêm tài khoản" on_close=on_close>
            <form class="space-y-4" on:submit=on_submit>
                <TextField label="Tên đăng nhập (chữ thường không dấu)" value=username />
                <TextField label="Họ tên" value=full_name />
                <label class="block">
                    <span class=LABEL_CLASS>"Vai trò"</span>
                    <select class=SELECT_CLASS on:change=move |ev| role.set(event_target_value(&ev))>
                        {options}
                    </select>
                </label>
                <p class="text-xs text-slate-500">
                    "Hệ thống tự tạo mật khẩu tạm và chỉ hiện một lần sau khi tạo."
                </p>
                <p class=ERROR_CLASS class:hidden=move || error.get().is_none() role="alert">
                    {move || error.get()}
                </p>
                <div class="flex justify-end gap-2 pt-2">
                    <button type="button" class=CANCEL_CLASS on:click=move |_| on_close.run(())>"Hủy"</button>
                    <button type="submit" class=SUBMIT_CLASS disabled=move || pending.get()>
                        {move || if pending.get() { "Đang tạo..." } else { "Tạo tài khoản" }}
                    </button>
                </div>
            </form>
        </Modal>
    }
}

#[component]
fn EditAccountModal(item: AccountItem, on_close: Callback<()>, on_saved: Callback<()>) -> impl IntoView {
    let toasts = expect_context::<Toasts>();
    let is_me = item.is_me;
    let user_id = item.id.clone();
    let username = item.username.clone();

    let full_name = RwSignal::new(item.full_name.clone());
    let role = RwSignal::new(item.role.clone());
    let error = RwSignal::new(None::<String>);

    let action = Action::new(move |input: &(String, String)| {
        let (full_name, role) = input.clone();
        let user_id = user_id.clone();
        async move { update_account(user_id, full_name, role).await }
    });
    let pending = action.pending();

    Effect::new(move |_| match action.value().get() {
        Some(Ok(r)) if r.ok => {
            toasts.push(true, r.message.clone());
            on_saved.run(());
        }
        Some(Ok(r)) => error.set(Some(r.message)),
        Some(Err(_)) => error.set(Some(NETWORK_ERROR.to_string())),
        None => {}
    });

    let on_submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        error.set(None);
        if let Err(m) = check_full_name(&full_name.get()) {
            error.set(Some(m));
            return;
        }
        action.dispatch((full_name.get(), role.get()));
    };

    let options = role_options(role);

    view! {
        <Modal title="Sửa tài khoản" on_close=on_close>
            <form class="space-y-4" on:submit=on_submit>
                <p class="rounded-xl border border-white/10 bg-white/[0.03] px-3.5 py-2.5 text-sm text-slate-300">
                    "Tên đăng nhập: " <span class="font-mono text-white">{username}</span>
                </p>
                <TextField label="Họ tên" value=full_name />
                <label class="block">
                    <span class=LABEL_CLASS>"Vai trò"</span>
                    <select
                        class=SELECT_CLASS
                        disabled=is_me
                        on:change=move |ev| role.set(event_target_value(&ev))
                    >
                        {options}
                    </select>
                </label>
                {is_me.then(|| view! {
                    <p class="text-xs text-slate-500">"Bạn không thể tự đổi vai trò của chính mình."</p>
                })}
                <p class="text-xs text-slate-500">
                    "Đổi vai trò sẽ đăng xuất người này khỏi mọi thiết bị để quyền mới có hiệu lực ngay."
                </p>
                <p class=ERROR_CLASS class:hidden=move || error.get().is_none() role="alert">
                    {move || error.get()}
                </p>
                <div class="flex justify-end gap-2 pt-2">
                    <button type="button" class=CANCEL_CLASS on:click=move |_| on_close.run(())>"Hủy"</button>
                    <button type="submit" class=SUBMIT_CLASS disabled=move || pending.get()>
                        {move || if pending.get() { "Đang lưu..." } else { "Lưu thay đổi" }}
                    </button>
                </div>
            </form>
        </Modal>
    }
}

#[component]
fn ResetPasswordModal(
    item: AccountItem,
    on_close: Callback<()>,
    on_done: Callback<(String, String)>,
) -> impl IntoView {
    let toasts = expect_context::<Toasts>();
    let error = RwSignal::new(None::<String>);
    let user_id = item.id.clone();
    let username = item.username.clone();
    let username_for_effect = item.username.clone();

    let action = Action::new(move |_: &()| {
        let user_id = user_id.clone();
        async move { reset_account_password(user_id).await }
    });
    let pending = action.pending();

    Effect::new(move |_| match action.value().get() {
        Some(Ok(r)) if r.ok => {
            toasts.push(true, r.message.clone());
            on_done.run((username_for_effect.clone(), r.temp_password.clone()));
        }
        Some(Ok(r)) => error.set(Some(r.message)),
        Some(Err(_)) => error.set(Some(NETWORK_ERROR.to_string())),
        None => {}
    });

    view! {
        <Modal title="Đặt lại mật khẩu?" on_close=on_close>
            <p class="text-sm leading-relaxed text-slate-300">
                "Tạo mật khẩu tạm mới cho "
                <span class="font-medium text-white">{item.full_name.clone()}</span>
                " ("
                <span class="font-mono">{username}</span>
                "). Họ sẽ bị đăng xuất khỏi mọi thiết bị và phải đổi mật khẩu khi đăng nhập lần tới."
            </p>
            <p class=format!("mt-4 {ERROR_CLASS}") class:hidden=move || error.get().is_none() role="alert">
                {move || error.get()}
            </p>
            <div class="mt-6 flex justify-end gap-2">
                <button type="button" class=CANCEL_CLASS on:click=move |_| on_close.run(())>"Hủy"</button>
                <button
                    type="button"
                    class=SUBMIT_CLASS
                    disabled=move || pending.get()
                    on:click=move |_| { action.dispatch(()); }
                >
                    {move || if pending.get() { "Đang đặt lại..." } else { "Đặt lại mật khẩu" }}
                </button>
            </div>
        </Modal>
    }
}

#[component]
fn ToggleActiveModal(item: AccountItem, on_close: Callback<()>, on_done: Callback<()>) -> impl IntoView {
    let toasts = expect_context::<Toasts>();
    let error = RwSignal::new(None::<String>);
    let user_id = item.id.clone();
    let lock = item.is_active; // đang hoạt động thì bấm là khóa
    let title = if lock { "Khóa tài khoản?" } else { "Mở khóa tài khoản?" };
    let button_text = if lock { "Khóa tài khoản" } else { "Mở khóa" };
    let button_class = if lock { DANGER_CLASS } else { SUBMIT_CLASS };

    let action = Action::new(move |_: &()| {
        let user_id = user_id.clone();
        async move { set_account_active(user_id, !lock).await }
    });
    let pending = action.pending();

    Effect::new(move |_| match action.value().get() {
        Some(Ok(r)) if r.ok => {
            toasts.push(true, r.message.clone());
            on_done.run(());
        }
        Some(Ok(r)) => error.set(Some(r.message)),
        Some(Err(_)) => error.set(Some(NETWORK_ERROR.to_string())),
        None => {}
    });

    view! {
        <Modal title=title on_close=on_close>
            <p class="text-sm leading-relaxed text-slate-300">
                {if lock {
                    "Người này sẽ bị đăng xuất khỏi mọi thiết bị và không đăng nhập được cho đến khi bạn mở khóa. Dữ liệu và lịch sử của họ vẫn được giữ nguyên."
                } else {
                    "Người này sẽ đăng nhập được trở lại bằng mật khẩu hiện có."
                }}
            </p>
            <p class="mt-2 text-sm text-slate-400">
                {item.full_name.clone()} " (" <span class="font-mono">{item.username.clone()}</span> ")"
            </p>
            <p class=format!("mt-4 {ERROR_CLASS}") class:hidden=move || error.get().is_none() role="alert">
                {move || error.get()}
            </p>
            <div class="mt-6 flex justify-end gap-2">
                <button type="button" class=CANCEL_CLASS on:click=move |_| on_close.run(())>"Hủy"</button>
                <button
                    type="button"
                    class=button_class
                    disabled=move || pending.get()
                    on:click=move |_| { action.dispatch(()); }
                >
                    {move || if pending.get() { "Đang xử lý..." } else { button_text }}
                </button>
            </div>
        </Modal>
    }
}

#[component]
fn AccountRow(
    item: AccountItem,
    on_edit: Callback<AccountItem>,
    on_reset: Callback<AccountItem>,
    on_toggle: Callback<AccountItem>,
    on_unlock: Callback<AccountItem>,
) -> impl IntoView {
    let for_edit = item.clone();
    let for_reset = item.clone();
    let for_toggle = item.clone();
    let for_unlock = item.clone();
    let AccountItem {
        username,
        full_name,
        role,
        must_change_password,
        is_active,
        last_login,
        is_me,
        lock_minutes,
        ..
    } = item;

    let role_text = role_label(&role);
    let role_class = role_badge_class(&role);
    let status_class = if is_active {
        "inline-flex items-center whitespace-nowrap rounded-full bg-emerald-400/15 px-2.5 py-1 text-xs font-medium text-emerald-300"
    } else {
        "inline-flex items-center whitespace-nowrap rounded-full bg-rose-400/15 px-2.5 py-1 text-xs font-medium text-rose-300"
    };
    let status_text = if is_active { "Hoạt động" } else { "Đã khóa" };
    let login_text = if last_login.is_empty() { "Chưa đăng nhập".to_string() } else { last_login };
    let toggle_text = if is_active { "Khóa" } else { "Mở khóa" };
    let toggle_class = if is_active {
        "rounded-full border border-rose-400/30 px-3 py-1.5 text-xs text-rose-300 transition hover:bg-rose-400/10"
    } else {
        "rounded-full border border-emerald-400/30 px-3 py-1.5 text-xs text-emerald-300 transition hover:bg-emerald-400/10"
    };
    let is_locked_out = lock_minutes > 0;

    view! {
        <tr class="border-t border-white/5 transition hover:bg-white/[0.03]">
            <td class="px-3 py-3">
                <div class="flex items-center gap-2">
                    <span class="text-slate-100">{full_name}</span>
                    {is_me.then(|| view! {
                        <span class="rounded-full bg-cyan-400/15 px-2 py-0.5 text-[11px] font-medium text-cyan-300">"Bạn"</span>
                    })}
                </div>
            </td>
            <td class="px-3 py-3 font-mono text-xs text-slate-300">{username}</td>
            <td class="px-3 py-3"><span class=role_class>{role_text}</span></td>
            <td class="px-3 py-3">
                <span class=status_class>{status_text}</span>
                {is_locked_out.then(|| view! {
                    <span class="ml-2 rounded-full bg-amber-400/15 px-2 py-0.5 text-[11px] text-amber-300">
                        {format!("Khóa đăng nhập {lock_minutes} phút")}
                    </span>
                })}
            </td>
            <td class="px-3 py-3 text-xs text-slate-300">
                {login_text}
                {must_change_password.then(|| view! {
                    <span class="ml-2 rounded-full bg-amber-400/15 px-2 py-0.5 text-[11px] text-amber-300">"Chờ đổi mật khẩu"</span>
                })}
            </td>
            <td class="px-3 py-3">
                <div class="flex flex-wrap justify-end gap-2">
                    {is_locked_out.then(|| view! {
                        <button
                            type="button"
                            class="rounded-full border border-amber-400/30 px-3 py-1.5 text-xs text-amber-300 transition hover:bg-amber-400/10"
                            on:click=move |_| on_unlock.run(for_unlock.clone())
                        >
                            "Mở khóa đăng nhập"
                        </button>
                    })}
                    <button
                        type="button"
                        class="rounded-full border border-white/10 px-3 py-1.5 text-xs text-slate-200 transition hover:bg-white/10 hover:text-white"
                        on:click=move |_| on_edit.run(for_edit.clone())
                    >
                        "Sửa"
                    </button>
                    {(!is_me).then(|| view! {
                        <button
                            type="button"
                            class="rounded-full border border-white/10 px-3 py-1.5 text-xs text-slate-200 transition hover:bg-white/10 hover:text-white"
                            on:click=move |_| on_reset.run(for_reset.clone())
                        >
                            "Đặt lại mật khẩu"
                        </button>
                        <button type="button" class=toggle_class on:click=move |_| on_toggle.run(for_toggle.clone())>
                            {toggle_text}
                        </button>
                    })}
                </div>
            </td>
        </tr>
    }
}

#[component]
pub fn AccountsPanel() -> impl IntoView {
    let refresh = RwSignal::new(0u32);
    let accounts = Resource::new(move || refresh.get(), |_| list_accounts());

    let create_open = RwSignal::new(false);
    let editing = RwSignal::new(None::<AccountItem>);
    let resetting = RwSignal::new(None::<AccountItem>);
    let toggling = RwSignal::new(None::<AccountItem>);
    // Mật khẩu tạm vừa tạo: (tên đăng nhập, mật khẩu). Hiện một lần rồi bị xóa khỏi bộ nhớ.
    let credential = RwSignal::new(None::<(String, String)>);

    let on_edit = Callback::new(move |item: AccountItem| editing.set(Some(item)));
    let on_reset = Callback::new(move |item: AccountItem| resetting.set(Some(item)));
    let on_toggle = Callback::new(move |item: AccountItem| toggling.set(Some(item)));
    // Mở khóa đăng nhập (do nhập sai mật khẩu nhiều lần): thao tác nhẹ nên không cần hộp xác nhận
    let toasts = expect_context::<Toasts>();
    let unlock_action = Action::new(move |user_id: &String| {
        let user_id = user_id.clone();
        async move { unlock_account_login(user_id).await }
    });
    Effect::new(move |_| match unlock_action.value().get() {
        Some(Ok(r)) if r.ok => {
            toasts.push(true, r.message.clone());
            refresh.update(|n| *n += 1);
        }
        Some(Ok(r)) => toasts.push(false, r.message.clone()),
        Some(Err(_)) => toasts.push(false, NETWORK_ERROR),
        None => {}
    });
    let on_unlock = Callback::new(move |item: AccountItem| {
        unlock_action.dispatch(item.id.clone());
    });
    view! {
        <div class="mb-4 flex flex-wrap items-center justify-between gap-3">
            <p class="text-sm text-slate-400">
                {move || {
                    accounts.get().and_then(|r| r.ok()).map(|list| {
                        let total = list.len();
                        let active = list.iter().filter(|a| a.is_active).count();
                        let waiting = list.iter().filter(|a| a.must_change_password && a.is_active).count();
                        let never = list.iter().filter(|a| a.last_login.is_empty() && a.is_active).count();
                        format!(
                            "{total} tài khoản · {active} đang hoạt động · {waiting} chờ đổi mật khẩu tạm · {never} chưa từng đăng nhập"
                        )
                    })
                }}
            </p>
            <button
                type="button"
                class="inline-flex h-9 items-center gap-2 rounded-full bg-cyan-400 px-4 text-xs font-semibold text-slate-950 transition hover:bg-cyan-300"
                on:click=move |_| create_open.set(true)
            >
                "+ Thêm tài khoản"
            </button>
        </div>

        <Transition fallback=|| view! { <TableSkeleton /> }>
            {move || {
                accounts.get().map(|result| match result {
                    Ok(list) => {
                        let rows = list
                            .into_iter()
                            .map(|item| {
                                view! { <AccountRow item=item on_edit=on_edit on_reset=on_reset on_toggle=on_toggle on_unlock=on_unlock /> }
                            })
                            .collect_view();
                        view! {
                            <div class="overflow-hidden rounded-2xl border border-white/10 bg-slate-900/60">
                                <div class="overflow-x-auto">
                                    <table class="w-full min-w-[56rem] text-sm">
                                        <thead class="bg-white/[0.03] text-xs uppercase tracking-wide text-slate-400">
                                            <tr>
                                                <th class="px-3 py-3 text-left font-medium">"Họ tên"</th>
                                                <th class="px-3 py-3 text-left font-medium">"Tên đăng nhập"</th>
                                                <th class="px-3 py-3 text-left font-medium">"Vai trò"</th>
                                                <th class="px-3 py-3 text-left font-medium">"Trạng thái"</th>
                                                <th class="px-3 py-3 text-left font-medium">"Đăng nhập gần nhất"</th>
                                                <th class="px-3 py-3"></th>
                                            </tr>
                                        </thead>
                                        <tbody>{rows}</tbody>
                                    </table>
                                </div>
                            </div>
                        }
                        .into_any()
                    }
                    Err(e) => view! {
                        <ErrorNotice title="Không tải được danh sách tài khoản." message=e.to_string() />
                    }
                    .into_any(),
                })
            }}
        </Transition>

        {move || {
            create_open.get().then(|| view! {
                <CreateAccountModal
                    on_close=Callback::new(move |_| create_open.set(false))
                    on_created=Callback::new(move |(username, password): (String, String)| {
                        create_open.set(false);
                        credential.set(Some((username, password)));
                        refresh.update(|n| *n += 1);
                    })
                />
            })
        }}

        {move || {
            editing.get().map(|item| view! {
                <EditAccountModal
                    item=item
                    on_close=Callback::new(move |_| editing.set(None))
                    on_saved=Callback::new(move |_| {
                        editing.set(None);
                        refresh.update(|n| *n += 1);
                    })
                />
            })
        }}

        {move || {
            resetting.get().map(|item| view! {
                <ResetPasswordModal
                    item=item
                    on_close=Callback::new(move |_| resetting.set(None))
                    on_done=Callback::new(move |(username, password): (String, String)| {
                        resetting.set(None);
                        credential.set(Some((username, password)));
                        refresh.update(|n| *n += 1);
                    })
                />
            })
        }}

        {move || {
            toggling.get().map(|item| view! {
                <ToggleActiveModal
                    item=item
                    on_close=Callback::new(move |_| toggling.set(None))
                    on_done=Callback::new(move |_| {
                        toggling.set(None);
                        refresh.update(|n| *n += 1);
                    })
                />
            })
        }}

        {move || {
            credential.get().map(|(username, password)| view! {
                <CredentialModal
                    username=username
                    password=password
                    on_close=Callback::new(move |_| credential.set(None))
                />
            })
        }}
    }
}