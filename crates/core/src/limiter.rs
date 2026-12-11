use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Global token-bucket speed limiter shared by every connection.
pub struct Limiter {
    b: Mutex<Bucket>,
}

struct Bucket {
    rate: u64,
    tokens: f64,
    last: Instant,
}

impl Limiter {
    pub fn new(rate: Option<u64>) -> Self {
        Limiter { b: Mutex::new(Bucket { rate: rate.unwrap_or(0), tokens: 0.0, last: Instant::now() }) }
    }

    pub fn set_rate(&self, rate: Option<u64>) {
        let mut b = self.b.lock().unwrap();
        b.rate = rate.unwrap_or(0);
        b.tokens = b.tokens.min(0.0).max(-(b.rate as f64));
        b.last = Instant::now();
    }

    pub fn rate(&self) -> Option<u64> {
        let r = self.b.lock().unwrap().rate;
        (r > 0).then_some(r)
    }

    /// Wait until `n` bytes may pass.
    pub async fn acquire(&self, n: usize) {
        let wait = {
            let mut b = self.b.lock().unwrap();
            if b.rate == 0 {
                return;
            }
            let now = Instant::now();
            let rate = b.rate as f64;
            let el = now.duration_since(b.last).as_secs_f64();
            b.last = now;
            // Allow at most a quarter second of burst.
            b.tokens = (b.tokens + el * rate).min(rate * 0.25);
            b.tokens -= n as f64;
            (b.tokens < 0.0).then(|| Duration::from_secs_f64(-b.tokens / rate))
        };
        if let Some(w) = wait {
            tokio::time::sleep(w).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn limiter_caps_rate() {
        let l = Limiter::new(Some(500_000));
        let t = Instant::now();
        for _ in 0..100 {
            l.acquire(10_000).await;
        }
        let s = t.elapsed().as_secs_f64();
        assert!((1.7..=2.3).contains(&s), "took {s}s, expected ~2s");
    }

    #[tokio::test]
    async fn unlimited_is_instant() {
        let l = Limiter::new(None);
        let t = Instant::now();
        for _ in 0..1000 {
            l.acquire(1 << 20).await;
        }
        assert!(t.elapsed() < Duration::from_millis(100));
    }
}
