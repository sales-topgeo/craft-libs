//! High 10 and High 4:2:2 (progressive, 8 and 10 bits) bit-exactness against ffmpeg's decoder on
//! libx264-generated fixtures. Skips without ffmpeg (or without a libx264 that makes the format).

use super::common;
use craft_video::h264::decode::Picture;
use std::path::PathBuf;
use std::process::Command;

struct Fx {
    name: &'static str,
    /// Picture size (not a multiple of 16: the stream carries cropping).
    size: (usize, usize),
    pix_fmt: &'static str,
    /// Source video filter chain after the lavfi source (before the pixel format conversion).
    filter: &'static str,
    frames: u32,
    /// Encoder arguments.
    args: &'static [&'static str],
}

const NOISE: &str = "noise=alls=10:allf=t+u";

const FIXTURES: &[Fx] = &[
    Fx {
        name: "hf_422_10_intra_cabac",
        size: (W, H),
        pix_fmt: "yuv422p10le",
        filter: NOISE,
        frames: 3,
        args: &["-profile:v", "high422", "-x264-params", "keyint=1:no-deblock=1"],
    },
    Fx {
        name: "hf_422_10_intra_cavlc",
        size: (W, H),
        pix_fmt: "yuv422p10le",
        filter: NOISE,
        frames: 3,
        args: &["-profile:v", "high422", "-x264-params", "keyint=1:no-deblock=1:cabac=0"],
    },
    Fx {
        name: "hf_422_10_intra_deblock",
        size: (W, H),
        pix_fmt: "yuv422p10le",
        filter: NOISE,
        frames: 3,
        args: &["-profile:v", "high422", "-x264-params", "keyint=1"],
    },
    Fx {
        name: "hf_422_10_intra_4x4_deblock",
        size: (W, H),
        pix_fmt: "yuv422p10le",
        filter: NOISE,
        frames: 3,
        args: &["-profile:v", "high422", "-x264-params", "keyint=1:8x8dct=0"],
    },
    Fx {
        name: "hf_422_8_intra_cabac",
        size: (W, H),
        pix_fmt: "yuv422p",
        filter: NOISE,
        frames: 3,
        args: &["-profile:v", "high422", "-x264-params", "keyint=1"],
    },
    Fx {
        name: "hf_422_8_intra_cavlc",
        size: (W, H),
        pix_fmt: "yuv422p",
        filter: NOISE,
        frames: 3,
        args: &["-profile:v", "high422", "-x264-params", "keyint=1:cabac=0"],
    },
    Fx {
        name: "hf_420_10_intra_cabac",
        size: (W, H),
        pix_fmt: "yuv420p10le",
        filter: NOISE,
        frames: 3,
        args: &["-profile:v", "high10", "-x264-params", "keyint=1"],
    },
    Fx {
        name: "hf_420_10_intra_cavlc",
        size: (W, H),
        pix_fmt: "yuv420p10le",
        filter: NOISE,
        frames: 3,
        args: &["-profile:v", "high10", "-x264-params", "keyint=1:cabac=0"],
    },
    Fx {
        name: "hf_422_10_lowqp",
        size: (W, H),
        pix_fmt: "yuv422p10le",
        filter: NOISE,
        frames: 3,
        args: &["-profile:v", "high422", "-qp", "6", "-x264-params", "keyint=1"],
    },
    Fx {
        name: "hf_422_10_highqp",
        size: (W, H),
        pix_fmt: "yuv422p10le",
        filter: NOISE,
        frames: 3,
        args: &["-profile:v", "high422", "-qp", "50", "-x264-params", "keyint=1"],
    },
    Fx {
        name: "hf_422_10_cqm",
        size: (W, H),
        pix_fmt: "yuv422p10le",
        filter: NOISE,
        frames: 3,
        args: &["-profile:v", "high422", "-x264-params", "keyint=1:cqm=jvt"],
    },
    Fx {
        name: "hf_422_10_p_cabac",
        size: (W, H),
        pix_fmt: "yuv422p10le",
        filter: NOISE,
        frames: 12,
        args: &["-profile:v", "high422", "-x264-params", "bframes=0:ref=3:no-deblock=1"],
    },
    Fx {
        name: "hf_422_10_p_deblock",
        size: (W, H),
        pix_fmt: "yuv422p10le",
        filter: NOISE,
        frames: 12,
        args: &["-profile:v", "high422", "-x264-params", "bframes=0:ref=3"],
    },
    Fx {
        name: "hf_422_10_p_cavlc",
        size: (W, H),
        pix_fmt: "yuv422p10le",
        filter: NOISE,
        frames: 12,
        args: &["-profile:v", "high422", "-x264-params", "bframes=0:ref=3:cabac=0"],
    },
    Fx {
        name: "hf_422_10_b_cabac",
        size: (W, H),
        pix_fmt: "yuv422p10le",
        filter: NOISE,
        frames: 20,
        args: &["-profile:v", "high422", "-x264-params", "bframes=3:b-pyramid=normal:ref=4"],
    },
    Fx {
        name: "hf_422_10_b_cavlc",
        size: (W, H),
        pix_fmt: "yuv422p10le",
        filter: NOISE,
        frames: 20,
        args: &["-profile:v", "high422", "-x264-params", "bframes=3:cabac=0:direct=temporal:weightb=1"],
    },
    Fx {
        name: "hf_422_8_b_cabac",
        size: (W, H),
        pix_fmt: "yuv422p",
        filter: NOISE,
        frames: 20,
        args: &["-profile:v", "high422", "-x264-params", "bframes=3:b-pyramid=normal:ref=4"],
    },
    Fx {
        name: "hf_420_10_b_cabac",
        size: (W, H),
        pix_fmt: "yuv420p10le",
        filter: NOISE,
        frames: 20,
        args: &["-profile:v", "high10", "-x264-params", "bframes=3:b-pyramid=normal:ref=4"],
    },
    Fx {
        name: "hf_420_10_b_cavlc",
        size: (W, H),
        pix_fmt: "yuv420p10le",
        filter: NOISE,
        frames: 20,
        args: &["-profile:v", "high10", "-x264-params", "bframes=3:cabac=0"],
    },
    Fx {
        name: "hf_422_10_weightp",
        size: (W, H),
        pix_fmt: "yuv422p10le",
        filter: "fade=in:0:20",
        frames: 20,
        args: &["-profile:v", "high422", "-x264-params", "bframes=2:weightp=2:weightb=1"],
    },
    Fx {
        name: "hf_420_10_weightp",
        size: (W, H),
        pix_fmt: "yuv420p10le",
        filter: "fade=in:0:20",
        frames: 20,
        args: &["-profile:v", "high10", "-x264-params", "bframes=2:weightp=2:weightb=1"],
    },
    Fx {
        name: "hf_422_10_crop",
        size: (178, 138),
        pix_fmt: "yuv422p10le",
        filter: NOISE,
        frames: 6,
        args: &["-profile:v", "high422", "-x264-params", "bframes=1"],
    },
    Fx {
        name: "hf_422_10_slices",
        size: (W, H),
        pix_fmt: "yuv422p10le",
        filter: NOISE,
        frames: 8,
        args: &["-profile:v", "high422", "-x264-params", "slices=4:bframes=2"],
    },
    Fx {
        name: "hf_422_10_constrained_intra",
        size: (W, H),
        pix_fmt: "yuv422p10le",
        filter: NOISE,
        frames: 8,
        args: &["-profile:v", "high422", "-x264-params", "constrained-intra=1:bframes=0"],
    },
];

const W: usize = 176;
const H: usize = 144;

fn run(cmd: &mut Command) -> bool {
    match cmd.output() {
        Ok(o) if o.status.success() => true,
        Ok(o) => {
            eprintln!("command failed: {:?}\n{}", cmd, String::from_utf8_lossy(&o.stderr));
            false
        }
        Err(e) => {
            eprintln!("failed to run {:?}: {e}", cmd);
            false
        }
    }
}

/// Generate (if needed) the stream and its ffmpeg reference decode; `None` when skipped.
fn ensure(f: &Fx) -> Option<(PathBuf, PathBuf)> {
    let ff = craft_media_testkit::ffmpeg_or_skip(f.name)?;
    let dir = common::fixtures_dir();
    let h264 = dir.join(format!("{}.h264", f.name));
    let yuv = dir.join(format!("{}.yuv", f.name));
    if !h264.exists() {
        let tmp = craft_media_testkit::temp_path(&h264);
        let mut vf = format!("testsrc2=size={}x{}:rate=25,format={}", f.size.0, f.size.1, f.pix_fmt);
        if !f.filter.is_empty() {
            vf.push(',');
            vf.push_str(f.filter);
        }
        let mut c = Command::new(&ff);
        c.args(["-hide_banner", "-loglevel", "error", "-y", "-f", "lavfi", "-i", &vf]);
        c.args(["-frames:v", &f.frames.to_string(), "-c:v", "libx264", "-pix_fmt", f.pix_fmt]);
        c.args(f.args);
        c.args(["-f", "h264"]).arg(&tmp);
        if !run(&mut c) {
            eprintln!("SKIPPED ({}): this libx264 cannot make the format", f.name);
            return None;
        }
        craft_media_testkit::fixtures::publish(&tmp, &h264).unwrap();
    }
    if !yuv.exists() {
        let tmp = craft_media_testkit::temp_path(&yuv);
        let mut c = Command::new(&ff);
        c.args(["-hide_banner", "-loglevel", "error", "-y", "-i"]).arg(&h264);
        c.args(["-fps_mode", "passthrough", "-f", "rawvideo", "-pix_fmt", f.pix_fmt]).arg(&tmp);
        assert!(run(&mut c), "reference decode failed for {}", f.name);
        craft_media_testkit::fixtures::publish(&tmp, &yuv).unwrap();
    }
    Some((h264, yuv))
}

/// The planes of `p` as little-endian samples bytes (what ffmpeg's rawvideo output holds).
fn raw_planes(p: &Picture) -> [Vec<u8>; 3] {
    if p.bit_depth > 8 {
        [&p.y16, &p.cb16, &p.cr16].map(|pl| pl.iter().flat_map(|s| s.to_le_bytes()).collect())
    } else {
        [p.y.clone(), p.u.clone(), p.v.clone()]
    }
}

fn compare(f: &Fx, pics: &[Picture], reference: &[u8]) -> Result<(), String> {
    let bytes = if f.pix_fmt.ends_with("10le") { 2 } else { 1 };
    let c422 = f.pix_fmt.starts_with("yuv422");
    let (w, h) = f.size;
    let (cw, ch) = (w.div_ceil(2), if c422 { h } else { h.div_ceil(2) });
    let fsize = (w * h + 2 * cw * ch) * bytes;
    if reference.len() != fsize * pics.len() {
        return Err(format!("decoder produced {} frames, reference has {}", pics.len(), reference.len() / fsize));
    }
    for (i, p) in pics.iter().enumerate() {
        if (p.width as usize, p.height as usize, p.chroma_422) != (w, h, c422) || usize::from(p.bit_depth) != if bytes == 2 { 10 } else { 8 } {
            return Err(format!("frame {i}: {}x{} 4:2:2 {} {} bits", p.width, p.height, p.chroma_422, p.bit_depth));
        }
        let fr = &reference[i * fsize..(i + 1) * fsize];
        let (a, b) = (w * h * bytes, cw * ch * bytes);
        let planes = [("Y", &fr[..a], w, 16), ("U", &fr[a..a + b], cw, 8), ("V", &fr[a + b..], cw, 8)];
        for ((name, want, pw, mbw), got) in planes.into_iter().zip(raw_planes(p)) {
            if got != want {
                let at = got.iter().zip(want).position(|(g, w)| g != w).unwrap_or(0) / bytes;
                let (x, y) = (at % pw, at / pw);
                let mbh = if name == "Y" || c422 { 16 } else { 8 };
                let count = got.iter().zip(want).filter(|(g, w)| g != w).count();
                return Err(format!(
                    "frame {i} (poc {}) plane {name}: first mismatch at ({x},{y}) MB ({}, {}), {count} bytes differ",
                    p.poc,
                    x / mbw,
                    y / mbh
                ));
            }
        }
    }
    Ok(())
}

fn check(name: &str) {
    let f = FIXTURES.iter().find(|f| f.name == name).unwrap_or_else(|| panic!("unknown fixture {name}"));
    let Some((h264, yuv)) = ensure(f) else { return };
    let reference = std::fs::read(&yuv).unwrap();
    for threads in [1, 3, 0] {
        let pics = match common::decode_file_threads(&h264, threads) {
            Ok(p) => p,
            Err((au, e, partial)) => panic!("{name} (threads {threads}): decode error at access unit {au}: {e} (after {} pictures)", partial.len()),
        };
        if let Err(e) = compare(f, &pics, &reference) {
            panic!("{name} (threads {threads}): {e}");
        }
        common::check_pts(&pics).unwrap_or_else(|e| panic!("{name} (threads {threads}): {e}"));
    }
}

macro_rules! tests {
    ($($name:ident),* $(,)?) => {
        $(
            #[test]
            fn $name() {
                check(stringify!($name));
            }
        )*
    };
}

tests!(
    hf_422_10_intra_cabac,
    hf_422_10_intra_cavlc,
    hf_422_10_intra_deblock,
    hf_422_10_intra_4x4_deblock,
    hf_422_8_intra_cabac,
    hf_422_8_intra_cavlc,
    hf_420_10_intra_cabac,
    hf_420_10_intra_cavlc,
    hf_422_10_lowqp,
    hf_422_10_highqp,
    hf_422_10_cqm,
    hf_422_10_p_cabac,
    hf_422_10_p_deblock,
    hf_422_10_p_cavlc,
    hf_422_10_b_cabac,
    hf_422_10_b_cavlc,
    hf_422_8_b_cabac,
    hf_420_10_b_cabac,
    hf_420_10_b_cavlc,
    hf_422_10_weightp,
    hf_420_10_weightp,
    hf_422_10_crop,
    hf_422_10_slices,
    hf_422_10_constrained_intra,
);
