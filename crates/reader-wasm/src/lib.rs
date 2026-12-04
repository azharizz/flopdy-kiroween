//! WASM decoder for the flopdy codec. Built for size (`opt-level = "z"`).
//!
//! Memory protocol: the host calls `alloc(len)`, copies the compressed bytes
//! in, calls `decode(ptr, len, &out_len)`, reads `out_len` bytes from the
//! returned pointer, then frees both buffers with `dealloc`. A null result
//! means a codec error and `out_len` holds its code (1 bad magic,
//! 2 truncated, 3 too large, 4 checksum, 5 bad bitmap stream).
//!
//! `decode` returns the text of a Codec stream. `decode_bitmaps` returns, for a
//! Bitmap_Stream, `u32 LE n`, `n + 1` offsets (`u32 LE`) and then `n` 1-bit BMP
//! files (see `flopdy_codec::bitmap::decode_to_bmp_table`).

use flopdy_codec::CodecError;

/// Safe core of the exports; host tests call this directly.
pub fn decode_slice(data: &[u8]) -> Result<Vec<u8>, CodecError> {
    flopdy_codec::decode(data)
}

/// Safe core of `decode_bitmaps`.
pub fn decode_bitmaps_slice(data: &[u8]) -> Result<Vec<u8>, CodecError> {
    flopdy_codec::bitmap::decode_to_bmp_table(data)
}

fn give(r: Result<Vec<u8>, CodecError>, out_len: *mut usize) -> *mut u8 {
    match r {
        Ok(v) => {
            // SAFETY: the callers' contract: `out_len` is writable.
            unsafe { *out_len = v.len() };
            Box::into_raw(v.into_boxed_slice()) as *mut u8
        }
        Err(e) => {
            unsafe { *out_len = e.code() };
            std::ptr::null_mut()
        }
    }
}

#[no_mangle]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    Box::into_raw(vec![0u8; len].into_boxed_slice()) as *mut u8
}

/// # Safety
/// `ptr` and `len` must come from `alloc` or `decode` and be freed once.
#[no_mangle]
pub unsafe extern "C" fn dealloc(ptr: *mut u8, len: usize) {
    if !ptr.is_null() {
        drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)));
    }
}

/// # Safety
/// `ptr` must point to `len` readable bytes and `out_len` to a writable `usize`.
#[no_mangle]
pub unsafe extern "C" fn decode(ptr: *const u8, len: usize, out_len: *mut usize) -> *mut u8 {
    let input = if len == 0 { &[][..] } else { std::slice::from_raw_parts(ptr, len) };
    give(decode_slice(input), out_len)
}

/// # Safety
/// `ptr` must point to `len` readable bytes and `out_len` to a writable `usize`.
#[no_mangle]
pub unsafe extern "C" fn decode_bitmaps(ptr: *const u8, len: usize, out_len: *mut usize) -> *mut u8 {
    let input = if len == 0 { &[][..] } else { std::slice::from_raw_parts(ptr, len) };
    give(decode_bitmaps_slice(input), out_len)
}

// ---------- incremental decoders (Iteration 3) ----------
//
// One stream per WASM instance: the page makes a new instance for each stream and drops it
// when the stream is done, so its memory is returned. The input bytes must stay allocated
// (not `dealloc`ed) until the last `*_next` call.

use flopdy_codec::bitmap::BitmapDecoder;
use flopdy_codec::drawing::DrawingDecoder;

static mut BITMAPS: Option<BitmapDecoder<'static>> = None;
static mut DRAWINGS: Option<DrawingDecoder<'static>> = None;

/// Gives one BMP file, or null: `*out_len == 0` at the end of the stream, else the error code.
fn give_item(r: Result<Option<Vec<u8>>, CodecError>, out_len: *mut usize) -> *mut u8 {
    match r {
        Ok(Some(v)) => give(Ok(v), out_len),
        Ok(None) => {
            unsafe { *out_len = 0 };
            std::ptr::null_mut()
        }
        Err(e) => give(Err(e), out_len),
    }
}

/// Starts a version 2 Bitmap_Stream (`3b`) at `ptr`. Returns the number of pictures, or minus the error code.
///
/// # Safety
/// `ptr` must point to `len` readable bytes that stay allocated until the stream is done.
#[no_mangle]
pub unsafe extern "C" fn bitmaps_begin(ptr: *const u8, len: usize) -> i32 {
    let input: &'static [u8] = if len == 0 { &[] } else { std::slice::from_raw_parts(ptr, len) };
    match BitmapDecoder::new_v2(input) {
        Ok(d) => {
            let n = d.len() as i32;
            *std::ptr::addr_of_mut!(BITMAPS) = Some(d);
            n
        }
        Err(e) => -(e.code() as i32),
    }
}

/// The next picture as a 1-bit BMP file (free it with `dealloc`).
///
/// # Safety
/// `out_len` must point to a writable `usize`.
#[no_mangle]
pub unsafe extern "C" fn bitmaps_next(out_len: *mut usize) -> *mut u8 {
    let d = &mut *std::ptr::addr_of_mut!(BITMAPS);
    give_item(
        match d.as_mut() {
            Some(d) => d.next_bitmap().map(|o| o.map(|b| flopdy_codec::bitmap::to_bmp(&b))),
            None => Ok(None),
        },
        out_len,
    )
}

/// Starts the Drawing stream at `ptr`. Returns the number of Drawings, or minus the error code.
///
/// # Safety
/// `ptr` must point to `len` readable bytes that stay allocated until the stream is done.
#[no_mangle]
pub unsafe extern "C" fn drawings_begin(ptr: *const u8, len: usize) -> i32 {
    let input: &'static [u8] = if len == 0 { &[] } else { std::slice::from_raw_parts(ptr, len) };
    match DrawingDecoder::new(input) {
        Ok(d) => {
            let n = d.len() as i32;
            *std::ptr::addr_of_mut!(DRAWINGS) = Some(d);
            n
        }
        Err(e) => -(e.code() as i32),
    }
}

/// The next Drawing as a 4-bit BMP file (free it with `dealloc`).
///
/// # Safety
/// `out_len` must point to a writable `usize`.
#[no_mangle]
pub unsafe extern "C" fn drawings_next(out_len: *mut usize) -> *mut u8 {
    let d = &mut *std::ptr::addr_of_mut!(DRAWINGS);
    give_item(
        match d.as_mut() {
            Some(d) => d.next_drawing().map(|o| o.map(|b| flopdy_codec::drawing::to_bmp(&b))),
            None => Ok(None),
        },
        out_len,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_data_round_trips() {
        for text in [&b""[..], b"hello hello hello", &[7u8; 5000]] {
            let enc = flopdy_codec::encode(text);
            assert_eq!(decode_slice(&enc).unwrap(), text);
        }
    }

    #[test]
    fn garbage_and_prefixes_are_errors() {
        assert!(decode_slice(b"garbage!").is_err());
        assert!(decode_slice(&[]).is_err());
        let enc = flopdy_codec::encode(b"some text to cut short");
        for n in 0..enc.len() {
            assert!(decode_slice(&enc[..n]).is_err());
        }
    }

    #[test]
    fn exports_round_trip_and_report_codes() {
        let enc = flopdy_codec::encode(b"through the C interface");
        unsafe {
            let p = alloc(enc.len());
            std::ptr::copy_nonoverlapping(enc.as_ptr(), p, enc.len());
            let mut n = 0usize;
            let out = decode(p, enc.len(), &mut n);
            assert!(!out.is_null());
            assert_eq!(std::slice::from_raw_parts(out, n), b"through the C interface");
            dealloc(out, n);
            dealloc(p, enc.len());

            let bad = alloc(4);
            let r = decode(bad, 4, &mut n);
            assert!(r.is_null());
            assert!((1..=4).contains(&n));
            dealloc(bad, 4);
        }
    }

    fn bitmaps() -> Vec<flopdy_codec::bitmap::Bitmap> {
        use flopdy_codec::bitmap::Bitmap;
        let mk = |w: usize, h: usize| Bitmap { w, h, px: (0..w * h).map(|i| (i % 5 == 0 || i % 7 == 1) as u8).collect() };
        vec![mk(12, 9), mk(33, 4), mk(1, 1)]
    }

    #[test]
    fn bitmaps_valid_data_gives_a_bmp_table() {
        let list = bitmaps();
        let t = decode_bitmaps_slice(&flopdy_codec::bitmap::encode(&list)).unwrap();
        assert_eq!(u32::from_le_bytes(t[0..4].try_into().unwrap()), 3);
        let off = |i: usize| u32::from_le_bytes(t[4 + 4 * i..8 + 4 * i].try_into().unwrap()) as usize;
        assert_eq!(off(3), t.len());
        for (i, b) in list.iter().enumerate() {
            assert_eq!(&t[off(i)..off(i + 1)], &flopdy_codec::bitmap::to_bmp(b)[..]);
        }
        assert_eq!(decode_bitmaps_slice(&flopdy_codec::bitmap::encode(&[])).unwrap(), 0u32.to_le_bytes().iter().chain(&8u32.to_le_bytes()).copied().collect::<Vec<u8>>());
    }

    #[test]
    fn bitmaps_garbage_and_prefixes_are_errors() {
        assert!(decode_bitmaps_slice(&[]).is_err());
        assert!(decode_bitmaps_slice(&[0xff; 12]).is_err());
        let enc = flopdy_codec::bitmap::encode(&bitmaps());
        for n in 0..enc.len() {
            let _ = decode_bitmaps_slice(&enc[..n]); // never panics
        }
        assert!(decode_bitmaps_slice(&enc[..enc.len() - 6]).is_err());
    }

    #[test]
    fn bitmaps_export_round_trips_and_reports_code_5() {
        let enc = flopdy_codec::bitmap::encode(&bitmaps());
        unsafe {
            let p = alloc(enc.len());
            std::ptr::copy_nonoverlapping(enc.as_ptr(), p, enc.len());
            let mut n = 0usize;
            let out = decode_bitmaps(p, enc.len(), &mut n);
            assert!(!out.is_null());
            assert_eq!(std::slice::from_raw_parts(out, n), &decode_bitmaps_slice(&enc).unwrap()[..]);
            dealloc(out, n);
            dealloc(p, enc.len());

            let bad = alloc(3);
            std::ptr::copy_nonoverlapping([1u8, 0xff, 0xff].as_ptr(), bad, 3);
            let r = decode_bitmaps(bad, 3, &mut n);
            assert!(r.is_null());
            assert_eq!(n, 5);
            dealloc(bad, 3);
        }
    }

    #[test]
    fn streams_give_one_bmp_at_a_time_then_null() {
        use flopdy_codec::drawing::Drawing;
        let ds = vec![
            Drawing { w: 7, h: 5, palette: vec![[255; 3], [0; 3]], px: (0..35).map(|i| (i % 3 == 0) as u8).collect() },
            Drawing { w: 3, h: 3, palette: vec![[255; 3], [9, 9, 9], [1, 2, 3]], px: vec![0, 1, 2, 2, 1, 0, 0, 0, 1] },
        ];
        let enc: &'static [u8] = Box::leak(flopdy_codec::drawing::encode(&ds).into_boxed_slice());
        let bm = bitmaps();
        let benc: &'static [u8] = Box::leak(flopdy_codec::bitmap::encode_v2(&bm).into_boxed_slice());
        unsafe {
            let mut n = 0usize;
            assert_eq!(drawings_begin(enc.as_ptr(), enc.len()), 2);
            for d in &ds {
                let p = drawings_next(&mut n);
                assert_eq!(std::slice::from_raw_parts(p, n), &flopdy_codec::drawing::to_bmp(d)[..]);
                dealloc(p, n);
            }
            assert!(drawings_next(&mut n).is_null());
            assert_eq!(n, 0, "0 means the end, not an error");
            assert_eq!(drawings_begin([9u8, 0, 0].as_ptr(), 3), -5);

            assert_eq!(bitmaps_begin(benc.as_ptr(), benc.len()), 3);
            for b in &bm {
                let p = bitmaps_next(&mut n);
                assert_eq!(std::slice::from_raw_parts(p, n), &flopdy_codec::bitmap::to_bmp(b)[..]);
                dealloc(p, n);
            }
            assert!(bitmaps_next(&mut n).is_null());
            assert_eq!(n, 0);
        }
    }
}
