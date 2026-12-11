//! End-to-end tests of the `downloadfast` binary against a tiny local HTTP server.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::{Child, Command, Output};
use std::time::{Duration, Instant};

const BIN: &str = env!("CARGO_BIN_EXE_downloadfast");

fn body(len: usize) -> Vec<u8> {
    (0..len).map(|i| (i % 251) as u8).collect()
}

/// Serves `len` bytes for any request (no range support), forever.
fn serve(len: usize) -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    std::thread::spawn(move || {
        let data = body(len);
        for s in l.incoming() {
            let Ok(mut s) = s else { continue };
            let data = data.clone();
            std::thread::spawn(move || {
                let mut req = Vec::new();
                let mut buf = [0u8; 1024];
                while !req.windows(4).any(|w| w == b"\r\n\r\n") {
                    match s.read(&mut buf) {
                        Ok(0) | Err(_) => return,
                        Ok(n) => req.extend_from_slice(&buf[..n]),
                    }
                }
                let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", data.len());
                let _ = s.write_all(head.as_bytes());
                let _ = s.write_all(&data);
            });
        }
    });
    format!("http://{addr}/files/sample.bin")
}

fn run(home: &Path, args: &[&str]) -> Output {
    Command::new(BIN).env("DOWNLOADFAST_HOME", home).args(args).output().unwrap()
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).to_string()
}

struct Daemon(Child);
impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.0.kill();
    }
}

#[test]
fn cli_add_list_via_service() {
    let url = serve(300_000);
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let dl = tmp.path().join("dl");
    let mut daemon = Daemon(Command::new(BIN).env("DOWNLOADFAST_HOME", &home).arg("daemon").spawn().unwrap());

    let deadline = Instant::now() + Duration::from_secs(15);
    while !home.join("ipc.json").exists() {
        assert!(Instant::now() < deadline, "service did not start");
        std::thread::sleep(Duration::from_millis(50));
    }

    let o = run(&home, &["add", &url, "-o", dl.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(stdout(&o).contains("Added #1"), "{}", stdout(&o));

    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let o = run(&home, &["list", "--json"]);
        let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
        if v[0]["status"] == "done" {
            break;
        }
        assert!(v[0]["status"] != "failed", "{v}");
        assert!(Instant::now() < deadline, "not done: {v}");
        std::thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(std::fs::read(dl.join("sample.bin")).unwrap(), body(300_000));
    assert!(stdout(&run(&home, &["list"])).contains("done"));

    let o = run(&home, &["config", "--limit", "1M", "--parallel", "2", "--schedule", "23:00-07:00"]);
    let s = stdout(&o);
    assert!(s.contains("1.0 MiB/s") && s.contains("23:00-07:00"), "{s}");

    let o = run(&home, &["remove", "1"]);
    assert!(o.status.success());
    assert!(stdout(&run(&home, &["list"])).contains("No downloads"));
    assert!(dl.join("sample.bin").exists(), "remove without --delete-file keeps the file");

    assert!(stdout(&run(&home, &["stop"])).contains("stopped"));
    let deadline = Instant::now() + Duration::from_secs(10);
    while daemon.0.try_wait().unwrap().is_none() {
        assert!(Instant::now() < deadline, "service did not exit");
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(!home.join("ipc.json").exists());
}

#[test]
fn cli_get_without_service() {
    let url = serve(123_456);
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let dl = tmp.path().join("dl");
    let o = run(&home, &["get", &url, "-o", dl.to_str().unwrap(), "--name", "renamed.bin"]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(std::fs::read(dl.join("renamed.bin")).unwrap(), body(123_456));
    assert!(!home.join("ipc.json").exists());

    let o = run(&home, &["get", "ftp://example.com/x"]);
    assert!(!o.status.success());
    let o = run(&home, &["get", &url, "-c", "40"]);
    assert!(!o.status.success(), "more than 32 connections must be refused");
}
