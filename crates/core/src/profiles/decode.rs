use super::Profile;
use chrono::{NaiveDate, NaiveDateTime};

/// NCSET010 and NCSET013 share a Nikon header with the total file length and
/// two fixed-width text fields. The version is reported as written in the file.
pub(super) fn nikon(profile: &mut Profile, bytes: &[u8]) {
    if bytes.len() != 32
        || &bytes[..8] != b"NIKON\0\0\0"
        || u64::from(u32::from_le_bytes(bytes[16..20].try_into().unwrap())) != profile.size
    {
        return;
    }
    let text = |field: &[u8]| {
        String::from_utf8(field.to_vec())
            .ok()
            .map(|s| s.trim_end_matches(['\0', ' ']).to_string())
            .filter(|s| !s.is_empty() && s.bytes().all(|b| b == b' ' || b.is_ascii_graphic()))
    };
    if let Some(model) = text(&bytes[8..16]) {
        profile.model = Some(format!("Nikon {model}"));
    }
    if let Some(version) = text(&bytes[24..32])
        && version.split_once('.').is_some_and(|(a, b)| {
            !a.is_empty() && !b.is_empty() && a.bytes().chain(b.bytes()).all(|b| b.is_ascii_digit())
        })
    {
        profile.fields.push(("Version in file".into(), version));
    }
}

fn field(bytes: &[u8], start: usize, len: usize) -> Option<&str> {
    let bytes = bytes.get(start..start + len)?.split(|&b| b == 0).next()?;
    (!bytes.is_empty() && bytes.iter().all(u8::is_ascii_graphic))
        .then(|| std::str::from_utf8(bytes).ok())
        .flatten()
}

/// The SONY1 header is documented in camset-dev/camset's sony_camset.ksy.
/// Legacy filename-prefix offsets are specific to the two models sampled by
/// raleighlittles/Sony-Camset-File-Parser.
pub(super) fn sony(profile: &mut Profile, bytes: &[u8]) {
    let modern = bytes.starts_with(b"SONY1");
    let legacy = bytes.starts_with(b"SONY!") || bytes.starts_with(b"SON\0!");
    if !(modern || legacy) {
        return;
    }
    let Some(model) = field(bytes, 5, 16) else {
        return;
    };
    profile.model = Some(model.into());
    if let Some(value) = field(bytes, 21, 16) {
        let saved = (value.len() == 15)
            .then(|| NaiveDateTime::parse_from_str(value, "%Y%m%d_%H%M%S").ok())
            .flatten()
            .map(|t| t.to_string())
            .or_else(|| {
                NaiveDate::parse_from_str(value.split_once('_')?.0, "%Y%m%d")
                    .ok()
                    .map(|d| d.to_string())
            });
        if let Some(saved) = saved {
            profile.fields.push(("Saved in camera".into(), saved));
        }
    }
    if legacy {
        if let Some(name) =
            field(bytes, 40, 12).filter(|s| s.to_ascii_uppercase().ends_with(".DAT"))
        {
            profile.fields.push(("Saved name".into(), name.into()));
        }
        let offset = match model {
            "ILCE-7RM4" => 2860,
            "ILCE-9M2" => 2760,
            _ => return,
        };
        if let Some(prefix) = field(bytes, offset, 4)
            .filter(|s| s.len() == 3 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'))
        {
            profile
                .fields
                .push(("Photo filename prefix".into(), prefix.into()));
        }
    } else if matches!(model, "ILCE-1M2" | "ILCE-7RM6")
        && let Some(header) = bytes.get(..60)
    {
        let checksum = header[..57].iter().enumerate().fold(0u8, |sum, (i, &b)| {
            sum.wrapping_add(b.wrapping_shl((i % 8) as u32))
        });
        if checksum == header[57] {
            profile.fields.push((
                "Firmware".into(),
                format!("{}.{:02}", header[54], header[55]),
            ));
            if let Some(system) = ["NTSC", "PAL"].get(header[56] as usize) {
                profile
                    .fields
                    .push(("Video system".into(), (*system).into()));
            }
            if bytes.len() as u64 == profile.size
                && let Some(fields) = settings(model, header, bytes)
            {
                profile.fields.extend(fields);
            }
        }
    }
}

/// Read the global section only, after checking the body's checksum. A new
/// firmware can move a menu setting, so mappings are scoped to a tested layout.
fn settings(model: &str, header: &[u8], bytes: &[u8]) -> Option<Vec<(String, String)>> {
    let (body, footer) = bytes
        .get(60..)?
        .split_at_checked(bytes.len().checked_sub(64)?)?;
    let sum = body
        .iter()
        .fold(0u32, |sum, b| sum.wrapping_add(u32::from(*b)));
    if sum != u32::from_le_bytes(footer.try_into().ok()?) {
        return None;
    }
    let (count, mut records) = body.split_at_checked(4)?;
    let count = u32::from_le_bytes(count.try_into().ok()?);
    let mut fields = Vec::new();
    for _ in 0..count {
        let (record, rest) = records.split_at_checked(8)?;
        if record[2..4] != [0xcf, 0x02] {
            return None;
        }
        let id = u16::from_le_bytes([record[0], record[1]]);
        let size = usize::from(u16::from_le_bytes([record[4], record[5]]));
        let count = usize::from(u16::from_le_bytes([record[6], record[7]]));
        let (value, rest) = rest.split_at_checked(size.checked_mul(count)?)?;
        records = rest;
        // Compared with the ten stills memories documented alongside Alex
        // Mustard's ILCE-7RM6 export. The slot order and names match the camera.
        if model == "ILCE-7RM6" && id == 0x1a5d && (size, count) == (10, 10) {
            for (i, slot) in value.chunks_exact(10).enumerate() {
                let end = slot.iter().position(|b| *b == 0).unwrap_or(slot.len());
                if let Ok(name) = std::str::from_utf8(&slot[..end])
                    && !name.trim().is_empty()
                    && !name.chars().any(char::is_control)
                {
                    fields.push((format!("MR{}", i + 1), name.trim().into()));
                }
            }
        }
        // camset-dev's ILCE-1M2 firmware 4.00 definition, global scalar values.
        if model == "ILCE-1M2" && header[54..56] == [4, 0] && (size, count) == (1, 1) {
            let (name, options): (_, &[&str]) = match id {
                0x02dd => ("Shutter type", &["Auto", "Mechanical", "Electronic"]),
                0x02f7 => ("SteadyShot", &["On", "Off"]),
                0x0350 => (
                    "Metering mode",
                    &[
                        "Multi",
                        "Center",
                        "Spot",
                        "Entire screen average",
                        "Highlight",
                    ],
                ),
                _ => continue,
            };
            if let Some(label) = options.get(usize::from(value[0])) {
                fields.push((name.into(), (*label).into()));
            }
        }
    }
    Some(fields)
}
