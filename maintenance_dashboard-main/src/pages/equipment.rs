use leptos::prelude::*;
use leptos_router::hooks::use_navigate;

use crate::api::equipment::{
    equipment_filter_options, list_equipment, EquipmentFilter, EquipmentInput, FilterOptions,
};
use crate::components::equipment_form::{EquipmentFormModal, FormMode};
use crate::components::equipment_table::{EquipmentTable, ErrorNotice, TableSkeleton};
use crate::components::icons::{Icon, IconKind};
use crate::components::page::PageHeader;
use crate::state::UserContext;
use crate::components::form::FilterSelect;
use crate::api::export::equipment_query;
use crate::components::export_links::ExportLinks;
#[component]
fn FilterBar(
    filter: RwSignal<EquipmentFilter>,
    options: Resource<Result<FilterOptions, ServerFnError>>,
) -> impl IntoView {
    // Nội dung đang gõ; chỉ áp dụng khi bấm Tìm hoặc nhấn Enter
    let draft = RwSignal::new(String::new());

    let on_search = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let text = draft.get();
        filter.update(|f| {
            f.search = text;
            f.page = 1;
        });
    };
    let on_reset = move |_| {
        draft.set(String::new());
        filter.set(EquipmentFilter::default());
    };

    let groups = Signal::derive(move || {
        options.get().and_then(|r| r.ok()).map(|o| o.groups).unwrap_or_default()
    });
    let locations = Signal::derive(move || {
        options.get().and_then(|r| r.ok()).map(|o| o.locations).unwrap_or_default()
    });
    let frequencies = Signal::derive(move || {
        options.get().and_then(|r| r.ok()).map(|o| o.frequencies).unwrap_or_default()
    });

    view! {
        <div class="space-y-3 rounded-2xl border border-white/10 bg-slate-900/60 p-4">
            <form class="flex gap-2" on:submit=on_search>
                <div class="relative flex-1">
                    <span class="pointer-events-none absolute left-3.5 top-1/2 -translate-y-1/2 text-slate-400">
                        <Icon kind=IconKind::Search class="size-4" />
                    </span>
                    <input
                        type="search"
                        placeholder="Tìm theo ID, tên, vị trí hoặc mã thiết bị..."
                        class="h-11 w-full rounded-xl border border-white/10 bg-slate-900/70 pl-10 pr-3 text-sm text-white placeholder:text-slate-500 focus:border-cyan-400 focus:outline-none focus:ring-2 focus:ring-cyan-400/30"
                        prop:value=move || draft.get()
                        on:input=move |ev| draft.set(event_target_value(&ev))
                    />
                </div>
                <button
                    type="submit"
                    class="h-11 rounded-xl bg-cyan-400 px-5 text-sm font-semibold text-slate-950 transition hover:bg-cyan-300"
                >
                    "Tìm"
                </button>
            </form>

            <div class="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4">
                <FilterSelect
                    label="Nhóm thiết bị"
                    all_label="Tất cả nhóm"
                    value=Signal::derive(move || filter.with(|f| f.group.clone()))
                    options=groups
                    on_change=Callback::new(move |v: String| {
                        filter.update(|f| {
                            f.group = v;
                            f.page = 1;
                        })
                    })
                />
                <FilterSelect
                    label="Vị trí"
                    all_label="Tất cả vị trí"
                    value=Signal::derive(move || filter.with(|f| f.location.clone()))
                    options=locations
                    on_change=Callback::new(move |v: String| {
                        filter.update(|f| {
                            f.location = v;
                            f.page = 1;
                        })
                    })
                />
                <FilterSelect
                    label="Tần suất"
                    all_label="Tất cả tần suất"
                    value=Signal::derive(move || filter.with(|f| f.frequency.clone()))
                    options=frequencies
                    on_change=Callback::new(move |v: String| {
                        filter.update(|f| {
                            f.frequency = v;
                            f.page = 1;
                        })
                    })
                />
                <div class="flex items-end">
                    <button
                        type="button"
                        class="h-10 w-full rounded-xl border border-white/10 text-sm text-slate-300 transition hover:bg-white/5 hover:text-white"
                        on:click=on_reset
                    >
                        "Xóa bộ lọc"
                    </button>
                </div>
            </div>
        </div>
    }
}

#[component]
pub fn EquipmentPage() -> impl IntoView {
    let user = expect_context::<UserContext>();
    let filter = RwSignal::new(EquipmentFilter::default());
    let options = Resource::new(|| (), |_| equipment_filter_options());
    // Dữ liệu tự tải lại mỗi khi bộ lọc thay đổi
    let rows = Resource::new(move || filter.get(), |f| list_equipment(f));

    // Chỉ để ẩn/hiện nút; server vẫn kiểm tra quyền thật ở mỗi thao tác ghi
    let can_edit = move || {
        user.0
            .get()
            .and_then(|r| r.ok())
            .flatten()
            .map(|u| u.can_edit())
            .unwrap_or(false)
    };

    let create_open = RwSignal::new(false);
    let created = RwSignal::new(None::<String>);
    let navigate = use_navigate();
    // Thêm xong thì chuyển sang trang chi tiết của thiết bị vừa tạo
    Effect::new(move |_| {
        if let Some(code) = created.get() {
            navigate(&format!("/equipment/{code}"), Default::default());
        }
    });

    view! {
        <PageHeader
            title="Quản lý thiết bị"
            description="Tìm kiếm, lọc, thêm và chỉnh sửa thiết bị bảo trì"
        >            
        <ExportLinks dataset="equipment" query=Signal::derive(move || equipment_query(&filter.get())) />
            {move || {
                can_edit().then(|| view! {
                    <button
                        type="button"
                        class="inline-flex h-9 items-center gap-2 rounded-full bg-cyan-400 px-4 text-xs font-semibold text-slate-950 transition hover:bg-cyan-300"
                        on:click=move |_| create_open.set(true)
                    >
                        <Icon kind=IconKind::Plus class="size-4" />
                        "Thêm thiết bị"
                    </button>
                })
            }}
        </PageHeader>

        <FilterBar filter=filter options=options />
        <div class="mt-4">
            // Transition giữ nội dung cũ trên màn hình trong lúc tải trang mới, không nháy
            <Transition fallback=|| view! { <TableSkeleton /> }>
                {move || {
                    rows.get().map(|result| match result {
                        Ok(data) => view! { <EquipmentTable data=data filter=filter /> }.into_any(),
                        Err(e) => view! {
                            <ErrorNotice title="Không tải được danh sách thiết bị." message=e.to_string() />
                        }
                        .into_any(),
                    })
                }}
            </Transition>
        </div>

        {move || {
            create_open.get().then(|| {
                let groups = options.get().and_then(|r| r.ok()).map(|o| o.groups).unwrap_or_default();
                let initial = EquipmentInput {
                    frequency_label: "6 tháng".to_string(),
                    ..Default::default()
                };
                view! {
                    <EquipmentFormModal
                        mode=FormMode::Create
                        initial=initial
                        groups=groups
                        on_close=Callback::new(move |_| create_open.set(false))
                        on_saved=Callback::new(move |code: String| {
                            create_open.set(false);
                            created.set(Some(code));
                        })
                    />
                }
            })
        }}
    }
}