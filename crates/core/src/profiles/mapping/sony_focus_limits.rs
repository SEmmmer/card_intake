use super::{Meaning, Record, Scope, Status};

const WIDE: u16 = 0x01b6;
const ZONE: u16 = 0x01b8;
const CENTER: u16 = 0x01ba;
const EXPAND: u16 = 0x01c2;
const TRACK_CENTER: u16 = 0x01c8;
const XS: u16 = 0x13d8;
const XL: u16 = 0x13da;

// Complete checked lists on the owner's four pages. Each of these seven
// options has a distinct signature among the 24 flags in the real export.
const PAGES: [(usize, &[u16]); 4] = [
    (0, &[WIDE, ZONE, CENTER, XS]), // Ordinary still A
    (1, &[WIDE, XS, TRACK_CENTER]), // Still MR1
    (2, &[WIDE, ZONE, XL, XS]),     // Still MR2
    (4, &[WIDE, ZONE, EXPAND]),     // Movie MR1
];

pub(in crate::profiles) fn is_flag(id: u16) -> bool {
    id.is_multiple_of(2) && matches!(id, 0x01b6..=0x01d0 | 0x13d8..=0x13ea)
}

/// A saved selection uses a separate group of records from the checkboxes.
/// Require agreement between the family, both detailed encodings at every
/// orientation, and the matching enabled option in this particular memory.
pub(super) fn selected_area(kind: &str, rows: &[Record<'_>]) -> Option<Meaning> {
    let byte = |id| {
        let r = rows.iter().find(|r| r.id == id)?;
        match (r.size, r.count, r.data) {
            (1, 1, [value]) => Some(*value),
            _ => None,
        }
    };
    let first = byte(0x03a7)?;
    let (detail, alternate, flag, label) = match (kind, first) {
        ("Still", 5) => (9, 8, 0x13dc, "Custom 1"),
        ("Still", 6) => (14, 14, TRACK_CENTER, "Tracking: Center Fix"),
        ("Movie", 4) => (8, 11, EXPAND, "Expand Spot"),
        _ => return None,
    };
    let group = super::BODY
        .usb_groups
        .iter()
        .find(|g| g.name == "Focus area")?;
    if group.ids.len() != 22
        || byte(flag) != Some(0)
        || !group.ids.iter().all(|&id| {
            let expected = match id {
                0x03a7 | 0x0ea2..=0x0ea6 => first,
                0x0f80..=0x0f90 => detail,
                0x1043..=0x1053 => alternate,
                _ => return false,
            };
            byte(id) == Some(expected)
        })
    {
        return None;
    }
    Some(Meaning {
        status: Status::ProfileInference,
        fields: vec![("Focus area".into(), format!("{label} (inferred)"))],
        source: if label == "Custom 1" {
            "The public α7R VI SPLITS memory is documented as AF Custom 1. Its 22 selection bytes and enabled Custom 1 flag agree. https://www.amustard.com/underwater-settings-for-sony-a7r-vi/"
        } else {
            "All 22 saved focus-area bytes agree with the two α1 II numbering schemes and the checked option in this α7R VI memory. The owner's menu readouts cover the allowed areas. Confirmation of the active selection is pending."
        }.into(),
        ..Meaning::default()
    })
}

pub(super) fn record(scope: Scope<'_>, r: Record<'_>) -> Option<Meaning> {
    if !scope.matches_body() || scope.section > 40 || (r.size, r.count) != (1, 1) {
        return None;
    }
    let checked = match r.data {
        [0] => true,
        [1] => false,
        _ => return None,
    };
    let name = match r.id {
        WIDE => "Wide",
        ZONE => "Zone",
        CENTER => "Center Fix",
        EXPAND => "Expand Spot",
        TRACK_CENTER => "Tracking: Center Fix",
        XS => "Spot: XS",
        XL => "Spot: XL",
        _ => return None,
    };
    // Only still pages supplied evidence for tracking. Other banks retain
    // the physical flag as a cross-body reference.
    if r.id == TRACK_CENTER
        && scope.section != 0
        && !super::sony_memory::STILL.contains(&scope.section)
    {
        return None;
    }
    let mut matching = PAGES.iter().filter(|(section, enabled)| {
        (*section != 4 || r.id != TRACK_CENTER) && enabled.contains(&r.id) == checked
    });
    let (status, source) = if matching
        .clone()
        .any(|(section, _)| *section == scope.section)
    {
        (
            Status::Confirmed,
            "This flag and value match the owner's camera menu in the corresponding global or memory section.",
        )
    } else if matching.next().is_some() {
        (
            Status::ProfileInference,
            "This section's own flag matches a code witnessed in another α7R VI menu or memory.",
        )
    } else {
        // Wide was never unchecked in the four observations.
        return None;
    };
    Some(Meaning {
        status,
        fields: vec![(
            format!("Focus Area Limit: {name}"),
            if checked {
                "Allowed (ticked)"
            } else {
                "Excluded"
            }
            .into(),
        )],
        field_statuses: vec![status],
        source: source.into(),
        reference_id: super::sony_reference::aligned_id(r.id).map(|id| format!("0x{id:04X}")),
        ..Meaning::default()
    })
}

#[cfg(test)]
mod tests {
    use super::super::{BODY, meaning};
    use super::*;

    fn scope(section: usize) -> Scope<'static> {
        Scope {
            model: &BODY.model,
            file_version: &BODY.file_version,
            layout: &BODY.layout,
            section,
        }
    }

    fn flag(id: u16, data: &[u8]) -> Record<'_> {
        Record {
            id,
            size: 1,
            count: 1,
            data,
            offset: 0,
        }
    }

    #[test]
    fn estimated_selection_needs_all_copies_and_the_enabled_flag_in_the_same_memory() {
        for (kind, flag_id, family, main, alternate, label) in [
            (
                "Still",
                TRACK_CENTER,
                6,
                14,
                14,
                "Tracking: Center Fix (inferred)",
            ),
            ("Still", 0x13dc, 5, 9, 8, "Custom 1 (inferred)"),
            ("Movie", EXPAND, 4, 8, 11, "Expand Spot (inferred)"),
        ] {
            let codes = [[family], [main], [alternate]];
            let mut rows = vec![flag(flag_id, &[0])];
            for (ids, data) in [
                (vec![0x03a7, 0x0ea2, 0x0ea4, 0x0ea6], &codes[0]),
                ((0x0f80..=0x0f90).step_by(2).collect(), &codes[1]),
                ((0x1043..=0x1053).step_by(2).collect(), &codes[2]),
            ] {
                rows.extend(ids.into_iter().map(|id| flag(id, data)));
            }
            let estimate = selected_area(kind, &rows).unwrap();
            assert_eq!(estimate.status, Status::ProfileInference);
            assert_eq!(estimate.fields[0].1, label);
            assert!(
                selected_area(if kind == "Still" { "Movie" } else { "Still" }, &rows).is_none()
            );
            for i in 0..rows.len() {
                let old = rows[i];
                rows[i].data = &[1];
                assert!(selected_area(kind, &rows).is_none());
                rows[i] = old;
            }
            assert!(selected_area(kind, &rows[1..]).is_none());
            assert!(selected_area(kind, &rows[..rows.len() - 1]).is_none());
        }
    }

    #[test]
    fn four_measured_pages_decode_their_own_complete_checked_lists() {
        // Raw bytes in on-disk ID order, independently of the lookup table.
        let pages: [(usize, &[u8; 24], &[&str]); 4] = [
            (
                0,
                b"000111111111110111111111",
                &["Wide", "Zone", "Center Fix", "Spot: XS"],
            ),
            (
                1,
                b"011111111011110111111111",
                &["Wide", "Tracking: Center Fix", "Spot: XS"],
            ),
            (
                2,
                b"001111111111110011111111",
                &["Wide", "Zone", "Spot: XS", "Spot: XL"],
            ),
            (
                4,
                b"001111011111111111111111",
                &["Wide", "Zone", "Expand Spot"],
            ),
        ];
        for (section, bytes, expected) in pages {
            let ids = (0x01b6..=0x01d0)
                .step_by(2)
                .chain((0x13d8..=0x13ea).step_by(2));
            let mut checked = Vec::new();
            for (id, raw) in ids.zip(bytes) {
                let data = [raw - b'0'];
                let m = meaning(scope(section), flag(id, &data), None, None);
                let (name, value) = &m.fields[0];
                assert_eq!(
                    m.status,
                    if matches!(id, WIDE | ZONE | CENTER | EXPAND | XS | XL)
                        || (id == TRACK_CENTER && section != 4)
                    {
                        Status::Confirmed
                    } else {
                        Status::Reference
                    }
                );
                if value == "Allowed (ticked)" {
                    checked.push(name.strip_prefix("Focus Area Limit: ").unwrap().to_owned());
                } else {
                    assert_eq!(value, "Excluded");
                }
            }
            assert_eq!(checked, expected, "section {section}");
        }
    }

    #[test]
    fn other_bytes_banks_and_layouts_keep_their_own_evidence_level() {
        let resolve = |section, id, raw| meaning(scope(section), flag(id, &[raw]), None, None);
        let alternate = resolve(1, ZONE, 0);
        assert_eq!(alternate.status, Status::ProfileInference);
        assert_eq!(alternate.fields[0].1, "Allowed (ticked)");
        assert_eq!(
            resolve(13, TRACK_CENTER, 0).status,
            Status::ProfileInference
        );
        for section in [4, 7, 20, 40] {
            assert_eq!(resolve(section, TRACK_CENTER, 0).status, Status::Reference);
        }
        assert_eq!(resolve(1, WIDE, 1).status, Status::Reference);
        let unlisted = resolve(0, XS, 2);
        assert_eq!(unlisted.field_statuses, [Status::Unknown]);
        assert_eq!(unlisted.fields[0].1, "Unmapped value (2)");
        let r = flag(XS, &[0]);
        for other in [
            Scope {
                model: "ILCE-1M2",
                ..scope(0)
            },
            Scope {
                layout: "other",
                ..scope(0)
            },
            Scope {
                file_version: "other",
                ..scope(1)
            },
            scope(41),
        ] {
            assert!(record(other, r).is_none());
        }
        assert!(
            record(
                scope(0),
                Record {
                    count: 2,
                    data: &[0, 0],
                    ..r
                }
            )
            .is_none()
        );
        assert!(record(scope(0), Record { data: &[], ..r }).is_none());
    }
}
