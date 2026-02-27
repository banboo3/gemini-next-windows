use tao::window::Window;
use wry::{http::Request, ProxyConfig, ProxyEndpoint, WebViewBuilder};

use crate::app::AppAction;
use crate::ime::{FOCUS_INPUT_SCRIPT, IME_FIX_SCRIPT};

pub const GEMINI_URL: &str = "https://gemini.google.com/app";

/// Build the main Gemini WebView attached to `window`.
/// `proxy_url` — optional HTTP proxy, e.g. "http://user:token@host:8080"
pub fn build_main_webview(
    window: &Window,
    user_agent: &str,
    proxy_url: Option<&str>,
    proxy: tao::event_loop::EventLoopProxy<AppAction>,
) -> wry::WebView {
    let mut builder = WebViewBuilder::new()
        .with_url(GEMINI_URL)
        .with_initialization_script(IME_FIX_SCRIPT)
        .with_user_agent(user_agent)
        .with_ipc_handler(move |req: Request<String>| {
            handle_ipc(req.body(), &proxy);
        });

    if let Some(config) = proxy_url.filter(|s| !s.is_empty()).and_then(parse_proxy) {
        builder = builder.with_proxy_config(config);
    }

    builder.build(window).expect("Failed to create main WebView")
}

/// Parse "http://user:token@host:port" into a ProxyConfig.
/// wry's ProxyConfig only needs host+port; auth is handled by WebView2 natively
/// via the Proxy-Authorization header when the proxy challenges with 407.
fn parse_proxy(url: &str) -> Option<ProxyConfig> {
    // Strip scheme
    let rest = url
        .strip_prefix("http://")
        .or_else(|| url.strip_prefix("https://"))
        .unwrap_or(url);

    // Strip userinfo (user:pass@)
    let host_port = if let Some(at) = rest.rfind('@') {
        &rest[at + 1..]
    } else {
        rest
    };

    // Split host:port
    let (host, port) = if let Some(colon) = host_port.rfind(':') {
        (&host_port[..colon], &host_port[colon + 1..])
    } else {
        (host_port, "8080")
    };

    if host.is_empty() {
        return None;
    }

    Some(ProxyConfig::Http(ProxyEndpoint {
        host: host.to_string(),
        port: port.to_string(),
    }))
}

fn handle_ipc(msg: &str, proxy: &tao::event_loop::EventLoopProxy<AppAction>) {
    // Messages arrive as JSON: { "type": "imeEnterFix" }
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(msg) {
        match v.get("type").and_then(|t| t.as_str()) {
            Some("imeEnterFix") => {
                proxy.send_event(AppAction::ImeEnterFix).ok();
            }
            Some("settingsChanged") => {
                if let Some(data) = v.get("settings") {
                    if let Ok(settings) = serde_json::from_value(data.clone()) {
                        proxy.send_event(AppAction::SettingsChanged(settings)).ok();
                    }
                }
            }
            _ => {}
        }
    }
}

/// Inject JS to focus the Gemini input field.
pub fn focus_input(webview: &wry::WebView) {
    webview.evaluate_script(FOCUS_INPUT_SCRIPT).ok();
}

/// Send a synthetic Enter key via JS (used after IME fix delay).
pub fn send_synthetic_enter(webview: &wry::WebView) {
    let js = r#"
    (function() {
        var target = document.activeElement || document.body;
        var down = new KeyboardEvent('keydown', {
            key: 'Enter', code: 'Enter', keyCode: 13, which: 13,
            bubbles: true, cancelable: true, isComposing: false
        });
        target.dispatchEvent(down);
        var up = new KeyboardEvent('keyup', {
            key: 'Enter', code: 'Enter', keyCode: 13, which: 13,
            bubbles: true, cancelable: true, isComposing: false
        });
        target.dispatchEvent(up);
    })();
    "#;
    webview.evaluate_script(js).ok();
}

/// Trigger new chat via JS click on Gemini's new-chat button.
/// Falls back gracefully if the button selector changes.
pub fn click_new_chat(webview: &wry::WebView) {
    let js = r#"
    (function() {
        var btn = document.querySelector('[data-test-id="new-chat-button"]')
            || document.querySelector('button[aria-label*="new chat" i]')
            || document.querySelector('button[aria-label*="New chat" i]');
        if (btn) { btn.click(); return; }
        // Fallback: send Ctrl+Shift+N as keyboard event
        document.dispatchEvent(new KeyboardEvent('keydown', {
            key: 'n', code: 'KeyN', ctrlKey: true, shiftKey: true,
            bubbles: true, cancelable: true
        }));
    })();
    "#;
    webview.evaluate_script(js).ok();
}
