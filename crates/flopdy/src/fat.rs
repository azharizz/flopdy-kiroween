//! Fat_Writer: writes a real FAT12 1.44 MB floppy image with the `fatfs` crate
//! and reports the clusters it allocated.
//!
//! No clock is used (`fatfs` is built without `chrono`), so the same files
//! always give the same image bytes.

use std::io::{Cursor, Read, Write};

use fatfs::{format_volume, FatType, FileSystem, FormatVolumeOptions, FsOptions};

pub const CLUSTER: usize = 512;
pub const DATA_CLUSTERS: usize = 2847;
pub const IMAGE_BYTES: usize = 1_474_560;
pub const VOLUME_LABEL: &str = "FLOPDY";
/// Directory entries per 512-byte cluster (32 bytes each).
const ENTRIES_PER_CLUSTER: usize = CLUSTER / 32;
/// FAT directories cannot hold more than this many entries.
const MAX_DIR_ENTRIES: usize = 65_536;

/// Everything written to one Disk.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DiskFiles {
    /// Root files, uppercase 8.3 names, in write order.
    pub root: Vec<(String, Vec<u8>)>,
    /// Files of the Picture_Dir `I/`: decimal number as file name, ascending.
    pub pics: Vec<(u32, Vec<u8>)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiskStats {
    pub total_clusters: usize,
    pub used_clusters: usize,
}

#[derive(Debug, thiserror::Error)]
pub enum FatError {
    #[error("files need {needed} clusters, the disk has {limit}")]
    DiskFull { needed: usize, limit: usize },
    #[error("bad file name {0:?}: root names must be uppercase 8.3, picture names decimal numbers")]
    BadName(String),
    #[error("too many pictures: {0}")]
    TooManyEntries(usize),
    #[error("fat error: {0}")]
    Io(String),
}

impl From<std::io::Error> for FatError {
    fn from(e: std::io::Error) -> Self {
        FatError::Io(e.to_string())
    }
}

fn clusters_of(len: usize) -> usize {
    len.div_ceil(CLUSTER)
}

/// Clusters of the Picture_Dir for `n` pictures. `.` and `..` share the first
/// cluster with the pictures, 16 entries per cluster. `fatfs` is built without
/// its `alloc` feature on purpose: with it, every file also gets a long-name
/// entry, which halves the pictures per directory cluster.
pub fn dir_clusters(n_pics: usize) -> usize {
    if n_pics == 0 {
        0
    } else {
        (n_pics + 2).div_ceil(ENTRIES_PER_CLUSTER)
    }
}

/// Pure model of the clusters `fatfs` allocates for `files`.
pub fn clusters_needed(files: &DiskFiles) -> usize {
    files.root.iter().map(|(_, d)| clusters_of(d.len())).sum::<usize>()
        + files.pics.iter().map(|(_, d)| clusters_of(d.len())).sum::<usize>()
        + dir_clusters(files.pics.len())
}

fn valid_root_name(name: &str) -> bool {
    let (stem, ext) = match name.split_once('.') {
        Some((s, e)) => (s, e),
        None => (name, ""),
    };
    let ok = |p: &str, max: usize| {
        p.len() <= max && p.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
    };
    !stem.is_empty() && ok(stem, 8) && ok(ext, 3) && !ext.contains('.')
}

fn format_options() -> FormatVolumeOptions {
    let mut label = [b' '; 11];
    label[..VOLUME_LABEL.len()].copy_from_slice(VOLUME_LABEL.as_bytes());
    FormatVolumeOptions::new()
        .fat_type(FatType::Fat12)
        .bytes_per_sector(512)
        .bytes_per_cluster(512)
        .max_root_dir_entries(224)
        .fats(2)
        .media(0xF0)
        .sectors_per_track(18)
        .heads(2)
        .drive_num(0)
        .volume_id(0x464C_4F50) // "FLOP"
        .volume_label(label)
}

fn stats_of<IO: fatfs::ReadWriteSeek>(fs: &FileSystem<IO>) -> Result<DiskStats, FatError> {
    let s = fs.stats()?;
    Ok(DiskStats {
        total_clusters: s.total_clusters() as usize,
        used_clusters: (s.total_clusters() - s.free_clusters()) as usize,
    })
}

/// Writes the 1,474,560-byte image. Fails before writing if the files do not fit.
pub fn write_image(files: &DiskFiles) -> Result<(Vec<u8>, DiskStats), FatError> {
    for (name, _) in &files.root {
        if !valid_root_name(name) {
            return Err(FatError::BadName(name.clone()));
        }
    }
    if files.pics.len() > MAX_DIR_ENTRIES - 2 {
        return Err(FatError::TooManyEntries(files.pics.len()));
    }
    let needed = clusters_needed(files);
    if needed > DATA_CLUSTERS {
        return Err(FatError::DiskFull { needed, limit: DATA_CLUSTERS });
    }

    let mut cur = Cursor::new(vec![0u8; IMAGE_BYTES]);
    format_volume(&mut cur, format_options())?;
    let stats;
    {
        let fs = FileSystem::new(&mut cur, FsOptions::new())?;
        {
            let root = fs.root_dir();
            for (name, data) in &files.root {
                let mut f = root.create_file(name)?;
                f.truncate()?;
                f.write_all(data)?;
                f.flush()?;
            }
            if !files.pics.is_empty() {
                let dir = root.create_dir("I")?;
                for (n, data) in &files.pics {
                    let mut f = dir.create_file(&n.to_string())?;
                    f.truncate()?;
                    f.write_all(data)?;
                    f.flush()?;
                }
            }
        }
        stats = stats_of(&fs)?;
        fs.unmount()?;
    }
    Ok((cur.into_inner(), stats))
}

/// Statistics of an existing image (total and used data clusters).
#[allow(dead_code)]
pub fn image_stats(image: &[u8]) -> Result<DiskStats, FatError> {
    let mut cur = Cursor::new(image.to_vec());
    let fs = FileSystem::new(&mut cur, FsOptions::new())?;
    stats_of(&fs)
}

#[allow(dead_code)]
fn short_name<IO: fatfs::ReadWriteSeek>(e: &fatfs::DirEntry<'_, IO>) -> String {
    String::from_utf8_lossy(e.short_file_name_as_bytes()).into_owned()
}

/// Reads every file back (for tests and checks).
#[allow(dead_code)]
pub fn read_back(image: &[u8]) -> Result<DiskFiles, FatError> {
    let mut cur = Cursor::new(image.to_vec());
    let fs = FileSystem::new(&mut cur, FsOptions::new())?;
    let mut out = DiskFiles::default();
    for entry in fs.root_dir().iter() {
        let entry = entry?;
        let name = short_name(&entry);
        if entry.is_file() {
            let mut data = Vec::new();
            entry.to_file().read_to_end(&mut data)?;
            out.root.push((name, data));
        } else if entry.is_dir() && name != "." && name != ".." {
            if name != "I" {
                return Err(FatError::BadName(name));
            }
            for sub in entry.to_dir().iter() {
                let sub = sub?;
                let n = short_name(&sub);
                if n == "." || n == ".." {
                    continue;
                }
                let num: u32 = n.parse().map_err(|_| FatError::BadName(n.clone()))?;
                let mut data = Vec::new();
                sub.to_file().read_to_end(&mut data)?;
                out.pics.push((num, data));
            }
        }
    }
    out.pics.sort_by_key(|(n, _)| *n);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn bytes(n: usize, seed: u8) -> Vec<u8> {
        (0..n).map(|i| (i as u8).wrapping_mul(31).wrapping_add(seed)).collect()
    }

    #[test]
    fn empty_image_reports_2847_total_and_0_used() {
        let (img, st) = write_image(&DiskFiles::default()).unwrap();
        assert_eq!(img.len(), IMAGE_BYTES);
        assert_eq!(st, DiskStats { total_clusters: 2847, used_clusters: 0 });
        assert_eq!(image_stats(&img).unwrap(), st);
    }

    #[test]
    fn a_txt_plus_picture_uses_four_clusters() {
        let f = DiskFiles {
            root: vec![("A.TXT".into(), bytes(513, 1))],
            pics: vec![(0, vec![7])],
        };
        let (img, st) = write_image(&f).unwrap();
        assert_eq!(st.used_clusters, 4);
        assert_eq!(clusters_needed(&f), 4);
        assert_eq!(read_back(&img).unwrap(), f);
    }

    #[test]
    fn boot_sector_geometry_and_label() {
        let (img, _) = write_image(&DiskFiles::default()).unwrap();
        let u16at = |o: usize| u16::from_le_bytes([img[o], img[o + 1]]) as usize;
        assert_eq!(u16at(11), 512, "bytes per sector");
        assert_eq!(img[13], 1, "sectors per cluster");
        assert_eq!(img[16], 2, "FAT copies");
        assert_eq!(u16at(17), 224, "root entries");
        assert_eq!(u16at(19), 2880, "total sectors");
        assert_eq!(img[21], 0xF0, "media descriptor");
        assert_eq!(&img[43..54], b"FLOPDY     ", "volume label");
        assert_eq!(&img[54..61], b"FAT12  ", "file system type");
        assert_eq!(&img[510..512], &[0x55, 0xAA]);
    }

    #[test]
    fn root_holds_only_the_given_entries() {
        let f = DiskFiles {
            root: vec![("OPEN.HTM".into(), bytes(1000, 2))],
            pics: vec![(0, bytes(10, 3)), (1, bytes(600, 4))],
        };
        let (img, _) = write_image(&f).unwrap();
        let fs = FileSystem::new(Cursor::new(img), FsOptions::new()).unwrap();
        let names: Vec<String> = fs.root_dir().iter().map(|e| short_name(&e.unwrap())).collect();
        assert_eq!(names, vec!["OPEN.HTM", "I"]);
    }

    #[test]
    fn single_file_of_2848_clusters_fails_with_numbers() {
        let f = DiskFiles { root: vec![("BIG.BIN".into(), vec![0; 2848 * 512])], pics: vec![] };
        let e = write_image(&f).unwrap_err();
        assert!(matches!(e, FatError::DiskFull { needed: 2848, limit: 2847 }));
        assert_eq!(e.to_string(), "files need 2848 clusters, the disk has 2847");
        // exactly full is fine
        let f = DiskFiles { root: vec![("BIG.BIN".into(), vec![1; 2847 * 512])], pics: vec![] };
        let (img, st) = write_image(&f).unwrap();
        assert_eq!(st.used_clusters, 2847);
        assert_eq!(read_back(&img).unwrap(), f);
    }

    #[test]
    fn bad_names_are_rejected() {
        for n in ["open.htm", "TOOLONGNAME.TXT", "A.TOOL", "", "A B.TXT"] {
            let f = DiskFiles { root: vec![(n.into(), vec![1])], pics: vec![] };
            assert!(matches!(write_image(&f), Err(FatError::BadName(_))), "{n}");
        }
    }

    #[test]
    fn zero_byte_file_uses_no_cluster() {
        let f = DiskFiles { root: vec![("E.TXT".into(), vec![])], pics: vec![] };
        let (_, st) = write_image(&f).unwrap();
        assert_eq!(st.used_clusters, 0);
    }

    #[test]
    fn picture_dir_grows_one_cluster_per_16_entries() {
        for n in [1usize, 14, 15, 30, 31, 46, 47] {
            let f = DiskFiles { root: vec![], pics: (0..n as u32).map(|i| (i, vec![1u8])).collect() };
            let (_, st) = write_image(&f).unwrap();
            assert_eq!(st.used_clusters, clusters_needed(&f), "n={n}");
        }
    }

    fn files_strategy() -> impl Strategy<Value = DiskFiles> {
        (
            prop::collection::vec(0usize..4000, 0..4),
            prop::collection::vec(0usize..2000, 0..60),
            any::<u8>(),
        )
            .prop_map(|(root, pics, seed)| DiskFiles {
                root: root
                    .into_iter()
                    .enumerate()
                    .map(|(i, n)| (format!("F{i}.DAT"), bytes(n, seed.wrapping_add(i as u8))))
                    .collect(),
                pics: pics
                    .into_iter()
                    .enumerate()
                    .map(|(i, n)| (i as u32, bytes(n, seed.wrapping_add(100 + i as u8))))
                    .collect(),
            })
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(100))]

        // Feature: baseline-pipeline, Property 4: FAT image is deterministic and fixed size
        #[test]
        fn image_is_deterministic_and_fixed_size(f in files_strategy()) {
            let (a, _) = write_image(&f).unwrap();
            let (b, _) = write_image(&f).unwrap();
            prop_assert_eq!(a.len(), IMAGE_BYTES);
            prop_assert!(a == b);
        }

        // Feature: baseline-pipeline, Property 5: FAT write/read round trip
        #[test]
        fn write_read_round_trip(f in files_strategy()) {
            let (img, _) = write_image(&f).unwrap();
            prop_assert_eq!(read_back(&img).unwrap(), f);
        }

        // Feature: baseline-pipeline, Property 6: Cluster model matches fatfs
        #[test]
        fn model_matches_fatfs(f in files_strategy()) {
            let (img, st) = write_image(&f).unwrap();
            prop_assert_eq!(st.used_clusters, clusters_needed(&f));
            prop_assert_eq!(image_stats(&img).unwrap().used_clusters, st.used_clusters);
        }

        // Feature: baseline-pipeline, Property 6: oversize sets are rejected with numbers
        #[test]
        fn oversize_is_rejected(extra in 1usize..40) {
            let f = DiskFiles { root: vec![("B.BIN".into(), vec![0; (2847 + extra) * 512])], pics: vec![] };
            match write_image(&f) {
                Err(FatError::DiskFull { needed, limit }) => {
                    prop_assert_eq!(needed, 2847 + extra);
                    prop_assert_eq!(limit, 2847);
                }
                other => prop_assert!(false, "{:?}", other.map(|_| ())),
            }
        }
    }
}

