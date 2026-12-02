use super::{Meaning, REFERENCE, Record, Scope, Status};

const PUBLIC: &str = "https://www.amustard.com/underwater-settings-for-sony-a7r-vi/";

// Produced by scripts/align-sony-profiles.py from the two published exports.
// Each run has a unique 19-record neighborhood in both layouts and independent
// matching payloads. This establishes a reference, not identical menu semantics.
const RANGES: &[(u16, u16, u16)] = &[
    (0x010d, 0x0185, 0x0113),
    (0x01b0, 0x0309, 0x019a),
    (0x0320, 0x0b82, 0x030b),
    (0x0b8b, 0x0c3f, 0x0b75),
    (0x0c5c, 0x0cd4, 0x0c46),
    (0x0e18, 0x0fd5, 0x0dde),
    (0x1066, 0x10a2, 0x1010),
    (0x116d, 0x1276, 0x108f),
    (0x1388, 0x13c3, 0x12ac),
    (0x1545, 0x1601, 0x147c),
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
        (0x0ca0, 4, 7) => {
            let mut fields = Vec::new();
            for (index, bytes) in r.data.chunks_exact(4).enumerate() {
                let value = u32::from_le_bytes(bytes.try_into().ok()?);
                let rule = rules.iter().find(|v| v.index == Some(index as u16))?;
                let label = published_shortcut(r.id, value)
                    .map(str::to_owned)
                    .unwrap_or_else(|| {
                        REFERENCE.tables[rule.table]
                            .iter()
                            .find(|(v, _)| *v == i64::from(value))
                            .map(|(_, name)| format!("{name} (α1 II reference)"))
                            .unwrap_or_else(|| format!("Unmapped shortcut (0x{value:04X})"))
                    });
                fields.push((rule.name.clone(), label));
            }
            fields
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
    Some(Meaning {
        status: Status::ProfileInference,
        fields,
        source: PUBLIC.into(),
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
