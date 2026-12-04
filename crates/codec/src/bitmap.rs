//! Bitmap_Stream: pure black-and-white pictures (unread Formulas) coded in ONE
//! arithmetic-coded stream by a pixel-context model.
//!
//! Format (no magic, the Container knows what the part is):
//! `varint n`, `n x (varint w, varint h)` with 1 <= w, h <= 4096, then all
//! pixels of all pictures, row by row, arithmetic coded. The model tables are
//! never reset between pictures, so a shape learned once makes the next cheaper.
//!
//! Version 2 (Iteration 3, `3b` and `3c`; stream starts with the byte 2) keeps the near template and
//! widens the *wide* one to 51 pixels hashed to 2^22 slots. Version 1 is unchanged.
//!
//! Model: two contexts from the pixels above and to the left (picture edge =
//! paper): a *near* template of 16 pixels (direct index) and a *wide* template
//! of 33 pixels (hashed to 2^20 slots). A small logistic mixer, weight set
//! picked by the 8 nearest pixels, combines them. Integer math only.

use crate::{get_varint, hash, put_varint, squash, stretch_table, CodecError, Decoder, Encoder};

pub const MAX_SIDE: usize = 4096;
/// Largest total pixel count `decode` accepts (2^28). The real Maths Disk holds about
/// 75 million pixels of unread Formulas; the limit only bounds the work a damaged header can ask for.
pub const MAX_PIXELS: usize = 1 << 28;

/// A pure black-and-white picture: `px` holds `w * h` bytes, 1 = ink, 0 = paper.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bitmap {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
}

const PAD_X: usize = 10;
const PAD_Y: usize = 4;
const WIDE_BITS: u32 = 20;
const WIDE_BITS_V2: u32 = 22;
/// Version byte that starts a version 2 stream.
pub const V2: u8 = 2;
/// Version 2 ring around the near template: (row above, from dx, to dx).
const RING_V2: [(usize, isize, isize); 7] =
    [(4, -3, 3), (3, -3, 3), (2, -7, -5), (2, 5, 7), (1, -9, -4), (1, 4, 7), (0, -9, -5)];
const LIMIT: u32 = 255;

struct PixModel {
    stretch: Vec<i16>,
    near: Vec<u32>,
    wide: Vec<u32>,
    v2: bool,
    wide_bits: u32,
    weights: Vec<i32>,
    // state of the pixel being coded
    ni: usize,
    wi: usize,
    inputs: [i32; 3],
    wbase: usize,
    pmix: i32,
}

/// Counter: probability in the top 22 bits, visit count in the low 10.
const INIT: u32 = (1 << 21) << 10;

impl PixModel {
    fn new(v2: bool) -> Self {
        let wide_bits = if v2 { WIDE_BITS_V2 } else { WIDE_BITS };
        PixModel {
            stretch: stretch_table(),
            near: vec![INIT; 1 << 16],
            wide: vec![INIT; 1 << wide_bits],
            v2,
            wide_bits,
            weights: vec![(1 << 16) / 2; 256 * 3],
            ni: 0,
            wi: 0,
            inputs: [0; 3],
            wbase: 0,
            pmix: 2048,
        }
    }

    /// Probability (16 bit) that the pixel at `pos` of the padded buffer is ink.
    fn predict(&mut self, b: &[u8], pos: usize, pw: usize) -> u32 {
        let g = |dy: usize, dx: isize| b[(pos as isize - (dy * pw) as isize + dx) as usize] as u32;
        // near: closest pixels first, so the low 8 bits are the nearest ones
        let mut n = 0u32;
        let near_taps: [(usize, isize); 16] = [
            (0, -1), (1, 0), (1, -1), (1, 1), (0, -2), (2, 0), (1, -2), (1, 2),
            (2, -1), (2, 1), (0, -3), (0, -4), (1, -3), (1, 3), (2, -2), (2, 2),
        ];
        for (i, &(dy, dx)) in near_taps.iter().enumerate() {
            n |= g(dy, dx) << i;
        }
        let mut w = 0u64;
        let mut k = 0;
        for &(dy, lo, hi) in &[(0usize, -8isize, -1isize), (1, -5, 5), (2, -4, 4), (3, -2, 2)] {
            for dx in lo..=hi {
                w |= (g(dy, dx) as u64) << k;
                k += 1;
            }
        }
        if self.v2 {
            // near template first (16 bits), then the ring
            w = n as u64;
            k = 16;
            for &(dy, lo, hi) in RING_V2.iter() {
                for dx in lo..=hi {
                    w |= (g(dy, dx) as u64) << k;
                    k += 1;
                }
            }
        }
        self.ni = n as usize;
        self.wi = (hash(w as u32, (w >> 32) as u32 ^ 0x5bd1) >> (32 - self.wide_bits)) as usize;
        let pn = (self.near[self.ni] >> 20).clamp(1, 4095) as usize;
        let pw_ = (self.wide[self.wi] >> 20).clamp(1, 4095) as usize;
        self.inputs = [self.stretch[pn] as i32, self.stretch[pw_] as i32, 256];
        self.wbase = (n as usize & 0xff) * 3;
        let mut dot = 0i64;
        for i in 0..3 {
            dot += self.inputs[i] as i64 * self.weights[self.wbase + i] as i64;
        }
        let s = ((dot >> 16) as i32).clamp(-2047, 2047);
        self.pmix = squash(s);
        (self.pmix as u32).clamp(1, 4095) << 4
    }

    fn update(&mut self, bit: u32) {
        for v in [&mut self.near[self.ni], &mut self.wide[self.wi]] {
            let (p, n) = ((*v >> 10) as i64, *v & 1023);
            let np = p + ((((bit as i64) << 22) - p) * 2) / (2 * n as i64 + 3);
            *v = (np.clamp(1, (1 << 22) - 1) as u32) << 10 | (n + u32::from(n < LIMIT));
        }
        let err = (((bit as i32) << 12) - self.pmix) * 7;
        for i in 0..3 {
            self.weights[self.wbase + i] += (self.inputs[i] * err + 0x8000) >> 16;
        }
    }
}

fn padded(w: usize, h: usize) -> (Vec<u8>, usize) {
    let pw = w + 2 * PAD_X;
    (vec![0u8; pw * (h + PAD_Y)], pw)
}

/// Codes all pictures in one stream. Every picture must be 1..=4096 per side.
pub fn encode(pics: &[Bitmap]) -> Vec<u8> {
    encode_with(pics, false)
}

/// Version 2 stream (byte 2, then the version 1 header, a wider model). Same limits.
pub fn encode_v2(pics: &[Bitmap]) -> Vec<u8> {
    encode_with(pics, true)
}

fn encode_with(pics: &[Bitmap], v2: bool) -> Vec<u8> {
    let mut out = Vec::new();
    if v2 {
        out.push(V2);
    }
    put_varint(&mut out, pics.len());
    for p in pics {
        debug_assert!((1..=MAX_SIDE).contains(&p.w) && (1..=MAX_SIDE).contains(&p.h));
        put_varint(&mut out, p.w);
        put_varint(&mut out, p.h);
    }
    let mut m = PixModel::new(v2);
    let mut enc = Encoder::new(out);
    for p in pics {
        let (mut buf, pw) = padded(p.w, p.h);
        for y in 0..p.h {
            for x in 0..p.w {
                let pos = (y + PAD_Y) * pw + x + PAD_X;
                let bit = (p.px[y * p.w + x] != 0) as u32;
                let pr = m.predict(&buf, pos, pw);
                enc.bit(bit, pr);
                m.update(bit);
                buf[pos] = bit as u8;
            }
        }
    }
    enc.finish()
}

/// Decodes the pictures of a stream one at a time, so a page can work in small chunks.
pub struct BitmapDecoder<'a> {
    m: PixModel,
    dec: Decoder<'a>,
    sizes: Vec<(usize, usize)>,
    next: usize,
}

impl<'a> BitmapDecoder<'a> {
    /// Reads the header and checks every size against the limits before it allocates.
    pub fn new(data: &'a [u8]) -> Result<Self, CodecError> {
        Self::open(data, false)
    }

    /// A version 2 stream (made by [`encode_v2`]).
    pub fn new_v2(data: &'a [u8]) -> Result<Self, CodecError> {
        if data.first() != Some(&V2) {
            return Err(CodecError::BadBitmap);
        }
        Self::open(&data[1..], true)
    }

    fn open(data: &'a [u8], v2: bool) -> Result<Self, CodecError> {
        let (n, mut at) = get_varint(data).ok_or(CodecError::BadBitmap)?;
        if n > data.len() / 2 {
            return Err(CodecError::BadBitmap);
        }
        let mut sizes = Vec::with_capacity(n);
        let mut total = 0usize;
        for _ in 0..n {
            let (w, a) = get_varint(&data[at..]).ok_or(CodecError::BadBitmap)?;
            at += a;
            let (h, a) = get_varint(&data[at..]).ok_or(CodecError::BadBitmap)?;
            at += a;
            if !(1..=MAX_SIDE).contains(&w) || !(1..=MAX_SIDE).contains(&h) {
                return Err(CodecError::BadBitmap);
            }
            total += w * h;
            if total > MAX_PIXELS {
                return Err(CodecError::BadBitmap);
            }
            sizes.push((w, h));
        }
        Ok(BitmapDecoder { m: PixModel::new(v2), dec: Decoder::new(&data[at..]), sizes, next: 0 })
    }

    pub fn len(&self) -> usize {
        self.sizes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.sizes.is_empty()
    }

    /// The next picture, or `None` after the last one.
    pub fn next_bitmap(&mut self) -> Result<Option<Bitmap>, CodecError> {
        let Some(&(w, h)) = self.sizes.get(self.next) else { return Ok(None) };
        self.next += 1;
        let (mut buf, pw) = padded(w, h);
        let mut px = vec![0u8; w * h];
        for y in 0..h {
            for x in 0..w {
                let pos = (y + PAD_Y) * pw + x + PAD_X;
                let pr = self.m.predict(&buf, pos, pw);
                let bit = self.dec.bit(pr);
                self.m.update(bit);
                buf[pos] = bit as u8;
                px[y * w + x] = bit as u8;
            }
            if self.dec.overrun > 0 {
                return Err(CodecError::Truncated);
            }
        }
        Ok(Some(Bitmap { w, h, px }))
    }
}

/// Decodes a stream made by [`encode`]. Never panics; checks every size
/// against the limits before it allocates.
pub fn decode(data: &[u8]) -> Result<Vec<Bitmap>, CodecError> {
    all(BitmapDecoder::new(data)?)
}

/// Decodes a version 2 stream.
pub fn decode_v2(data: &[u8]) -> Result<Vec<Bitmap>, CodecError> {
    all(BitmapDecoder::new_v2(data)?)
}

fn all(mut d: BitmapDecoder) -> Result<Vec<Bitmap>, CodecError> {
    let mut pics = Vec::with_capacity(d.len());
    while let Some(b) = d.next_bitmap()? {
        pics.push(b);
    }
    Ok(pics)
}

/// 1-bit BMP: 62-byte header, white and black palette, rows bottom-up, padded to 4 bytes.
pub fn to_bmp(b: &Bitmap) -> Vec<u8> {
    let row = b.w.div_ceil(32) * 4;
    let size = 62 + row * b.h;
    let mut o = Vec::with_capacity(size);
    o.extend_from_slice(b"BM");
    o.extend_from_slice(&(size as u32).to_le_bytes());
    o.extend_from_slice(&[0; 4]);
    o.extend_from_slice(&62u32.to_le_bytes());
    o.extend_from_slice(&40u32.to_le_bytes());
    o.extend_from_slice(&(b.w as u32).to_le_bytes());
    o.extend_from_slice(&(b.h as u32).to_le_bytes());
    o.extend_from_slice(&1u16.to_le_bytes());
    o.extend_from_slice(&1u16.to_le_bytes());
    o.extend_from_slice(&[0; 4]); // no compression
    o.extend_from_slice(&((row * b.h) as u32).to_le_bytes());
    o.extend_from_slice(&[0; 8]); // resolution
    o.extend_from_slice(&2u32.to_le_bytes());
    o.extend_from_slice(&[0; 4]);
    o.extend_from_slice(&[255, 255, 255, 0, 0, 0, 0, 0]); // paper, ink
    for y in (0..b.h).rev() {
        let start = o.len();
        o.resize(start + row, 0);
        for x in 0..b.w {
            if b.px[y * b.w + x] != 0 {
                o[start + x / 8] |= 0x80 >> (x % 8);
            }
        }
    }
    o
}

/// For the WASM decoder: `u32 LE n`, `n + 1` offsets (`u32 LE`, from the start
/// of the buffer, the last is the end), then the BMP files.
pub fn decode_to_bmp_table(data: &[u8]) -> Result<Vec<u8>, CodecError> {
    let pics = decode(data)?;
    let files: Vec<Vec<u8>> = pics.iter().map(to_bmp).collect();
    let head = 4 + 4 * (files.len() + 1);
    let mut out = Vec::with_capacity(head + files.iter().map(Vec::len).sum::<usize>());
    out.extend_from_slice(&(files.len() as u32).to_le_bytes());
    let mut off = head;
    for f in &files {
        out.extend_from_slice(&(off as u32).to_le_bytes());
        off += f.len();
    }
    out.extend_from_slice(&(off as u32).to_le_bytes());
    for f in &files {
        out.extend_from_slice(f);
    }
    Ok(out)
}
