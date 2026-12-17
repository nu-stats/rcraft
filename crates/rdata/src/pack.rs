//! Writes a `.zip` (P8.5.5c): the browser edition saves a project as one
//! file, because a browser cannot write a folder. Each file is deflated (or
//! stored, when that is smaller); the names are UTF-8; the time is the
//! zip's earliest, so the same project makes the same bytes. The reader is
//! [`crate::unpack`]: what is written here opens there.

use std::io::Write;

use flate2::write::DeflateEncoder;
use flate2::{Compression, Crc};

/// Most files and bytes written (the zip's own plain-format limits).
const MAX_FILES: usize = 65_000;
const MAX_BYTES: usize = 4_000_000_000;

/// Zip's earliest date (1980-01-01) and midnight.
const DOS_DATE: u16 = 0x0021;
const DOS_TIME: u16 = 0;

struct Entry {
    name: Vec<u8>,
    crc: u32,
    method: u16,
    packed: usize,
    size: usize,
    offset: usize,
}

fn le16(out: &mut Vec<u8>, n: u16) {
    out.extend_from_slice(&n.to_le_bytes());
}

fn le32(out: &mut Vec<u8>, n: u32) {
    out.extend_from_slice(&n.to_le_bytes());
}

/// The zip of `files` (a name with `/` for folders, and the bytes).
pub fn zip(files: &[(&str, &[u8])]) -> Result<Vec<u8>, String> {
    if files.len() > MAX_FILES {
        return Err(format!("{} files are too many for a zip", files.len()));
    }
    let mut out: Vec<u8> = Vec::new();
    let mut entries = Vec::new();
    for (name, bytes) in files {
        let mut crc = Crc::new();
        crc.update(bytes);
        let mut z = DeflateEncoder::new(Vec::new(), Compression::default());
        z.write_all(bytes).map_err(|e| e.to_string())?;
        let deflated = z.finish().map_err(|e| e.to_string())?;
        let (method, data): (u16, &[u8]) = if deflated.len() < bytes.len() {
            (8, &deflated)
        } else {
            (0, bytes)
        };
        let offset = out.len();
        let name_bytes = name.as_bytes().to_vec();
        let too_big =
            |n: usize| u32::try_from(n).map_err(|_| "a file is too large for a zip".to_string());
        le32(&mut out, 0x0403_4b50);
        le16(&mut out, 20);
        le16(&mut out, 0x0800); // names are UTF-8
        le16(&mut out, method);
        le16(&mut out, DOS_TIME);
        le16(&mut out, DOS_DATE);
        le32(&mut out, crc.sum());
        le32(&mut out, too_big(data.len())?);
        le32(&mut out, too_big(bytes.len())?);
        le16(
            &mut out,
            u16::try_from(name_bytes.len()).map_err(|_| "a file name is too long")?,
        );
        le16(&mut out, 0);
        out.extend_from_slice(&name_bytes);
        out.extend_from_slice(data);
        if out.len() > MAX_BYTES {
            return Err("the zip would be over 4 GB".into());
        }
        entries.push(Entry {
            name: name_bytes,
            crc: crc.sum(),
            method,
            packed: data.len(),
            size: bytes.len(),
            offset,
        });
    }
    let directory = out.len();
    for e in &entries {
        let to32 = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
        le32(&mut out, 0x0201_4b50);
        le16(&mut out, 20);
        le16(&mut out, 20);
        le16(&mut out, 0x0800);
        le16(&mut out, e.method);
        le16(&mut out, DOS_TIME);
        le16(&mut out, DOS_DATE);
        le32(&mut out, e.crc);
        le32(&mut out, to32(e.packed));
        le32(&mut out, to32(e.size));
        le16(&mut out, u16::try_from(e.name.len()).unwrap_or(u16::MAX));
        le16(&mut out, 0);
        le16(&mut out, 0);
        le16(&mut out, 0);
        le16(&mut out, 0);
        le32(&mut out, 0);
        le32(&mut out, to32(e.offset));
        out.extend_from_slice(&e.name);
    }
    let size = out.len() - directory;
    le32(&mut out, 0x0605_4b50);
    le16(&mut out, 0);
    le16(&mut out, 0);
    let count = u16::try_from(entries.len()).unwrap_or(u16::MAX);
    le16(&mut out, count);
    le16(&mut out, count);
    le32(
        &mut out,
        u32::try_from(size).map_err(|_| "the zip is too large")?,
    );
    le32(
        &mut out,
        u32::try_from(directory).map_err(|_| "the zip is too large")?,
    );
    le16(&mut out, 0);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::unpack::open_folder;

    #[test]
    fn what_is_written_opens_with_the_same_names_and_bytes() {
        let big = "a line of text\n".repeat(400);
        let random: Vec<u8> = (0..300u32).map(|i| (i * 7919 % 251) as u8).collect();
        let files: Vec<(&str, &[u8])> = vec![
            ("wages.rcraft", b"RCraft project 1\nname\twages\n"),
            ("script.R", big.as_bytes()),
            ("workspace.RData", &random),
            ("é notes/plan.md", b""),
        ];
        let zipped = zip(&files).unwrap();
        let back = open_folder(&zipped, "wages.zip", 10_000_000)
            .unwrap()
            .unwrap();
        assert_eq!(back.len(), 4);
        for (name, bytes) in &files {
            let found = back.iter().find(|f| f.name == *name).unwrap();
            assert_eq!(&found.bytes[..], *bytes, "{name}");
        }
        // the text is deflated, the noise may not be
        assert!(zipped.len() < big.len());
    }

    #[test]
    fn the_same_files_make_the_same_zip() {
        let files: Vec<(&str, &[u8])> = vec![("a.txt", b"hello hello hello hello")];
        assert_eq!(zip(&files).unwrap(), zip(&files).unwrap());
    }

    #[test]
    fn no_files_is_an_empty_but_valid_zip() {
        let z = zip(&[]).unwrap();
        assert_eq!(z.len(), 22);
    }
}
