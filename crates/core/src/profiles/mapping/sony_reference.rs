use super::{Meaning, REFERENCE, Record, Scope, Status};

const PUBLIC: &str = "https://www.amustard.com/underwater-settings-for-sony-a7r-vi/";

// Produced by scripts/align-sony-profiles.py from the two published exports.
// Each run is unique in both layouts. Independent payload matches or distinct
// USB-tested controls corroborate its position (see the generator).
const RANGES: &[(u16, u16, u16)] = &[
    (0x0018, 0x0076, 0x0018),
    (0x010d, 0x0185, 0x0113),
    (0x01b0, 0x0309, 0x019a),
    (0x030b, 0x0316, 0x02f4),
    (0x0320, 0x0b82, 0x030b),
    (0x0b8b, 0x0c3f, 0x0b75),
    (0x0c45, 0x0c59, 0x0c2d),
    (0x0c5c, 0x0cd4, 0x0c46),
    (0x0e18, 0x0fd5, 0x0dde),
    (0x1035, 0x1063, 0x0fdc),
    (0x1066, 0x10a2, 0x1010),
    (0x116d, 0x1276, 0x108f),
    (0x1388, 0x13c3, 0x12ac),
    (0x13d8, 0x13ea, 0x12ff),
    (0x13ee, 0x142e, 0x1315),
    (0x1454, 0x146a, 0x1393),
    (0x1545, 0x1601, 0x147c),
    (0x167b, 0x16ad, 0x167c),
    (0x18bc, 0x18c8, 0x1903),
];

pub(super) fn aligned_id(id: u16) -> Option<u16> {
    // α1 II's shutter type would land here. Both the USB switch and nine
    // published still memories locate it at 0x02F1 on the α7R VI.
    if id == 0x02f3 {
        return None;
    }
    let &(lo, hi, start) = RANGES.get(RANGES.partition_point(|&(_, hi, _)| hi < id))?;
    (lo..=hi).contains(&id).then(|| start + (id - lo))
}

// Bounded candidates from joint global/MR shape, field order and upstream
// slot proofs. The offline alignment script rechecks these against both
// public layouts. Repeated defaults alone do not verify a label or value.
pub(super) fn structural_candidate(id: u16) -> Option<u16> {
    match id {
        0x007d => Some(0x0078),
        0x00c7 => Some(0x00cb),
        0x127c..=0x130c => Some(id - 0x00dd),
        0x1370..=0x1375 => Some(id - 0x00ee),
        0x1376..=0x1386 => Some(id - 0x00e8),
        0x13cf | 0x13d3 => Some(id - 0x00da),
        0x1430..=0x1452 if id.is_multiple_of(2) => Some(id - 0x00cd),
        0x148d..=0x14a3 if !id.is_multiple_of(2) => Some(id - 0x0090),
        0x153d | 0x153f | 0x1541 | 0x1543 | 0x1544 => Some(id - 0x00cb),
        0x1678 => Some(0x1672),
        0x16b2 | 0x1710 | 0x171c | 0x171e | 0x1720..=0x1722 | 0x1724 | 0x1728 | 0x172c | 0x1732 => {
            Some(id)
        }
        0x16ba..=0x16bf => Some(id + 3),
        0x16ef => Some(0x16f3),
        0x186b => Some(0x18a6),
        0x1874 | 0x1885 | 0x1888 => Some(id + 0x43),
        0x189f => Some(0x18e4),
        _ => None,
    }
}

pub(in crate::profiles) fn has_memory_menu_evidence(id: u16) -> bool {
    matches!(
        id,
        0x00c7
            | 0x030e
            | 0x0310
            | 0x0312
            | 0x0314
            | 0x0316
            | 0x0c55
            | 0x0c57
            | 0x0c59
            | 0x1010
            | 0x13ee..=0x146a | 0x16b2 | 0x171c | 0x171e | 0x1874 | 0x1885
    )
}

// Independent anchors identify the same single control in both layouts.
// Only transfer a measured or in-range same-model scalar into a memory.
pub(super) fn memory_scalar(scope: Scope<'_>, r: Record<'_>) -> Option<Meaning> {
    if !scope.matches_body()
        || !(1..=40).contains(&scope.section)
        || !matches!(r.id, 0x030e | 0x0312 | 0x0314 | 0x0c55 | 0x0c57 | 0x0c59)
        || r.data.len() != usize::from(r.size) * usize::from(r.count)
    {
        return None;
    }
    let id = aligned_id(r.id)?;
    let group = super::BODY
        .usb_groups
        .iter()
        .find(|g| g.ids == [r.id] && g.matches(r))?;
    let mut m = group.observation(r.data);
    match m.status {
        Status::Confirmed => (),
        Status::Inferred => m.fields[0].1.push_str(" (inferred)"),
        _ => return None,
    }
    m.status = Status::GlobalMatch;
    m.reference_id = Some(format!("0x{id:04X}"));
    m.source = "The memory stores its own scalar in a bounded run of the same controls on both bodies. The displayed value follows the α7R VI global measurement or scale.".into();
    Some(m)
}

pub(super) fn observed_menu(scope: Scope<'_>, r: Record<'_>) -> Option<Meaning> {
    if !scope.matches_body_global() || (r.size, r.count) != (1, 1) {
        return None;
    }
    let (status, name, value) = match (r.id, r.data) {
        (0x007d, [0]) => (
            Status::ProfileInference,
            "Airplane Mode (stored copy)",
            "On",
        ),
        (0x0417, [0]) => (Status::ProfileInference, "Airplane Mode", "On"),
        (0x0050, [4]) => (Status::ProfileInference, "Power Save Start Time", "1 Min."),
        (0x0495, [0]) => (Status::ProfileInference, "Finder Frame Rate", "Standard"),
        (0x0359, [1]) => (Status::Confirmed, "Exposure step", "0.3 EV"),
        (0x02ba, [0]) => (Status::Confirmed, "Movie file numbering", "Series"),
        (0x02bb, [3]) => (Status::Confirmed, "Movie file name format", "Date + Title"),
        (0x127d, [0]) => (
            Status::ProfileInference,
            "Touch panel · Shooting screen",
            "On",
        ),
        (0x127e, [1]) => (
            Status::ProfileInference,
            "Touch panel · Footer icon touch",
            "Off",
        ),
        (0x127f, [0]) => (
            Status::ProfileInference,
            "Touch panel · Swipe right",
            "Icon display: Left",
        ),
        (0x1280, [0]) => (
            Status::ProfileInference,
            "Touch panel · Swipe left",
            "Icon display: Right",
        ),
        (0x1281, [0]) => (
            Status::ProfileInference,
            "Touch panel · Icons when monitor flipped",
            "Flip",
        ),
        _ => return None,
    };
    let source = if status == Status::Confirmed {
        "Owner's α7R VI menu readout and the aligned record in the same export."
    } else if matches!(r.id, 0x0050 | 0x007d | 0x0417 | 0x0495) {
        PUBLIC
    } else {
        "The five readouts on the owner's shooting touch panel match this ordered set of α1 II reference fields. The two swipe directions have not varied independently."
    };
    Some(Meaning {
        status,
        fields: vec![(name.into(), value.into())],
        field_statuses: vec![status],
        source: source.into(),
        reference_id: aligned_id(r.id)
            .or_else(|| structural_candidate(r.id))
            .map(|id| format!("0x{id:04X}")),
        ..Meaning::default()
    })
}

// These Camset rules describe repeated whole elements rather than selecting a
// single index. Keep the working copy separate from the three recall slots.
pub(super) fn array_reference(scope: Scope<'_>, r: Record<'_>) -> Option<Meaning> {
    if !scope.matches_body_global() || r.data.len() != usize::from(r.size) * usize::from(r.count) {
        return None;
    }
    let candidate = structural_candidate(r.id);
    let old = aligned_id(r.id).or(candidate)?;
    let rule = REFERENCE
        .rules
        .get(&(false, old, r.size, r.count))?
        .first()?;
    let options = &REFERENCE.tables[rule.table];
    let mut fields = Vec::new();
    let mut field_statuses = Vec::new();
    let mut add = |name, value: Option<String>, bytes: &[u8]| {
        field_statuses.push(if value.is_some() {
            Status::Reference
        } else {
            Status::Unknown
        });
        fields.push((
            name,
            value.unwrap_or_else(|| format!("Unmapped value (0x{})", super::records::hex(bytes))),
        ));
    };
    match (r.id, r.size, r.count) {
        (0x0c1b | 0x0c1f | 0x0c2b | 0x0c51 | 0x0eba | 0x0ebe | 0x0ec2 | 0x0ec6 | 0x0eca, 1, 4) => {
            for (i, &byte) in r.data.iter().enumerate() {
                let slot = if i == 3 {
                    "Working copy".into()
                } else {
                    format!("Hold {}", i + 1)
                };
                add(
                    format!("{} · {slot}", rule.name),
                    options
                        .iter()
                        .find(|(n, _)| *n == i64::from(byte))
                        .map(|(_, label)| label.clone()),
                    &[byte],
                );
            }
        }
        (0x0b8b | 0x16ef, 1, 6)
        | (0x167b | 0x16a0, 256, 6)
        | (0x1681 | 0x1687 | 0x168d | 0x1693 | 0x172c | 0x1732, 4, 6) => {
            for (i, bytes) in r.data.chunks_exact(r.size.into()).enumerate() {
                let value = match r.size {
                    1 if r.id == 0x16ef => Some(format!("Stored code {}", bytes[0])),
                    1 => match bytes[0] {
                        0 => Some("Empty".into()),
                        1 => Some("Registered".into()),
                        _ => None,
                    },
                    4 => super::records::signed(bytes).map(|v| format!("Stored value {v}")),
                    _ => {
                        let end = bytes.iter().position(|&b| b == 0)?;
                        if bytes[end..].iter().any(|&b| b != 0) {
                            return None;
                        }
                        let text = std::str::from_utf8(&bytes[..end]).ok()?;
                        if text.chars().any(char::is_control) {
                            return None;
                        }
                        Some(if text.is_empty() { "—" } else { text }.into())
                    }
                };
                add(format!("{} · slot {}", rule.name, i + 1), value, bytes);
            }
        }
        (0x1888, 1, 4) => {
            for (index, byte) in r.data.iter().enumerate() {
                add(
                    format!("{} · element {}", rule.name, index + 1),
                    Some(format!("Stored code {byte}")),
                    &[*byte],
                );
            }
        }
        (0x159d | 0x1601, 4, 100) => {
            let mut entries = Vec::new();
            for bytes in r.data.chunks_exact(4) {
                let n = u32::from_le_bytes(bytes.try_into().ok()?);
                if r.id == 0x159d {
                    if n == 0 {
                        continue;
                    }
                    let date =
                        chrono::NaiveDate::from_ymd_opt((n >> 12) as i32, n >> 8 & 15, n & 255)?;
                    entries.push(date.to_string());
                } else {
                    match n {
                        1 => continue,
                        0x40000000 => entries.push("CLIP".into()),
                        0x40000064..=0x400003e7 => entries.push(format!("DCF {}", n & 0x3fffffff)),
                        _ => return None,
                    }
                }
            }
            add(
                rule.name.clone(),
                Some(if entries.is_empty() {
                    "None selected".into()
                } else {
                    entries.join(", ")
                }),
                &[],
            );
        }
        _ => return None,
    }
    if candidate.is_some() {
        for level in &mut field_statuses {
            if *level == Status::Reference {
                *level = Status::Candidate;
            }
        }
    }
    Some(Meaning {
        status: if candidate.is_some() || field_statuses.iter().all(|&s| s == Status::Unknown) {
            Status::Candidate
        } else {
            Status::Reference
        },
        fields,
        source: if candidate.is_some() {
            "Ordered global and MR shapes match this multi-slot table in the upstream reference. Slot meanings remain provisional on the 7RM6.".into()
        } else {
            REFERENCE.source.clone()
        },
        conflict: None,
        reference_id: Some(format!("0x{old:04X}")),
        field_statuses: if candidate.is_some() || field_statuses.contains(&Status::Unknown) {
            field_statuses
        } else {
            vec![]
        },
    })
}

// The two ordered menus in the published α7R VI export use different codes
// for some functions. Keep the record ID as part of the lookup.
pub(super) fn published_shortcut(id: u16, value: u32) -> Option<&'static str> {
    Some(match (id, value) {
        // In the published export MOVIE follows the shooting assignment
        // while playback AF-ON retains Enlarge Image.
        (0x0457, 0x036b) => "Follow Custom",
        // Both α7R VI exports store the movie follow-still code here. The
        // owner identified the effective action as Illumination On.
        (0x1a3a, 0x035d) => "Follow Custom",
        (0x045a | 0x0ca0, 0x00bc) => "Shutter Type",
        (0x045a | 0x0ca0, 0x010c) => "Flash Mode",
        (0x045a | 0x0ca0, 0x010f) => "Wireless Flash",
        (0x045a | 0x0ca0, 0x011c) => "Creative Look",
        (0x045a, 0x013a) => "Subject Recognition in AF",
        (0x045a, 0x012e) => "Focus Area",
        (0x045a, 0x013b) => "Recognition Target",
        (0x045a, 0x0821) => "Pre-Capture",
        (0x045a, 0x0117) => "White Balance",
        (0x045a, 0x00e8) | (0x0ca0, 0x00e7) => "Live View Display",
        (0x045a, 0x00f7) => "ISO",
        (0x045a, 0x03a7) => "Shooting Mode",
        (0x0ca0, 0x026e) => "Auto Review",
        (0x0ca0, 0x0129) => "AF with Shutter",
        _ => return None,
    })
}

pub(super) fn from_published_profile(scope: Scope<'_>, r: Record<'_>) -> Option<Meaning> {
    if !scope.matches_body_global() {
        return None;
    }
    let old = aligned_id(r.id)?;
    let rules = REFERENCE.rules.get(&(false, old, r.size, r.count))?;
    let fields = match (r.id, r.size, r.count) {
        (0x0b71, 47, 1) => {
            // Both α7R VI exports have different, cleanly terminated movie titles
            // here, next to (and distinct from) the measured still-file prefix.
            let end = r.data.iter().position(|&b| b == 0)?;
            if r.data.len() != 47
                || !r.data[..end].iter().all(|b| (0x20..=0x7e).contains(b))
                || r.data[end..].iter().any(|&b| b != 0)
            {
                return None;
            }
            let title = std::str::from_utf8(&r.data[..end]).ok()?;
            vec![(
                "Movie file title".into(),
                if title.is_empty() { "—" } else { title }.into(),
            )]
        }
        (0x0ca0 | 0x0ca7 | 0x0cae | 0x0cb5 | 0x0cbc | 0x0cc3, 4, 7) if r.data.len() == 28 => {
            let mut fields = Vec::new();
            let mut field_statuses = Vec::new();
            for (index, bytes) in r.data.chunks_exact(4).enumerate() {
                let value = u32::from_le_bytes(bytes.try_into().ok()?);
                let rule = rules.iter().find(|v| v.index == Some(index as u16))?;
                let (label, status) = if value == 2 {
                    ("(empty)".into(), Status::ProfileInference)
                } else if let Some(label) = published_shortcut(0x0ca0, value) {
                    (label.into(), Status::ProfileInference)
                } else if let Some((_, label)) = REFERENCE.tables[rule.table]
                    .iter()
                    .find(|(n, _)| *n == i64::from(value))
                {
                    (format!("{label} (α1 II reference)"), Status::Reference)
                } else {
                    (
                        format!("Unmapped shortcut (0x{value:04X})"),
                        Status::Unknown,
                    )
                };
                fields.push((rule.name.clone(), label));
                field_statuses.push(status);
            }
            let status = if field_statuses.contains(&Status::ProfileInference) {
                Status::ProfileInference
            } else if field_statuses.contains(&Status::Reference) {
                Status::Reference
            } else {
                Status::Candidate
            };
            return Some(Meaning {
                status,
                fields,
                field_statuses,
                source: PUBLIC.into(),
                reference_id: Some(format!("0x{old:04X}")),
                ..Meaning::default()
            });
        }
        (id, 4, 1) => {
            let value = u32::from_le_bytes(r.data.try_into().ok()?);
            let label = match (id, value) {
                (0x0424, 0x07b5) => "Switch Drive Mode",
                (0x0425, 0x07da) => "Switch Focus Area",
                (0x0426, 0x0367) => "Finder/Monitor Select",
                (0x0427, 0x010c) => "Flash Mode",
                (0x0432, 0x0339) => "AF On",
                (0x0433, 0x034e) => "Subject Recognition On/Off Toggle",
                _ => return None,
            };
            vec![(rules.first()?.name.clone(), label.into())]
        }
        _ => return None,
    };
    let owner_title = r.id == 0x0b71 && fields.first().is_some_and(|(_, title)| title == "EM_");
    Some(Meaning {
        status: if owner_title {
            Status::Confirmed
        } else {
            Status::ProfileInference
        },
        field_statuses: if owner_title {
            vec![Status::Confirmed]
        } else {
            vec![]
        },
        fields,
        source: if owner_title {
            "Owner read the movie title and filename preview on the camera."
        } else {
            PUBLIC
        }
        .into(),
        reference_id: Some(format!("0x{old:04X}")),
        ..Meaning::default()
    })
}

#[cfg(test)]
mod tests {
    use super::super::{BODY, reference};
    use super::*;

    fn scope(section: usize) -> Scope<'static> {
        Scope {
            model: &BODY.model,
            file_version: &BODY.file_version,
            layout: &BODY.layout,
            section,
        }
    }

    #[test]
    fn alignments_follow_shifted_ids_and_drop_an_experimentally_contradicted_name() {
        assert_eq!(aligned_id(0x0b70), Some(0x0b5b));
        assert_eq!(aligned_id(0x0ca0), Some(0x0c8a));
        assert_eq!(aligned_id(0x0e2c), Some(0x0df2));
        assert_eq!(aligned_id(0x0186), None);
        assert_eq!(aligned_id(0x02f3), None);
        assert_eq!(aligned_id(0x0052), Some(0x0052));
        assert_eq!(aligned_id(0x1043), Some(0x0fea));
        assert_eq!(aligned_id(0x16ad), Some(0x16ae));
        let r = Record {
            id: 0x02f3,
            size: 1,
            count: 1,
            data: &[2],
            offset: 0,
        };
        assert!(reference(scope(0), r).is_none());
        let m = reference(
            scope(0),
            Record {
                id: 0x029e,
                data: &[0],
                ..r
            },
        )
        .unwrap();
        assert_eq!(m.status, Status::Reference);
        assert_eq!(m.reference_id.as_deref(), Some("0x0288"));
        assert_eq!(m.fields[0].0, "Long Exposure NR");
    }

    #[test]
    fn movie_title_requires_its_global_shape_and_zero_padding() {
        let mut bytes = [0; 47];
        bytes[..3].copy_from_slice(b"EM_");
        let row = Record {
            id: 0x0b71,
            data: &bytes,
            size: 47,
            count: 1,
            offset: 0,
        };
        assert_eq!(
            from_published_profile(scope(0), row).unwrap().fields[0].1,
            "EM_"
        );
        assert!(from_published_profile(scope(1), row).is_none());
        assert!(
            from_published_profile(
                scope(0),
                Record {
                    data: &[1; 47],
                    ..row
                }
            )
            .is_none()
        );
        let mut dirty = bytes;
        dirty[7] = 1;
        assert!(
            from_published_profile(
                scope(0),
                Record {
                    data: &dirty,
                    ..row
                }
            )
            .is_none()
        );
    }

    #[test]
    fn compound_references_preserve_slots_and_reject_invalid_dates() {
        let r = Record {
            id: 0x0c2b,
            size: 1,
            count: 4,
            data: &[0, 1, 255, 0],
            offset: 0,
        };
        let holds = array_reference(scope(0), r).unwrap();
        assert_eq!(holds.fields.len(), 4);
        assert_eq!(holds.fields[1].1, "Large");
        assert_eq!(holds.field_statuses[2], Status::Unknown);
        assert!(holds.fields[3].0.ends_with("Working copy"));
        assert!(array_reference(scope(1), r).is_none());
        let bytes = |day: u32| {
            let mut data = [0; 400];
            data[..4].copy_from_slice(&((2024u32 << 12) | (2 << 8) | day).to_le_bytes());
            data
        };
        let valid = bytes(29);
        let date = Record {
            id: 0x159d,
            size: 4,
            count: 100,
            data: &valid,
            offset: 0,
        };
        assert_eq!(
            array_reference(scope(0), date).unwrap().fields[0].1,
            "2024-02-29"
        );
        assert!(
            array_reference(
                scope(0),
                Record {
                    data: &bytes(31),
                    ..date
                }
            )
            .is_none()
        );
    }

    #[test]
    fn bounded_runs_check_section_shape_value_and_evidence() {
        let row = Record {
            id: 0x0310,
            size: 1,
            count: 1,
            data: &[2],
            offset: 0,
        };
        for section in [0, 1, 40] {
            let m = reference(scope(section), row).unwrap();
            assert_eq!(m.status, Status::Reference);
            assert_eq!(m.fields[0].1, "Active");
            let invalid = reference(
                scope(section),
                Record {
                    data: &[255],
                    ..row
                },
            )
            .unwrap();
            assert_eq!(invalid.field_statuses, [Status::Unknown]);
        }
        assert!(reference(scope(41), row).is_none());
        assert!(reference(scope(1), Record { data: &[], ..row }).is_none());
        let word = Record {
            id: 0x1462,
            size: 4,
            data: &297i32.to_le_bytes(),
            ..row
        };
        assert!(reference(scope(0), word).is_none());
        let y = reference(scope(2), word).unwrap();
        assert_eq!(y.reference_id.as_deref(), Some("0x13A1"));
        assert!(y.fields[0].1.contains("297"));
        let orientation = reference(scope(2), Record { id: 0x1430, ..word }).unwrap();
        assert_eq!(orientation.status, Status::Candidate);
        let interval = Record {
            id: 0x0c55,
            size: 4,
            data: &3i32.to_le_bytes(),
            ..row
        };
        let m = memory_scalar(scope(2), interval).unwrap();
        assert_eq!(m.status, Status::GlobalMatch);
        assert_eq!(m.fields[0].1, "3 s (inferred)");
        assert!(memory_scalar(scope(0), interval).is_none());
        assert!(
            memory_scalar(
                scope(2),
                Record {
                    data: &99i32.to_le_bytes(),
                    ..interval
                }
            )
            .is_none()
        );
        for (id, byte, label) in [
            (0x0050, 4, "1 Min."),
            (0x007d, 0, "On"),
            (0x0417, 0, "On"),
            (0x0495, 0, "Standard"),
        ] {
            let rec = Record {
                id,
                data: &[byte],
                ..row
            };
            let m = observed_menu(scope(0), rec).unwrap();
            assert_eq!(m.fields[0].1, label);
            assert_eq!(m.status, Status::ProfileInference);
            assert!(observed_menu(scope(1), rec).is_none());
            assert!(
                observed_menu(
                    scope(0),
                    Record {
                        data: &[0xff],
                        ..rec
                    }
                )
                .is_none()
            );
        }
        let flags = reference(
            scope(0),
            Record {
                id: 0x16ba,
                data: &[0],
                ..row
            },
        )
        .unwrap();
        assert_eq!(flags.status, Status::Candidate);
        assert!(flags.fields[0].1.contains("Initial or unticked"));
        let slots = array_reference(
            scope(0),
            Record {
                id: 0x172c,
                size: 4,
                count: 6,
                data: &[0; 24],
                ..row
            },
        )
        .unwrap();
        assert_eq!(slots.field_statuses, [Status::Candidate; 6]);
        assert!(slots.fields[5].0.ends_with("slot 6"));
        for id in [0x017a, 0x13ec, 0x18bf] {
            assert!(reference(scope(1), Record { id, ..row }).is_none());
        }
    }

    #[test]
    fn drive_mode_ticks_and_aspect_markers_are_candidates_beside_their_anchors() {
        let tick = Record {
            id: 0x1497,
            size: 1,
            count: 1,
            data: &[1],
            offset: 0,
        };
        assert!(aligned_id(tick.id).is_none());
        let excluded = reference(scope(0), tick).unwrap();
        assert_eq!(excluded.status, Status::Candidate);
        assert_eq!(excluded.reference_id.as_deref(), Some("0x1407"));
        assert_eq!(
            excluded.fields,
            [(
                "Drive Mode Limit: Self-timer (Single)".to_owned(),
                "Excluded".to_owned()
            )]
        );
        assert!(reference(scope(0), Record { id: 0x1498, ..tick }).is_none());
        let level = Record {
            id: 0x1544,
            data: &[12],
            ..tick
        };
        let level = reference(scope(0), level).unwrap();
        assert_eq!(level.status, Status::Candidate);
        assert_eq!(
            level.fields,
            [("Aspect Marker Level (Playback)".to_owned(), "12".to_owned())]
        );
    }

    #[test]
    fn common_boolean_neighborhoods_remain_candidates() {
        let r = Record {
            id: 0x1282,
            size: 1,
            count: 1,
            data: &[1],
            offset: 0,
        };
        assert!(aligned_id(r.id).is_none());
        let candidate = reference(scope(0), r).unwrap();
        assert_eq!(candidate.status, Status::Candidate);
        assert_eq!(candidate.field_statuses, [Status::Candidate]);
        assert_eq!(candidate.fields[0].1, "Off");
        let new_code = reference(scope(0), Record { data: &[125], ..r }).unwrap();
        assert_eq!(new_code.field_statuses, [Status::Unknown]);
    }

    #[test]
    fn the_7rm6_does_not_inherit_the_a1ii_fifth_button() {
        let a1 = Scope {
            model: "ILCE-1M2",
            file_version: "4.00",
            layout: crate::profiles::records::A1II,
            section: 0,
        };
        for (a7_id, a1_id) in [(0x0428, 0x0413), (0x0442, 0x042d), (0x0453, 0x043e)] {
            let row = Record {
                id: a7_id,
                size: 4,
                count: 1,
                data: &[0x5c, 0x03, 0, 0],
                offset: 0,
            };
            assert!(reference(scope(0), row).is_none());
            let source = Record { id: a1_id, ..row };
            let original = reference(a1, source).unwrap();
            assert_eq!(original.status, Status::Documented);
            assert!(original.fields[0].0.ends_with("Custom Button 5"));
            assert!(
                reference(
                    Scope {
                        layout: "other",
                        ..scope(0)
                    },
                    source
                )
                .is_none()
            );
        }
    }

    #[test]
    fn shortcut_arrays_keep_verified_new_codes_cross_body_leads_and_unknowns_distinct() {
        let codes: [u32; 7] = [0xbc, 0x129, 0x6f, 0x11c, 0x10f, 0xe7, 0xabcdef];
        let bytes: Vec<_> = codes.iter().flat_map(|v| v.to_le_bytes()).collect();
        let r = Record {
            id: 0x0ca0,
            size: 4,
            count: 7,
            data: &bytes,
            offset: 0,
        };
        let result = from_published_profile(scope(0), r).unwrap();
        assert_eq!(result.status, Status::ProfileInference);
        assert_eq!(result.fields.len(), 7);
        assert_eq!(result.fields[0].1, "Shutter Type");
        assert_eq!(result.fields[2].1, "Format (α1 II reference)");
        assert_eq!(result.fields[6].1, "Unmapped shortcut (0xABCDEF)");
        for id in [0x0ca0, 0x0ca7, 0x0cae, 0x0cb5, 0x0cbc, 0x0cc3] {
            let page = from_published_profile(scope(0), Record { id, ..r }).unwrap();
            assert_eq!(page.field_statuses[1], Status::ProfileInference);
            assert_eq!(page.field_statuses[2], Status::Reference);
            assert_eq!(page.field_statuses[6], Status::Unknown);
            assert!(
                from_published_profile(
                    scope(0),
                    Record {
                        id,
                        data: &bytes[..24],
                        ..r
                    }
                )
                .is_none()
            );
        }
        assert!(from_published_profile(scope(1), r).is_none());
        assert!(
            from_published_profile(
                Scope {
                    layout: "other",
                    ..scope(0)
                },
                r
            )
            .is_none()
        );
    }
}
