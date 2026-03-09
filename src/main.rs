#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod hotkey;
mod ime;
mod local_proxy;
mod settings;
mod settings_ui;
mod tray;
mod webview;
mod window;

use std::time::{Duration, Instant};

use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoop, EventLoopBuilder},
    window::WindowBuilder,
};

const HOTKEY_POLL_INTERVAL: Duration = Duration::from_millis(50);

use app::AppAction;

fn main() {
    // Initialize COM for file dialogs
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok();
    }

    // Initialize rustls crypto provider (required before any TLS operations)
    rustls::crypto::ring::default_provider()
        .install_default()
        .expect("Failed to install rustls crypto provider");

    let event_loop: EventLoop<AppAction> = EventLoopBuilder::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let mut current_settings = settings::load();

    // Start local relay proxy before WebView2 is created
    let local_proxy_addr = start_local_proxy_if_needed(&current_settings);

    let main_window = WindowBuilder::new()
        .with_title("Gemini Next Desktop")
        .with_inner_size(LogicalSize::new(1200u32, 800u32))
        .with_window_icon(tray::window_icon())
        .build(&event_loop)
        .expect("Failed to create main window");

    window::set_always_on_top(&main_window, current_settings.always_on_top);

    // Use local relay address when available, otherwise direct proxy_url
    let webview_proxy = local_proxy_addr
        .map(|addr| format!("http://{addr}"))
        .or_else(|| current_settings.proxy_url.clone());

    let main_webview = webview::build_main_webview(
        &main_window,
        &current_settings.user_agent,
        webview_proxy.as_deref(),
    );

    let _tray = tray::Tray::new(proxy.clone());

    let mut hotkey_mgr = hotkey::HotkeyManager::new();
    hotkey_mgr.register(&current_settings);

    let mut settings_window: Option<(tao::window::Window, wry::WebView)> = None;
    let mut last_toggle = Instant::now() - Duration::from_secs(1);
    let mut next_hotkey_poll = Instant::now();

    event_loop.run(move |event, event_loop_window_target, control_flow| {
        let now = Instant::now();
        if now >= next_hotkey_poll {
            hotkey_mgr.poll(&proxy);
            next_hotkey_poll = now + HOTKEY_POLL_INTERVAL;
        }
        *control_flow = ControlFlow::WaitUntil(next_hotkey_poll);

        match event {
            Event::WindowEvent { event: WindowEvent::CloseRequested, window_id, .. } => {
                if let Some((ref sw, _)) = settings_window {
                    if sw.id() == window_id {
                        settings_window = None;
                        return;
                    }
                }
                if main_window.id() == window_id {
                    main_window.set_visible(false);
                }
            }

            Event::UserEvent(action) => match action {
                AppAction::ShowHideWindow => {
                    let now = Instant::now();
                    if now.duration_since(last_toggle) < Duration::from_millis(300) {
                        return;
                    }
                    last_toggle = now;
                    let visible = window::toggle_visibility(&main_window);
                    if visible {
                        std::thread::sleep(Duration::from_millis(100));
                        webview::focus_input(&main_webview);
                    }
                }

                AppAction::NewChat => {
                    if !main_window.is_visible() {
                        main_window.set_visible(true);
                        main_window.set_focus();
                        std::thread::sleep(Duration::from_millis(200));
                    }
                    webview::click_new_chat(&main_webview);
                }

                AppAction::OpenSettings => {
                    if settings_window.is_none() {
                        let (sw, wv) = settings_ui::build_settings_window(
                            event_loop_window_target,
                            &current_settings,
                            proxy.clone(),
                        );
                        settings_window = Some((sw, wv));
                    } else if let Some((ref sw, _)) = settings_window {
                        sw.set_focus();
                    }
                }

                AppAction::SettingsChanged(new_settings) => {
                    let aot_changed = new_settings.always_on_top != current_settings.always_on_top;
                    let login_changed =
                        new_settings.launch_at_login != current_settings.launch_at_login;

                    current_settings = new_settings;
                    settings::save(&current_settings);

                    if aot_changed {
                        window::set_always_on_top(&main_window, current_settings.always_on_top);
                    }
                    if login_changed {
                        set_launch_at_login(current_settings.launch_at_login);
                    }

                    hotkey_mgr.register(&current_settings);
                    settings_window = None;
                }

                AppAction::QuitApp => {
                    *control_flow = ControlFlow::Exit;
                }
            },

            _ => {}
        }
    });
}

/// If Railway proxy is configured, start the local relay and return its address.
fn start_local_proxy_if_needed(s: &settings::Settings) -> Option<std::net::SocketAddr> {
    let proxy_url = s.proxy_url.as_deref().filter(|u| !u.is_empty())?;
    let (host, port, token) = parse_railway_url(proxy_url)?;

    let rt = tokio::runtime::Runtime::new().ok()?;
    let addr = rt.block_on(local_proxy::start(host, port, token))?;
    std::mem::forget(rt); // keep runtime alive to drive background tasks
    Some(addr)
}

/// Parse "http://user:TOKEN@host:port" or "http://user:TOKEN@host" → (host, port, token)
/// Port defaults to 443 when omitted (Railway public endpoints are always on 443).
fn parse_railway_url(url: &str) -> Option<(String, u16, String)> {
    let rest = url
        .strip_prefix("http://")
        .or_else(|| url.strip_prefix("https://"))
        .unwrap_or(url);

    let (userinfo, host_port) = rest.rsplit_once('@')?;
    let token = userinfo.splitn(2, ':').nth(1).unwrap_or(userinfo).to_string();

    // host_port may be "host:port" or just "host"
    let host_port = host_port.trim_end_matches('/');
    let (host, port) = if let Some((h, p)) = host_port.rsplit_once(':') {
        // Make sure the part after ':' is actually a port number, not an IPv6 address fragment
        if let Ok(port) = p.parse::<u16>() {
            (h, port)
        } else {
            (host_port, 443u16)
        }
    } else {
        (host_port, 443u16)
    };

    if host.is_empty() {
        return None;
    }

    Some((host.to_string(), port, token))
}

fn set_launch_at_login(enable: bool) {
    #[cfg(windows)]
    {
        let exe = match std::env::current_exe() {
            Ok(p) => p,
            Err(_) => return,
        };
        if enable {
            let path_str = exe.to_string_lossy();
            std::process::Command::new("reg")
                .args([
                    "add",
                    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                    "/v", "GeminiNextDesktop",
                    "/t", "REG_SZ",
                    "/d", &path_str,
                    "/f",
                ])
                .output()
                .ok();
        } else {
            std::process::Command::new("reg")
                .args([
                    "delete",
                    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                    "/v", "GeminiNextDesktop",
                    "/f",
                ])
                .output()
                .ok();
        }
    }
}
