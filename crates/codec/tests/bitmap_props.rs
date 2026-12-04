//! Bitmap_Stream properties (self-opening-disk design.md, Property 7).

use flopdy_codec::bitmap::{decode, decode_to_bmp_table, encode, to_bmp, Bitmap};
use proptest::prelude::*;

fn arb_bitmap() -> impl Strategy<Value = Bitmap> {
    (1usize..=24, 1usize..=24).prop_flat_map(|(w, h)| {
        prop::collection::vec(0u8..=1, w * h).prop_map(move |px| Bitmap { w, h, px })
    })
}

fn drawn(w: usize, h: usize) -> Bitmap {
    let mut px = vec![0u8; w * h];
    for y in 0..h {
        for x in 0..w {
            px[y * w + x] = u8::from((x + y) % 7 < 2 || x == 3);
        }
    }
    Bitmap { w, h, px }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    // Feature: self-opening-disk, Property 7: Bitmap_Stream round trip and rejection
    #[test]
    fn bitmap_round_trip(l in prop::collection::vec(arb_bitmap(), 0..6)) {
        let e = encode(&l);
        prop_assert_eq!(&decode(&e).unwrap(), &l);
        prop_assert_eq!(encode(&l), e);
    }

    // Feature: self-opening-disk, Property 7: Bitmap_Stream round trip and rejection
    #[test]
    fn bitmap_prefixes_never_panic(l in prop::collection::vec(arb_bitmap(), 1..4)) {
        let e = encode(&l);
        for n in 0..e.len() {
            let _ = decode(&e[..n]);
        }
    }

    // Feature: self-opening-disk, Property 7: Bitmap_Stream round trip and rejection
    #[test]
    fn bitmap_garbage_never_panics(b in prop::collection::vec(any::<u8>(), 0..200)) {
        let _ = decode(&b);
        let _ = decode_to_bmp_table(&b);
    }

    // Feature: self-opening-disk, Property 7: Bitmap_Stream round trip and rejection
    #[test]
    fn bitmap_bmp_layout(b in arb_bitmap()) {
        let f = to_bmp(&b);
        let row = b.w.div_ceil(32) * 4;
        prop_assert_eq!(f.len(), 62 + b.h * row);
        for y in 0..b.h {
            for x in 0..b.w {
                let byte = f[62 + (b.h - 1 - y) * row + x / 8];
                prop_assert_eq!((byte >> (7 - x % 8)) & 1, b.px[y * b.w + x]);
            }
        }
    }
}

#[test]
fn bitmap_empty_list_and_size_limits() {
    assert_eq!(decode(&encode(&[])).unwrap(), vec![]);
    // 1 picture, width 5000: over the side limit, rejected before any allocation
    assert!(decode(&[1, 0x88, 0x27, 1, 0, 0, 0, 0, 0]).is_err());
    // 17 pictures of 4096 x 4096 declare more than 2^28 pixels in total
    let mut d = vec![17u8];
    for _ in 0..17 {
        d.extend_from_slice(&[0x80, 0x20, 0x80, 0x20]); // 4096 x 4096
    }
    d.extend_from_slice(&[0; 8]);
    assert!(decode(&d).is_err());
}

#[test]
fn bitmap_table_offsets() {
    let l = vec![drawn(10, 5), drawn(33, 4)];
    let t = decode_to_bmp_table(&encode(&l)).unwrap();
    assert_eq!(u32::from_le_bytes(t[0..4].try_into().unwrap()), 2);
    let off = |i: usize| u32::from_le_bytes(t[4 + 4 * i..8 + 4 * i].try_into().unwrap()) as usize;
    assert_eq!(off(2), t.len());
    assert_eq!(&t[off(0)..off(1)], &to_bmp(&l[0])[..]);
    assert_eq!(&t[off(1)..off(2)], &to_bmp(&l[1])[..]);
}

#[test]
fn bitmap_repeated_shape_costs_less() {
    let one = encode(&[drawn(30, 20)]).len();
    let two = encode(&[drawn(30, 20), drawn(30, 20)]).len();
    assert!(two - one < one / 2, "first {one}, both {two}");
}
