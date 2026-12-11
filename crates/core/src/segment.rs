use crate::model::Segment;

/// Split `len` bytes into at most `n` (1..=32) contiguous segments of at least `min` bytes.
pub fn plan_segments(len: u64, n: usize, min: u64) -> Vec<Segment> {
    if len == 0 {
        return Vec::new();
    }
    let by_size = (len / min.max(1)).max(1);
    let n = (n.clamp(1, crate::MAX_CONNECTIONS as usize) as u64).min(by_size);
    let base = len / n;
    let extra = len % n;
    let mut out = Vec::with_capacity(n as usize);
    let mut start = 0;
    for i in 0..n {
        let size = base + u64::from(i < extra);
        out.push(Segment::new(start, start + size - 1));
        start += size;
    }
    out
}

/// Runtime view of a segment while workers are busy with it.
#[derive(Clone, Debug)]
pub struct Slot {
    pub seg: Segment,
    /// Bytes handed out to the worker (>= seg.pos, which counts bytes on disk).
    pub claimed: u64,
    pub busy: bool,
    /// Set when an unknown-length stream reached its end.
    pub finished: bool,
}

impl Slot {
    pub fn new(seg: Segment) -> Self {
        Slot { claimed: seg.pos, seg, busy: false, finished: false }
    }

    pub fn done(&self) -> bool {
        self.finished || self.seg.is_done()
    }

    fn unclaimed(&self) -> u64 {
        if self.claimed > self.seg.end {
            0
        } else {
            (self.seg.end - self.claimed).saturating_add(1)
        }
    }
}

/// Give a worker something to do: first an idle unfinished segment, otherwise split the
/// busy segment with the most bytes left in half (dynamic re-splitting).
pub fn take_work(slots: &mut Vec<Slot>, min: u64, allow_split: bool) -> Option<usize> {
    if let Some(i) = slots.iter().position(|s| !s.busy && !s.done()) {
        let s = &mut slots[i];
        s.busy = true;
        s.claimed = s.seg.pos;
        return Some(i);
    }
    if !allow_split {
        return None;
    }
    let (i, rem) = slots
        .iter()
        .enumerate()
        .filter(|(_, s)| s.busy && !s.done() && s.seg.end != u64::MAX)
        .map(|(i, s)| (i, s.unclaimed()))
        .max_by_key(|&(_, r)| r)?;
    if rem < 2 * min.max(1) {
        return None;
    }
    let mid = slots[i].claimed + rem / 2;
    let old_end = slots[i].seg.end;
    slots[i].seg.end = mid - 1;
    let mut s = Slot::new(Segment::new(mid, old_end));
    s.busy = true;
    slots.push(s);
    Some(slots.len() - 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_8_even_segments() {
        let segs = plan_segments(80 << 20, 8, 1 << 20);
        assert_eq!(segs.len(), 8);
        assert_eq!(segs[0], Segment::new(0, (10 << 20) - 1));
        assert_eq!(segs[7].end, (80 << 20) - 1);
        for w in segs.windows(2) {
            assert_eq!(w[0].end + 1, w[1].start);
        }
        assert_eq!(plan_segments(1000, 8, 1 << 20).len(), 1);
        assert_eq!(plan_segments(1001, 3, 1).iter().map(|s| s.end - s.start + 1).sum::<u64>(), 1001);
        assert_eq!(plan_segments(10 << 20, 99, 1 << 10).len(), 32);
        assert!(plan_segments(0, 8, 1).is_empty());
    }

    #[test]
    fn steal_splits_largest() {
        let mut slots = vec![
            Slot::new(Segment::new(0, 99)),
            Slot::new(Segment::new(100, 999)),
        ];
        assert_eq!(take_work(&mut slots, 10, true), Some(0));
        assert_eq!(take_work(&mut slots, 10, true), Some(1));
        slots[0].seg.pos = 100; // first finished
        slots[0].busy = false;
        slots[1].claimed = 200;
        slots[1].seg.pos = 200;
        // remaining of slot 1: 200..=999 => 800 bytes, split at 600
        assert_eq!(take_work(&mut slots, 10, true), Some(2));
        assert_eq!(slots[1].seg.end, 599);
        assert_eq!(slots[2].seg, Segment::new(600, 999));
        // too small to split
        let mut tiny = vec![Slot::new(Segment::new(0, 15))];
        take_work(&mut tiny, 10, true);
        assert_eq!(take_work(&mut tiny, 10, true), None);
        // splitting disabled
        let mut one = vec![Slot::new(Segment::new(0, 1000))];
        take_work(&mut one, 1, false);
        assert_eq!(take_work(&mut one, 1, false), None);
    }
}
