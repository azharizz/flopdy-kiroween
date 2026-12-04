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
}
