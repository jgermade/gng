//! Minimal ZIP reader: enough to open a ROM set (stored or deflated entries).

use crate::RomError;

pub struct Entry {
    pub name: String,
    pub data: Vec<u8>,
}

fn u16le(b: &[u8], at: usize) -> Option<usize> {
    Some(usize::from(u16::from_le_bytes(
        b.get(at..at + 2)?.try_into().ok()?,
    )))
}

fn u32le(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// Largest single file in the supported set; anything bigger is not ours.
const MAX_ENTRY: usize = 0x8_0000;

/// Reads the entries of `zip` for which `wanted` returns true.
pub fn read(zip: &[u8], wanted: impl Fn(&str) -> bool) -> Result<Vec<Entry>, RomError> {
    parse(zip, wanted).ok_or(RomError::BadZip)
}

fn parse(zip: &[u8], wanted: impl Fn(&str) -> bool) -> Option<Vec<Entry>> {
    // The end-of-central-directory record sits in the last 64 KiB + 22 bytes.
    let floor = zip.len().saturating_sub(0x1_0016);
    let end = (floor..=zip.len().checked_sub(22)?)
        .rev()
        .find(|&i| zip[i..].starts_with(b"PK\x05\x06"))?;
    let count = u16le(zip, end + 10)?;
    let mut at = u32le(zip, end + 16)? as usize;
    let mut out = Vec::new();
    for _ in 0..count {
        if !zip.get(at..)?.starts_with(b"PK\x01\x02") {
            return None;
        }
        let method = u16le(zip, at + 10)?;
        let packed = u32le(zip, at + 20)? as usize;
        let size = u32le(zip, at + 24)? as usize;
        let (name_len, extra, comment) = (
            u16le(zip, at + 28)?,
            u16le(zip, at + 30)?,
            u16le(zip, at + 32)?,
        );
        let local = u32le(zip, at + 42)? as usize;
        let name = String::from_utf8_lossy(zip.get(at + 46..at + 46 + name_len)?).into_owned();
        at += 46 + name_len + extra + comment;
        // Some tools nest the files in a folder; only the base name matters.
        let base = name
            .rsplit('/')
            .next()
            .unwrap_or(&name)
            .to_ascii_lowercase();
        if !wanted(&base) {
            continue;
        }
        if size > MAX_ENTRY {
            return None;
        }
        let start = local + 30 + u16le(zip, local + 26)? + u16le(zip, local + 28)?;
        let raw = zip.get(start..start.checked_add(packed)?)?;
        let data = match method {
            0 => raw.to_vec(),
            8 => miniz_oxide::inflate::decompress_to_vec_with_limit(raw, size).ok()?,
            _ => return None,
        };
        if data.len() != size {
            return None;
        }
        out.push(Entry { name: base, data });
    }
    Some(out)
}

pub fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, slot) in table.iter_mut().enumerate() {
        *slot = (0..8).fold(i as u32, |c, _| {
            if c & 1 == 1 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            }
        });
    }
    !data.iter().fold(!0u32, |c, &b| {
        table[((c ^ u32::from(b)) & 0xFF) as usize] ^ (c >> 8)
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Builds a ZIP with stored entries.
    pub fn make_zip(files: &[(&str, &[u8])]) -> Vec<u8> {
        let (mut body, mut dir) = (Vec::new(), Vec::new());
        for (name, data) in files {
            let offset = body.len() as u32;
            let sizes = [crc32(data), data.len() as u32, data.len() as u32];
            body.extend(b"PK\x03\x04\x14\0\0\0\0\0\0\0\0\0");
            dir.extend(b"PK\x01\x02\x14\0\x14\0\0\0\0\0\0\0\0\0");
            for v in sizes {
                body.extend(v.to_le_bytes());
                dir.extend(v.to_le_bytes());
            }
            body.extend((name.len() as u16).to_le_bytes());
            body.extend([0, 0]);
            body.extend(name.as_bytes());
            body.extend(*data);
            dir.extend((name.len() as u16).to_le_bytes());
            dir.extend([0; 12]);
            dir.extend(offset.to_le_bytes());
            dir.extend(name.as_bytes());
        }
        let (at, len, n) = (body.len() as u32, dir.len() as u32, files.len() as u16);
        body.extend(dir);
        body.extend(b"PK\x05\x06\0\0\0\0");
        body.extend(n.to_le_bytes());
        body.extend(n.to_le_bytes());
        body.extend(len.to_le_bytes());
        body.extend(at.to_le_bytes());
        body.extend([0, 0]);
        body
    }

    #[test]
    fn crc32_matches_the_standard_check_value() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn reads_wanted_entries_by_base_name() {
        let zip = make_zip(&[("ghouls/A.BIN", b"hello"), ("other", b"no")]);
        let entries = read(&zip, |n| n == "a.bin").unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].data, b"hello");
    }

    #[test]
    fn malformed_archives_are_errors_not_panics() {
        let zip = make_zip(&[("a", b"hello")]);
        for cut in 0..zip.len() {
            assert!(read(&zip[..cut], |_| true).is_err());
        }
        for i in 0..zip.len() {
            let mut z = zip.clone();
            z[i] = 0xFF;
            let _ = read(&z, |_| true);
        }
    }
}
