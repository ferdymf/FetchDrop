use crate::engine::paths::icon_png_file;

pub fn send_notification(title: impl Into<String>, body: impl Into<String>) {
    let title = title.into();
    let body = body.into();

    std::thread::spawn(move || {
        let mut notif = notify_rust::Notification::new();
        notif.appname("FetchDrop").summary(&title).body(&body);

        #[cfg(target_os = "linux")]
        {
            let icon_path = icon_png_file();
            if icon_path.exists()
                && let Some(s) = icon_path.to_str()
            {
                notif.icon(s);
            }
        }

        #[cfg(not(target_os = "linux"))]
        let _ = icon_png_file;

        if let Err(err) = notif.show() {
            log::warn!("Notifikasi desktop gagal dikirim: {err}");
        }
    });
}
