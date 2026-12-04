//! Drawing stream: Figures of a few flat colours coded as palette pictures in ONE
//! arithmetic-coded stream, one shared model for all of them.
//!
//! Format (no magic, the Container knows what the part is): `varint n`, then per
//! Drawing `varint w`, `varint h`, `u8 k` (2..=16 colours), `k` x 3 bytes RGB (colour 0
//! is the paper), then all pixels of all Drawings, row by row, arithmetic coded.
//!
//! Model: per pixel, node 0 codes "index equals the West index"; if not, the index is
//! coded as a 4-bit binary tree (nodes 1..=15). Each decision mixes three counters
//! (contexts from the West, North, North-West, North-East and farther neighbours, each
//! with the node) in a logistic mixer picked by the node and by how flat the
//! neighbourhood is. A flat area costs about one decision per pixel. Integer math only.

use crate::{get_varint, put_varint, squash, stretch_table, CodecError, Decoder, Encoder};

pub const MAX_SIDE: usize = 4096;
/// Largest total pixel count `decode` accepts (2^30).
pub const MAX_PIXELS: usize = 1 << 30;
pub const MAX_COLOURS: usize = 16;

/// A palette picture: `px` holds `w * h` indices into `palette` (index 0 is the paper).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drawing {
    pub w: usize,
    pub h: usize,
    pub palette: Vec<[u8; 3]>,
    pub px: Vec<u8>,
}

const PAD: usize = 2;
const LIMIT: u32 = 1020;
const INIT: u32 = (1 << 21) << 10;

struct Model {
    stretch: Vec<i16>,
    t: [Vec<u32>; 4],
    weights: Vec<i32>,
    base: [usize; 4],
    flat: usize,
    // state of the decision being coded
    idx: [usize; 4],
    inputs: [i32; 5],
    wbase: usize,
    pmix: i32,
}

impl Model {
    fn new() -> Self {
        Model {
            stretch: stretch_table(),
            t: [vec![INIT; 1 << 12], vec![INIT; 1 << 20], vec![INIT; 1 << 20], vec![INIT; 1 << 24]],
            weights: vec![20000; 16 * 4 * 5],
            base: [0; 4],
            flat: 0,
            idx: [0; 4],
            inputs: [0; 5],
            wbase: 0,
            pmix: 2048,
        }
    }

    /// Sets the contexts of the pixel at `pos` of the padded buffer (row width `pw`).
    fn at(&mut self, b: &[u8], pos: usize, pw: usize) {
        let g = |dy: usize, dx: isize| b[(pos as isize - (dy * pw) as isize + dx) as usize] as usize;
        let (w, ww, n, nn, nw, ne) = (g(0, -1), g(0, -2), g(1, 0), g(2, 0), g(1, -1), g(1, 1));
        self.base[0] = (w << 4 | n) << 4;
        self.base[1] = ((w << 12) | (n << 8) | (nw << 4) | ne) << 4;
        self.base[2] = ((w << 12) | (ww << 8) | (n << 4) | nn) << 4;
        let (nne, nnw, nww) = (g(2, 1), g(2, -1), g(1, -2));
        let h = (w | ww << 4 | n << 8 | nn << 12 | nw << 16 | ne << 20 | nne << 24 | nnw << 28) as u32;
        self.base[3] = (crate::hash(h, nww as u32 ^ 0x9e37) >> 8) as usize & !15;
        self.flat = usize::from(w == n) * 2 + usize::from(nw == n && ne == n);
    }

    fn predict(&mut self, node: usize) -> u32 {
        for i in 0..4 {
            self.idx[i] = self.base[i] | node;
        }
        for i in 0..4 {
            let p = (self.t[i][self.idx[i]] >> 20).clamp(1, 4095) as usize;
            self.inputs[i] = self.stretch[p] as i32;
        }
        self.inputs[4] = 256;
        self.wbase = (node * 4 + self.flat) * 5;
        let mut dot = 0i64;
        for i in 0..5 {
            dot += self.inputs[i] as i64 * self.weights[self.wbase + i] as i64;
        }
        self.pmix = squash(((dot >> 16) as i32).clamp(-2047, 2047));
        (self.pmix as u32).clamp(1, 4095) << 4
    }

    fn update(&mut self, bit: u32) {
        for i in 0..4 {
            let v = &mut self.t[i][self.idx[i]];
            let (p, n) = ((*v >> 10) as i64, *v & 1023);
            let np = p + ((((bit as i64) << 22) - p) * 2) / (2 * n as i64 + 3);
            *v = (np.clamp(1, (1 << 22) - 1) as u32) << 10 | (n + u32::from(n < LIMIT));
        }
        let err = (((bit as i32) << 12) - self.pmix) * 10;
        for i in 0..5 {
            self.weights[self.wbase + i] += (self.inputs[i] * err + 0x8000) >> 16;
        }
    }
}

fn padded(w: usize, h: usize) -> (Vec<u8>, usize) {
    let pw = w + PAD + 1;
    (vec![0u8; pw * (h + PAD)], pw)
}

/// Codes all Drawings in one stream. Every Drawing needs 1..=4096 per side, 2..=16 colours and indices below the colour count.
pub fn encode(list: &[Drawing]) -> Vec<u8> {
    let mut out = Vec::new();
    put_varint(&mut out, list.len());
    for d in list {
        debug_assert!((1..=MAX_SIDE).contains(&d.w) && (1..=MAX_SIDE).contains(&d.h));
        debug_assert!((2..=MAX_COLOURS).contains(&d.palette.len()) && d.px.len() == d.w * d.h);
        put_varint(&mut out, d.w);
        put_varint(&mut out, d.h);
        out.push(d.palette.len() as u8);
        for c in &d.palette {
            out.extend_from_slice(c);
        }
    }
    let mut m = Model::new();
    let mut enc = Encoder::new(out);
    for d in list {
        let (mut buf, pw) = padded(d.w, d.h);
        for y in 0..d.h {
            for x in 0..d.w {
                let pos = (y + PAD) * pw + x + PAD;
                let v = d.px[y * d.w + x];
                m.at(&buf, pos, pw);
                let same = (v == buf[pos - 1]) as u32;
                let pr = m.predict(0);
                enc.bit(same, pr);
                m.update(same);
                if same == 0 {
                    let mut node = 1usize;
                    for i in (0..4).rev() {
                        let bit = ((v >> i) & 1) as u32;
                        let pr = m.predict(node);
                        enc.bit(bit, pr);
                        m.update(bit);
                        node = node << 1 | bit as usize;
                    }
                }
                buf[pos] = v;
            }
        }
    }
    enc.finish()
}

/// Decodes the Drawings of a stream one at a time, so a page can work in small chunks.
pub struct DrawingDecoder<'a> {
    m: Model,
    dec: Decoder<'a>,
    heads: Vec<(usize, usize, Vec<[u8; 3]>)>,
    next: usize,
}

impl<'a> DrawingDecoder<'a> {
    /// Reads the header and checks every size against the limits before it allocates.
    pub fn new(data: &'a [u8]) -> Result<Self, CodecError> {
        let (n, mut at) = get_varint(data).ok_or(CodecError::BadBitmap)?;
        if n > data.len() / 6 {
            return Err(CodecError::BadBitmap);
        }
        let mut heads = Vec::with_capacity(n);
        let mut total = 0usize;
        for _ in 0..n {
            let (w, a) = get_varint(data.get(at..).ok_or(CodecError::BadBitmap)?).ok_or(CodecError::BadBitmap)?;
            at += a;
            let (h, a) = get_varint(data.get(at..).ok_or(CodecError::BadBitmap)?).ok_or(CodecError::BadBitmap)?;
            at += a;
            let k = *data.get(at).ok_or(CodecError::BadBitmap)? as usize;
            at += 1;
            if !(1..=MAX_SIDE).contains(&w) || !(1..=MAX_SIDE).contains(&h) || !(2..=MAX_COLOURS).contains(&k) {
                return Err(CodecError::BadBitmap);
            }
            let rgb = data.get(at..at + 3 * k).ok_or(CodecError::BadBitmap)?;
            at += 3 * k;
            total += w * h;
            if total > MAX_PIXELS {
                return Err(CodecError::BadBitmap);
            }
            heads.push((w, h, rgb.chunks(3).map(|c| [c[0], c[1], c[2]]).collect()));
        }
        Ok(DrawingDecoder { m: Model::new(), dec: Decoder::new(&data[at..]), heads, next: 0 })
    }

    pub fn len(&self) -> usize {
        self.heads.len()
    }

    pub fn is_empty(&self) -> bool {
        self.heads.is_empty()
    }

    /// The next Drawing, or `None` after the last one.
    pub fn next_drawing(&mut self) -> Result<Option<Drawing>, CodecError> {
        let Some((w, h, palette)) = self.heads.get(self.next).cloned() else { return Ok(None) };
        self.next += 1;
        let (mut buf, pw) = padded(w, h);
        let mut px = vec![0u8; w * h];
        for y in 0..h {
            for x in 0..w {
                let pos = (y + PAD) * pw + x + PAD;
                self.m.at(&buf, pos, pw);
                let pr = self.m.predict(0);
                let same = self.dec.bit(pr);
                self.m.update(same);
                let v = if same == 1 {
                    buf[pos - 1]
                } else {
                    let mut node = 1usize;
                    for _ in 0..4 {
                        let pr = self.m.predict(node);
                        let bit = self.dec.bit(pr);
                        self.m.update(bit);
                        node = node << 1 | bit as usize;
                    }
                    (node & 15) as u8
                };
                if v as usize >= palette.len() {
                    return Err(CodecError::BadBitmap);
                }
                buf[pos] = v;
                px[y * w + x] = v;
            }
            if self.dec.overrun > 4 {
                return Err(CodecError::Truncated);
            }
        }
        Ok(Some(Drawing { w, h, palette, px }))
    }
}

/// Decodes a whole stream made by [`encode`]. Never panics.
pub fn decode(data: &[u8]) -> Result<Vec<Drawing>, CodecError> {
    let mut d = DrawingDecoder::new(data)?;
    let mut out = Vec::with_capacity(d.len());
    while let Some(x) = d.next_drawing()? {
        out.push(x);
    }
    Ok(out)
}

/// 4-bit palette BMP: 118-byte header, rows bottom-up, padded to 4 bytes, high nibble first.
pub fn to_bmp(d: &Drawing) -> Vec<u8> {
    let row = (d.w * 4).div_ceil(32) * 4;
    let size = 118 + row * d.h;
    let mut o = Vec::with_capacity(size);
    o.extend_from_slice(b"BM");
    o.extend_from_slice(&(size as u32).to_le_bytes());
    o.extend_from_slice(&[0; 4]);
    o.extend_from_slice(&118u32.to_le_bytes());
    o.extend_from_slice(&40u32.to_le_bytes());
    o.extend_from_slice(&(d.w as u32).to_le_bytes());
    o.extend_from_slice(&(d.h as u32).to_le_bytes());
    o.extend_from_slice(&1u16.to_le_bytes());
    o.extend_from_slice(&4u16.to_le_bytes());
    o.extend_from_slice(&[0; 4]);
    o.extend_from_slice(&((row * d.h) as u32).to_le_bytes());
    o.extend_from_slice(&[0; 8]);
    o.extend_from_slice(&16u32.to_le_bytes());
    o.extend_from_slice(&[0; 4]);
    for i in 0..16 {
        let c = d.palette.get(i).copied().unwrap_or([0; 3]);
        o.extend_from_slice(&[c[2], c[1], c[0], 0]);
    }
    for y in (0..d.h).rev() {
        let start = o.len();
        o.resize(start + row, 0);
        for x in 0..d.w {
            let v = d.px[y * d.w + x] & 15;
            o[start + x / 2] |= if x % 2 == 0 { v << 4 } else { v };
        }
    }
    o
}
