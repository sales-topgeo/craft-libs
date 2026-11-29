//! Capped CRF: constant quality, with a VBV that raises the QP only where a frame would overflow the buffer.

use super::common::{Yuv, synth};
use craft_video::h264::*;

const FPS: usize = 25;
const SECONDS: usize = 4;
const CRF: f32 = 18.0;

/// Noise that changes every frame: costs far more than any cap used below.
fn noise(w: usize, h: usize, t: usize) -> Yuv {
    let mut x = 0x9e37_79b9u32 ^ (t as u32).wrapping_mul(0x85eb_ca6b);
    let mut next = move || {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        x
    };
    let y = (0..w * h).map(|_| (next() >> 24) as u8).collect();
    let u = (0..w * h / 4).map(|_| (next() >> 24) as u8).collect();
    let v = (0..w * h / 4).map(|_| (next() >> 24) as u8).collect();
    Yuv { w, h, y, u, v }
}

/// A static smooth gradient: cheap at any quality.
fn gradient(w: usize, h: usize, _t: usize) -> Yuv {
    let y = (0..w * h).map(|k| (16 + (k % w) * 200 / w + (k / w) * 20 / h) as u8).collect();
    Yuv { w, h, y, u: vec![128; w * h / 4], v: vec![128; w * h / 4] }
}

/// Bits per frame, in output order.
fn frame_bits(rate: RateControl, make: fn(usize, usize, usize) -> Yuv) -> Vec<f64> {
    let (w, h) = (160usize, 120usize);
    let mut c = EncoderConfig::new(w as u32, h as u32, FPS as u32, 1);
    c.rate = rate;
    let mut enc = Encoder::new(c).unwrap();
    let mut sizes = Vec::new();
    for t in 0..FPS * SECONDS {
        let f = make(w, h, t);
        sizes.extend(enc.encode(&f.frame(), t as i64).unwrap().iter().map(|p| p.data.len() as f64 * 8.0));
    }
    sizes.extend(enc.flush().iter().map(|p| p.data.len() as f64 * 8.0));
    assert_eq!(sizes.len(), FPS * SECONDS);
    sizes
}

/// The largest number of kbit in any window of one second (`FPS` frames).
fn peak_kbps(bits: &[f64]) -> f64 {
    bits.windows(FPS).map(|w| w.iter().sum::<f64>() / 1000.0).fold(0.0, f64::max)
}

fn mean_kbps(bits: &[f64]) -> f64 {
    bits.iter().sum::<f64>() / 1000.0 / SECONDS as f64
}

#[test]
fn capped_crf_keeps_the_peak_rate_where_plain_crf_exceeds_it() {
    let plain = frame_bits(RateControl::Crf(CRF), noise);
    let cap = (mean_kbps(&plain) / 4.0) as u32;
    // A buffer of a quarter second: any window of one second then holds at most the cap plus the buffer.
    let buffer = cap / 4;
    let capped = frame_bits(RateControl::CappedCrf { crf: CRF, max_kbps: cap, buffer_kbits: Some(buffer) }, noise);
    let (plain_peak, capped_peak) = (peak_kbps(&plain), peak_kbps(&capped));
    eprintln!("hard clip: cap {cap} kbit/s, buffer {buffer} kbit, plain peak {plain_peak:.0}, capped peak {capped_peak:.0}");
    assert!(plain_peak > cap as f64 * 2.0, "plain CRF peaks at {plain_peak:.0} kbit/s, not far above the {cap} kbit/s cap");
    // The VBV bound is cap + buffer per second. The 15 % margin covers the rate model's frame size
    // prediction, which is an estimate and may miss by a few percent on a single frame.
    let bound = (cap + buffer) as f64 * 1.15;
    assert!(capped_peak <= bound, "capped peak {capped_peak:.0} kbit/s above {bound:.0}");
}

#[test]
fn capped_crf_leaves_an_easy_clip_to_the_quality() {
    let plain = frame_bits(RateControl::Crf(CRF), gradient);
    let cap = (mean_kbps(&plain) * 8.0).max(400.0) as u32;
    let capped = frame_bits(RateControl::CappedCrf { crf: CRF, max_kbps: cap, buffer_kbits: None }, gradient);
    eprintln!("easy clip: cap {cap} kbit/s, plain mean {:.0}, capped mean {:.0}", mean_kbps(&plain), mean_kbps(&capped));
    assert!(mean_kbps(&capped) < cap as f64 * 0.5);
}

#[test]
fn a_very_high_cap_gives_the_size_of_plain_crf() {
    let plain: f64 = frame_bits(RateControl::Crf(CRF), synth).iter().sum();
    let capped: f64 = frame_bits(RateControl::CappedCrf { crf: CRF, max_kbps: 200_000, buffer_kbits: None }, synth).iter().sum();
    eprintln!("high cap: plain {plain:.0} bits, capped {capped:.0} bits");
    assert!((capped / plain - 1.0).abs() < 0.05);
}

#[test]
fn capped_crf_refuses_bad_inputs() {
    for rate in [
        RateControl::CappedCrf { crf: f32::NAN, max_kbps: 1000, buffer_kbits: None },
        RateControl::CappedCrf { crf: 20.0, max_kbps: 0, buffer_kbits: None },
        RateControl::CappedCrf { crf: 20.0, max_kbps: 1000, buffer_kbits: Some(0) },
    ] {
        let mut c = EncoderConfig::new(64, 48, 25, 1);
        c.rate = rate;
        assert!(matches!(Encoder::new(c), Err(Error::InvalidConfig(_))), "{rate:?}");
    }
}
