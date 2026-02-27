use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

/// Windows VK modifier bit flags
pub mod modifiers {
    pub const CTRL: u32 = 1 << 0;
    pub const ALT: u32 = 1 << 1;
    pub const SHIFT: u32 = 1 << 2;
    pub const WIN: u32 = 1 << 3;
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HotKey {
    /// Windows VK_ constant (e.g. 0xC0 for backtick)
    pub vk_code: u32,
    /// Modifier bits: bit0=Ctrl, bit1=Alt, bit2=Shift, bit3=Win
    pub modifiers: u32,
}

impl HotKey {
    /// Default show/hide: Ctrl+`  (VK_OEM_3 = 0xC0)
    pub fn default_show_hide() -> Self {
        Self { vk_code: 0xC0, modifiers: modifiers::CTRL }
    }

    /// Default new chat: Ctrl+Shift+N  (VK_N = 0x4E)
    pub fn default_new_chat() -> Self {
        Self { vk_code: 0x4E, modifiers: modifiers::CTRL | modifiers::SHIFT }
    }

    /// Human-readable label, e.g. "Ctrl+`"
    pub fn display_name(&self) -> String {
        let mut parts = Vec::new();
        if self.modifiers & modifiers::CTRL != 0 { parts.push("Ctrl"); }
        if self.modifiers & modifiers::ALT != 0 { parts.push("Alt"); }
        if self.modifiers & modifiers::SHIFT != 0 { parts.push("Shift"); }
        if self.modifiers & modifiers::WIN != 0 { parts.push("Win"); }
        parts.push(vk_name(self.vk_code));
        parts.join("+")
    }
}

fn vk_name(vk: u32) -> &'static str {
    match vk {
        0x30 => "0", 0x31 => "1", 0x32 => "2", 0x33 => "3", 0x34 => "4",
        0x35 => "5", 0x36 => "6", 0x37 => "7", 0x38 => "8", 0x39 => "9",
        0x41 => "A", 0x42 => "B", 0x43 => "C", 0x44 => "D", 0x45 => "E",
        0x46 => "F", 0x47 => "G", 0x48 => "H", 0x49 => "I", 0x4A => "J",
        0x4B => "K", 0x4C => "L", 0x4D => "M", 0x4E => "N", 0x4F => "O",
        0x50 => "P", 0x51 => "Q", 0x52 => "R", 0x53 => "S", 0x54 => "T",
        0x55 => "U", 0x56 => "V", 0x57 => "W", 0x58 => "X", 0x59 => "Y",
        0x5A => "Z",
        0xC0 => "`", 0xBD => "-", 0xBB => "=", 0xDB => "[", 0xDD => "]",
        0xDC => "\\", 0xBA => ";", 0xDE => "'", 0xBC => ",", 0xBE => ".",
        0xBF => "/", 0x20 => "Space", 0x0D => "Enter", 0x1B => "Esc",
        0x70 => "F1", 0x71 => "F2", 0x72 => "F3", 0x73 => "F4",
        0x74 => "F5", 0x75 => "F6", 0x76 => "F7", 0x77 => "F8",
        0x78 => "F9", 0x79 => "F10", 0x7A => "F11", 0x7B => "F12",
        _ => "?",
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    pub show_hide_hotkey: Option<HotKey>,
    pub new_chat_hotkey: Option<HotKey>,
    pub always_on_top: bool,
    pub user_agent: String,
    pub launch_at_login: bool,
    /// HTTP proxy URL, e.g. "http://user:token@your-app.railway.app:8080"
    /// None or empty string means direct connection.
    #[serde(default)]
    pub proxy_url: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            show_hide_hotkey: Some(HotKey::default_show_hide()),
            new_chat_hotkey: Some(HotKey::default_new_chat()),
            always_on_top: false,
            user_agent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36".to_string(),
            launch_at_login: false,
            proxy_url: None,
        }
    }
}

fn settings_path() -> Option<PathBuf> {
    dirs::data_dir().map(|d| d.join("GeminiNextDesktop").join("settings.json"))
}

pub fn load() -> Settings {
    let path = match settings_path() {
        Some(p) => p,
        None => return Settings::default(),
    };
    let data = match fs::read_to_string(&path) {
        Ok(s) => s,
        Err(_) => return Settings::default(),
    };
    serde_json::from_str(&data).unwrap_or_default()
}

pub fn save(settings: &Settings) {
    let path = match settings_path() {
        Some(p) => p,
        None => return,
    };
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).ok();
    }
    if let Ok(json) = serde_json::to_string_pretty(settings) {
        fs::write(&path, json).ok();
    }
}
