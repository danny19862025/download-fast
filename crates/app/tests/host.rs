//! Drive the native-messaging bridge exactly as a browser does.

use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const BIN: &str = env!("CARGO_BIN_EXE_downloadfast");
const ORIGIN: &str = "chrome-extension://lmgmihaadaddpnodkkfgefobenmajdmc/";

fn serve(len: usize) -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let Ok(mut s) = s else { continue };
            std::thread::spawn(move || {
                let mut req = Vec::new();
                let mut buf = [0u8; 1024];
                while !req.windows(4).any(|w| w == b"\r\n\r\n") {
                    match s.read(&mut buf) {
                        Ok(0) | Err(_) => return,
                        Ok(n) => req.extend_from_slice(&buf[..n]),
                    }
                }
                let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {len}\r\nConnection: close\r\n\r\n");
                let _ = s.write_all(head.as_bytes());
                let _ = s.write_all(&vec![7u8; len]);
            });
        }
    });
    format!("http://{addr}/files/from-browser.bin")
}

fn frame(v: &Value) -> Vec<u8> {
    let body = serde_json::to_vec(v).unwrap();
    let mut out = (body.len() as u32).to_ne_bytes().to_vec();
    out.extend(body);
    out
}

/// Start the bridge, send `msgs`, close stdin, and read every reply.
fn talk(home: &Path, msgs: &[Value]) -> Vec<Value> {
    let mut child = Command::new(BIN)
        .arg(ORIGIN)
        .env("DOWNLOADFAST_HOME", home)
        .env("DOWNLOADFAST_HOST_LAUNCH", "daemon")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    for m in msgs {
        input.write_all(&frame(m)).unwrap();
    }
    drop(input);
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "bridge exited with {}", out.status);
    let mut replies = Vec::new();
    let mut rest = &out.stdout[..];
    while rest.len() >= 4 {
        let n = u32::from_ne_bytes(rest[..4].try_into().unwrap()) as usize;
        replies.push(serde_json::from_slice(&rest[4..4 + n]).unwrap());
        rest = &rest[4 + n..];
    }
    assert!(rest.is_empty(), "stray bytes on stdout");
    replies
}

#[test]
fn browser_link_reaches_downloadfast() {
    let url = serve(200_000);
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let dl = tmp.path().join("dl");
    std::fs::create_dir_all(&home).unwrap();
    let _stop = StopOnDrop(home.clone());
    let o = Command::new(BIN).env("DOWNLOADFAST_HOME", &home).args(["config", "--dir", dl.to_str().unwrap()]).output().unwrap();
    assert!(o.status.success());

    let r = talk(&home, &[json!({ "cmd": "ping" })]);
    assert_eq!(r[0]["ok"], true);
    assert_eq!(r[0]["running"], false);

    // Not running yet: the bridge starts the service, then queues the link.
    let r = talk(
        &home,
        &[
            json!({ "cmd": "add", "urls": [url], "filename": "C:\\Users\\me\\Downloads\\picked name.bin" }),
            json!({ "cmd": "ping" }),
            json!({ "cmd": "nonsense" }),
        ],
    );
    assert_eq!(r.len(), 3);
    assert_eq!(r[0]["ok"], true, "{}", r[0]);
    assert_eq!(r[0]["id"], 1);
    assert_eq!(r[1]["running"], true);
    assert_eq!(r[2]["ok"], false);

    let r = talk(&home, &[json!({ "cmd": "add", "urls": ["ftp://example.com/x"] })]);
    assert_eq!(r[0]["ok"], false);
    assert!(r[0]["error"].as_str().unwrap().contains("http"), "{}", r[0]);

    // Sorting by type is off unless turned on, so the file is in the download folder itself.
    let file = dl.join("picked name.bin");
    let deadline = Instant::now() + Duration::from_secs(30);
    while !file.exists() {
        assert!(Instant::now() < deadline, "download did not finish");
        std::thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(std::fs::metadata(&file).unwrap().len(), 200_000);

    let o = Command::new(BIN).env("DOWNLOADFAST_HOME", &home).arg("stop").output().unwrap();
    assert!(String::from_utf8_lossy(&o.stdout).contains("stopped"));
}

/// Stop the service the bridge started, even if an assertion failed.
struct StopOnDrop(std::path::PathBuf);
impl Drop for StopOnDrop {
    fn drop(&mut self) {
        let _ = Command::new(BIN).env("DOWNLOADFAST_HOME", &self.0).arg("stop").output();
    }
}
