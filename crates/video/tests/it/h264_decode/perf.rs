//! Decode speed on a 1080p High-profile stream (ignored by default; run with
//! `cargo test --release -p craft-video --features h264-decode,threads --test h264_decode perf:: -- --ignored --nocapture`).

use super::common;

use craft_video::h264::decode::Decoder;
use std::time::Instant;

/// Split an Annex B stream before every slice NAL that follows another slice (one picture per
/// chunk, as the decoder limits the pictures one call may produce).
fn split_pictures(data: &[u8]) -> Vec<&[u8]> {
    let mut starts = vec![];
    let mut i = 0;
    let mut prev_slice = false;
    while i + 4 < data.len() {
        if data[i..i + 3] == [0, 0, 1] {
            let t = data[i + 3] & 31;
            let slice = t == 1 || t == 5;
            if prev_slice && (slice || matches!(t, 6..=9)) {
                starts.push(if i > 0 && data[i - 1] == 0 { i - 1 } else { i });
            }
            prev_slice = slice || (prev_slice && !matches!(t, 6..=9));
            i += 3;
        } else {
            i += 1;
        }
    }
    let mut out = vec![];
    let mut from = 0;
    for s in starts {
        out.push(&data[from..s]);
        from = s;
    }
    out.push(&data[from..]);
    out
}

fn bench(data: &[u8], threads: usize, iters: usize) -> (usize, f64) {
    let mut best = f64::MAX;
    let mut frames = 0;
    let chunks = split_pictures(data);
    for _ in 0..iters {
        let mut dec = Decoder::with_threads(threads);
        let t0 = Instant::now();
        frames = 0;
        for c in &chunks {
            frames += dec.decode(c, 0).expect("decode").len();
        }
        frames += dec.flush().len();
        best = best.min(t0.elapsed().as_secs_f64());
    }
    (frames, best)
}

#[test]
#[ignore]
fn perf_1080p() {
    let f = common::fixture("bench_1080p");
    let Some((h264, _)) = common::ensure(f) else { return };
    // correctness first
    common::check_fixture("bench_1080p").unwrap();
    let data = std::fs::read(h264).unwrap();
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
    for threads in [1, cores.min(16)] {
        let (frames, secs) = bench(&data, threads, 5);
        println!("1080p High CRF20 ({} KB): {threads} thread(s): {frames} frames in {secs:.3}s = {:.1} fps", data.len() / 1024, frames as f64 / secs);
    }
}
