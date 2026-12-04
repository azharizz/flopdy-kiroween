//! Golden bytes: the `FCM1` output must not change when the arithmetic coder
//! is factored out (self-opening-disk task 1.2).

use flopdy_codec::{decode, encode};

fn fnv(data: &[u8]) -> u64 {
    data.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}

fn repeated(n: usize) -> Vec<u8> {
    let unit = b"Plants use sunlight, water and carbon dioxide to make food.\n";
    unit.iter().cycle().take(n).copied().collect()
}

#[test]
fn golden_empty_and_short() {
    assert_eq!(hex(&encode(b"")), GOLDEN_EMPTY);
    assert_eq!(hex(&encode(b"Flopdy reads.")), GOLDEN_SHORT);
}

#[test]
fn golden_repeated_2k() {
    let e = encode(&repeated(2048));
    assert_eq!((e.len(), fnv(&e)), GOLDEN_2K);
    assert_eq!(decode(&e).unwrap(), repeated(2048));
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

const GOLDEN_EMPTY: &str = "46434d31000000000000000000";
const GOLDEN_SHORT: &str = "46434d310dc559792a85ef6745274b211d71c82183032db474";
const GOLDEN_2K: (usize, u64) = (124, 18443759515529982319);
