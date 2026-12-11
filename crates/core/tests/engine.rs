mod common;

use common::{content, start};
use sha2::{Digest, Sha256};
use std::path::Path;
use std::sync::atomic::Ordering::SeqCst;
use std::time::{Duration, Instant};
use downloadfast_core::engine::host_key;
use downloadfast_core::*;

fn tuning() -> Tuning {
    Tuning {
        min_segment: 64 * 1024,
        backoff_base: Duration::from_millis(50),
        persist_every: Duration::from_millis(100),
        progress_every: Duration::from_millis(50),
        ..Default::default()
    }
}

fn manager(store: Store, dir: &Path, f: impl FnOnce(&mut Config)) -> Manager {
    let mut cfg = Config { base_dir: dir.to_path_buf(), sort_by_category: false, ..Config::default() };
    f(&mut cfg);
    let m = Manager::with_tuning(store, cfg, tuning()).unwrap();
    m.start();
    m
}

fn mem_manager(dir: &Path) -> Manager {
    manager(Store::open_in_memory().unwrap(), dir, |_| {})
}

fn add(m: &Manager, urls: &[String]) -> i64 {
    m.add(AddRequest { urls: urls.to_vec(), ..Default::default() }).unwrap()
}

async fn wait_settled(m: &Manager, id: i64, secs: u64) -> DownloadInfo {
    let deadline = Instant::now() + Duration::from_secs(secs);
    loop {
        let d = m.get(id).unwrap();
        if d.download.status.is_settled() {
            return d;
        }
        assert!(Instant::now() < deadline, "timed out; status {:?}", d.download.status);
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}

async fn wait_bytes(m: &Manager, id: i64, at_least: u64) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while m.get(id).unwrap().download.done < at_least {
        assert!(Instant::now() < deadline, "no progress");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

fn assert_done(d: &DownloadInfo, len: u64) {
    assert_eq!(d.download.status, Status::Done, "error: {:?}", d.download.error);
    let data = std::fs::read(d.download.final_path()).unwrap();
    assert_eq!(data.len() as u64, len);
    assert!(data == content(len), "content differs");
    assert!(!d.download.part_path().exists());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn downloads_with_8_connections_bytes_match() {
    let s = start().await;
    let dir = tempfile::tempdir().unwrap();
    let m = mem_manager(dir.path());
    let id = add(&m, &[s.url("/file/4194304?delay_ms=5")]);
    let d = wait_settled(&m, id, 30).await;
    assert_done(&d, 4194304);
    assert!(d.download.resumable);
    let max = s.stats.max_active.load(SeqCst);
    assert!(max >= 6, "only {max} parallel connections");
    assert!(max <= 9, "{max} parallel connections");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn ignores_range_falls_back() {
    let s = start().await;
    let dir = tempfile::tempdir().unwrap();
    let m = mem_manager(dir.path());
    let id = add(&m, &[s.url("/norange/1000000")]);
    let d = wait_settled(&m, id, 30).await;
    assert_done(&d, 1000000);
    assert!(!d.download.resumable);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn no_length_single_connection() {
    let s = start().await;
    let dir = tempfile::tempdir().unwrap();
    let m = mem_manager(dir.path());
    let id = add(&m, &[s.url("/nolen/500000")]);
    let d = wait_settled(&m, id, 30).await;
    assert_done(&d, 500000);
    assert_eq!(d.download.total, Some(500000));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn empty_file() {
    let s = start().await;
    let dir = tempfile::tempdir().unwrap();
    let m = mem_manager(dir.path());
    let id = add(&m, &[s.url("/file/0")]);
    let d = wait_settled(&m, id, 30).await;
    assert_done(&d, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pause_then_resume_completes() {
    let s = start().await;
    let dir = tempfile::tempdir().unwrap();
    let m = mem_manager(dir.path());
    let len = 4 << 20;
    let id = add(&m, &[s.url(&format!("/file/{len}?delay_ms=40"))]);
    wait_bytes(&m, id, 200_000).await;
    m.pause(id).await.unwrap();
    let d = m.get(id).unwrap();
    assert_eq!(d.download.status, Status::Paused);
    assert!(d.download.part_path().exists());
    assert!(d.download.done < len);
    m.resume(id).await.unwrap();
    let d = wait_settled(&m, id, 60).await;
    assert_done(&d, len);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn resume_after_engine_restart() {
    let s = start().await;
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("t.db");
    let len: u64 = 4 << 20;
    let m1 = manager(Store::open(&db).unwrap(), dir.path(), |_| {});
    let id = add(&m1, &[s.url(&format!("/file/{len}?delay_ms=40"))]);
    wait_bytes(&m1, id, 1_000_000).await;
    m1.shutdown().await;
    let served_first = s.stats.bytes.load(SeqCst);
    assert_eq!(m1.get(id).unwrap().download.status, Status::Queued);
    drop(m1);

    let m2 = manager(Store::open(&db).unwrap(), dir.path(), |_| {});
    let d = wait_settled(&m2, id, 60).await;
    assert_done(&d, len);
    let served_second = s.stats.bytes.load(SeqCst) - served_first;
    assert!(served_second < len - 500_000, "re-downloaded {served_second} of {len} bytes");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn queue_respects_max_parallel() {
    let s = start().await;
    let dir = tempfile::tempdir().unwrap();
    let m = manager(Store::open_in_memory().unwrap(), dir.path(), |c| c.max_parallel = 2);
    let ids: Vec<i64> = (0..4).map(|_| add(&m, &[s.url("/file/600000?delay_ms=30")])).collect();
    let mut peak = 0;
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        let list = m.list().unwrap();
        let running = list.iter().filter(|d| d.download.status == Status::Running).count();
        assert!(running <= 2, "{running} running");
        peak = peak.max(running);
        if list.iter().all(|d| d.download.status == Status::Done) {
            break;
        }
        assert!(Instant::now() < deadline);
        tokio::time::sleep(Duration::from_millis(15)).await;
    }
    assert_eq!(peak, 2);
    let mut names: Vec<String> = ids.iter().map(|&i| m.get(i).unwrap().download.file_name).collect();
    names.sort();
    assert_eq!(names, vec!["600000", "600000 (1)", "600000 (2)", "600000 (3)"]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn downloads_share_one_server_politely() {
    let s = start().await;
    let dir = tempfile::tempdir().unwrap();
    let m = manager(Store::open_in_memory().unwrap(), dir.path(), |c| c.max_parallel = 3);
    let ids: Vec<i64> = (0..3).map(|_| add(&m, &[s.url("/file/3145728?delay_ms=10")])).collect();
    let mut all_moving = false;
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        let list: Vec<DownloadInfo> = ids.iter().map(|&i| m.get(i).unwrap()).collect();
        if list.iter().all(|d| d.download.done > 0 && d.download.status == Status::Running) {
            all_moving = true;
        }
        if list.iter().all(|d| d.download.status.is_settled()) {
            for d in &list {
                assert_done(d, 3145728);
            }
            break;
        }
        assert!(Instant::now() < deadline, "not finished");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(all_moving, "a download to a busy server was starved");
    // 8 data connections in total, plus a moment's overlap with the short probe requests.
    let max = s.stats.max_active.load(SeqCst);
    assert!(max <= 10, "{max} connections to one server");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn speed_limit_is_respected() {
    let s = start().await;
    let dir = tempfile::tempdir().unwrap();
    let m = manager(Store::open_in_memory().unwrap(), dir.path(), |c| c.speed_limit = Some(400_000));
    let t = Instant::now();
    let id = add(&m, &[s.url("/file/800000")]);
    let d = wait_settled(&m, id, 30).await;
    assert_done(&d, 800000);
    let secs = t.elapsed().as_secs_f64();
    assert!((1.6..=3.0).contains(&secs), "took {secs}s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn retries_transient_errors() {
    let s = start().await;
    s.stats.flaky_left.store(4, SeqCst);
    let dir = tempfile::tempdir().unwrap();
    let m = mem_manager(dir.path());
    let id = add(&m, &[s.url("/flaky/2000000")]);
    let d = wait_settled(&m, id, 30).await;
    assert_done(&d, 2000000);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn failover_to_second_mirror() {
    let s = start().await;
    let dir = tempfile::tempdir().unwrap();
    let m = mem_manager(dir.path());
    // A mirror that is gone entirely.
    let id = add(&m, &[s.url("/missing"), s.url("/file/1000000")]);
    let d = wait_settled(&m, id, 30).await;
    assert_done(&d, 1000000);
    assert!(m.store().mirrors(id).unwrap()[0].bad);
    // A mirror that keeps dropping connections mid-transfer.
    let id = add(&m, &[s.url("/broken/2000000"), s.url("/file/2000000")]);
    let d = wait_settled(&m, id, 30).await;
    assert_done(&d, 2000000);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn mirror_size_mismatch_rejected() {
    let s = start().await;
    let dir = tempfile::tempdir().unwrap();
    let m = mem_manager(dir.path());
    let id = add(&m, &[s.url("/file/1000000"), s.url("/file/999999")]);
    let d = wait_settled(&m, id, 30).await;
    assert_done(&d, 1000000);
    let mirrors = m.store().mirrors(id).unwrap();
    assert!(!mirrors[0].bad);
    assert!(mirrors[1].bad);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn sha256_ok_and_mismatch() {
    let s = start().await;
    let dir = tempfile::tempdir().unwrap();
    let m = mem_manager(dir.path());
    let good = hex::encode(Sha256::digest(content(300000)));
    let id = m
        .add(AddRequest { urls: vec![s.url("/file/300000")], sha256: Some(good.to_uppercase()), ..Default::default() })
        .unwrap();
    assert_done(&wait_settled(&m, id, 30).await, 300000);

    let id = m
        .add(AddRequest { urls: vec![s.url("/file/300001")], sha256: Some("0".repeat(64)), ..Default::default() })
        .unwrap();
    let d = wait_settled(&m, id, 30).await;
    assert_eq!(d.download.status, Status::Failed);
    assert!(d.download.error.as_deref().unwrap_or("").contains("checksum mismatch"));
    assert!(d.download.part_path().exists(), "partial file is kept for inspection");

    assert!(m.add(AddRequest { urls: vec![s.url("/file/1")], sha256: Some("xyz".into()), ..Default::default() }).is_err());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn respects_retry_after() {
    let s = start().await;
    s.stats.ratelimit_left.store(1, SeqCst);
    let dir = tempfile::tempdir().unwrap();
    let m = mem_manager(dir.path());
    let url = s.url("/ratelimit/500000");
    let t = Instant::now();
    let id = add(&m, &[url.clone()]);
    let d = wait_settled(&m, id, 30).await;
    assert_done(&d, 500000);
    assert!(t.elapsed() >= Duration::from_secs(2), "did not wait for Retry-After");
    assert_eq!(m.host_limit(&host_key(&url)), Some(4));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn names_and_category_folders() {
    let s = start().await;
    let dir = tempfile::tempdir().unwrap();
    let m = manager(Store::open_in_memory().unwrap(), dir.path(), |c| c.sort_by_category = true);
    let id = add(&m, &[s.url("/named/1000")]);
    let d = wait_settled(&m, id, 30).await;
    assert_done(&d, 1000);
    assert_eq!(d.download.final_path(), dir.path().join("Documents").join("report final.pdf"));
    assert_eq!(d.download.category, Category::Documents);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn remove_running_deletes_partial() {
    let s = start().await;
    let dir = tempfile::tempdir().unwrap();
    let m = mem_manager(dir.path());
    let id = add(&m, &[s.url("/file/4194304?delay_ms=50")]);
    wait_bytes(&m, id, 100_000).await;
    let part = m.get(id).unwrap().download.part_path();
    assert!(part.exists());
    m.remove(id, false).await.unwrap();
    assert!(m.get(id).is_err());
    assert!(!part.exists());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn rejects_non_http() {
    let dir = tempfile::tempdir().unwrap();
    let m = mem_manager(dir.path());
    assert!(m.add(AddRequest { urls: vec!["ftp://x/y".into()], ..Default::default() }).is_err());
    assert!(m.add(AddRequest { urls: vec!["file:///etc/passwd".into()], ..Default::default() }).is_err());
    assert!(m.add(AddRequest { urls: vec![], ..Default::default() }).is_err());
}
