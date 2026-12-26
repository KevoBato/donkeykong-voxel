//! Finds and reads the player's own `dkong.zip`. Files are told apart by
//! their contents (CRC-32), so it doesn't matter what they are called.
use std::path::{Path, PathBuf};

pub const ZIP: &str = "dkong.zip";
pub const SIZE: usize = 0x8300;
/// Where in `Roms` the game's tables are, its sounds, and its pictures.
pub const PROGRAM: std::ops::Range<usize> = 0..0x4000;
pub const SOUND: std::ops::Range<usize> = 0x4000..0x5000;
pub const ART: std::ops::Range<usize> = 0x5000..SIZE;

/// The MAME set, US set 1, in this order: the program, the sounds, the pictures and the colours. Name, CRC, size.
const CHIPS: [(&str, u32, usize); 15] = [
    ("c_5et_g.bin", 0xba70b88b, 0x1000),
    ("c_5ct_g.bin", 0x5ec461ec, 0x1000),
    ("c_5bt_g.bin", 0x1c97d324, 0x1000),
    ("c_5at_g.bin", 0xb9005ac0, 0x1000),
    ("s_3i_b.bin", 0x45a4ed06, 0x800),
    ("s_3j_b.bin", 0x4743fe92, 0x800),
    ("v_5h_b.bin", 0x12c8c95d, 0x800),
    ("v_3pt.bin", 0x15e9c5e9, 0x800),
    ("l_4m_b.bin", 0x59f8054d, 0x800),
    ("l_4n_b.bin", 0x672e4714, 0x800),
    ("l_4r_b.bin", 0xfeaa59ee, 0x800),
    ("l_4s_b.bin", 0x20f2ef7e, 0x800),
    ("c-2k.bpr", 0xe273ede5, 0x100),
    ("c-2j.bpr", 0xd6412358, 0x100),
    ("v-5e.bpr", 0xb869b8f5, 0x100),
];

/// The set's files, one after another.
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
        Err(format!("This zip lacks {which}. The MAME set \"dkong\" (US set 1) is needed."))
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
            eprintln!("donkeykong: could not make {}: {e}", folder.display());
        }
        folder
    }
    #[cfg(not(target_os = "linux"))]
    home()
}

/// The first good `dkong.zip` in the working folder, the program's or one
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
        assert!(Roms::from_zip(&empty).err().unwrap().contains("15 of its 15"));
        let mut lying = empty;
        lying[10] = 3;
        assert!(Roms::from_zip(&lying).is_err());
    }
}
