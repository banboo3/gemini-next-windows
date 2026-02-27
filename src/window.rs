use tao::window::Window;

#[cfg(windows)]
use windows::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{SetWindowPos, HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOMOVE, SWP_NOSIZE},
};

/// Set or clear the always-on-top (TOPMOST) flag for the window.
pub fn set_always_on_top(window: &Window, enabled: bool) {
    #[cfg(windows)]
    {
        use tao::platform::windows::WindowExtWindows;
        let hwnd = HWND(window.hwnd() as *mut std::ffi::c_void);
        let insert_after = if enabled { HWND_TOPMOST } else { HWND_NOTOPMOST };
        unsafe {
            SetWindowPos(hwnd, insert_after, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE).ok();
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (window, enabled);
    }
}

/// Toggle window visibility. Returns the new visible state.
pub fn toggle_visibility(window: &Window) -> bool {
    let visible = window.is_visible();
    if visible {
        window.set_visible(false);
        false
    } else {
        window.set_visible(true);
        window.set_focus();
        true
    }
}
