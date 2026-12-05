use leptos::prelude::window;

/// Chuyển trang và tải lại toàn bộ (không phải chuyển trang trong ứng dụng).
/// Dùng sau khi đăng nhập/đăng xuất để mọi trạng thái người dùng được nạp mới. Chỉ gọi phía trình duyệt.
pub fn hard_navigate(path: &str) {
    let _ = window().location().set_href(path);
}

/// Giới hạn kích thước file nhập (khớp với giới hạn ở server).
pub const MAX_FILE_BYTES: f64 = 500_000.0;

/// Đọc file vừa được chọn trong ô `<input type="file">` đã phát sinh sự kiện `ev`.
/// Kết quả (tên file, nội dung văn bản UTF-8) được trả qua `on_done`.
/// Chỉ có tác dụng trên trình duyệt; phía server hàm này không làm gì.
pub fn read_chosen_file(
    ev: leptos::ev::Event,
    on_done: impl FnOnce(Result<Option<(String, String)>, String>) + 'static,
) {
    #[cfg(feature = "hydrate")]
    {
        use wasm_bindgen_futures::JsFuture;

        let input = leptos::prelude::event_target::<web_sys::HtmlInputElement>(&ev);
        let Some(file) = input.files().and_then(|files| files.get(0)) else {
            on_done(Ok(None));
            return;
        };
        let name = file.name();
        if file.size() > MAX_FILE_BYTES {
            on_done(Err(format!(
                "File quá lớn (tối đa {} KB). Hãy kiểm tra lại: file nhập chỉ nên chứa bảng dữ liệu.",
                (MAX_FILE_BYTES / 1000.0) as u32
            )));
            return;
        }
        leptos::task::spawn_local(async move {
            let result = match JsFuture::from(file.text()).await {
                Ok(value) => match value.as_string() {
                    Some(text) => Ok(Some((name, text))),
                    None => Err("Không đọc được nội dung file.".to_string()),
                },
                Err(_) => Err("Không đọc được file. Hãy thử lưu lại dạng CSV UTF-8.".to_string()),
            };
            on_done(result);
        });
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = (ev, on_done);
    }
}