//! WASM decoder for the flopdy codec. Built for size (`opt-level = "z"`).
//!
//! Memory protocol: the host calls `alloc(len)`, copies the compressed bytes
//! in, calls `decode(ptr, len, &out_len)`, reads `out_len` bytes from the
//! returned pointer, then frees both buffers with `dealloc`. A null result
//! means a codec error and `out_len` holds its code (1 bad magic,
//! 2 truncated, 3 too large, 4 checksum).

use flopdy_codec::CodecError;

/// Safe core of the exports; host tests call this directly.
pub fn decode_slice(data: &[u8]) -> Result<Vec<u8>, CodecError> {
    flopdy_codec::decode(data)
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
    match decode_slice(input) {
        Ok(v) => {
            *out_len = v.len();
            Box::into_raw(v.into_boxed_slice()) as *mut u8
        }
        Err(e) => {
            *out_len = e.code();
            std::ptr::null_mut()
        }
    }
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
}
