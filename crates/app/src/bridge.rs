//! Browser bridge for the Microsoft Store version.
//!
//! A Store (MSIX) app cannot register a native-messaging host: Windows keeps its
//! registry writes inside the package, where browsers never look. So while Download
//! Fast is open it also listens on a fixed port on 127.0.0.1, and the extension
//! falls back to it when native messaging is not there.
//!
//! The bridge speaks the same three messages as the native host (see host.rs):
//!   POST /v1  {"cmd":"ping"} | {"cmd":"add","urls":[..],"filename":".."} | {"cmd":"show"}
//!
//! Who may use it:
//! - only connections to 127.0.0.1 (the socket is bound there);
//! - only requests whose Host is 127.0.0.1:PORT or localhost:PORT (stops DNS rebinding);
//! - only requests whose Origin is the Download Fast extension: the Chrome Web Store,
//!   Edge Add-ons or unpacked Chrome ID, or a Firefox extension (moz-extension://).
//!   Web pages cannot set Origin, so a site cannot add downloads or open the window.
//!   Firefox gives each installed extension a random origin, so any Firefox extension
//!   passes this check; extensions can already download files themselves.
//! - nothing else: no list, no settings, no files.

use anyhow::Result;
use serde::Deserialize;
use serde_json::{json, Value};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio_util::sync::CancellationToken;

use downloadfast_core::ipc::{self, Request, ShowHook};
use downloadfast_core::{AddRequest, Manager};

/// The port the extension looks for. Keep in step with BRIDGE_URL in extension/src/logic.js.
pub const PORT: u16 = 47873;

const MAX_HEAD: usize = 16 * 1024;
const MAX_BODY: usize = 1024 * 1024;

/// Is this the Download Fast extension?
pub fn origin_allowed(origin: &str) -> bool {
    if let Some(id) = origin.strip_prefix("chrome-extension://") {
        return crate::host::chromium_ids().contains(&id.trim_end_matches('/'));
    }
    if let Some(uuid) = origin.strip_prefix("moz-extension://") {
        let uuid = uuid.trim_end_matches('/');
        return !uuid.is_empty() && uuid.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
    }
    false
}

/// Was the request addressed to this machine's loopback by name?
pub fn host_allowed(host: &str, port: u16) -> bool {
    host == format!("127.0.0.1:{port}") || host == format!("localhost:{port}")
}

/// What the bridge does with one message.
pub trait Dispatch: Send + Sync + 'static {
    fn call(&self, msg: Value) -> impl std::future::Future<Output = Value> + Send;
}

/// The real dispatcher: the running Download Fast.
pub struct Local {
    pub manager: Manager,
    pub show: Option<ShowHook>,
}

#[derive(Deserialize)]
#[serde(tag = "cmd", rename_all = "lowercase")]
enum Msg {
    Ping,
    Add {
        urls: Vec<String>,
        #[serde(default)]
        filename: Option<String>,
    },
    Show,
}

impl Dispatch for Local {
    async fn call(&self, v: Value) -> Value {
        let msg: Msg = match serde_json::from_value(v) {
            Ok(m) => m,
            Err(e) => return json!({ "ok": false, "error": format!("bad message: {e}") }),
        };
        let r: Result<Value> = async {
            Ok(match msg {
                Msg::Ping => json!({
                    "ok": true,
                    "version": downloadfast_core::VERSION,
                    "running": true,
                    "window": self.show.is_some(),
                    "via": "bridge",
                }),
                Msg::Add { urls, filename } => {
                    if urls.is_empty() {
                        anyhow::bail!("no link to download");
                    }
                    let file_name = filename
                        .map(|f| f.rsplit(['/', '\\']).next().unwrap_or_default().to_string())
                        .filter(|f| !f.trim().is_empty());
                    let v = ipc::handle(
                        &self.manager,
                        Request::Add(AddRequest { urls, file_name, ..Default::default() }),
                        None,
                        self.show.as_ref(),
                    )
                    .await?;
                    json!({ "ok": true, "id": v["id"] })
                }
                Msg::Show => match &self.show {
                    Some(f) => {
                        f();
                        json!({ "ok": true })
                    }
                    None => anyhow::bail!("Download Fast is running without a window"),
                },
            })
        }
        .await;
        r.unwrap_or_else(|e| json!({ "ok": false, "error": format!("{e:#}") }))
    }
}

/// Listen on 127.0.0.1:`port` until `shutdown`. Fails if the port is taken.
pub async fn start<D: Dispatch>(port: u16, dispatch: D, shutdown: CancellationToken) -> Result<u16> {
    let listener = TcpListener::bind(("127.0.0.1", port)).await?;
    let port = listener.local_addr()?.port();
    let dispatch = std::sync::Arc::new(dispatch);
    tokio::spawn(async move {
        loop {
            let (sock, _) = tokio::select! {
                _ = shutdown.cancelled() => break,
                r = listener.accept() => match r { Ok(x) => x, Err(_) => continue },
            };
            let d = dispatch.clone();
            tokio::spawn(async move {
                let _ = tokio::time::timeout(Duration::from_secs(10), serve(sock, port, &*d)).await;
            });
        }
    });
    Ok(port)
}

/// Start the bridge for a running instance; a taken port is reported, not fatal.
pub async fn start_for(manager: Manager, show: Option<ShowHook>, shutdown: CancellationToken) {
    if let Err(e) = start(PORT, Local { manager, show }, shutdown).await {
        eprintln!("Browser bridge not started (port {PORT}): {e}");
    }
}

struct Head {
    method: String,
    path: String,
    headers: Vec<(String, String)>,
}

impl Head {
    fn get(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }
}

fn parse_head(raw: &str) -> Option<Head> {
    let mut lines = raw.split("\r\n");
    let mut first = lines.next()?.split(' ');
    let (method, path) = (first.next()?.to_string(), first.next()?.to_string());
    let headers = lines
        .filter(|l| !l.is_empty())
        .filter_map(|l| l.split_once(':').map(|(k, v)| (k.trim().to_string(), v.trim().to_string())))
        .collect();
    Some(Head { method, path, headers })
}

async fn reply(sock: &mut TcpStream, status: &str, origin: Option<&str>, body: Option<&Value>) -> Result<()> {
    let body = body.map(serde_json::to_vec).transpose()?.unwrap_or_default();
    let mut head = format!("HTTP/1.1 {status}\r\nConnection: close\r\nVary: Origin\r\nCache-Control: no-store\r\n");
    if let Some(o) = origin {
        head += &format!(
            "Access-Control-Allow-Origin: {o}\r\nAccess-Control-Allow-Methods: POST\r\n\
             Access-Control-Allow-Headers: content-type\r\nAccess-Control-Allow-Private-Network: true\r\n\
             Access-Control-Max-Age: 600\r\n"
        );
    }
    if !body.is_empty() {
        head += "Content-Type: application/json\r\n";
    }
    head += &format!("Content-Length: {}\r\n\r\n", body.len());
    sock.write_all(head.as_bytes()).await?;
    sock.write_all(&body).await?;
    sock.flush().await?;
    Ok(())
}

async fn serve<D: Dispatch>(mut sock: TcpStream, port: u16, d: &D) -> Result<()> {
    // Read the head.
    let mut buf = Vec::with_capacity(1024);
    let end = loop {
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break i;
        }
        if buf.len() > MAX_HEAD {
            return reply(&mut sock, "431 Request Header Fields Too Large", None, None).await;
        }
        let mut chunk = [0u8; 4096];
        let n = sock.read(&mut chunk).await?;
        if n == 0 {
            return Ok(());
        }
        buf.extend_from_slice(&chunk[..n]);
    };
    let Some(head) = std::str::from_utf8(&buf[..end]).ok().and_then(parse_head) else {
        return reply(&mut sock, "400 Bad Request", None, None).await;
    };

    if !head.get("host").is_some_and(|h| host_allowed(h, port)) {
        return reply(&mut sock, "403 Forbidden", None, None).await;
    }
    let Some(origin) = head.get("origin").filter(|o| origin_allowed(o)).map(str::to_string) else {
        return reply(&mut sock, "403 Forbidden", None, None).await;
    };
    if head.path != "/v1" {
        return reply(&mut sock, "404 Not Found", Some(&origin), None).await;
    }
    match head.method.as_str() {
        "OPTIONS" => reply(&mut sock, "204 No Content", Some(&origin), None).await,
        "POST" => {
            let len: usize = head.get("content-length").and_then(|v| v.parse().ok()).unwrap_or(0);
            if len > MAX_BODY {
                return reply(&mut sock, "413 Payload Too Large", Some(&origin), None).await;
            }
            let mut body = buf[end + 4..].to_vec();
            while body.len() < len {
                let mut chunk = vec![0u8; (len - body.len()).min(64 * 1024)];
                let n = sock.read(&mut chunk).await?;
                if n == 0 {
                    break;
                }
                body.extend_from_slice(&chunk[..n]);
            }
            body.truncate(len);
            let answer = match serde_json::from_slice::<Value>(&body) {
                Ok(v) => d.call(v).await,
                Err(e) => json!({ "ok": false, "error": format!("bad message: {e}") }),
            };
            reply(&mut sock, "200 OK", Some(&origin), Some(&answer)).await
        }
        _ => reply(&mut sock, "405 Method Not Allowed", Some(&origin), None).await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_extension_is_allowed() {
        assert!(origin_allowed("chrome-extension://kimnhmehlpgdocpbdjpplgphbicfmbfo"));
        assert!(origin_allowed("chrome-extension://iaonjdfdcghggijldhoilheddddbannh"));
        assert!(origin_allowed("moz-extension://1006f2a4-c823-4aaa-8619-e0956215353f"));
        assert!(!origin_allowed("chrome-extension://aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"));
        assert!(!origin_allowed("https://example.com"));
        assert!(!origin_allowed("http://127.0.0.1:47873"));
        assert!(!origin_allowed("null"));
        assert!(!origin_allowed("moz-extension://"));
        assert!(!origin_allowed("moz-extension://evil.example.com"));
    }

    #[test]
    fn only_loopback_hosts() {
        assert!(host_allowed("127.0.0.1:47873", 47873));
        assert!(host_allowed("localhost:47873", 47873));
        assert!(!host_allowed("attacker.example:47873", 47873));
        assert!(!host_allowed("127.0.0.1", 47873));
    }

    struct Echo;
    impl Dispatch for Echo {
        async fn call(&self, v: Value) -> Value {
            json!({ "ok": true, "echo": v })
        }
    }

    async fn send(port: u16, raw: String) -> String {
        let mut s = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        s.write_all(raw.as_bytes()).await.unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).await.unwrap();
        out
    }

    fn post(port: u16, host: &str, origin: Option<&str>, body: &str) -> String {
        let o = origin.map(|o| format!("Origin: {o}\r\n")).unwrap_or_default();
        let _ = port;
        format!(
            "POST /v1 HTTP/1.1\r\nHost: {host}\r\n{o}Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        )
    }

    #[tokio::test]
    async fn serves_the_extension_and_refuses_the_rest() {
        let stop = CancellationToken::new();
        let port = start(0, Echo, stop.clone()).await.unwrap();
        let host = format!("127.0.0.1:{port}");
        let ext = "moz-extension://1006f2a4-c823-4aaa-8619-e0956215353f";

        let ok = send(port, post(port, &host, Some(ext), r#"{"cmd":"ping"}"#)).await;
        assert!(ok.starts_with("HTTP/1.1 200"), "{ok}");
        assert!(ok.contains(&format!("Access-Control-Allow-Origin: {ext}")));
        assert!(ok.ends_with(r#"{"echo":{"cmd":"ping"},"ok":true}"#), "{ok}");

        let pre = send(
            port,
            format!("OPTIONS /v1 HTTP/1.1\r\nHost: {host}\r\nOrigin: {ext}\r\nAccess-Control-Request-Method: POST\r\n\r\n"),
        )
        .await;
        assert!(pre.starts_with("HTTP/1.1 204"), "{pre}");
        assert!(pre.contains("Access-Control-Allow-Headers: content-type"));

        let site = send(port, post(port, &host, Some("https://example.com"), r#"{"cmd":"add","urls":["https://x/y"]}"#)).await;
        assert!(site.starts_with("HTTP/1.1 403"), "{site}");
        assert!(!site.contains("Access-Control-Allow-Origin"));

        let none = send(port, post(port, &host, None, r#"{"cmd":"ping"}"#)).await;
        assert!(none.starts_with("HTTP/1.1 403"), "{none}");

        let rebind = send(port, post(port, &format!("evil.example:{port}"), Some(ext), r#"{"cmd":"ping"}"#)).await;
        assert!(rebind.starts_with("HTTP/1.1 403"), "{rebind}");

        let bad = send(port, post(port, &host, Some(ext), "not json")).await;
        assert!(bad.contains(r#""ok":false"#), "{bad}");
        stop.cancel();
    }
}
