/// IME fix initialization script — injected at document start.
/// Adapted for WebView2: only intercepts stale isComposing Enter events.
/// Does NOT dispatch synthetic Enter after compositionend (that triggers
/// Gemini's send on WebView2).
pub const IME_FIX_SCRIPT: &str = r#"
(function() {
    if (window.__imeFixInstalled) return;
    window.__imeFixInstalled = true;

    var actuallyComposing = false;
    var fixInProgress = false;

    document.addEventListener('compositionstart', function(e) {
        actuallyComposing = true;
    }, true);

    document.addEventListener('compositionend', function(e) {
        actuallyComposing = false;
    }, true);

    document.addEventListener('keydown', function(e) {
        if (e.key !== 'Enter' || e.shiftKey) return;

        // WebView2 bug: isComposing=true lingers after compositionend has fired.
        // Block this stale event and ask native to re-send a fresh Enter.
        if (e.isComposing && !actuallyComposing && !fixInProgress) {
            e.stopImmediatePropagation();
            e.preventDefault();
            fixInProgress = true;
            setTimeout(function() { fixInProgress = false; }, 1000);
            try {
                window.chrome.webview.postMessage(JSON.stringify({ type: 'imeEnterFix' }));
            } catch(err) {}
            return;
        }
    }, true);

    console.log('[IME] fix installed (WebView2)');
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
