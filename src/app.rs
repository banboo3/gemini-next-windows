use crate::settings::Settings;

/// Actions dispatched through the tao EventLoopProxy
#[derive(Debug, Clone)]
pub enum AppAction {
    ShowHideWindow,
    NewChat,
    OpenSettings,
    QuitApp,
    SettingsChanged(Settings),
    ImeEnterFix,
}
