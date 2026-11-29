//! Sample storage types: `u8` for 8-bit pictures and `u16` for 9 and 10-bit pictures.
//!
//! The reconstruction code is generic over [`Sample`], so each type gets its own optimised copy.
//! Finished macroblock rows are shared between pictures as type-erased [`Rows`].

use crate::h264::decode::inter::{self, McBlock};

/// One plane (or a few lines of it) of finished samples, type-erased.
#[derive(Clone)]
pub enum Rows {
    U8(Box<[u8]>),
    U16(Box<[u16]>),
}

/// Picture sample format: bit depth (luma and chroma are the same) and chroma subsampling.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Format {
    pub bits: u32,
    /// 4:2:2 (chroma as tall as luma) instead of 4:2:0.
    pub c422: bool,
}

impl Format {
    #[cfg(test)]
    pub const YUV420_8: Format = Format { bits: 8, c422: false };

    /// Largest sample value.
    pub fn max(self) -> i32 {
        (1 << self.bits) - 1
    }

    /// Mid-grey: 1 << (BitDepth - 1).
    pub fn mid(self) -> i32 {
        1 << (self.bits - 1)
    }

    /// MbHeightC: chroma lines per macroblock.
    pub fn mb_hc(self) -> usize {
        if self.c422 { 16 } else { 8 }
    }

    /// QpBdOffset.
    pub fn qp_bd(self) -> i32 {
        6 * (self.bits as i32 - 8)
    }

    pub fn bytes_per_sample(self) -> u64 {
        if self.bits > 8 { 2 } else { 1 }
    }
}

pub trait Sample: Copy + Default + PartialEq + Send + Sync + std::fmt::Debug + 'static {
    /// Bound of the inverse transform inputs: -2^R_BITS .. 2^R_BITS - 1 (7 + bit depth, rounded up).
    const R_BITS: u32;
    fn to_i32(self) -> i32;
    /// Truncating conversion (callers clip first).
    fn from_i32(v: i32) -> Self;
    /// Clip1: clamp to 0..=max.
    fn clip(v: i32, max: i32) -> Self;
    fn rows(r: &Rows) -> &[Self];
    fn into_rows(b: Box<[Self]>) -> Rows;
    fn mc_luma_win(src: &[Self], ss: usize, blk: McBlock, out: &mut [Self], os: usize);
    fn mc_chroma_win(src: &[Self], ss: usize, blk: McBlock, out: &mut [Self], os: usize);
}

impl Sample for u8 {
    const R_BITS: u32 = 15;
    #[inline(always)]
    fn to_i32(self) -> i32 {
        self as i32
    }
    #[inline(always)]
    fn from_i32(v: i32) -> Self {
        v as u8
    }
    #[inline(always)]
    fn clip(v: i32, _max: i32) -> Self {
        v.clamp(0, 255) as u8
    }
    fn rows(r: &Rows) -> &[Self] {
        match r {
            Rows::U8(b) => b,
            Rows::U16(_) => &[],
        }
    }
    fn into_rows(b: Box<[Self]>) -> Rows {
        Rows::U8(b)
    }
    fn mc_luma_win(src: &[Self], ss: usize, blk: McBlock, out: &mut [Self], os: usize) {
        inter::u8_impl::mc_luma_win(src, ss, blk, out, os)
    }
    fn mc_chroma_win(src: &[Self], ss: usize, blk: McBlock, out: &mut [Self], os: usize) {
        inter::u8_impl::mc_chroma_win(src, ss, blk, out, os)
    }
}

impl Sample for u16 {
    const R_BITS: u32 = 17;
    #[inline(always)]
    fn to_i32(self) -> i32 {
        self as i32
    }
    #[inline(always)]
    fn from_i32(v: i32) -> Self {
        v as u16
    }
    #[inline(always)]
    fn clip(v: i32, max: i32) -> Self {
        v.clamp(0, max) as u16
    }
    fn rows(r: &Rows) -> &[Self] {
        match r {
            Rows::U16(b) => b,
            Rows::U8(_) => &[],
        }
    }
    fn into_rows(b: Box<[Self]>) -> Rows {
        Rows::U16(b)
    }
    fn mc_luma_win(src: &[Self], ss: usize, blk: McBlock, out: &mut [Self], os: usize) {
        inter::u16_impl::mc_luma_win(src, ss, blk, out, os)
    }
    fn mc_chroma_win(src: &[Self], ss: usize, blk: McBlock, out: &mut [Self], os: usize) {
        inter::u16_impl::mc_chroma_win(src, ss, blk, out, os)
    }
}
