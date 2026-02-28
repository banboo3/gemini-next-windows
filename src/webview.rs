use tao::window::Window;
use wry::{ProxyConfig, ProxyEndpoint, WebViewBuilder};

use crate::ime::{FOCUS_INPUT_SCRIPT, IME_FIX_SCRIPT, STEALTH_SCRIPT};

pub const GEMINI_URL: &str = "https://gemini.google.com/app";

/// Build the main Gemini WebView attached to `window`.
/// `proxy_url` — optional HTTP proxy, e.g. "http://user:token@host:8080"
pub fn build_main_webview(
    window: &Window,
    user_agent: &str,
    proxy_url: Option<&str>,
) -> wry::WebView {
    let mut builder = WebViewBuilder::new()
        .with_url(GEMINI_URL)
        .with_initialization_script(STEALTH_SCRIPT)
        .with_initialization_script(IME_FIX_SCRIPT)
        .with_user_agent(user_agent);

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

/// Inject JS to focus the Gemini input field.
pub fn focus_input(webview: &wry::WebView) {
    webview.evaluate_script(FOCUS_INPUT_SCRIPT).ok();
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
