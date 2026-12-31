//! Only to see whether the benchmark notices a slower Dardo: `DARDO_SLOW=what:number,what:number`.

use std::hint;
use std::time::{Duration, Instant};

/// How much of it, or 0.
pub fn of(what: &str) -> u64 {
    let all = std::env::var("DARDO_SLOW").unwrap_or_default();
    let mut each = all.split(',').filter_map(|one| one.split_once(':'));
    each.find_map(|(name, number)| (name == what).then(|| number.parse().unwrap_or(0))).unwrap_or(0)
}

pub fn computes(ms: u64) {
    let began = Instant::now();
    while began.elapsed() < Duration::from_millis(ms) {
        hint::spin_loop();
    }
}

pub async fn waits(ms: u64) {
    if ms > 0 {
        tokio::time::sleep(Duration::from_millis(ms)).await;
    }
}
