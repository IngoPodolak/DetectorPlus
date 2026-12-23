// Detector firmware files (.cyacd / .cyacd2), checked with the same rules the
// original's native firmware-update library (libCypress.so, called from
// CypressFwUpdate.SensorUpdate::CyBtldr_Program) applies before it flashes a
// detector. Addresses below are function entries in libCypress.so (arm64).
// This build only reads and checks a file; it never flashes a detector.

use crate::i18n::tr;

/// CyBtldr_FromAscii @0x56d0: hex pairs to bytes; odd length -> error 3.
pub fn from_ascii(s: &str) -> Result<Vec<u8>, u8> {
    let b = s.as_bytes();
    if b.len() % 2 != 0 {
        return Err(3);
    }
    let hex = |c: u8| -> u8 {
        // CyBtldr_FromHex: '0'-'9', 'a'-'f' (after tolower); anything else 0
        match c.to_ascii_lowercase() {
            c @ b'0'..=b'9' => c - b'0',
            c @ b'a'..=b'f' => c - b'a' + 10,
            _ => 0,
        }
    };
    Ok(b.chunks(2).map(|p| (hex(p[0]) << 4) | hex(p[1])).collect())
}

/// CyBtldr_ComputeChecksum16bit @0x4238. Type 1 = CRC-16 (reflected poly
/// 0x8408, start 0xFFFF, result inverted and byte-swapped); otherwise the
/// two's complement of the 16-bit byte sum.
pub fn checksum16(data: &[u8], crc: bool) -> u16 {
    if crc {
        if data.is_empty() {
            return 0;
        }
        let mut c: u16 = 0xFFFF;
        for &byte in data {
            let mut b = byte as u16;
            for _ in 0..8 {
                c = if (c & 1) == (b & 1) { c >> 1 } else { (c >> 1) ^ 0x8408 };
                b >>= 1;
            }
        }
        (c ^ 0xFFFF).swap_bytes()
    } else {
        let s = data.iter().fold(0u16, |a, &b| a.wrapping_add(b as u16));
        (s ^ 0xFFFF).wrapping_add(1)
    }
}

#[derive(Debug, PartialEq)]
pub struct Report {
    /// 0 = .cyacd, 1 = .cyacd2 (CyBtldr_ParseCyacdFileVersion @0x597c)
    pub version: u8,
    pub silicon_id: u32,
    pub silicon_rev: u8,
    /// 0 = byte sum, 1 = CRC-16
    pub checksum_crc: bool,
    pub app_id: Option<u8>,
    pub product_id: Option<u32>,
    pub rows: usize,
    pub data_bytes: usize,
    pub bad_rows: Vec<usize>,
    /// Whole-file fingerprint with the file's own checksum type.
    pub fingerprint: u16,
}

pub fn check(name: &str, text: &str) -> Result<Report, String> {
    let lower = name.to_ascii_lowercase();
    let mut lines = text.lines().map(|l| l.trim_end_matches(['\r', '\n'])).filter(|l| !l.is_empty());
    let header = lines.next().ok_or(tr("Die Datei ist leer.", "The file is empty."))?;
    // CyBtldr_ParseCyacdFileVersion: by extension; .cyacd2 carries the
    // version in its first header byte, which must not be 0 (error 4)
    let version = if lower.ends_with(".cyacd2") {
        if header.len() < 2 {
            return Err(tr("Kopfzeile zu kurz.", "Header line too short.").into());
        }
        let v = from_ascii(&header[..2]).map_err(|_| tr("Kopfzeile ist kein Hex-Text.", "Header line is not hex text."))?[0];
        if v == 0 {
            return Err(tr("Ungültige Dateiversion 0 in der Kopfzeile.", "Invalid file version 0 in the header line.").into());
        }
        v
    } else if lower.ends_with(".cyacd") {
        0
    } else {
        return Err(tr("Nur .cyacd- oder .cyacd2-Dateien werden unterstützt.", "Only .cyacd or .cyacd2 files are supported.").into());
    };
    if version > 1 {
        return Err(trf!("Dateiversion {version} kennt das Original nicht.", "The original does not know file version {version}."));
    }
    let hb = from_ascii(header).map_err(|_| tr("Kopfzeile hat eine ungerade Zeichenzahl.", "Header line has an odd number of characters.").to_string())?;
    let be16 = |b: &[u8]| u16::from_be_bytes([b[0], b[1]]);
    let le32 = |b: &[u8]| u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    let (silicon_id, silicon_rev, checksum_crc, app_id, product_id) = if version == 0 {
        // CyBtldr_ParseHeader @0x5bc0: >= 5 bytes; silicon ID big-endian,
        // revision byte 4, checksum type byte 5 (0 when missing)
        if hb.len() < 5 {
            return Err(tr("Kopfzeile zu kurz (mindestens 5 Bytes).", "Header line too short (at least 5 bytes).").into());
        }
        ((be16(&hb[0..2]) as u32) << 16 | be16(&hb[2..4]) as u32, hb[4], hb.len() >= 6 && hb[5] == 1, None, None)
    } else {
        // CyBtldr_ParseHeader_v1 @0x5cf8: exactly 12 bytes; silicon ID and
        // product ID little-endian
        if hb.len() != 12 {
            return Err(tr("Kopfzeile muss genau 12 Bytes haben.", "Header line must be exactly 12 bytes.").into());
        }
        (le32(&hb[1..5]), hb[5], hb[6] == 1, Some(hb[7]), Some(le32(&hb[8..12])))
    };
    let mut rows = 0;
    let mut data_bytes = 0;
    let mut bad_rows = Vec::new();
    for (n, line) in lines.enumerate() {
        let lineno = n + 2;
        if version == 1 && line.starts_with('@') {
            continue; // meta rows (@APPINFO, @EIV:) — ProcessMetaRow_v1
        }
        if !line.starts_with(':') {
            bad_rows.push(lineno); // error 5
            continue;
        }
        let Ok(b) = from_ascii(&line[1..]) else {
            bad_rows.push(lineno);
            continue;
        };
        rows += 1;
        if version == 0 {
            // CyBtldr_ParseRowData @0x5e44: array, row (BE16), size (BE16),
            // data, checksum; size + 6 must equal the byte count (error 4)
            if line.len() < 7 || b.len() < 6 || be16(&b[3..5]) as usize + 6 != b.len() {
                bad_rows.push(lineno);
            } else {
                data_bytes += be16(&b[3..5]) as usize;
            }
        } else {
            // CyBtldr_ParseRowData_v1 @0x6034: address (LE32) then data, at
            // least 5 bytes (error 4)
            if b.len() < 5 {
                bad_rows.push(lineno);
            } else {
                data_bytes += b.len() - 4;
            }
        }
    }
    if rows == 0 {
        return Err(tr("Die Datei enthält keine Datenzeilen.", "The file contains no data rows.").into());
    }
    Ok(Report { version, silicon_id, silicon_rev, checksum_crc, app_id, product_id, rows, data_bytes, bad_rows, fingerprint: checksum16(text.as_bytes(), checksum_crc) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksums() {
        // CRC-16/X-25 check value of "123456789" is 0x906E; the library
        // returns it byte-swapped
        assert_eq!(checksum16(b"123456789", true), 0x6E90);
        assert_eq!(checksum16(&[0x01, 0x02, 0x03], false), 0xFFFA);
        assert_eq!(checksum16(&[], true), 0);
    }

    #[test]
    fn parse_v0() {
        let f = "1E9602AA0000\n:0000000004112233449A\n:00000100021122FF\n";
        let r = check("x.cyacd", f).unwrap();
        assert_eq!(r.version, 0);
        assert_eq!(r.silicon_id, 0x1E9602AA);
        assert_eq!(r.rows, 2);
        assert_eq!(r.data_bytes, 6);
        assert!(r.bad_rows.is_empty());
        assert!(check("x.cyacd", "1E96\n:00").is_err());
    }

    #[test]
    fn parse_v1() {
        let f = "01AA02961E000100785634120\n";
        assert!(check("x.cyacd2", f).is_err()); // odd length
        let f = "01AA02961E00010078563412\n@APPINFO:0x10000000,0x8000\n:00000010AABBCCDD\n";
        let r = check("x.cyacd2", f).unwrap();
        assert_eq!(r.silicon_id, 0x1E9602AA);
        assert_eq!(r.product_id, Some(0x12345678));
        assert_eq!(r.app_id, Some(0));
        assert_eq!(r.data_bytes, 4);
    }
}
