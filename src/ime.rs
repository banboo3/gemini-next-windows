/// IME fix initialization script — injected at document start.
///
/// WebView2 bug: after compositionend, the next keydown event still has
/// isComposing=true. We patch isComposing on the original event via
/// Object.defineProperty so Gemini sees the correct value on a fully
/// trusted, native event.
pub const IME_FIX_SCRIPT: &str = r#"
(function() {
    var actuallyComposing = false;

    document.addEventListener('compositionstart', function() {
        actuallyComposing = true;
    }, true);

    document.addEventListener('compositionend', function() {
        actuallyComposing = false;
    }, true);

    document.addEventListener('keydown', function(e) {
        if (e.isComposing && !actuallyComposing) {
            Object.defineProperty(e, 'isComposing', { value: false });
        }
    }, true);
})();
"#;

/// Hide WebView2 fingerprints so the page sees a standard Chrome browser.
///
/// 1. Removes `window.chrome.webview` (WebView2-specific API)
/// 2. Patches `navigator.userAgentData.brands` to drop Edge/WebView2 entries
/// 3. Cleans `navigator.userAgent` of any "Edg/" suffix that WebView2 may inject
pub const STEALTH_SCRIPT: &str = r#"
(function() {
    // 1. Remove WebView2-specific API
    if (window.chrome && window.chrome.webview) {
        delete window.chrome.webview;
    }

    // 2. Patch userAgentData brands in-place
    var uad = navigator.userAgentData;
    if (uad && uad.brands) {
        var filter = function(b) { return !/edge|webview/i.test(b.brand); };
        Object.defineProperty(uad, 'brands', {
            value: uad.brands.filter(filter),
            configurable: true
        });
        var origHEV = uad.getHighEntropyValues.bind(uad);
        uad.getHighEntropyValues = function(hints) {
            return origHEV(hints).then(function(v) {
                if (v.brands) v.brands = v.brands.filter(filter);
                if (v.fullVersionList) v.fullVersionList = v.fullVersionList.filter(filter);
                return v;
            });
        };
    }

    // 3. Clean userAgent string
    var ua = navigator.userAgent;
    if (/Edg\//.test(ua)) {
        Object.defineProperty(navigator, 'userAgent', {
            value: ua.replace(/\s*Edg\/[\d.]+/, ''),
            configurable: false
        });
    }
})();
"#;

/// Focus the Gemini input field (contenteditable or textarea).
pub const FOCUS_INPUT_SCRIPT: &str = r#"
(function() {
    var el = document.querySelector('[contenteditable="true"]');
    if (!el) el = document.querySelector('textarea');
    if (el) el.focus();
})();
"#;
