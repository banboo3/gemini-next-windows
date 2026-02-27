use tao::event_loop::EventLoopProxy;
use tray_icon::{
    menu::{Menu, MenuEvent, MenuItem},
    TrayIcon, TrayIconBuilder,
};

use crate::app::AppAction;

const ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");

pub struct Tray {
    _icon: TrayIcon,
}

impl Tray {
    pub fn new(proxy: EventLoopProxy<AppAction>) -> Self {
        let menu = Menu::new();
        let show_item = MenuItem::new("Show / Hide", true, None);
        let settings_item = MenuItem::new("Settings", true, None);
        let quit_item = MenuItem::new("Quit", true, None);

        menu.append(&show_item).ok();
        menu.append(&settings_item).ok();
        menu.append(&quit_item).ok();

        let show_item_id = show_item.id().clone();
        let quit_item_id = quit_item.id().clone();
        let settings_item_id = settings_item.id().clone();

        // Spawn a thread to forward tray menu events into the event loop
        let proxy_clone = proxy.clone();
        std::thread::spawn(move || {
            loop {
                if let Ok(event) = MenuEvent::receiver().recv() {
                    if event.id == show_item_id {
                        proxy_clone.send_event(AppAction::ShowHideWindow).ok();
                    } else if event.id == settings_item_id {
                        proxy_clone.send_event(AppAction::OpenSettings).ok();
                    } else if event.id == quit_item_id {
                        proxy_clone.send_event(AppAction::QuitApp).ok();
                    }
                }
            }
        });

        let icon = load_tray_icon();
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("Gemini Next Desktop")
            .with_icon(icon)
            .build()
            .expect("Failed to create tray icon");

        // Forward tray icon click events (left-click = show/hide)
        let proxy_click = proxy;
        std::thread::spawn(move || {
            loop {
                if let Ok(event) = tray_icon::TrayIconEvent::receiver().recv() {
                    if matches!(event, tray_icon::TrayIconEvent::Click { .. }) {
                        proxy_click.send_event(AppAction::ShowHideWindow).ok();
                    }
                }
            }
        });

        Self { _icon: tray }
    }
}

fn load_tray_icon() -> tray_icon::Icon {
    if let Ok(rgba) = decode_png_to_rgba(ICON_PNG, 32) {
        if let Ok(icon) = tray_icon::Icon::from_rgba(rgba, 32, 32) {
            return icon;
        }
    }
    // Minimal 16x16 transparent RGBA fallback
    tray_icon::Icon::from_rgba(vec![0u8; 16 * 16 * 4], 16, 16)
        .expect("Failed to create fallback tray icon")
}

/// Decode embedded PNG to RGBA pixels, resized to `size x size`.
fn decode_png_to_rgba(png_bytes: &[u8], size: u32) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let img = image::load_from_memory_with_format(png_bytes, image::ImageFormat::Png)?;
    let resized = img.resize_exact(size, size, image::imageops::FilterType::Lanczos3);
    Ok(resized.to_rgba8().into_raw())
}

/// Build a tao window icon from the embedded PNG (for taskbar + title bar).
pub fn window_icon() -> Option<tao::window::Icon> {
    let rgba = decode_png_to_rgba(ICON_PNG, 64).ok()?;
    tao::window::Icon::from_rgba(rgba, 64, 64).ok()
}
