// Cypress bootloader host, written from the rules of the original's
// libCypress.so (see MECHANICS.md "Firmware update"): packet framing,
// commands, row programming with chunking, row and application verify.
// The link (Bluetooth bootloader service, or the actor tunnel through the
// detector's own service) is supplied by the caller.

#![allow(dead_code)]

use crate::cyacd;
use crate::i18n::tr;

pub const CMD_VERIFY_CHECKSUM: u8 = 0x31;
pub const CMD_GET_FLASH_SIZE: u8 = 0x32;
pub const CMD_SEND_DATA: u8 = 0x37;
pub const CMD_ENTER: u8 = 0x38;
pub const CMD_PROGRAM_ROW: u8 = 0x39;
pub const CMD_VERIFY_ROW: u8 = 0x3A;
pub const CMD_EXIT: u8 = 0x3B;
pub const CMD_PROGRAM_DATA: u8 = 0x49;
pub const CMD_SET_METADATA: u8 = 0x4C;
pub const CMD_SET_EIV: u8 = 0x4D;

/// Security key sent with "enter bootloader" to the detector (sensor) bootloader
/// (UpgradeService::.ctor); the actor bootloader gets none.
pub const SENSOR_KEY: [u8; 6] = [0x49, 0xA1, 0x34, 0xB6, 0xC7, 0x79];
/// Largest packet per write: 250 for the detector, 72 for the actor tunnel.
pub const SENSOR_MAX_TRANSFER: usize = 250;
pub const ACTOR_MAX_TRANSFER: usize = 72;

/// One packet out, optionally one reply back.
pub trait Link {
    fn xfer(&mut self, packet: Vec<u8>, reply: bool) -> impl std::future::Future<Output = Result<Vec<u8>, String>> + Send;
}

/// `01 | cmd | len LE16 | payload | checksum LE16 | 17` (sub_46a4 @0x46a4).
pub fn packet(cmd: u8, payload: &[u8], crc: bool) -> Vec<u8> {
    let mut p = Vec::with_capacity(payload.len() + 7);
    p.push(0x01);
    p.push(cmd);
    p.extend_from_slice(&(payload.len() as u16).to_le_bytes());
    p.extend_from_slice(payload);
    let c = cyacd::checksum16(&p, crc);
    p.extend_from_slice(&c.to_le_bytes());
    p.push(0x17);
    p
}

/// Checks a device reply and returns its payload (status 0 = OK; other
/// statuses come back as `status | 0x4000` like the library).
pub fn parse_reply(r: &[u8]) -> Result<Vec<u8>, String> {
    if r.len() < 7 || r[0] != 0x01 || *r.last().unwrap() != 0x17 {
        return Err(trf!("Ungültige Antwort vom Bootloader ({} Bytes)", "Invalid reply from the bootloader ({} bytes)", r.len()));
    }
    let len = u16::from_le_bytes([r[2], r[3]]) as usize;
    if len + 7 != r.len() {
        return Err(tr("Antwortlänge passt nicht", "Reply length does not match").into());
    }
    if r[1] != 0 {
        return Err(trf!("Bootloader meldet Fehler 0x{:04X}", "Bootloader reports error 0x{:04X}", r[1] as u16 | 0x4000));
    }
    Ok(r[4..4 + len].to_vec())
}

/// CRC-32C used for .cyacd2 data (CyBtldr_ComputeChecksum32bit @0x43b8).
pub fn crc32c(data: &[u8]) -> u32 {
    let mut c: u32 = 0xFFFF_FFFF;
    for &b in data {
        c ^= b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { (c >> 1) ^ 0x82F6_3B78 } else { c >> 1 };
        }
    }
    !c
}

struct Session<'a, L: Link> {
    link: &'a mut L,
    crc: bool,
}

impl<L: Link> Session<'_, L> {
    async fn cmd(&mut self, cmd: u8, payload: &[u8]) -> Result<Vec<u8>, String> {
        let r = self.link.xfer(packet(cmd, payload, self.crc), true).await?;
        parse_reply(&r)
    }
}

/// Flash one image. `name` decides the format (.cyacd / .cyacd2).
pub async fn program<L: Link>(name: &str, text: &str, key: Option<[u8; 6]>, max_transfer: usize, link: &mut L, mut progress: impl FnMut(f32) + Send) -> Result<(), String> {
    let report = cyacd::check(name, text)?;
    if !report.bad_rows.is_empty() {
        return Err(trf!("Firmware-Datei fehlerhaft (Zeile {})", "Firmware file is faulty (row {})", report.bad_rows[0]));
    }
    let lines: Vec<&str> = text.lines().map(|l| l.trim()).filter(|l| !l.is_empty()).collect();
    let data_rows = lines.iter().skip(1).filter(|l| l.starts_with(':')).count().max(1);
    let mut s = Session { link, crc: report.checksum_crc };
    if report.version == 0 {
        // StartBootloadOperation @0x23c8: enter, compare chip, bootloader 1.x
        let r = s.cmd(CMD_ENTER, key.as_ref().map(|k| &k[..]).unwrap_or(&[])).await.map_err(|e| trf!("Bootloader-Start: {e}", "Bootloader start: {e}"))?;
        if r.len() < 8 {
            return Err(tr("Antwort auf Bootloader-Start zu kurz", "Reply to bootloader start too short").into());
        }
        let sid = u32::from_le_bytes([r[0], r[1], r[2], r[3]]);
        if sid != report.silicon_id || r[4] != report.silicon_rev {
            return Err(trf!("Firmware passt nicht zu diesem Chip ({sid:08X} statt {:08X})", "Firmware does not match this chip ({sid:08X} instead of {:08X})", report.silicon_id));
        }
        let blver = r[5] as u32 | (r[6] as u32) << 8 | (r[7] as u32) << 16;
        if blver & 0xFF0000 != 0x010000 {
            return Err(trf!("Bootloader-Version {blver:06X} wird nicht unterstützt", "Bootloader version {blver:06X} is not supported"));
        }
        let mut ranges: Vec<(u8, u16, u16)> = Vec::new();
        for (k, line) in lines.iter().skip(1).filter(|l| l.starts_with(':')).enumerate() {
            let b = cyacd::from_ascii(&line[1..]).map_err(|_| tr("Hex-Fehler", "Hex error"))?;
            let (array, row, size) = (b[0], u16::from_be_bytes([b[1], b[2]]), u16::from_be_bytes([b[3], b[4]]) as usize);
            let data = &b[5..5 + size];
            let file_ck = b[5 + size];
            // ValidateRow @0x21e4: flash size once per array
            let range = match ranges.iter().find(|r| r.0 == array) {
                Some(r) => *r,
                None => {
                    let fr = s.cmd(CMD_GET_FLASH_SIZE, &[array]).await?;
                    if fr.len() < 4 {
                        return Err(tr("Antwort Flash-Größe zu kurz", "Flash size reply too short").into());
                    }
                    let r = (array, u16::from_le_bytes([fr[0], fr[1]]), u16::from_le_bytes([fr[2], fr[3]]));
                    ranges.push(r);
                    r
                }
            };
            if row < range.1 || row > range.2 {
                return Err(trf!("Zeile {row} liegt außerhalb des Speichers", "Row {row} is outside the memory"));
            }
            // ProgramRow @0x2a7c with the chunking of sub_2bfc, using
            // min(chunk, remaining) so short rows are never over-read
            let chunk = max_transfer - 7;
            let mut off = 0;
            let at = |e: String| trf!("Zeile {} von {data_rows}: {e}", "Row {} of {data_rows}: {e}", k + 1);
            while size - off > max_transfer - 10 {
                let n = chunk.min(size - off);
                s.cmd(CMD_SEND_DATA, &data[off..off + n]).await.map_err(at)?;
                off += n;
            }
            let mut p = vec![array];
            p.extend_from_slice(&row.to_le_bytes());
            p.extend_from_slice(&data[off..]);
            s.cmd(CMD_PROGRAM_ROW, &p).await.map_err(at)?;
            // VerifyRow @0x2e74
            let v = s.cmd(CMD_VERIFY_ROW, &[array, row as u8, (row >> 8) as u8]).await.map_err(at)?;
            let expect = file_ck.wrapping_add(array).wrapping_add(row as u8).wrapping_add((row >> 8) as u8).wrapping_add(size as u8).wrapping_add((size >> 8) as u8);
            if v.first() != Some(&expect) {
                return Err(trf!("Prüfsumme von Zeile {row} stimmt nicht", "Checksum of row {row} does not match"));
            }
            progress((k + 1) as f32 / data_rows as f32);
        }
        let v = s.cmd(CMD_VERIFY_CHECKSUM, &[]).await.map_err(|e| trf!("Gesamtprüfung: {e}", "Overall check: {e}"))?;
        if v.first() == Some(&0) {
            return Err(tr("Gesamtprüfung der Firmware fehlgeschlagen", "Overall firmware check failed").into());
        }
    } else {
        // RunAction_v1 @0x3db4
        let product = report.product_id.unwrap_or(0);
        let app_id = report.app_id.unwrap_or(0);
        let mut p = product.to_le_bytes().to_vec();
        p.extend_from_slice(&[0, 0]);
        s.cmd(CMD_ENTER, &p).await?;
        // application start and size: @APPINFO, otherwise from the rows
        let mut start = u32::MAX;
        let mut end = 0u32;
        let mut info = None;
        for l in &lines[1..] {
            if let Some(rest) = l.strip_prefix("@APPINFO:") {
                let mut it = rest.split(',').map(|x| u32::from_str_radix(x.trim().trim_start_matches("0x"), 16).unwrap_or(0));
                info = Some((it.next().unwrap_or(0), it.next().unwrap_or(0)));
            } else if let Some(h) = l.strip_prefix(':') {
                let b = cyacd::from_ascii(h).map_err(|_| tr("Hex-Fehler", "Hex error"))?;
                let a = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
                start = start.min(a);
                end = end.max(a + (b.len() - 4) as u32);
            }
        }
        let (st, sz) = info.unwrap_or((start, end.saturating_sub(start)));
        let mut m = vec![app_id];
        m.extend_from_slice(&st.to_le_bytes());
        m.extend_from_slice(&sz.to_le_bytes());
        s.cmd(CMD_SET_METADATA, &m).await?;
        let mut k = 0;
        for l in &lines[1..] {
            if let Some(h) = l.strip_prefix(':') {
                let b = cyacd::from_ascii(h).map_err(|_| tr("Hex-Fehler", "Hex error"))?;
                let data = &b[4..];
                let chunk = max_transfer - 7;
                let mut off = 0;
                while data.len() - off > max_transfer - 15 {
                    let n = chunk.min(data.len() - off);
                    s.cmd(CMD_SEND_DATA, &data[off..off + n]).await?;
                    off += n;
                }
                let mut p = b[0..4].to_vec();
                p.extend_from_slice(&crc32c(data).to_le_bytes());
                p.extend_from_slice(&data[off..]);
                s.cmd(CMD_PROGRAM_DATA, &p).await?;
                k += 1;
                progress(k as f32 / data_rows as f32);
            } else if let Some(h) = l.strip_prefix("@EIV:") {
                let b = cyacd::from_ascii(h).map_err(|_| tr("Hex-Fehler in @EIV", "Hex error in @EIV"))?;
                s.cmd(CMD_SET_EIV, &b).await?;
            }
        }
        let v = s.cmd(CMD_VERIFY_CHECKSUM, &[app_id]).await?;
        if v.first() == Some(&0) {
            return Err(tr("Gesamtprüfung der Firmware fehlgeschlagen", "Overall firmware check failed").into());
        }
    }
    // EndBootloadOperation @0x299c: exit, no reply is read
    let _ = s.link.xfer(packet(CMD_EXIT, &[], s.crc), false).await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A simulated v0 bootloader with 128-byte rows in rows 0..=511.
    struct FakeDevice {
        sid: u32,
        buf: Vec<u8>,
        flash: std::collections::HashMap<u16, Vec<u8>>,
        exited: bool,
        max: usize,
    }

    fn reply(status: u8, data: &[u8]) -> Vec<u8> {
        let mut p = vec![0x01, status];
        p.extend_from_slice(&(data.len() as u16).to_le_bytes());
        p.extend_from_slice(data);
        p.extend_from_slice(&[0, 0, 0x17]);
        p
    }

    impl Link for FakeDevice {
        fn xfer(&mut self, pk: Vec<u8>, _reply: bool) -> impl std::future::Future<Output = Result<Vec<u8>, String>> + Send {
            assert!(pk.len() <= self.max, "packet larger than the transfer size");
            assert_eq!(pk[0], 1);
            assert_eq!(*pk.last().unwrap(), 0x17);
            let n = u16::from_le_bytes([pk[2], pk[3]]) as usize;
            let pl = pk[4..4 + n].to_vec();
            let ck = u16::from_le_bytes([pk[4 + n], pk[5 + n]]);
            assert_eq!(ck, cyacd::checksum16(&pk[..4 + n], false));
            let r = match pk[1] {
                CMD_ENTER => {
                    let mut d = self.sid.to_le_bytes().to_vec();
                    d.extend_from_slice(&[0x00, 0x00, 0x00, 0x01]);
                    reply(0, &d)
                }
                CMD_GET_FLASH_SIZE => reply(0, &[0, 0, 0xFF, 0x01]),
                CMD_SEND_DATA => {
                    self.buf.extend_from_slice(&pl);
                    reply(0, &[])
                }
                CMD_PROGRAM_ROW => {
                    let row = u16::from_le_bytes([pl[1], pl[2]]);
                    let mut d = std::mem::take(&mut self.buf);
                    d.extend_from_slice(&pl[3..]);
                    self.flash.insert(row, d);
                    reply(0, &[])
                }
                CMD_VERIFY_ROW => {
                    let row = u16::from_le_bytes([pl[1], pl[2]]);
                    let d = &self.flash[&row];
                    // device: sum of the row data plus array/row/size bytes
                    let mut s = d.iter().fold(0u8, |a, &b| a.wrapping_add(b));
                    let file_ck = 0u8.wrapping_sub(s).wrapping_sub(pl[0]).wrapping_sub(pl[1]).wrapping_sub(pl[2]).wrapping_sub(d.len() as u8).wrapping_sub((d.len() >> 8) as u8);
                    s = file_ck.wrapping_add(pl[0]).wrapping_add(pl[1]).wrapping_add(pl[2]).wrapping_add(d.len() as u8).wrapping_add((d.len() >> 8) as u8);
                    reply(0, &[s])
                }
                CMD_VERIFY_CHECKSUM => reply(0, &[1]),
                CMD_EXIT => {
                    self.exited = true;
                    Vec::new()
                }
                c => panic!("unexpected command {c:02X}"),
            };
            async move { Ok(r) }
        }
    }

    fn row_line(row: u16, data: &[u8]) -> String {
        let mut b = vec![0u8];
        b.extend_from_slice(&row.to_be_bytes());
        b.extend_from_slice(&(data.len() as u16).to_be_bytes());
        b.extend_from_slice(data);
        let s = b.iter().fold(0u8, |a, &x| a.wrapping_add(x));
        b.push(0u8.wrapping_sub(s));
        format!(":{}", b.iter().map(|x| format!("{x:02X}")).collect::<String>())
    }

    fn run(max: usize, row_len: usize) -> FakeDevice {
        let data: Vec<u8> = (0..row_len).map(|i| (i * 7) as u8).collect();
        let file = format!("1E9602AA0000\n{}\n{}\n", row_line(4, &data), row_line(5, &data[..row_len / 2]));
        let mut dev = FakeDevice { sid: 0x1E9602AA, buf: Vec::new(), flash: Default::default(), exited: false, max };
        let mut last = 0.0;
        let r = futures::executor::block_on(program("x.cyacd", &file, Some(SENSOR_KEY), max, &mut dev, |p| last = p));
        assert_eq!(r, Ok(()));
        assert_eq!(last, 1.0);
        assert_eq!(dev.flash[&4], data);
        assert_eq!(dev.flash[&5], data[..row_len / 2]);
        assert!(dev.exited);
        dev
    }

    #[test]
    fn sensor_and_actor_sizes() {
        run(SENSOR_MAX_TRANSFER, 128);
        run(SENSOR_MAX_TRANSFER, 256);
        run(ACTOR_MAX_TRANSFER, 64);
        run(ACTOR_MAX_TRANSFER, 128);
    }

    #[test]
    fn crc32c_check() {
        assert_eq!(crc32c(b"123456789"), 0xE306_9283);
    }

    #[test]
    fn wrong_chip_is_refused() {
        let file = format!("1E9602AB0000\n{}\n", row_line(1, &[1, 2, 3]));
        let mut dev = FakeDevice { sid: 0x1E9602AA, buf: Vec::new(), flash: Default::default(), exited: false, max: 250 };
        let r = futures::executor::block_on(program("x.cyacd", &file, None, 250, &mut dev, |_| {}));
        assert!(r.is_err());
    }
}
