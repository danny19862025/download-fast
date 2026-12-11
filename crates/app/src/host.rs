//! Native-messaging bridge. Browsers start `downloadfast` with special arguments;
//! it then reads length-prefixed JSON from stdin, passes links to the running
//! Download Fast (starting it if needed) and answers on stdout.
//!
//! Messages:
//!   {"cmd":"ping"}                                  -> {"ok":true,"version":..,"running":bool,"window":bool}
//!   {"cmd":"add","urls":[..],"filename":"x.iso"}     -> {"ok":true,"id":N}
//!   {"cmd":"show"}                                  -> {"ok":true}
//! Failures answer {"ok":false,"error":"..."}.

use anyhow::{anyhow, bail, Result};
use serde::Deserialize;
use serde_json::{json, Value};
use std::io::{ErrorKind, Read, Write};

use std::time::{Duration, Instant};
use downloadfast_core::ipc::{Client, Request};
use downloadfast_core::AddRequest;

pub const HOST_NAME: &str = "app.downloadfast.host";
pub const FIREFOX_ID: &str = "downloadfast@downloadfast.app";
/// The ID of the extension when loaded by hand (fixed by the "key" in manifest.chrome.json).
pub const CHROME_ID: &str = "lmgmihaadaddpnodkkfgefobenmajdmc";
/// The IDs the Chrome Web Store and Edge Add-ons give the published extension.
/// Empty until it is published. Once set, `setup-browser` (run by the installer) asks
/// Chrome and Edge to add it from their store, and the program accepts it.
/// Chrome Web Store item ID (Developer Dashboard).
pub const CHROME_STORE_ID: &str = "kimnhmehlpgdocpbdjpplgphbicfmbfo";
/// Edge Add-ons "CRX ID" (Partner Center, Extension overview).
pub const EDGE_STORE_ID: &str = "iaonjdfdcghggijldhoilheddddbannh";

/// Every Chrome-family extension ID allowed to talk to the program.
pub fn chromium_ids() -> Vec<&'static str> {
    [CHROME_ID, CHROME_STORE_ID, EDGE_STORE_ID].into_iter().filter(|id| !id.is_empty()).collect()
}

/// Largest message accepted from the browser.
const MAX_MESSAGE: u32 = 1024 * 1024;

/// Chrome passes the caller's origin; Firefox passes the manifest path and the extension ID.
pub fn is_browser_launch(args: &[String]) -> bool {
    match args.get(1) {
        Some(a) if a.starts_with("chrome-extension://") => true,
        Some(a) => a.ends_with(".json") && args.get(2).is_some_and(|id| id == FIREFOX_ID),
        None => false,
    }
}

/// Read one message. `Ok(None)` when the browser closed the pipe.
pub fn read_msg(r: &mut impl Read) -> Result<Option<Value>> {
    let mut len = [0u8; 4];
    match r.read_exact(&mut len) {
        Err(e) if e.kind() == ErrorKind::UnexpectedEof => return Ok(None),
        Err(e) => return Err(e.into()),
        Ok(()) => {}
    }
    let n = u32::from_ne_bytes(len);
    if n > MAX_MESSAGE {
        bail!("message too large ({n} bytes)");
    }
    let mut buf = vec![0u8; n as usize];
    r.read_exact(&mut buf)?;
    Ok(Some(serde_json::from_slice(&buf)?))
}

pub fn write_msg(w: &mut impl Write, v: &Value) -> Result<()> {
    let body = serde_json::to_vec(v)?;
    w.write_all(&(body.len() as u32).to_ne_bytes())?;
    w.write_all(&body)?;
    w.flush()?;
    Ok(())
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

pub fn run() -> Result<i32> {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
    let mut input = std::io::stdin().lock();
    let mut output = std::io::stdout().lock();
    loop {
        let reply = match read_msg(&mut input) {
            Ok(None) => return Ok(0),
            Ok(Some(v)) => rt.block_on(handle(v)),
            Err(e) => {
                // The stream is out of step; answer once and stop.
                let _ = write_msg(&mut output, &json!({ "ok": false, "error": format!("{e:#}") }));
                return Ok(1);
            }
        };
        write_msg(&mut output, &reply)?;
    }
}

async fn handle(v: Value) -> Value {
    let msg: Msg = match serde_json::from_value(v) {
        Ok(m) => m,
        Err(e) => return json!({ "ok": false, "error": format!("bad message: {e}") }),
    };
    match respond(msg).await {
        Ok(v) => v,
        Err(e) => json!({ "ok": false, "error": format!("{e:#}") }),
    }
}

async fn has_window(c: &Client) -> bool {
    c.request(Request::Ping).await.ok().and_then(|v| v["gui"].as_bool()).unwrap_or(false)
}

async fn respond(msg: Msg) -> Result<Value> {
    match msg {
        Msg::Ping => {
            let c = Client::connect().await;
            let window = match &c {
                Some(c) => has_window(c).await,
                None => false,
            };
            Ok(json!({ "ok": true, "version": downloadfast_core::VERSION, "running": c.is_some(), "window": window }))
        }
        Msg::Add { urls, filename } => {
            let filename = filename
                .map(|f| f.rsplit(['/', '\\']).next().unwrap_or_default().to_string())
                .filter(|f| !f.trim().is_empty());
            let c = ensure_running().await?;
            let v = c
                .request(Request::Add(AddRequest { urls, file_name: filename, ..Default::default() }))
                .await?;
            Ok(json!({ "ok": true, "id": v["id"] }))
        }
        Msg::Show => {
            match Client::connect().await {
                Some(c) if has_window(&c).await => {
                    c.request(Request::Show).await?;
                }
                // Not running, or running without a window: the window takes over.
                _ => {
                    crate::spawn::detached(&["gui"])?;
                    wait_for_service(Duration::from_secs(15), None).await?;
                }
            }
            Ok(json!({ "ok": true }))
        }
    }
}

/// Wait until the control port answers. Gives up early if `child` exits first.
async fn wait_for_service(limit: Duration, mut child: Option<&mut crate::spawn::Detached>) -> Result<Client> {
    let deadline = Instant::now() + limit;
    loop {
        if let Some(c) = Client::connect().await {
            return Ok(c);
        }
        if let Some(ch) = child.as_deref_mut() {
            if ch.exited() {
                bail!("Download Fast exited before it was ready");
            }
        }
        if Instant::now() > deadline {
            bail!("Download Fast did not start in time");
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// Connect, starting Download Fast if needed: the window by default, or the
/// background service when there is no display (or DOWNLOADFAST_HOST_LAUNCH=daemon).
async fn ensure_running() -> Result<Client> {
    if let Some(c) = Client::connect().await {
        return Ok(c);
    }
    let preferred = std::env::var("DOWNLOADFAST_HOST_LAUNCH").unwrap_or_else(|_| "gui".into());
    let mode = if preferred == "daemon" { "daemon" } else { "gui" };
    let mut child = crate::spawn::detached(&[mode])?;
    match wait_for_service(Duration::from_secs(15), Some(&mut child)).await {
        Ok(c) => Ok(c),
        Err(_) if mode == "gui" => {
            let mut child = crate::spawn::detached(&["daemon"])?;
            wait_for_service(Duration::from_secs(10), Some(&mut child))
                .await
                .map_err(|e| anyhow!("could not start Download Fast: {e}"))
        }
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_framing_roundtrip() {
        let mut buf = Vec::new();
        let a = json!({ "cmd": "add", "urls": ["https://example.com/ü.iso"] });
        write_msg(&mut buf, &a).unwrap();
        write_msg(&mut buf, &json!({ "cmd": "ping" })).unwrap();
        let body = serde_json::to_vec(&a).unwrap();
        assert_eq!(&buf[..4], &(body.len() as u32).to_ne_bytes());

        let mut r = &buf[..];
        assert_eq!(read_msg(&mut r).unwrap(), Some(a));
        assert_eq!(read_msg(&mut r).unwrap(), Some(json!({ "cmd": "ping" })));
        assert_eq!(read_msg(&mut r).unwrap(), None, "clean end of stream");

        let huge = (MAX_MESSAGE + 1).to_ne_bytes();
        assert!(read_msg(&mut &huge[..]).is_err());
        let truncated = [10u8, 0, 0, 0, b'{'];
        assert!(read_msg(&mut &truncated[..]).is_err());
    }

    #[test]
    fn recognises_browser_launches() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert!(is_browser_launch(&s(&["downloadfast", "chrome-extension://lmgm/"])));
        assert!(is_browser_launch(&s(&["downloadfast", "chrome-extension://lmgm/", "--parent-window=0"])));
        assert!(is_browser_launch(&s(&["downloadfast", "/usr/lib/mozilla/native-messaging-hosts/app.downloadfast.host.json", FIREFOX_ID])));
        assert!(!is_browser_launch(&s(&["downloadfast", "add", "https://x/y"])));
        assert!(!is_browser_launch(&s(&["downloadfast", "list.json"])));
        assert!(!is_browser_launch(&s(&["downloadfast"])));
    }
}
