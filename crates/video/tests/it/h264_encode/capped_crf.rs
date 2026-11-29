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

/// A smooth gradient with a little texture, scrolling two pixels per frame: cheap at any quality.
fn gradient(w: usize, h: usize, t: usize) -> Yuv {
    let y = (0..w * h).map(|k| (16 + ((k % w) + 2 * t) % w * 200 / w + (k / w) * 20 / h + (k * 7 % 5)) as u8).collect();
    Yuv { w, h, y, u: vec![128; w * h / 4], v: vec![128; w * h / 4] }
}

/// Bits per frame, in output order.
fn frame_bits(rate: RateControl, make: fn(usize, usize, usize) -> Yuv) -> Vec<f64> {
    run(rate, make, SECONDS).0
}

/// Bits and slice QP of every frame, in output order, for a clip of `seconds`.
fn run(rate: RateControl, make: fn(usize, usize, usize) -> Yuv, seconds: usize) -> (Vec<f64>, Vec<u8>) {
    let (w, h) = (160usize, 120usize);
    let mut c = EncoderConfig::new(w as u32, h as u32, FPS as u32, 1);
    c.rate = rate;
    let mut enc = Encoder::new(c).unwrap();
    let mut packets = Vec::new();
    for t in 0..FPS * seconds {
        let f = make(w, h, t);
        packets.extend(enc.encode(&f.frame(), t as i64).unwrap());
    }
    packets.extend(enc.flush());
    assert_eq!(packets.len(), FPS * seconds);
    (packets.iter().map(|p| p.data.len() as f64 * 8.0).collect(), packets.iter().map(|p| p.qp).collect())
}

/// The largest number of kbit in any window of one second (`FPS` frames).
fn peak_kbps(bits: &[f64]) -> f64 {
    bits.windows(FPS).map(|w| w.iter().sum::<f64>() / 1000.0).fold(0.0, f64::max)
}

fn mean_kbps(bits: &[f64]) -> f64 {
    mean_kbps_over(bits, SECONDS)
}

fn mean_kbps_over(bits: &[f64], seconds: usize) -> f64 {
    bits.iter().sum::<f64>() / 1000.0 / seconds as f64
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
    // The cap is twice the plain 1 s peak: the VBV must never raise the QP, so the sizes match.
    let cap = (peak_kbps(&plain) * 2.0).ceil() as u32;
    let capped = frame_bits(RateControl::CappedCrf { crf: CRF, max_kbps: cap, buffer_kbits: None }, gradient);
    let (p, c) = (plain.iter().sum::<f64>(), capped.iter().sum::<f64>());
    eprintln!("easy clip: cap {cap} kbit/s, plain peak {:.0}, plain {p:.0} bits, capped {c:.0} bits, ratio {:.5}", peak_kbps(&plain), c / p);
    assert!((c / p - 1.0).abs() < 0.02, "capped {c:.0} bits against plain {p:.0}");
}

#[test]
fn capped_crf_pays_back_an_overshoot_and_may_raise_the_qp_far_above_the_crf() {
    const LONG: usize = 8;
    const LOW_CRF: f32 = 10.0;
    let plain = run(RateControl::Crf(LOW_CRF), noise, 2).0;
    let cap = (mean_kbps_over(&plain, 2) / 8.0) as u32;
    let buffer = cap / 4;
    let (bits, qps) = run(RateControl::CappedCrf { crf: LOW_CRF, max_kbps: cap, buffer_kbits: Some(buffer) }, noise, LONG);
    let mean = mean_kbps_over(&bits, LONG);
    let top = *qps.iter().max().unwrap();
    eprintln!("long run: cap {cap} kbit/s, buffer {buffer} kbit, plain mean {:.0}, capped mean {mean:.0}, max QP {top}", mean_kbps_over(&plain, 2));
    assert!(mean <= cap as f64 * 1.10, "mean {mean:.0} kbit/s above the {cap} kbit/s cap");
    // The old loop raised the QP by at most 30 steps above the CRF-derived value.
    assert!(top as f32 > LOW_CRF + 30.0, "max QP {top}");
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
        // larger than MaxCPB of every level
        RateControl::CappedCrf { crf: 20.0, max_kbps: 1000, buffer_kbits: Some(u32::MAX) },
    ] {
        let mut c = EncoderConfig::new(64, 48, 25, 1);
        c.rate = rate;
        assert!(matches!(Encoder::new(c), Err(Error::InvalidConfig(_))), "{rate:?}");
    }
}

#[test]
fn capped_crf_is_single_pass_only() {
    // real statistics, so only the rate control can make the second pass invalid
    let mut first = EncoderConfig::new(64, 48, 25, 1);
    first.rate = RateControl::Cbr { kbps: 500 };
    first.pass = Pass::First;
    let mut enc = Encoder::new(first).unwrap();
    for t in 0..4 {
        enc.encode(&noise(64, 48, t).frame(), t as i64).unwrap();
    }
    enc.flush();
    let stats = enc.pass_stats().unwrap();
    for pass in [Pass::First, Pass::Second(stats)] {
        let mut c = EncoderConfig::new(64, 48, 25, 1);
        c.rate = RateControl::CappedCrf { crf: 20.0, max_kbps: 1000, buffer_kbits: None };
        c.pass = pass;
        assert!(matches!(Encoder::new(c), Err(Error::InvalidConfig(_))));
    }
}

#[test]
fn a_large_buffer_raises_the_level() {
    let level = |buffer| {
        let mut c = EncoderConfig::new(64, 48, 25, 1);
        c.rate = RateControl::CappedCrf { crf: 20.0, max_kbps: 1000, buffer_kbits: buffer };
        Encoder::new(c).unwrap().avcc()[3]
    };
    assert!(level(Some(30_000)) > level(None));
}
