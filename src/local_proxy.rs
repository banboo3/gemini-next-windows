/// Local proxy relay — listens on 127.0.0.1:18080, forwards CONNECT tunnels
/// to Railway over WebSocket, optionally via the corporate proxy.
///
/// Traffic flow (corporate network):
///   WebView2 → 127.0.0.1:18080 → Corp proxy → TLS → Railway WS /tunnel → Google
/// Traffic flow (direct):
///   WebView2 → 127.0.0.1:18080 → TLS → Railway WS /tunnel → Google
use base64::{engine::general_purpose::STANDARD, Engine};
use futures_util::{SinkExt, StreamExt};
use rustls::ClientConfig;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio_rustls::TlsConnector;
use tokio_tungstenite::tungstenite::protocol::Message;

pub const LOCAL_PORT: u16 = 18080;

type BoxError = Box<dyn std::error::Error + Send + Sync>;

/// Unified async read+write stream trait object
trait AsyncReadWrite: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send {}
impl<T: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send> AsyncReadWrite for T {}
type DynStream = Box<dyn AsyncReadWrite>;

#[derive(Debug, Clone)]
pub struct SystemProxy {
    pub host: String,
    pub port: u16,
}

/// Read the system HTTP proxy from the Windows registry.
pub fn read_system_proxy() -> Option<SystemProxy> {
    #[cfg(windows)]
    {
        use windows::core::PCWSTR;
        use windows::Win32::System::Registry::{
            RegOpenKeyExW, RegQueryValueExW, HKEY_CURRENT_USER, KEY_READ, REG_DWORD, REG_SZ,
        };

        let subkey: Vec<u16> =
            "Software\\Microsoft\\Windows\\CurrentVersion\\Internet Settings\0"
                .encode_utf16()
                .collect();

        let mut hkey = windows::Win32::System::Registry::HKEY::default();
        unsafe {
            if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(subkey.as_ptr()), 0, KEY_READ, &mut hkey)
                .is_err()
            {
                return None;
            }

            let enable_name: Vec<u16> = "ProxyEnable\0".encode_utf16().collect();
            let mut enable_val: u32 = 0;
            let mut enable_size = std::mem::size_of::<u32>() as u32;
            let mut reg_type = REG_DWORD;
            if RegQueryValueExW(
                hkey,
                PCWSTR(enable_name.as_ptr()),
                None,
                Some(&mut reg_type),
                Some(&mut enable_val as *mut u32 as *mut u8),
                Some(&mut enable_size),
            )
            .is_err()
                || enable_val == 0
            {
                return None;
            }

            let server_name: Vec<u16> = "ProxyServer\0".encode_utf16().collect();
            let mut buf = vec![0u8; 512];
            let mut buf_size = buf.len() as u32;
            let mut reg_type2 = REG_SZ;
            if RegQueryValueExW(
                hkey,
                PCWSTR(server_name.as_ptr()),
                None,
                Some(&mut reg_type2),
                Some(buf.as_mut_ptr()),
                Some(&mut buf_size),
            )
            .is_err()
            {
                return None;
            }

            let words: Vec<u16> = buf[..buf_size as usize]
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            let proxy_str = String::from_utf16_lossy(&words)
                .trim_end_matches('\0')
                .to_string();

            parse_proxy_server(&proxy_str)
        }
    }
    #[cfg(not(windows))]
    None
}

fn parse_proxy_server(s: &str) -> Option<SystemProxy> {
    let addr = if s.contains('=') {
        s.split(';')
            .find_map(|part| {
                let part = part.trim();
                part.strip_prefix("https=")
                    .or_else(|| part.strip_prefix("http="))
            })
            .unwrap_or(s)
    } else {
        s
    };
    let addr = addr
        .strip_prefix("http://")
        .or_else(|| addr.strip_prefix("https://"))
        .unwrap_or(addr);
    let (host, port_str) = addr.rsplit_once(':')?;
    let port: u16 = port_str.trim_end_matches('/').parse().ok()?;
    if host.is_empty() {
        return None;
    }
    Some(SystemProxy { host: host.to_string(), port })
}

/// Send a plain HTTPS GET to Railway to wake it from sleep.
/// Railway free tier sleeps after ~5 min of inactivity; any HTTP request wakes it.
/// We fire-and-forget: if it fails (e.g. already awake, network error) we just continue.
async fn wake_railway(
    host: &str,
    port: u16,
    system_proxy: &Option<SystemProxy>,
    tls_config: Arc<ClientConfig>,
) {
    println!("[LocalProxy] Waking Railway at {host}:{port}...");
    let result = async {
        let mut stream = connect_to_railway_tls(host, port, system_proxy, tls_config).await?;
        // Send a minimal HTTP/1.1 GET to /health — Railway just needs to see an HTTP request
        let req = format!(
            "GET /health HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n"
        );
        stream.write_all(req.as_bytes()).await?;
        // Read a few bytes of the response (we don't care about the content)
        let mut buf = [0u8; 256];
        let _ = stream.read(&mut buf).await;
        Ok::<_, BoxError>(())
    }
    .await;

    match result {
        Ok(_) => println!("[LocalProxy] Railway wake-up ping sent."),
        Err(e) => println!("[LocalProxy] Wake-up ping failed (may already be awake): {e}"),
    }
}

/// Build a rustls ClientConfig that trusts the OS certificate store.
fn tls_config() -> Arc<ClientConfig> {
    let mut roots = rustls::RootCertStore::empty();
    let result = rustls_native_certs::load_native_certs();
    for cert in result.certs {
        roots.add(cert).ok();
    }
    Arc::new(
        ClientConfig::builder()
            .with_root_certificates(roots)
            .with_no_client_auth(),
    )
}

pub async fn start(
    railway_host: String,
    railway_port: u16,
    railway_token: String,
) -> Option<SocketAddr> {
    let system_proxy = read_system_proxy();
    println!(
        "[LocalProxy] System proxy: {}",
        system_proxy
            .as_ref()
            .map(|p| format!("{}:{}", p.host, p.port))
            .unwrap_or_else(|| "none (direct)".to_string())
    );

    let tls_config = tls_config();

    // Wake up Railway if it's sleeping (free tier sleeps after inactivity).
    // Send a plain HTTPS GET — Railway wakes on any HTTP request.
    wake_railway(&railway_host, railway_port, &system_proxy, tls_config.clone()).await;

    let addr = SocketAddr::from(([127, 0, 0, 1], LOCAL_PORT));
    let listener = TcpListener::bind(addr).await.ok()?;
    let bound = listener.local_addr().ok()?;
    println!("[LocalProxy] Listening on {bound}");

    tokio::spawn(async move {
        loop {
            let Ok((client, peer)) = listener.accept().await else { continue };
            let railway_host = railway_host.clone();
            let railway_token = railway_token.clone();
            let system_proxy = system_proxy.clone();
            let tls_config = tls_config.clone();
            tokio::spawn(async move {
                if let Err(e) = handle_client(
                    client,
                    railway_host,
                    railway_port,
                    railway_token,
                    system_proxy,
                    tls_config,
                )
                .await
                {
                    let s = e.to_string();
                    if !s.contains("reset") && !s.contains("broken pipe") {
                        eprintln!("[LocalProxy] Error from {peer}: {e}");
                    }
                }
            });
        }
    });

    Some(bound)
}

async fn handle_client(
    mut client: TcpStream,
    railway_host: String,
    railway_port: u16,
    railway_token: String,
    system_proxy: Option<SystemProxy>,
    tls_config: Arc<ClientConfig>,
) -> Result<(), BoxError> {
    // Read CONNECT request from WebView2
    let mut buf = vec![0u8; 4096];
    let n = client.read(&mut buf).await?;
    let request = std::str::from_utf8(&buf[..n]).unwrap_or("");
    let target = parse_connect_target(request).ok_or("Not a CONNECT request")?;
    println!("[LocalProxy] CONNECT {target} → Railway WS {railway_host}:{railway_port}");

    // Connect to Railway over TLS (via corp proxy if present)
    let upstream: DynStream =
        connect_to_railway_tls(&railway_host, railway_port, &system_proxy, tls_config).await?;

    // WebSocket client handshake over the TLS stream
    let ws_url = format!(
        "wss://{railway_host}/tunnel?target={target}"
    );
    let ws_request = tokio_tungstenite::tungstenite::http::Request::builder()
        .uri(&ws_url)
        .header("Host", &railway_host)
        .header("Authorization", format!("Bearer {railway_token}"))
        .header("Connection", "Upgrade")
        .header("Upgrade", "websocket")
        .header("Sec-WebSocket-Version", "13")
        .header("Sec-WebSocket-Key", generate_ws_key())
        .body(())
        .map_err(|e| format!("WS request build error: {e}"))?;

    let (ws_stream, _resp) = tokio_tungstenite::client_async(ws_request, upstream)
        .await
        .map_err(|e| format!("WS handshake failed: {e}"))?;

    println!("[LocalProxy] WS tunnel established for {target}");

    // Tell WebView2 the tunnel is ready
    client.write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n").await?;

    // Bidirectional relay: WebView2 TCP bytes ↔ WebSocket binary frames
    let (mut ws_sink, mut ws_stream) = ws_stream.split();
    let (mut client_read, mut client_write) = client.into_split();

    // Client → WS: read from WebView2, send as binary frames
    let client_to_ws = async {
        let mut buf = vec![0u8; 32 * 1024];
        loop {
            let n = match client_read.read(&mut buf).await {
                Ok(0) | Err(_) => break,
                Ok(n) => n,
            };
            if ws_sink.send(Message::Binary(buf[..n].to_vec().into())).await.is_err() {
                break;
            }
        }
    };

    // WS → Client: read binary frames, write to WebView2
    let ws_to_client = async {
        while let Some(msg) = ws_stream.next().await {
            match msg {
                Ok(Message::Binary(data)) => {
                    if client_write.write_all(&data).await.is_err() {
                        break;
                    }
                }
                Ok(Message::Close(_)) | Err(_) => break,
                _ => {}
            }
        }
    };

    tokio::select! {
        _ = client_to_ws => {}
        _ = ws_to_client => {}
    }

    Ok(())
}

/// Connect to Railway over TLS.
/// If a corporate proxy is configured, tunnel through it first via CONNECT,
/// then perform the TLS handshake over that tunnel.
async fn connect_to_railway_tls(
    railway_host: &str,
    railway_port: u16,
    system_proxy: &Option<SystemProxy>,
    tls_config: Arc<ClientConfig>,
) -> Result<DynStream, BoxError> {
    // Step 1: get a raw TCP stream (direct or via corp proxy tunnel)
    let tcp: TcpStream = if let Some(corp) = system_proxy {
        let corp_addr = format!("{}:{}", corp.host, corp.port);
        let mut stream = TcpStream::connect(&corp_addr).await?;

        // Ask corp proxy to open a tunnel to Railway
        let req = format!(
            "CONNECT {railway_host}:{railway_port} HTTP/1.1\r\nHost: {railway_host}:{railway_port}\r\n\r\n"
        );
        stream.write_all(req.as_bytes()).await?;

        let mut buf = vec![0u8; 1024];
        let n = stream.read(&mut buf).await?;
        let resp = std::str::from_utf8(&buf[..n]).unwrap_or("");
        if !resp.contains("200") {
            return Err(format!("Corp proxy rejected CONNECT to Railway: {resp}").into());
        }
        stream
    } else {
        TcpStream::connect(format!("{railway_host}:{railway_port}")).await?
    };

    // Step 2: TLS handshake over the TCP stream
    let connector = TlsConnector::from(tls_config);
    let server_name = rustls::pki_types::ServerName::try_from(railway_host.to_string())?;
    let tls_stream = connector.connect(server_name, tcp).await?;

    Ok(Box::new(tls_stream))
}

fn generate_ws_key() -> String {
    let mut key = [0u8; 16];
    use std::time::{SystemTime, UNIX_EPOCH};
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    // Simple pseudo-random fill — just needs to be unique per handshake
    for (i, byte) in key.iter_mut().enumerate() {
        *byte = ((seed >> (i % 16)) ^ (i as u128 * 251)) as u8;
    }
    STANDARD.encode(key)
}

fn parse_connect_target(request: &str) -> Option<&str> {
    let line = request.lines().next()?;
    let mut parts = line.split_whitespace();
    if parts.next()? != "CONNECT" {
        return None;
    }
    parts.next()
}
