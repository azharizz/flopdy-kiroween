//! Flopdy text codec: a small context-mixing compressor (lpaq family).
//!
//! Integer arithmetic only, `std` only, no threads, files or clock. The same
//! code therefore runs natively and as `wasm32-unknown-unknown` with identical
//! results.
//!
//! Stream: magic `FCM2`, original length (LEB128), arithmetic-coded payload,
//! CRC-32 of the original bytes (4 bytes, little endian).
//!
//! Model: bitwise prediction. Eight hashed contexts (orders 1, 2, 3, 4, 6, the
//! current word, the word pair, and a sparse order-3 context) each map to a
//! 12-bit adaptive probability (2^22 slots each), and a match model predicts
//! the next bit from the longest recent repeat of the last 5 bytes. Two
//! logistic mixers (weight sets chosen by the partial byte, and by the match
//! length) are averaged, one APM keyed on the previous byte refines the
//! result, and a 32-bit binary arithmetic coder writes it. Iteration 2 (FCM2)
//! added the last three contexts' worth of model: word pair, sparse context,
//! match model, second mixer and larger tables; FCM1 streams are not readable.

pub mod bitmap;
pub mod drawing;

const MAGIC: &[u8; 4] = b"FCM2";
/// Largest original length `decode` accepts (2^28 bytes).
pub const MAX_LEN: usize = 1 << 28;
const N_CTX: usize = 8;
const N_IN: usize = N_CTX + 2; // contexts, the match model and a bias input
const MM_BITS: u32 = 20;
const MM_MIN: usize = 5;
const TABLE_BITS: u32 = 22;
const COUNT_LIMIT: u16 = 10;

/// Why `decode` refused its input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodecError {
    BadMagic,
    Truncated,
    LengthTooLarge,
    ChecksumMismatch,
    /// A Bitmap_Stream with a bad header, a size over the limits, or too few bytes.
    BadBitmap,
}

impl CodecError {
    /// Stable numeric code (1 to 5), used by the WASM wrapper.
    pub fn code(self) -> usize {
        match self {
            CodecError::BadMagic => 1,
            CodecError::Truncated => 2,
            CodecError::LengthTooLarge => 3,
            CodecError::ChecksumMismatch => 4,
            CodecError::BadBitmap => 5,
        }
    }
}

impl std::fmt::Display for CodecError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            CodecError::BadMagic => "not a Flopdy codec stream (bad magic)",
            CodecError::Truncated => "codec stream is truncated",
            CodecError::LengthTooLarge => "codec stream claims too large an original length",
            CodecError::ChecksumMismatch => "codec stream checksum mismatch",
            CodecError::BadBitmap => "bitmap stream is damaged or out of limits",
        })
    }
}

impl std::error::Error for CodecError {}

// ---------- shared helpers ----------

fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, t) in table.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
        *t = c;
    }
    let mut c = !0u32;
    for &b in data {
        c = table[((c ^ b as u32) & 255) as usize] ^ (c >> 8);
    }
    !c
}

/// Logistic function, 12-bit: maps stretch domain -2047..2047 to 0..4095.
pub(crate) fn squash(d: i32) -> i32 {
    const T: [i32; 33] = [
        1, 2, 3, 6, 10, 16, 27, 45, 73, 120, 194, 310, 488, 747, 1101, 1546, 2047, 2549, 2994, 3348,
        3607, 3785, 3901, 3975, 4022, 4050, 4068, 4079, 4085, 4089, 4092, 4093, 4094,
    ];
    if d > 2047 {
        return 4095;
    }
    if d < -2047 {
        return 0;
    }
    let w = d & 127;
    let i = ((d >> 7) + 16) as usize;
    (T[i] * (128 - w) + T[i + 1] * w + 64) >> 7
}

#[inline]
pub(crate) fn hash(a: u32, b: u32) -> u32 {
    let h = a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_mul(0x85EB_CA6B).rotate_left(13);
    h.wrapping_mul(0xC2B2_AE35) ^ (h >> 15)
}

/// Inverse of `squash`: 12-bit probability to the stretch domain.
pub(crate) fn stretch_table() -> Vec<i16> {
    let mut stretch = vec![0i16; 4096];
    let mut pi = 0usize;
    for x in -2047..=2047 {
        let v = squash(x) as usize;
        for s in stretch.iter_mut().take(v + 1).skip(pi) {
            *s = x as i16;
        }
        pi = v + 1;
    }
    stretch
}

// ---------- model ----------

struct Model {
    stretch: Vec<i16>,
    /// Per context: 2^20 counters. Value = probability(12 bit) << 4 | visit count(4 bit).
    tables: Vec<Vec<u16>>,
    idx: [usize; N_CTX],
    base: [u32; N_CTX],
    inputs: [i32; N_IN],
    weights: Vec<i32>,
    wbase: usize,
    weights2: Vec<i32>,
    wbase2: usize,
    pmix: i32,
    apm: Vec<u16>,
    apm_idx: usize,
    c0: u32,
    c4: u32,
    c8: u32,
    word: u32,
    prev_word: u32,
    /// Match model: the byte history, the last position per 5-byte hash, and the current match.
    hist: Vec<u8>,
    mm: Vec<u32>,
    mptr: usize,
    mlen: usize,
    /// P(predicted bit is right) per match length bucket, 16 bit.
    mcount: [u16; 64],
    mexp: i32,
    midx: usize,
    /// Probability that the next bit is 1 (12 bit, 1..4095).
    pr: u32,
}

impl Model {
    fn new() -> Self {
        let stretch = stretch_table();
        let mut apm = vec![0u16; 256 * 256 * 33];
        for (i, a) in apm.iter_mut().enumerate() {
            *a = (squash((i as i32 % 33 - 16) * 128) * 16) as u16;
        }
        let mut m = Model {
            stretch,
            tables: (0..N_CTX).map(|_| vec![2048u16 << 4; 1 << TABLE_BITS]).collect(),
            idx: [0; N_CTX],
            base: [0; N_CTX],
            inputs: [0; N_IN],
            weights: vec![(1 << 16) / N_CTX as i32; 256 * N_IN],
            wbase: 0,
            weights2: vec![(1 << 16) / N_CTX as i32; 3 * 16 * 256 * N_IN / 256],
            wbase2: 0,
            pmix: 2048,
            apm,
            apm_idx: 0,
            c0: 1,
            c4: 0,
            c8: 0,
            word: 0,
            prev_word: 0,
            hist: Vec::new(),
            mm: vec![0; 1 << MM_BITS],
            mptr: 0,
            mlen: 0,
            mcount: [3 << 14; 64],
            mexp: -1,
            midx: 0,
            pr: 2048,
        };
        m.predict();
        m
    }

    fn predict(&mut self) {
        let c0 = self.c0;
        for i in 0..N_CTX {
            let k = (hash(self.base[i], c0) >> (32 - TABLE_BITS)) as usize;
            self.idx[i] = k;
            let p = (self.tables[i][k] >> 4) as usize;
            self.inputs[i] = self.stretch[p] as i32;
        }
        // match model: stretch(P(right)) with the sign of the predicted bit
        self.mexp = -1;
        self.inputs[N_CTX] = 0;
        if self.mlen > 0 {
            let pb = self.hist[self.mptr] as u32 | 256;
            let nb = 32 - c0.leading_zeros() - 1; // bits of this byte already known
            if pb >> (8 - nb) == c0 {
                let bit = (pb >> (7 - nb)) & 1;
                self.mexp = bit as i32;
                self.midx = self.mlen.min(63);
                let st = self.stretch[(self.mcount[self.midx] >> 4) as usize] as i32;
                self.inputs[N_CTX] = if bit == 1 { st } else { -st };
            }
        }
        self.inputs[N_CTX + 1] = 256;
        self.wbase = c0 as usize * N_IN;
        self.wbase2 = ((self.mlen.min(15) * 3 + (self.mexp + 1) as usize) * 1) * N_IN;
        let (mut dot, mut dot2) = (0i64, 0i64);
        for i in 0..N_IN {
            dot += self.inputs[i] as i64 * self.weights[self.wbase + i] as i64;
            dot2 += self.inputs[i] as i64 * self.weights2[self.wbase2 + i] as i64;
        }
        let s = (((dot + dot2) >> 17) as i32).clamp(-2047, 2047);
        self.pmix = squash(s);
        // APM keyed on the previous byte and the partial byte.
        let pos = s + 2048;
        let (lo, wt) = ((pos >> 7) as usize, (pos & 127) as u32);
        let ctx = ((self.c4 & 0xff) as usize) << 8 | c0 as usize;
        self.apm_idx = ctx * 33 + lo + usize::from(wt >= 64);
        let a = &self.apm[ctx * 33..];
        let pa = (a[lo] as u32 * (128 - wt) + a[lo + 1] as u32 * wt) >> 11;
        self.pr = ((self.pmix as u32 + 3 * pa + 2) >> 2).clamp(1, 4095);
    }

    /// Called at each byte boundary: extends or looks up the match.
    fn match_byte(&mut self, c: u8) {
        self.hist.push(c);
        let n = self.hist.len();
        if self.mlen > 0 {
            self.mlen += 1;
            self.mptr += 1;
        }
        if n >= MM_MIN {
            let mut h = 0u32;
            for &b in &self.hist[n - MM_MIN..] {
                h = hash(h, b as u32 + 1);
            }
            let slot = (h >> (32 - MM_BITS)) as usize;
            if self.mlen == 0 {
                let cand = self.mm[slot] as usize;
                if cand > 0 {
                    let mut l = 0;
                    while l < 32 && l < cand && self.hist[cand - 1 - l] == self.hist[n - 1 - l] {
                        l += 1;
                    }
                    if l >= MM_MIN {
                        self.mlen = l;
                        self.mptr = cand;
                    }
                }
            }
            self.mm[slot] = n as u32;
        }
    }

    fn update(&mut self, bit: u32) {
        for i in 0..N_CTX {
            let v = &mut self.tables[i][self.idx[i]];
            let (mut p, mut n) = ((*v >> 4) as i32, *v & 15);
            p += (((bit as i32) << 12) - p) * 2 / (2 * n as i32 + 3);
            if n < COUNT_LIMIT {
                n += 1;
            }
            *v = (p.clamp(1, 4095) as u16) << 4 | n;
        }
        if self.mexp >= 0 {
            let v = &mut self.mcount[self.midx];
            let hit = (self.mexp as u32 == bit) as i32;
            *v = (*v as i32 + (((hit << 16) - hit - *v as i32) >> 6)).clamp(64, 65535 - 64) as u16;
            if hit == 0 {
                self.mlen = 0;
            }
        }
        let err = (((bit as i32) << 12) - self.pmix) * 7;
        for i in 0..N_IN {
            self.weights[self.wbase + i] += (self.inputs[i] * err + 0x8000) >> 16;
            self.weights2[self.wbase2 + i] += (self.inputs[i] * err + 0x8000) >> 16;
        }
        let a = &mut self.apm[self.apm_idx];
        *a = (*a as i32 + ((((bit << 16) as i32) - *a as i32) >> 6)) as u16;

        self.c0 = self.c0 << 1 | bit;
        if self.c0 >= 256 {
            let c = self.c0 & 255;
            self.c0 = 1;
            self.match_byte(c as u8);
            self.c8 = self.c8 << 8 | self.c4 >> 24;
            self.c4 = self.c4 << 8 | c;
            if (c as u8).is_ascii_alphanumeric() {
                self.word = hash(self.word, (c as u8).to_ascii_lowercase() as u32 + 1);
            } else {
                if self.word != 0 {
                    self.prev_word = self.word;
                }
                self.word = 0;
            }
            let c4 = self.c4;
            self.base = [
                c4 & 0xff,
                (c4 & 0xffff) | 1 << 24,
                (c4 & 0xff_ffff) | 2 << 24,
                hash(c4, 3),
                hash(c4, self.c8 & 0xffff) ^ 5,
                hash(self.word, c4 & 0xff).wrapping_add(6),
                hash(self.word ^ self.prev_word.rotate_left(7), 7),
                hash(c4 & 0xffff_ff00, 8),
            ];
        }
        self.predict();
    }
}

// ---------- binary arithmetic coder ----------

/// Carry-less 32-bit binary arithmetic encoder. `p` is the probability that
/// the bit is 1, 16 bit (1..65535). The text codec passes its 12-bit
/// probability shifted left by 4, which gives the same split as before.
pub(crate) struct Encoder {
    x1: u32,
    x2: u32,
    pub(crate) out: Vec<u8>,
}

impl Encoder {
    pub(crate) fn new(out: Vec<u8>) -> Self {
        Encoder { x1: 0, x2: u32::MAX, out }
    }

    pub(crate) fn bit(&mut self, bit: u32, p: u32) {
        let mid = self.x1 + (((self.x2 - self.x1) as u64 * p as u64) >> 16) as u32;
        if bit == 1 {
            self.x2 = mid;
        } else {
            self.x1 = mid + 1;
        }
        while (self.x1 ^ self.x2) & 0xff00_0000 == 0 {
            self.out.push((self.x2 >> 24) as u8);
            self.x1 <<= 8;
            self.x2 = self.x2 << 8 | 255;
        }
    }

    /// Flushes the coder and returns the buffer.
    pub(crate) fn finish(mut self) -> Vec<u8> {
        self.out.extend_from_slice(&self.x1.to_be_bytes());
        self.out
    }
}

/// Decoder matching [`Encoder`]. Reading past the end yields zero bytes and
/// is counted in `overrun`.
pub(crate) struct Decoder<'a> {
    x1: u32,
    x2: u32,
    x: u32,
    data: &'a [u8],
    pos: usize,
    pub(crate) overrun: usize,
}

impl<'a> Decoder<'a> {
    pub(crate) fn new(data: &'a [u8]) -> Self {
        let mut d = Decoder { x1: 0, x2: u32::MAX, x: 0, data, pos: 0, overrun: 0 };
        for _ in 0..4 {
            d.x = d.x << 8 | d.next();
        }
        d
    }

    fn next(&mut self) -> u32 {
        match self.data.get(self.pos) {
            Some(&b) => {
                self.pos += 1;
                b as u32
            }
            None => {
                self.overrun += 1;
                0
            }
        }
    }

    pub(crate) fn bit(&mut self, p: u32) -> u32 {
        let mid = self.x1 + (((self.x2 - self.x1) as u64 * p as u64) >> 16) as u32;
        let bit = (self.x <= mid) as u32;
        if bit == 1 {
            self.x2 = mid;
        } else {
            self.x1 = mid + 1;
        }
        while (self.x1 ^ self.x2) & 0xff00_0000 == 0 {
            self.x1 <<= 8;
            self.x2 = self.x2 << 8 | 255;
            self.x = self.x << 8 | self.next();
        }
        bit
    }
}

// ---------- stream ----------

pub(crate) fn put_varint(out: &mut Vec<u8>, mut v: usize) {
    while v >= 0x80 {
        out.push((v & 0x7f) as u8 | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

pub(crate) fn get_varint(data: &[u8]) -> Option<(usize, usize)> {
    let mut v = 0usize;
    for (i, &b) in data.iter().enumerate().take(9) {
        v |= ((b & 0x7f) as usize) << (7 * i);
        if b & 0x80 == 0 {
            return Some((v, i + 1));
        }
    }
    None
}

/// Compresses `input`. Always succeeds; the output is deterministic.
pub fn encode(input: &[u8]) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    put_varint(&mut out, input.len());
    let mut m = Model::new();
    let mut enc = Encoder::new(out);
    for &c in input {
        for i in (0..8).rev() {
            let bit = (c as u32 >> i) & 1;
            enc.bit(bit, m.pr << 4);
            m.update(bit);
        }
    }
    let mut out = enc.finish();
    out.extend_from_slice(&crc32(input).to_le_bytes());
    out
}

/// Decompresses a stream made by [`encode`]. Returns an error, never panics,
/// for truncated or foreign input.
pub fn decode(data: &[u8]) -> Result<Vec<u8>, CodecError> {
    if data.len() < 4 {
        return Err(CodecError::Truncated);
    }
    if &data[..4] != MAGIC {
        return Err(CodecError::BadMagic);
    }
    let (len, used) = get_varint(&data[4..]).ok_or(CodecError::Truncated)?;
    if len > MAX_LEN {
        return Err(CodecError::LengthTooLarge);
    }
    let body = &data[4 + used..];
    if body.len() < 8 {
        return Err(CodecError::Truncated);
    }
    let (payload, crc_bytes) = body.split_at(body.len() - 4);
    let crc = u32::from_le_bytes([crc_bytes[0], crc_bytes[1], crc_bytes[2], crc_bytes[3]]);

    let mut m = Model::new();
    let mut out = Vec::with_capacity(len.min(1 << 20));
    let mut dec = Decoder::new(payload);
    for _ in 0..len {
        let mut c = 1u32;
        while c < 256 {
            let bit = dec.bit(m.pr << 4);
            m.update(bit);
            c = c << 1 | bit;
        }
        out.push(c as u8);
        if dec.overrun > 4 {
            return Err(CodecError::Truncated);
        }
    }
    if crc32(&out) != crc {
        return Err(CodecError::ChecksumMismatch);
    }
    Ok(out)
}
