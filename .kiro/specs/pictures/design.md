# Design Document

## Overview

`3b` and `3c` follow the chain of `2b` and `2c` (ingest Fine, Text_Stream, Codec text, Bitmap_Stream, one Container, Prefix_Search). Only the Figures differ.

```
Figure file --> img::figure_art --> Drawing (palette picture) --> Drawing stream (codec crate)
                               \--> AVIF (avifenc) --> split at final mdat --> header | picture data
all headers --> Header stream (Codec) 
Container mode 2: wasm | text | bits | drawings | headers | figure 0.. (len 0 = next Drawing)
```

## Detection (exact)

1. Flatten on white; shrink to 640 px longest side (Lanczos3; never enlarged).
2. Histogram of 4 bits per channel. Each bin's colour is the mean of its pixels (integer). Bins sorted by count descending, ties by colour value (r, g, b) ascending.
3. Distance = |dr| + |dg| + |db|. For each bin colour `c` in that order, with `d` the distance to the nearest palette colour (ties: lower index): `d <= 24`: flat. `d <= 60`: merged as a shade (not flat). Otherwise, if its bin holds at least 0.25% of the pixels and the palette has fewer than 16 colours, it becomes a new palette colour (flat). Else it is neither (not flat, no palette entry).
4. Drawing only if flat pixels are at least 88% of all pixels and the palette has at least 2 colours.
5. Each pixel maps to the palette colour with the least weighted distance: distance times 3 for colour 0 (paper, the most common colour), times 2 for the ink colours; ties to the lower index.
6. The Drawing is used only if `encode(&[drawing]).len()` is smaller than the Figure's AVIF.

## Drawing coder (`flopdy_codec::drawing`)

Stream: `varint n`; per Drawing `varint w, varint h, u8 k, k * 3 bytes RGB` (`1 <= w, h <= 4096`, `2 <= k <= 16`); then all pixels of all Drawings in one arithmetic-coded run (the coder of the text codec). Per pixel, node 0 codes "index equals West" (West = 0 at the left edge, paper above the first row); if not, the index is coded as a 4-bit binary tree (nodes 1 to 15). Each binary decision mixes 3 counters (contexts: W+N; W+N+NW+NE; W+WW+N+NN, each with the node) in a logistic mixer picked by the node. This is about one decision per pixel in flat areas, which keeps the time low. Integer math only, tables are never reset between Drawings. The decoder is incremental (`DrawingDecoder::next`) so the page can decode in chunks. `to_bmp` writes a 4-bit palette BMP.

The Bitmap_Stream decoder gets the same incremental form (`BitmapDecoder`); `decode` uses it, so the format is unchanged.

## AVIF and headers

`img::split_avif(&[u8]) -> (header_len)` walks the top-level boxes (size, type; size 1 = 64-bit size, size 0 = to end) and returns the end of the 8-byte (or 16-byte) header of the last `mdat`. A file without an `mdat` has all bytes as header. Header stream = for each AVIF in Figure order `varint header_len, header bytes`, then `flopdy_codec::encode`.

## Cache

`figure_art` caches one entry per Figure under settings id `art3-avif-s2-q32-iq-320`: byte 0 = 0 and the AVIF file, or byte 0 = 1 and the Drawing stream of one Drawing. The old `fig-q35-s4-320` entries stay for the baseline and `2x`.

## Container mode 2

Same as modes 0 and 1 (magic `0xF2`), with two more varints after `bits_len`: `drawings_len`, `headers_len`. Parts order: wasm, text, bits, drawings, headers, figures. A figure length of 0 means "the next Drawing"; an AVIF never has length 0. Mode 2 carries no PNGs. Modes 0 and 1 are written as before.

## Reader (`reader/open3.html`)

A copy of `open.html` with: mode 2 container parsing; one WASM instance per stream (module compiled once); text first, section list built at once; a background pump that decodes Formula bitmaps and Drawings in order, about 12 ms per slice, then `setTimeout`; AVIF Figures joined from header and Picture data when the Header stream is ready; pictures shown as `blob:` URLs for BMP and PNG, `data:` URLs for AVIF (Firefox does not show AVIF from a `blob:` URL on `file://`); a picture that is not ready yet shows a placeholder and is filled in when it is. WASM exports: `bitmaps_begin/bitmaps_next`, `drawings_begin/drawings_next` (one stream per instance, state in a static).

`flopdy read` on a mode 2 file decodes everything natively and writes a Browser-mode page with `open3.html` (Drawings as BMP, joined AVIF).

## Implementation notes

- `reader/reader.wasm` is rebuilt (42,901 bytes raw, was 32,097). `2b` pages must not change, so `2b` keeps embedding `reader/reader-it2.wasm`, a frozen copy of the Iteration 2 decoder (`Assets::reader_wasm`); `3b` embeds `reader/reader.wasm` (`Assets::reader3_wasm`). Both have `decode` and `decode_bitmaps`.
- The Prefix_Search of `3b`/`3c` builds the Drawing stream again for every probe (the model is 80 MB and is allocated each time). Measured in BENCHMARKS.
- A Figure with a mode 2 Container length of 0 is a Drawing, so an AVIF always keeps at least one byte of Picture data (`min(len - 1)` when a file has no `mdat`).
- `SectionStat.figure_bytes` of `3b`/`3c` counts AVIF Picture data only; Drawings have no stand-alone size in a shared stream. The Pack totals (`figures_bytes`, `drawings`, `header_bytes`) are exact.
- The page decodes Formula bitmaps, Drawings and AVIF joins as three chains of about 12 ms slices; a picture a Section needs before its turn shows a placeholder and is filled in when it arrives (the order is book order, not "what is on the screen").

## Decisions

| Choice | Why |
|---|---|
| New `open3.html`, `open.html` untouched | `2a`, `2b` outputs must not change |
| Drawing vs AVIF compared with a fresh model | the decision depends only on the picture, so the cache is stable; the shared model only does better |
| Palette stored raw, not coded | at most 49 bytes per Drawing, simple |
| BMP (4-bit) for Drawings in the page | no deflate needed; blobs are small enough |
| Pictures decoded in book order = id order | ids are assigned in first-use order |
| `3a` skipped | see requirements |
| Prefix_Search re-encodes the Drawing stream per probe | exact size; cost measured in BENCHMARKS |

## Testing

Round trips and rejection for the Drawing coder (property tests), detection examples (flat picture yes, noise no), `split_avif` and header stream round trip, container mode 2 round trip, pack test with a fake source, Node check of `open3.html` with the real wasm, one headless Chrome check of a 3b maths page.
