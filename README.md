# Gemini Next Desktop (Windows)

A lightweight native Windows desktop client for Google Gemini, built with Rust + WebView2.

## Features

- WebView2 rendering of gemini.google.com with persistent login session
- Global hotkey: show/hide window (default: `Ctrl+\``)
- Global hotkey: new chat (default: `Ctrl+Shift+N`)
- Always-on-top window toggle
- Hide to system tray on close
- Settings UI (proxy, hotkeys, user-agent, always-on-top, launch at login)
- IME fix for CJK input (Chinese/Japanese/Korean)
- Flexible proxy support (see below)

## Requirements

- Windows 10/11
- [WebView2 Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/) (pre-installed on Windows 11)
- Rust toolchain (for building from source)

## Build

```powershell
cd gemini-next-windows
cargo build --release
.\target\release\gemini-next-windows.exe
```

## Proxy Configuration

The app supports three network modes. You only need to configure the **Proxy Server** field in Settings — everything else is automatic.

### Mode 1: Direct connection (no proxy needed)

Leave the Proxy Server field **empty**.

The app connects directly to Google. Works when your network can reach Google without any proxy.

```
WebView2 → Google
```

### Mode 2: Corporate network (system proxy only)

Leave the Proxy Server field **empty**.

When no Railway proxy is configured, the app automatically follows the Windows system proxy settings. If your company proxy can reach Google, this is all you need.

```
WebView2 → Corporate proxy (from Windows system settings) → Google
```

### Mode 3: Corporate network + Railway relay (cannot reach Google directly)

Fill in the **Proxy Server** field with your Railway proxy address,and **the "user" can be set any character**:

```
http://user:YOUR_TOKEN@your-app.up.railway.app
```

> **Important:** Do not include a port number. Railway's public endpoint is always on port 443, and corporate proxies typically only allow `CONNECT` to port 443. The app defaults to port 443 when no port is specified.

The app starts a local relay proxy automatically. It reads your corporate proxy from Windows system settings and chains the connections. The local relay establishes a **WebSocket tunnel** to Railway over TLS, which passes cleanly through Railway's HTTP reverse proxy on port 443:

```
WebView2 → Local relay (127.0.0.1:18080) → Corporate proxy → TLS → Railway WS /tunnel → Google
```

### Mode 4: Home/VPN + Railway relay

Same as Mode 3 — fill in the Railway address. When no system proxy is detected, the app connects directly to Railway over TLS and opens the WebSocket tunnel:

```
WebView2 → Local relay (127.0.0.1:18080) → TLS → Railway WS /tunnel → Google
```

### Summary

| Environment | Proxy Server setting | Traffic path |
|---|---|---|
| Direct access to Google | *(empty)* | WebView2 → Google |
| Corporate proxy, proxy can reach Google | *(empty)* | WebView2 → Corp proxy → Google |
| Corporate proxy, needs Railway | `http://user:token@railway-host` | WebView2 → Local relay → Corp proxy → Railway → Google |
| Home/VPN, needs Railway | `http://user:token@railway-host` | WebView2 → Local relay → Railway → Google |

> **Note:** Proxy changes require an app restart to take effect.

## Settings

Open settings via the system tray menu or `Ctrl+,` (if configured).

| Setting | Description |
|---|---|
| Always on Top | Keep window above all other windows |
| Launch at Login | Start automatically with Windows |
| Show/Hide Hotkey | Global hotkey to toggle window visibility |
| New Chat Hotkey | Global hotkey to start a new Gemini chat |
| User Agent | Custom browser user-agent string |
| Proxy Server | Railway proxy URL (see above) |

Settings are saved to:
```
%APPDATA%\GeminiNextDesktop\settings.json
```

## Deploying the Railway Proxy Server

See the `gemini-proxy-server` project for the server-side component.
