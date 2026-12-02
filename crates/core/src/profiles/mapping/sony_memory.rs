//! Evidence from an α7R VI export published with ten named still memories, and
//! the owner's five identified movie memories. Section numbers are one-based.
use super::{BODY, Meaning, Record, Scope, Status, records};

pub(super) const PUBLIC: &str = "https://www.amustard.com/underwater-settings-for-sony-a7r-vi/";
const MOVIE_SOURCE: &str =
    "Owner-identified movie memories and the recording formats and frame rates in their titles";
pub(super) const STILL: [usize; 10] = [1, 2, 3, 13, 14, 15, 16, 17, 18, 19];
// Both named banks start with a group of three. The public still bank then
// occupies seven consecutive sections. The owner's first five movie titles
// anchor the second bank; five further exposure blocks end at section 26.
const MOVIE: [usize; 10] = [4, 5, 6, 20, 21, 22, 23, 24, 25, 26];
const KELVIN: [u16; 3] = [0x0ba7, 0x0ba9, 0x0bab];

fn inference(name: &str, value: String, source: &str) -> Meaning {
    Meaning {
        status: Status::ProfileInference,
        fields: vec![(name.into(), value)],
        source: source.into(),
        ..Meaning::default()
    }
}

fn slot(section: usize) -> Option<(&'static str, usize, u16)> {
    if let Some(i) = STILL.iter().position(|&n| n == section) {
        return Some(("Still", i + 1, 0x1a5d));
    }
    let i = MOVIE.iter().position(|&n| n == section)?;
    Some(("Movie", i + 1, 0x1a67))
}

pub(in crate::profiles) fn estimated_position(section: usize) -> bool {
    (22..=26).contains(&section)
}

fn title<'a>(global: &[Record<'a>], names_id: u16, number: usize) -> Option<&'a str> {
    let names = global
        .iter()
        .find(|r| (r.id, r.size, r.count) == (names_id, 10, 10))?;
    records::text(names.data.chunks_exact(10).nth(number - 1)?)
}

pub(in crate::profiles) fn section_name(
    scope: Scope<'_>,
    global: &[Record<'_>],
    index: usize,
) -> Option<String> {
    if !scope.matches_body() {
        return None;
    }
    let (kind, number, names_id) = slot(index)?;
    let mut name = format!("{kind} MR{number}");
    if let Some(title) = title(global, names_id, number) {
        name.push_str(" · ");
        name.push_str(title);
    }
    Some(format!("{name} (section {index}, inferred)"))
}

fn exposure(r: Record<'_>, section: usize) -> Option<String> {
    if (r.id, r.size, r.count) != (0x0186, 320, 40) {
        return None;
    }
    let block = r.data.chunks_exact(320).nth(section.checked_sub(1)?)?;
    let word = |at| u16::from_le_bytes([block[at], block[at + 1]]);
    let (f, num, den) = (word(288), word(290), word(292));
    let mut fields = Vec::new();
    if f > 0 && f < u16::MAX {
        fields.push(format!("F{}", f64::from(f) / 100.0));
    }
    if num > 0 && den > 0 && num < u16::MAX && den < u16::MAX {
        fields.push(if den == 1 {
            format!("{num} s")
        } else {
            format!("{num}/{den} s")
        });
    }
    (!fields.is_empty()).then(|| fields.join(" · "))
}

fn movie_value(r: Record<'_>) -> Option<Meaning> {
    match (r.id, r.size, r.count, r.data) {
        (0x0216, 1, 1, [raw]) => {
            let resolution = match raw {
                5 => "8K",
                6 | 9 => "4K",
                8 => "Full HD",
                _ => return None,
            };
            let group = BODY.usb_groups.iter().find(|g| g.ids == [r.id])?;
            let format = group.values.get(&records::hex(r.data))?;
            let mut result = inference("Movie resolution", resolution.into(), MOVIE_SOURCE);
            result
                .fields
                .push(("Movie file format".into(), format.clone()));
            result.source = format!("{MOVIE_SOURCE} · {}", group.source());
            Some(result)
        }
        (0x18c5, 4, 1, bytes) => {
            let rate = match u32::from_le_bytes(bytes.try_into().ok()?) {
                1 => "60p",
                3 => "30p",
                7 => "120p",
                _ => return None,
            };
            Some(inference("Recording frame rate", rate.into(), MOVIE_SOURCE))
        }
        _ => None,
    }
}

fn exposure_mode(r: Record<'_>) -> Option<Meaning> {
    let value = match (r.id, r.size, r.count, r.data) {
        (0x0ba3, 1, 1, [2]) => "Aperture priority",
        (0x0ba3, 1, 1, [4]) => "Manual",
        _ => return None,
    };
    Some(inference("Saved exposure mode", value.into(), PUBLIC))
}

fn memory_group(name: &str) -> bool {
    matches!(
        name,
        "ISO sensitivity"
            | "Preset white balance"
            | "Focus area"
            | "Focus mode"
            | "Subject recognition in AF"
            | "Color space"
            | "Shutter type"
            | "Live view setting effect"
            | "Creative Look"
    )
}

pub(in crate::profiles) fn record(scope: Scope<'_>, r: Record<'_>) -> Option<Meaning> {
    if !scope.matches_body() {
        return None;
    }
    if scope.section == 0 && matches!((r.id, r.size, r.count), (0x1a71 | 0x1a7b, 10, 10)) {
        let names = r
            .data
            .chunks_exact(10)
            .enumerate()
            .map(|(i, b)| format!("MR{} · {}", i + 1, records::text(b).unwrap_or("—")))
            .collect::<Vec<_>>()
            .join("\n");
        return Some(inference(
            "Additional memory titles (shooting mode unresolved)",
            names,
            "Four consecutive ten-title tables match the camera's four shooting modes. The two remaining tables were empty in both same-model samples.",
        ));
    }
    if scope.section == 0 && (r.id, r.size, r.count) == (0x0186, 320, 40) {
        let blocks: Vec<_> = (1..=40)
            .filter_map(|i| Some(format!("Block {i} · {}", exposure(r, i)?)))
            .collect();
        let value = if blocks.is_empty() {
            "No stored exposure values".into()
        } else {
            blocks.join("\n")
        };
        return Some(inference(
            "Stored apertures and shutter speeds (partial record)",
            value,
            PUBLIC,
        ));
    }
    let (kind, _, _) = slot(scope.section)?;
    if kind == "Movie" {
        if estimated_position(scope.section) {
            return None;
        }
        return movie_value(r);
    }
    if let Some(mode) = exposure_mode(r) {
        return Some(mode);
    }
    if (r.size, r.count) != (1, 1) {
        return None;
    }
    let name = if KELVIN.contains(&r.id) {
        "Stored color temperature"
    } else {
        let group = BODY
            .usb_groups
            .iter()
            .find(|g| memory_group(&g.name) && g.ids.contains(&r.id))?;
        if group.ids.len() == 1 {
            if group.name == "Creative Look" && !matches!(r.data, [0] | [10]) {
                return None;
            }
            let value = group.values.get(&records::hex(r.data))?;
            return Some(inference(&group.name, value.clone(), PUBLIC));
        }
        &group.name
    };
    Some(inference(
        name,
        "This record contributes to the combined memory setting.".into(),
        PUBLIC,
    ))
}

pub(in crate::profiles) fn highlights(
    scope: Scope<'_>,
    global: &[Record<'_>],
    rows: &[Record<'_>],
) -> Vec<Meaning> {
    if !scope.matches_body() || !(1..=40).contains(&scope.section) {
        return Vec::new();
    }
    let mut out = Vec::new();
    if let Some(value) = global.iter().find_map(|&r| exposure(r, scope.section)) {
        out.push(inference("Stored exposure", value, PUBLIC));
    }
    let slot = slot(scope.section);
    if out.is_empty() && slot.is_none_or(|(_, n, id)| title(global, id, n).is_none()) {
        return out;
    }
    out.extend(super::sony_looks::active(scope, rows));
    let Some((kind, _, _)) = slot else {
        return out;
    };
    out.extend(super::sony_focus_limits::selected_area(kind, rows));
    if kind == "Movie" {
        if !estimated_position(scope.section) {
            out.extend(rows.iter().filter_map(|&r| movie_value(r)));
        }
        return out;
    }
    out.extend(rows.iter().filter_map(|&r| exposure_mode(r)));
    let lookup = |ids: &[u16]| -> Option<Vec<u8>> {
        ids.iter()
            .map(|id| {
                let r = rows
                    .iter()
                    .find(|r| (r.id, r.size, r.count) == (*id, 1, 1))?;
                r.data.first().copied()
            })
            .collect()
    };
    for group in BODY.usb_groups.iter().filter(|g| memory_group(&g.name)) {
        let Some(bytes) = lookup(&group.ids) else {
            continue;
        };
        // Only Wide was independently identified in these saved focus-area records.
        if (group.name == "Focus area" && bytes.iter().any(|&b| b != 0))
            || (group.name == "Focus mode" && bytes.iter().any(|&b| b != 2))
            || (group.name == "Creative Look" && !matches!(bytes.as_slice(), [0] | [10]))
        {
            continue;
        }
        if group.name == "Preset white balance" && bytes == [11, 11] {
            out.push(inference(
                &group.name,
                "Color temperature/filter".into(),
                PUBLIC,
            ));
        } else if let Some(value) = group.values.get(&records::hex(&bytes)) {
            out.push(inference(&group.name, value.clone(), PUBLIC));
        }
    }
    if let Some(bytes) = lookup(&KELVIN)
        && let [a, b, c] = bytes.as_slice()
        && a == b
        && a == c
        && *a <= 74
    {
        out.push(inference(
            "Stored color temperature",
            format!("{} K", 2500 + 100 * u16::from(*a)),
            "The three saved-memory values agree. The public still memories support 4200–4800 K. USB measurements of the global color-temperature setting support 2500–9900 K in 100 K steps.",
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scope(section: usize) -> Scope<'static> {
        Scope {
            model: &BODY.model,
            file_version: &BODY.file_version,
            layout: &BODY.layout,
            section,
        }
    }

    fn row(id: u16, size: u16, count: u16, data: &[u8]) -> Record<'_> {
        Record {
            id,
            size,
            count,
            data,
            offset: 0,
        }
    }

    #[test]
    fn titles_and_saved_exposures_follow_the_physical_section() {
        let mut names = [0; 100];
        names[30..36].copy_from_slice(b"Surf 4");
        let mut blocks = vec![0; 320 * 40];
        let index = 12 * 320 + 288;
        blocks[index..index + 6].copy_from_slice(&[118, 2, 1, 0, 250, 0]);
        let global = [row(0x1a5d, 10, 10, &names), row(0x0186, 320, 40, &blocks)];
        assert_eq!(
            section_name(scope(0), &global, 13).unwrap(),
            "Still MR4 · Surf 4 (section 13, inferred)"
        );
        assert!(
            section_name(scope(0), &global, 20)
                .unwrap()
                .starts_with("Movie MR4 ")
        );
        for i in [0, 7, 27, 40] {
            assert!(section_name(scope(0), &global, i).is_none());
        }
        assert_eq!(
            section_name(scope(0), &global, 22).unwrap(),
            "Movie MR6 (section 22, inferred)"
        );
        assert_eq!(
            section_name(scope(0), &global, 26).unwrap(),
            "Movie MR10 (section 26, inferred)"
        );
        assert_eq!(
            highlights(scope(13), &global, &[])[0].fields[0].1,
            "F6.3 · 1/250 s"
        );
        assert!(highlights(scope(12), &global, &[]).is_empty());
        let mut unassigned = blocks.clone();
        let at = 6 * 320 + 288;
        unassigned[at..at + 6].copy_from_slice(&[118, 2, 1, 0, 250, 0]);
        assert_eq!(
            highlights(scope(7), &[row(0x0186, 320, 40, &unassigned)], &[])[0].fields[0].1,
            "F6.3 · 1/250 s"
        );
        assert!(exposure(row(0x017a, 320, 40, &blocks), 13).is_none());
        let other = Scope {
            layout: "different",
            ..scope(13)
        };
        assert!(section_name(other, &global, 13).is_none());
        assert!(highlights(other, &global, &[]).is_empty());
    }

    #[test]
    fn movie_values_require_a_known_section_shape_and_recorded_code() {
        for (value, label) in [(5, "8K"), (6, "4K"), (9, "4K"), (8, "Full HD")] {
            let raw = [value];
            let entry = row(0x0216, 1, 1, &raw);
            let m = record(scope(4), entry).unwrap();
            assert_eq!(m.status, Status::ProfileInference);
            assert_eq!(m.fields[0].1, label);
            assert!(record(scope(7), entry).is_none());
        }
        assert_eq!(
            record(scope(20), row(0x18c5, 4, 1, &[7, 0, 0, 0]))
                .unwrap()
                .fields[0]
                .1,
            "120p"
        );
        assert!(record(scope(20), row(0x18c5, 4, 1, &[0, 0, 0, 7])).is_none());
        assert!(record(scope(20), row(0x18c5, 1, 4, &[7, 0, 0, 0])).is_none());
    }

    #[test]
    fn an_untitled_template_or_a_mixed_iso_tuple_does_not_claim_a_saved_iso() {
        let mut rows = [0x0349, 0x0e2c, 0x1037, 0x1039].map(|id| row(id, 1, 1, &[5]));
        assert!(highlights(scope(1), &[], &rows).is_empty());
        let mut names = [0; 100];
        names[0] = b'A';
        let global = [row(0x1a5d, 10, 10, &names)];
        assert_eq!(
            highlights(scope(1), &global, &rows)[0].fields[0].1,
            "ISO 100"
        );
        rows[3].data = &[6];
        assert!(highlights(scope(1), &global, &rows).is_empty());
    }
}
