//! SONY1 record framing, shared by the quick card preview and the full viewer.
use sha2::{Digest, Sha256};

pub(super) const A1II: &str = "3f233210afddd4beb5c903e79136f631f6e4915a24318c503afa7b9f610347c3";

pub(super) fn valid_header(bytes: &[u8]) -> bool {
    bytes.len() >= 60
        && bytes.starts_with(b"SONY1")
        && bytes[..57].iter().enumerate().fold(0u8, |sum, (i, &b)| {
            sum.wrapping_add(b.wrapping_shl((i % 8) as u32))
        }) == bytes[57]
}

pub(super) fn body(bytes: &[u8]) -> Result<&[u8], &'static str> {
    if !valid_header(bytes) {
        return Err("Header checksum or signature did not match.");
    }
    if bytes.len() < 64 {
        return Err("The file ends before its checksum.");
    }
    let (data, footer) = bytes[60..].split_at(bytes.len() - 64);
    let sum = checksum(data);
    if sum != u32::from_le_bytes(footer.try_into().unwrap()) {
        return Err("Body checksum did not match.");
    }
    Ok(data)
}

pub(super) fn checksum(data: &[u8]) -> u32 {
    data.iter()
        .fold(0u32, |sum, b| sum.wrapping_add(u32::from(*b)))
}

#[derive(Clone, Copy)]
pub(super) struct Record<'a> {
    pub id: u16,
    pub size: u16,
    pub count: u16,
    pub data: &'a [u8],
    pub offset: usize,
}

pub(super) fn section<'a>(
    input: &mut &'a [u8],
    offset: usize,
) -> Result<Vec<Record<'a>>, &'static str> {
    let (count, mut rest) = input
        .split_at_checked(4)
        .ok_or("Incomplete section header.")?;
    let n = u32::from_le_bytes(count.try_into().unwrap()) as usize;
    if n > rest.len() / 8 {
        return Err("Section record count exceeds its length.");
    }
    let mut entries = Vec::with_capacity(n);
    for _ in 0..n {
        let pos = offset + input.len() - rest.len();
        let (h, tail) = rest
            .split_at_checked(8)
            .ok_or("Incomplete record header.")?;
        if h[2..4] != [0xcf, 0x02] {
            return Err("Unrecognized record marker.");
        }
        let id = u16::from_le_bytes([h[0], h[1]]);
        let size = u16::from_le_bytes([h[4], h[5]]);
        let count = u16::from_le_bytes([h[6], h[7]]);
        let (data, next) = tail
            .split_at_checked(usize::from(size) * usize::from(count))
            .ok_or("Incomplete record value.")?;
        entries.push(Record {
            id,
            size,
            count,
            data,
            offset: pos + 8,
        });
        rest = next;
    }
    *input = rest;
    Ok(entries)
}

pub(super) struct Document<'a> {
    pub sections: Vec<Vec<Record<'a>>>,
    pub layout: String,
}

pub(super) fn parse(bytes: &[u8]) -> Result<Document<'_>, &'static str> {
    let mut rest = body(bytes)?;
    let mut sections = Vec::new();
    let mut digest = Sha256::new();
    while !rest.is_empty() {
        let offset = bytes.len() - 4 - rest.len();
        let rows = section(&mut rest, offset)?;
        digest.update(&bytes[offset..offset + 4]);
        for row in &rows {
            digest.update(&bytes[row.offset - 8..row.offset]);
        }
        sections.push(rows);
    }
    if sections.is_empty() {
        return Err("The file has no settings sections.");
    }
    Ok(Document {
        sections,
        layout: format!("{:x}", digest.finalize()),
    })
}

pub(super) fn signed(bytes: &[u8]) -> Option<i64> {
    match bytes.len() {
        1 => Some(i64::from(bytes[0] as i8)),
        2 => Some(i64::from(i16::from_le_bytes(bytes.try_into().ok()?))),
        4 => Some(i64::from(i32::from_le_bytes(bytes.try_into().ok()?))),
        8 => Some(i64::from_le_bytes(bytes.try_into().ok()?)),
        _ => None,
    }
}

pub(super) fn text(bytes: &[u8]) -> Option<&str> {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    let value = std::str::from_utf8(&bytes[..end]).ok()?.trim();
    (!value.is_empty() && !value.chars().any(char::is_control)).then_some(value)
}

pub(super) fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(2 * bytes.len());
    for b in bytes {
        out.push(DIGITS[(b >> 4) as usize] as char);
        out.push(DIGITS[(b & 15) as usize] as char);
    }
    out
}
