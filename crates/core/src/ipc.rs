//! Local control channel: JSON lines over TCP on 127.0.0.1, guarded by a random token that
//! is stored in a file only the current user can read.

use crate::config::Config;
use crate::manager::{AddRequest, Manager};
use anyhow::{anyhow, Context, Result};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio_util::sync::CancellationToken;

const MAX_LINE: u64 = 4 << 20;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum Request {
    Ping,
    Add(AddRequest),
    List,
    Get { id: i64 },
    Pause { id: Option<i64> },
    Resume { id: Option<i64> },
    Remove { id: i64, #[serde(default)] delete_file: bool },
    Move { id: i64, delta: i32 },
    GetConfig,
    SetConfig { config: Config },
    /// Bring the GUI window to the front (if one is running).
    Show,
    Shutdown,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Envelope {
    token: String,
    request: Request,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Response {
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default)]
    pub data: Value,
}

impl Response {
    fn ok(data: Value) -> Self {
        Response { ok: true, error: None, data }
    }
    fn err(e: impl std::fmt::Display) -> Self {
        Response { ok: false, error: Some(e.to_string()), data: Value::Null }
    }
    pub fn into_result(self) -> Result<Value> {
        if self.ok {
            Ok(self.data)
        } else {
            Err(anyhow!(self.error.unwrap_or_else(|| "unknown error".into())))
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct IpcInfo {
    pub port: u16,
    pub token: String,
    pub pid: u32,
}

pub type ShowHook = Arc<dyn Fn() + Send + Sync>;

pub struct Server {
    pub info: IpcInfo,
    file: PathBuf,
}

impl Server {
    /// Remove the control file (only if it still points at us).
    pub fn cleanup(&self) {
        if let Ok(s) = std::fs::read_to_string(&self.file) {
            if let Ok(i) = serde_json::from_str::<IpcInfo>(&s) {
                if i.pid == self.info.pid && i.port == self.info.port {
                    let _ = std::fs::remove_file(&self.file);
                }
            }
        }
    }
}

fn write_info(path: &PathBuf, info: &IpcInfo) -> Result<()> {
    if let Some(p) = path.parent() {
        std::fs::create_dir_all(p)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec(info)?)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600))?;
    }
    std::fs::rename(&tmp, path)?;
    Ok(())
}

/// Bind the control port, publish it, and serve requests in the background.
pub async fn start_server(
    manager: Manager,
    shutdown: CancellationToken,
    on_show: Option<ShowHook>,
) -> Result<Server> {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
    let mut raw = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut raw);
    let info = IpcInfo {
        port: listener.local_addr()?.port(),
        token: hex::encode(raw),
        pid: std::process::id(),
    };
    let file = crate::paths::ipc_file();
    write_info(&file, &info)?;
    let token = info.token.clone();
    tokio::spawn(async move {
        loop {
            let (sock, _) = tokio::select! {
                _ = shutdown.cancelled() => break,
                r = listener.accept() => match r { Ok(x) => x, Err(_) => continue },
            };
            let (m, t, s, show) = (manager.clone(), token.clone(), shutdown.clone(), on_show.clone());
            tokio::spawn(async move {
                let _ = handle_conn(sock, m, t, s, show).await;
            });
        }
    });
    Ok(Server { info, file })
}

async fn handle_conn(
    sock: TcpStream,
    m: Manager,
    token: String,
    shutdown: CancellationToken,
    show: Option<ShowHook>,
) -> Result<()> {
    let (r, mut w) = sock.into_split();
    let mut reader = BufReader::new(r.take(MAX_LINE));
    let mut line = String::new();
    loop {
        line.clear();
        if reader.read_line(&mut line).await? == 0 {
            return Ok(());
        }
        let resp = match serde_json::from_str::<Envelope>(&line) {
            Err(e) => Response::err(format!("bad request: {e}")),
            Ok(env) if env.token != token => Response::err("not authorised"),
            Ok(env) => match handle(&m, env.request, Some(&shutdown), show.as_ref()).await {
                Ok(v) => Response::ok(v),
                Err(e) => Response::err(format!("{e:#}")),
            },
        };
        let mut out = serde_json::to_vec(&resp)?;
        out.push(b'\n');
        w.write_all(&out).await?;
    }
}

/// Execute one request against a manager (used by the server and by offline CLI commands).
pub async fn handle(
    m: &Manager,
    req: Request,
    shutdown: Option<&CancellationToken>,
    show: Option<&ShowHook>,
) -> Result<Value> {
        Ok(match req {
            Request::Ping => json!({ "version": crate::VERSION, "gui": show.is_some() }),
            Request::Add(a) => json!({ "id": m.add(a)? }),
            Request::List => serde_json::to_value(m.list()?)?,
            Request::Get { id } => serde_json::to_value(m.get(id)?)?,
            Request::Pause { id: Some(id) } => { m.pause(id).await?; Value::Null }
            Request::Pause { id: None } => { m.pause_all().await?; Value::Null }
            Request::Resume { id: Some(id) } => { m.resume(id).await?; Value::Null }
            Request::Resume { id: None } => { m.resume_all().await?; Value::Null }
            Request::Remove { id, delete_file } => { m.remove(id, delete_file).await?; Value::Null }
            Request::Move { id, delta } => { m.move_in_queue(id, delta)?; Value::Null }
            Request::GetConfig => serde_json::to_value(m.config())?,
            Request::SetConfig { config } => { m.set_config(config)?; Value::Null }
            Request::Show => {
                if let Some(f) = show { f() }
                Value::Null
            }
            Request::Shutdown => {
                if let Some(s) = shutdown { s.cancel() }
                Value::Null
            }
        })
}

/// Client for a running Download Fast instance.
pub struct Client {
    info: IpcInfo,
}

impl Client {
    pub fn read_info() -> Option<IpcInfo> {
        let s = std::fs::read_to_string(crate::paths::ipc_file()).ok()?;
        serde_json::from_str(&s).ok()
    }

    /// Connect to a running instance, if there is one that answers.
    pub async fn connect() -> Option<Client> {
        let c = Client { info: Self::read_info()? };
        match tokio::time::timeout(Duration::from_secs(2), c.call(Request::Ping)).await {
            Ok(Ok(r)) if r.ok => Some(c),
            _ => None,
        }
    }

    pub async fn call(&self, request: Request) -> Result<Response> {
        let mut s = TcpStream::connect(("127.0.0.1", self.info.port))
            .await
            .context("Download Fast is not running")?;
        let mut line = serde_json::to_vec(&Envelope { token: self.info.token.clone(), request })?;
        line.push(b'\n');
        s.write_all(&line).await?;
        let mut reader = BufReader::new(s);
        let mut out = String::new();
        reader.read_line(&mut out).await?;
        Ok(serde_json::from_str(&out).context("bad reply from Download Fast")?)
    }

    pub async fn request(&self, request: Request) -> Result<Value> {
        self.call(request).await?.into_result()
    }
}
