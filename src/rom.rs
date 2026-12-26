//! Finds and reads the player's own `galaga.zip`. Files are told apart by
//! their contents (CRC-32), so it doesn't matter what they are called.
use std::path::{Path, PathBuf};

pub const ZIP: &str = "galaga.zip";
pub const SIZE: usize = 0x4000 + 0x1000 + 0x1000 + 0x1000 + 0x2000 + 0x220 + 0x200;

/// The MAME set, Namco Rev. B, in the order the game wants: name, CRC, size.
const CHIPS: [(&str, u32, usize); 14] = [
    ("gg1_1b.3p", 0xab036c9f, 0x1000),
    ("gg1_2b.3m", 0xd9232240, 0x1000),
    ("gg1_3.2m", 0x753ce503, 0x1000),
    ("gg1_4b.2l", 0x499fcc76, 0x1000),
    ("gg1_5b.3f", 0xbb5caae3, 0x1000),
    ("gg1_7b.2c", 0xd016686b, 0x1000),
    ("gg1_9.4l", 0x58b2f47c, 0x1000),
    ("gg1_11.4d", 0xad447c80, 0x1000),
    ("gg1_10.4f", 0xdd6f1afc, 0x1000),
    ("prom-5.5n", 0x54603c6b, 0x20),
    ("prom-4.2n", 0x59b6edab, 0x100),
    ("prom-3.1c", 0x4a04bb6b, 0x100),
    ("prom-1.1d", 0x7a2815b4, 0x100),
    ("prom-2.5c", 0x77245b66, 0x100),
];

/// The set's files, one after another.
#[derive(Clone)]
pub struct Roms(pub Vec<u8>);

impl Roms {
    pub fn from_zip(zip: &[u8]) -> Result<Self, String> {
        let files = unzip(zip)?;
        let mut out = Vec::with_capacity(SIZE);
        let mut missing = Vec::new();
        for (name, crc, size) in CHIPS {
            match files.iter().find(|f| f.len() == size && crate::png::crc32(f) == crc) {
                Some(file) => out.extend_from_slice(file),
                None => missing.push(name),
            }
        }
        if missing.is_empty() {
            return Ok(Self(out));
        }
        let which = if missing.len() > 4 { format!("{} of its {} files", missing.len(), CHIPS.len()) } else { missing.join(", ") };
        Err(format!("This zip lacks {which}. The MAME set \"galaga\" (Namco rev. B) is needed."))
    }

    pub fn read(zip: &Path) -> Result<Self, String> {
        let bytes = std::fs::read(zip).map_err(|e| format!("Could not read {}: {e}", zip.display()))?;
        Self::from_zip(&bytes)
    }
}

/// Files of the sizes the set has; others are passed over.
fn unzip(zip: &[u8]) -> Result<Vec<Vec<u8>>, String> {
    const DAMAGED: &str = "The zip file is damaged.";
    let number = |at: usize, n: usize| -> Result<usize, String> {
        let bytes = zip.get(at..at + n).ok_or(DAMAGED)?;
        Ok(bytes.iter().rev().fold(0, |v, b| v << 8 | usize::from(*b)))
    };
    // The list of files is found from a record at the very end.
    let end = zip.windows(4).rposition(|w| w == b"PK\x05\x06").ok_or("This is not a zip file.")?;
    let (count, mut at) = (number(end + 10, 2)?, number(end + 16, 4)?);
    let mut files = Vec::new();
    for _ in 0..count {
        if number(at, 4)? != 0x0201_4B50 {
            return Err(DAMAGED.into());
        }
        let (method, packed, size) = (number(at + 10, 2)?, number(at + 20, 4)?, number(at + 24, 4)?);
        let local = number(at + 42, 4)?;
        at += 46 + number(at + 28, 2)? + number(at + 30, 2)? + number(at + 32, 2)?;
        if !CHIPS.iter().any(|c| c.2 == size) {
            continue;
        }
        let start = local + 30 + number(local + 26, 2)? + number(local + 28, 2)?;
        let data = zip.get(start..start + packed).ok_or(DAMAGED)?;
        match method {
            0 => files.push(data.to_vec()),
            8 => files.push(crate::png::inflate(data, size)?),
            _ => {}
        }
    }
    Ok(files)
}

/// The folder the program is in, where it keeps its files.
pub fn home() -> PathBuf {
    std::env::current_exe().ok().and_then(|e| Some(e.parent()?.to_path_buf())).unwrap_or_default()
}

/// The folder settings and scores are kept in.
pub fn data() -> PathBuf {
    #[cfg(target_os = "linux")]
    {
        let folder = crate::linux::data_dir();
        if let Err(e) = std::fs::create_dir_all(&folder) {
            eprintln!("galaga: could not make {}: {e}", folder.display());
        }
        folder
    }
    #[cfg(not(target_os = "linux"))]
    home()
}

/// The first good `galaga.zip` in the working folder, the program's or one
/// above it, or a `roms` folder in those. The error is what was wrong with
/// one, or None if there was none.
pub fn find() -> Result<Roms, Option<String>> {
    let mut folders: Vec<PathBuf> = std::env::current_dir().into_iter().collect();
    folders.extend(home().ancestors().map(Path::to_path_buf));
    #[cfg(target_os = "linux")]
    {
        folders.extend(crate::linux::appimage_dir());
        folders.push(crate::linux::data_dir());
        folders.extend(crate::linux::BATOCERA_ROMS.map(PathBuf::from));
    }
    let mut problem = None;
    for zip in folders.iter().flat_map(|f| [f.join(ZIP), f.join("roms").join(ZIP)]).filter(|z| z.is_file()) {
        match Roms::read(&zip) {
            Ok(roms) => return Ok(roms),
            Err(e) => problem = Some(e),
        }
    }
    Err(problem)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sizes_add_up() {
        assert_eq!(CHIPS.iter().map(|c| c.2).sum::<usize>(), SIZE);
    }

    #[test]
    fn bad_zips_are_refused() {
        assert!(Roms::from_zip(b"not a zip").is_err());
        let empty = [b"PK\x05\x06".as_slice(), &[0; 18]].concat();
        assert!(Roms::from_zip(&empty).err().unwrap().contains("14 of its 14"));
        let mut lying = empty;
        lying[10] = 3;
        assert!(Roms::from_zip(&lying).is_err());
    }
}
