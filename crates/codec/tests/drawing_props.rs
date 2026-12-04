//! Drawing stream properties (pictures design.md, "Drawing coder").

use flopdy_codec::drawing::{decode, encode, to_bmp, Drawing, DrawingDecoder};
use proptest::prelude::*;

fn arb_drawing() -> impl Strategy<Value = Drawing> {
    (1usize..=20, 1usize..=20, 2usize..=16).prop_flat_map(|(w, h, k)| {
        (prop::collection::vec(0u8..k as u8, w * h), prop::collection::vec(any::<[u8; 3]>(), k))
            .prop_map(move |(px, palette)| Drawing { w, h, palette, px })
    })
}

fn shape(w: usize, h: usize) -> Drawing {
    let mut px = vec![0u8; w * h];
    for y in 0..h {
        for x in 0..w {
            px[y * w + x] = if (x + y) % 9 < 2 { 1 } else if x == 5 || y == 7 { 2 } else { 0 };
        }
    }
    Drawing { w, h, palette: vec![[255, 255, 255], [0, 0, 0], [200, 30, 30]], px }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(12))]

    // Feature: pictures, Property 1: Drawing stream round trip and rejection
    #[test]
    fn drawing_round_trip(l in prop::collection::vec(arb_drawing(), 0..5)) {
        let e = encode(&l);
        prop_assert_eq!(&decode(&e).unwrap(), &l);
        prop_assert_eq!(encode(&l), e);
    }

    // Feature: pictures, Property 1: Drawing stream round trip and rejection
    #[test]
    fn drawing_prefixes_and_garbage_never_panic(l in prop::collection::vec(arb_drawing(), 1..3), junk in prop::collection::vec(any::<u8>(), 0..64)) {
        let e = encode(&l);
        for n in 0..e.len() {
            let _ = decode(&e[..n]);
        }
        let _ = decode(&junk);
    }
}

#[test]
fn drawing_empty_list_and_chunked_decoder() {
    assert_eq!(decode(&encode(&[])).unwrap(), vec![]);
    let l = vec![shape(40, 30), shape(17, 9)];
    let e = encode(&l);
    let mut d = DrawingDecoder::new(&e).unwrap();
    assert_eq!(d.len(), 2);
    assert_eq!(d.next_drawing().unwrap().as_ref(), Some(&l[0]));
    assert_eq!(d.next_drawing().unwrap().as_ref(), Some(&l[1]));
    assert_eq!(d.next_drawing().unwrap(), None);
}

#[test]
fn drawing_damage_is_an_error() {
    let e = encode(&[shape(60, 40)]);
    assert!(decode(&e[..e.len() - 8]).is_err());
    assert!(decode(&[1, 0, 5, 2]).is_err()); // width 0
    assert!(decode(&[1, 5, 5, 1, 0, 0, 0]).is_err()); // one colour
}

#[test]
fn drawing_bmp_has_the_right_length_and_pixels() {
    let d = shape(5, 3);
    let b = to_bmp(&d);
    let row = 4; // 5 pixels x 4 bits = 3 bytes, padded to 4
    assert_eq!(b.len(), 118 + row * 3);
    assert_eq!(&b[..2], b"BM");
    // last row of the picture is stored first
    let first = &b[118..118 + 3];
    let want: Vec<u8> = (0..5).map(|x| d.px[2 * 5 + x]).collect();
    assert_eq!(first[0], want[0] << 4 | want[1]);
    assert_eq!(first[2], want[4] << 4);
}
