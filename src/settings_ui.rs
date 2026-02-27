use tao::{
    dpi::LogicalSize,
    event_loop::{EventLoopProxy, EventLoopWindowTarget},
    window::{Window, WindowBuilder},
};
use wry::{http::Request, WebContext, WebViewBuilder};

use crate::app::AppAction;
use crate::settings::Settings;

const SETTINGS_HTML: &str = include_str!("../assets/settings.html");

pub fn build_settings_window(
    event_loop: &EventLoopWindowTarget<AppAction>,
    settings: &Settings,
    proxy: EventLoopProxy<AppAction>,
) -> (Window, wry::WebView) {
    let window = WindowBuilder::new()
        .with_title("Gemini Next Desktop — Settings")
        .with_inner_size(LogicalSize::new(480u32, 520u32))
        .with_resizable(false)
        .build(event_loop)
        .expect("Failed to create settings window");

    let settings_json = serde_json::to_string(settings).unwrap_or_default();
    let init_script = format!(
        "window.__initialSettings = {};\
         document.addEventListener('DOMContentLoaded', function() {{ if (typeof init === 'function') init(); }});\
         if (document.readyState !== 'loading' && typeof init === 'function') init();",
        settings_json
    );

    // Use a separate WebContext so the settings WebView gets its own browser
    // process without the proxy that the main WebView uses.
    let data_dir = dirs::data_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("GeminiNextDesktop")
        .join("settings_webview");
    let mut context = WebContext::new(Some(data_dir));

    let webview = WebViewBuilder::with_web_context(&mut context)
        .with_html(SETTINGS_HTML)
        .with_initialization_script(&init_script)
        .with_ipc_handler(move |req: Request<String>| {
            let msg = req.body();
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(msg) {
                if v.get("type").and_then(|t| t.as_str()) == Some("settingsChanged") {
                    if let Some(data) = v.get("settings") {
                        if let Ok(new_settings) =
                            serde_json::from_value::<Settings>(data.clone())
                        {
                            proxy.send_event(AppAction::SettingsChanged(new_settings)).ok();
                        }
                    }
                }
            }
        })
        .build(&window)
        .expect("Failed to create settings WebView");

    // Leak the context so it lives as long as the webview
    std::mem::forget(context);

    (window, webview)
}
