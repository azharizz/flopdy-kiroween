//! Codec properties 1 to 3 (baseline-pipeline design.md).

use flopdy_codec::{decode, encode, CodecError};
use proptest::prelude::*;

fn sample_text(n: usize) -> Vec<u8> {
    let mut s = String::new();
    let mut i = 0;
    while s.len() < n {
        s.push_str(&format!(
            "<p>Plants use sunlight, water and carbon dioxide to make food. Question {i}: why are leaves green?</p>\n"
        ));
        i += 1;
    }
    s.truncate(n);
    s.into_bytes()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    // Feature: baseline-pipeline, Property 1: Codec round trip
    #[test]
    fn round_trip(b in prop::collection::vec(any::<u8>(), 0..3000)) {
        prop_assert_eq!(decode(&encode(&b)).unwrap(), b);
    }

    // Feature: baseline-pipeline, Property 1: Codec round trip (skewed bytes)
    #[test]
    fn round_trip_text_like(b in prop::collection::vec(prop::sample::select(b"ab cde\n.".to_vec()), 0..4000)) {
        prop_assert_eq!(decode(&encode(&b)).unwrap(), b);
    }

    // Feature: baseline-pipeline, Property 2: Codec encode is deterministic
    #[test]
    fn deterministic(b in prop::collection::vec(any::<u8>(), 0..2000)) {
        prop_assert_eq!(encode(&b), encode(&b));
    }

    // Feature: baseline-pipeline, Property 3: Codec decode rejects bad input without panicking
    #[test]
    fn garbage_never_panics(d in prop::collection::vec(any::<u8>(), 0..300)) {
        let _ = decode(&d);
        let mut with_magic = b"FCM1".to_vec();
        with_magic.extend_from_slice(&d);
        let _ = decode(&with_magic);
    }

    // Feature: baseline-pipeline, Property 3: every strict prefix is an error
    #[test]
    fn prefixes_are_errors(b in prop::collection::vec(any::<u8>(), 1..600), cut in 0usize..1000) {
        let e = encode(&b);
        let cut = cut % e.len(); // strict prefix: 0..len-1
        prop_assert!(decode(&e[..cut]).is_err());
    }
}

#[test]
fn empty_round_trip() {
    assert_eq!(decode(&encode(&[])).unwrap(), Vec::<u8>::new());
}

#[test]
fn one_mib_round_trip_and_shrinks_text() {
    let b = sample_text(1 << 20);
    let e = encode(&b);
    assert_eq!(decode(&e).unwrap(), b);
    assert!(e.len() * 10 < b.len(), "{} -> {}", b.len(), e.len());
}

#[test]
fn errors_are_typed() {
    assert_eq!(decode(b"nope....").unwrap_err(), CodecError::BadMagic);
    assert_eq!(decode(b"FC").unwrap_err(), CodecError::Truncated);
    let mut huge = b"FCM1".to_vec();
    huge.extend_from_slice(&[0xff, 0xff, 0xff, 0xff, 0x0f]);
    huge.extend_from_slice(&[0; 8]);
    assert_eq!(decode(&huge).unwrap_err(), CodecError::LengthTooLarge);
    let mut e = encode(b"hello hello hello world");
    let last = e.len() - 1;
    e[last] ^= 0x55;
    assert_eq!(decode(&e).unwrap_err(), CodecError::ChecksumMismatch);
}
