use crate::data::short;
use eframe::egui::Context;
use tray_icon::{
    menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu},
    Icon, TrayIcon, TrayIconBuilder, TrayIconEvent,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
pub const TITLE: &str = "Zapret Desktop · Rust";
pub fn show() {
    unsafe {
        let h = FindWindowW(
            std::ptr::null(),
            TITLE.encode_utf16().chain([0]).collect::<Vec<_>>().as_ptr(),
        );
        if !h.is_null() {
            ShowWindowAsync(h, SW_RESTORE);
            SetForegroundWindow(h);
        }
    }
}
pub fn icon(on: bool) -> Icon {
    let mut img = image::load_from_memory(include_bytes!("../ZapretMark.png"))
        .unwrap()
        .into_rgba8();
    if !on {
        for px in img.pixels_mut() {
            let y = ((px[0] as u16 + px[1] as u16 + px[2] as u16) / 3) as u8;
            *px = image::Rgba([y, y, y, px[3]])
        }
    }
    Icon::from_rgba(img.to_vec(), img.width(), img.height()).unwrap()
}
pub fn menu(files: &[String]) -> Menu {
    let m = Menu::new();
    for (id, name) in [
        ("show", "Открыть Zapret"),
        ("start", "Запустить"),
        ("stop", "Остановить"),
        ("restart", "Перезапустить"),
        ("updates", "Обновления"),
        ("settings", "Настройки"),
        ("exit", "Выйти из интерфейса"),
    ] {
        if id == "updates" {
            let sub = Submenu::new("Сменить стратегию", true);
            for f in files {
                let _ = sub.append(&MenuItem::with_id(format!("use:{f}"), short(f), true, None));
            }
            let _ = m.append(&sub);
        }
        if matches!(id, "exit" | "start" | "updates") {
            let _ = m.append(&PredefinedMenuItem::separator());
        }
        let _ = m.append(&MenuItem::with_id(id, name, true, None));
    }
    m
}
pub fn build(c: &Context, files: &[String]) -> Option<TrayIcon> {
    let ctx = c.clone();
    MenuEvent::set_event_handler(Some(move |e: MenuEvent| {
        show();
        ctx.data_mut(|d| d.insert_temp("tray".into(), e.id.0));
        ctx.request_repaint();
    }));
    let ctx = c.clone();
    TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
        if matches!(
            e,
            TrayIconEvent::Click {
                button: tray_icon::MouseButton::Left,
                ..
            }
        ) {
            show();
            ctx.data_mut(|d| d.insert_temp("tray".into(), "show".to_string()));
            ctx.request_repaint();
        }
    }));
    TrayIconBuilder::new()
        .with_menu(Box::new(menu(files)))
        .with_menu_on_left_click(false)
        .with_icon(icon(false))
        .with_tooltip("Zapret Desktop")
        .build()
        .ok()
}
pub fn notify(msg: &str) {
    let msg = msg.chars().take(160).collect::<String>();
    std::thread::spawn(move || {
        let _ = crate::system::ps(&format!(
            r#"Add-Type -AssemblyName System.Windows.Forms
 $n=New-Object Windows.Forms.NotifyIcon
 $n.Icon=[Drawing.SystemIcons]::Information
 $n.Visible=$true
 $n.ShowBalloonTip(3500,'Zapret Desktop',{},[Windows.Forms.ToolTipIcon]::Info)
 Start-Sleep 4
 $n.Dispose()"#,
            crate::system::q(&msg)
        ));
    });
}

pub fn visible() -> bool {
    unsafe {
        let h = FindWindowW(
            std::ptr::null(),
            TITLE.encode_utf16().chain([0]).collect::<Vec<_>>().as_ptr(),
        );
        !h.is_null() && IsWindowVisible(h) != 0
    }
}
pub fn wake_hidden() {
    unsafe {
        let h = FindWindowW(
            std::ptr::null(),
            TITLE.encode_utf16().chain([0]).collect::<Vec<_>>().as_ptr(),
        );
        if !h.is_null() && IsWindowVisible(h) == 0 {
            PostMessageW(h, WM_PAINT, 0, 0);
        }
    }
}
