use global_hotkey::{
    hotkey::{Code, HotKey as GHotKey, Modifiers},
    GlobalHotKeyEvent, GlobalHotKeyManager,
};
use std::collections::HashMap;
use tao::event_loop::EventLoopProxy;

use crate::app::AppAction;
use crate::settings::{HotKey, Settings};

pub struct HotkeyManager {
    manager: GlobalHotKeyManager,
    id_to_action: HashMap<u32, AppAction>,
}

impl HotkeyManager {
    pub fn new() -> Self {
        Self {
            manager: GlobalHotKeyManager::new().expect("Failed to create GlobalHotKeyManager"),
            id_to_action: HashMap::new(),
        }
    }

    /// Register hotkeys from settings. Unregisters any previously registered ones.
    pub fn register(&mut self, settings: &Settings) {
        // Rebuild manager to cleanly unregister all previous hotkeys
        self.id_to_action.clear();
        // Rebuild manager to clear all registrations
        self.manager = GlobalHotKeyManager::new().expect("Failed to recreate GlobalHotKeyManager");

        if let Some(hk) = &settings.show_hide_hotkey {
            self.register_one(hk, AppAction::ShowHideWindow);
        }
        if let Some(hk) = &settings.new_chat_hotkey {
            self.register_one(hk, AppAction::NewChat);
        }
    }

    fn register_one(&mut self, hk: &HotKey, action: AppAction) {
        let Some(code) = vk_to_code(hk.vk_code) else {
            eprintln!("[Hotkey] Unknown VK code: 0x{:X}", hk.vk_code);
            return;
        };
        let mods = vk_mods_to_modifiers(hk.modifiers);
        let gh = GHotKey::new(Some(mods), code);
        match self.manager.register(gh) {
            Ok(_) => {
                self.id_to_action.insert(gh.id(), action);
                println!("[Hotkey] Registered: {}", hk.display_name());
            }
            Err(e) => eprintln!("[Hotkey] Failed to register {}: {e}", hk.display_name()),
        }
    }

    /// Poll for hotkey events and dispatch via proxy. Call this every event loop iteration.
    pub fn poll(&self, proxy: &EventLoopProxy<AppAction>) {
        while let Ok(event) = GlobalHotKeyEvent::receiver().try_recv() {
            if let Some(action) = self.id_to_action.get(&event.id) {
                proxy.send_event(action.clone()).ok();
            }
        }
    }
}

fn vk_mods_to_modifiers(mods: u32) -> Modifiers {
    use crate::settings::modifiers;
    let mut m = Modifiers::empty();
    if mods & modifiers::CTRL != 0 { m |= Modifiers::CONTROL; }
    if mods & modifiers::ALT != 0 { m |= Modifiers::ALT; }
    if mods & modifiers::SHIFT != 0 { m |= Modifiers::SHIFT; }
    if mods & modifiers::WIN != 0 { m |= Modifiers::SUPER; }
    m
}

fn vk_to_code(vk: u32) -> Option<Code> {
    Some(match vk {
        0x30 => Code::Digit0, 0x31 => Code::Digit1, 0x32 => Code::Digit2,
        0x33 => Code::Digit3, 0x34 => Code::Digit4, 0x35 => Code::Digit5,
        0x36 => Code::Digit6, 0x37 => Code::Digit7, 0x38 => Code::Digit8,
        0x39 => Code::Digit9,
        0x41 => Code::KeyA, 0x42 => Code::KeyB, 0x43 => Code::KeyC,
        0x44 => Code::KeyD, 0x45 => Code::KeyE, 0x46 => Code::KeyF,
        0x47 => Code::KeyG, 0x48 => Code::KeyH, 0x49 => Code::KeyI,
        0x4A => Code::KeyJ, 0x4B => Code::KeyK, 0x4C => Code::KeyL,
        0x4D => Code::KeyM, 0x4E => Code::KeyN, 0x4F => Code::KeyO,
        0x50 => Code::KeyP, 0x51 => Code::KeyQ, 0x52 => Code::KeyR,
        0x53 => Code::KeyS, 0x54 => Code::KeyT, 0x55 => Code::KeyU,
        0x56 => Code::KeyV, 0x57 => Code::KeyW, 0x58 => Code::KeyX,
        0x59 => Code::KeyY, 0x5A => Code::KeyZ,
        0xC0 => Code::Backquote,
        0xBD => Code::Minus, 0xBB => Code::Equal,
        0xDB => Code::BracketLeft, 0xDD => Code::BracketRight,
        0xDC => Code::Backslash, 0xBA => Code::Semicolon,
        0xDE => Code::Quote, 0xBC => Code::Comma,
        0xBE => Code::Period, 0xBF => Code::Slash,
        0x20 => Code::Space, 0x0D => Code::Enter, 0x1B => Code::Escape,
        0x70 => Code::F1, 0x71 => Code::F2, 0x72 => Code::F3, 0x73 => Code::F4,
        0x74 => Code::F5, 0x75 => Code::F6, 0x76 => Code::F7, 0x77 => Code::F8,
        0x78 => Code::F9, 0x79 => Code::F10, 0x7A => Code::F11, 0x7B => Code::F12,
        _ => return None,
    })
}
