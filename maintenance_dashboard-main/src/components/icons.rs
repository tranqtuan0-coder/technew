use leptos::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum IconKind {
    Dashboard,
    Equipment,
    CalendarYear,
    CalendarMonth,
    History,
    ImportExport,
    Settings,
    Search,
    Bell,
    ChevronRight,
    Check,
    Alert,
    Plus,
    Download,
    Close,
    Edit,
    Trash,
}

impl IconKind {
    /// Dữ liệu đường vẽ SVG (lưới 24x24, nét 2px).
    pub fn path(self) -> &'static str {
        match self {
            IconKind::Dashboard => "M3 3h7v9H3z M14 3h7v5h-7z M14 12h7v9h-7z M3 16h7v5H3z",
            IconKind::Equipment => "M21 8l-9-5-9 5v8l9 5 9-5z M3 8l9 5 9-5 M12 13v8",
            IconKind::CalendarYear => "M3 5h18v16H3z M3 10h18 M8 3v4 M16 3v4",
            IconKind::CalendarMonth => {
                "M3 5h18v16H3z M3 10h18 M8 3v4 M16 3v4 M8 14h.01 M12 14h.01 M16 14h.01 M8 18h.01 M12 18h.01"
            }
            IconKind::History => "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z M12 7v5l3 2",
            IconKind::ImportExport => "M7 4v13 M3 13l4 4 4-4 M17 20V7 M13 11l4-4 4 4",
            IconKind::Settings => "M4 6h16 M4 12h16 M4 18h16 M9 4v4 M15 10v4 M7 16v4",
            IconKind::Search => "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14z M21 21l-4.3-4.3",
            IconKind::Bell => "M18 8a6 6 0 0 0-12 0c0 7-3 9-3 9h18s-3-2-3-9 M10.3 21a2 2 0 0 0 3.4 0",
            IconKind::ChevronRight => "M9 6l6 6-6 6",
            IconKind::Check => "M5 12l5 5 9-10",
            IconKind::Alert => "M12 4l9 16H3z M12 10v4 M12 17h.01",
            IconKind::Plus => "M12 5v14 M5 12h14",
            IconKind::Download => "M12 4v11 M7 11l5 5 5-5 M5 20h14",
            IconKind::Close => "M6 6l12 12 M18 6L6 18",
            IconKind::Edit => "M4 20h4L19 9l-4-4L4 16z M14 6l4 4",
            IconKind::Trash => "M4 7h16 M10 11v6 M14 11v6 M6 7l1 13h10l1-13 M9 7V4h6v3",
        }
    }
}

#[component]
pub fn Icon(
    kind: IconKind,
    #[prop(default = "size-5")] class: &'static str,
) -> impl IntoView {
    view! {
        <svg
            xmlns="http://www.w3.org/2000/svg"
            viewBox="0 0 24 24"
            width="20"
            height="20"
            fill="none"
            stroke="currentColor"
            stroke-width="2"
            stroke-linecap="round"
            stroke-linejoin="round"
            class=class
            aria-hidden="true"
        >
            <path d=kind.path() />
        </svg>
    }
}