//! α7R VI global assignments. The owner confirmed that the photographed menus
//! and the saved profile had the same settings, and read the captions for still
//! upper 5/lower 6 and playback lower 1/lower 3 on the camera. A Fn code can
//! move within its own bank. Playback keys and Fn can encode an action differently.
use super::{Meaning, REFERENCE, Record, Scope, Status, sony_memory, sony_reference};

const SOURCE: &str = "α7R VI shortcut mapping from the camera menus and matching profile";

fn camera_label(id: u16, code: u32) -> Option<&'static str> {
    Some(match (id, code) {
        (0x045a, 0x011c) => "Creative Look",
        (0x045a, 0x0108) => "Metering Mode",
        (0x045a, 0x00d1) | (0x0466, 0x00d2) => "SteadyShot",
        (0x045a, 0x03c9) => "Face Memory",
        (0x045a, 0x000a) => "Image Quality Settings",
        (0x045a, 0x00c2) => "Anti-flicker Shoot.",
        (0x045a, 0x0117) => "White Balance",
        (0x045a, 0x035c) => "Not set",
        (0x045a, 0x010f) => "Wireless Flash",
        (0x045a, 0x03ca) => "Regist. Face Priority",
        (0x045a, 0x0121) => "Zebra Level",
        (0x045a, 0x0070) => "Rec. Media Settings",
        (0x0466, 0x0372) => "Follow Fnct Menu",
        (0x13c3, 0x04b4) => "Send",
        (0x13c3, 0x082b) => "Playback Filter Condition",
        (0x13c3, 0x09f7) | (0x0451, 0x0150) => "Protect",
        (0x13c3 | 0x044f, 0x0151) => "Rating",
        (0x13c3 | 0x0457 | 0x1334, 0x014d) => "Enlarge Image",
        (0x13c3 | 0x0456, 0x0162) => "Image Index",
        (0x13c3, 0x0371) => "FTP Trans. (This Img.)",
        (0x13c3, 0x015b) => "Photo Capture",
        (0x13c3, 0x082a) => "Play Set of Multi Media",
        (0x13c3, 0x0158) => "Crop",
        (0x13c3, 0x0159) => "Rotate",
        (0x13c3, 0x0163) => "Display as Group",
        (0x0459, 0x09c2) => "Function Menu",
        (0x0452, 0x0155) => "Delete",
        (0x1a39, 0x0e55) => "Illumination On",
        (0x0450 | 0x1a3b, 0x036b) => "Follow Custom",
        _ => return None,
    })
}

fn shortcut_reference_id(id: u16) -> Option<u16> {
    // Both keys enlarge on the owner's camera. In the published α7R VI
    // export, MOVIE (0x0457) follows shooting while AF-ON (0x1334) enlarges.
    // The latter's nine-record neighborhood also aligns with α1 II AF-ON.
    if id == 0x1334 {
        return Some(0x1244);
    }
    sony_reference::aligned_id(id)
}

fn reference_label(id: u16, index: Option<u16>, count: u16, code: u32) -> Option<&'static str> {
    let old = shortcut_reference_id(id)?;
    let rules = REFERENCE.rules.get(&(false, old, 4, count))?;
    let rule = rules.iter().find(|rule| rule.index == index)?;
    REFERENCE.tables[rule.table]
        .iter()
        .find(|(value, _)| *value == i64::from(code))
        .map(|(_, label)| label.as_str())
}

pub(super) fn record(scope: Scope<'_>, r: Record<'_>) -> Option<Meaning> {
    if !scope.matches_body_global() || r.size != 4 || r.data.len() != usize::from(r.count) * 4 {
        return None;
    }
    let (mode, button) = match (r.id, r.count) {
        (0x045a, 12) => ("Still", None),
        (0x0466, 12) => ("Movie", None),
        (0x13c3, 12) => ("Playback", None),
        (0x0456, 1) => ("Playback", Some("AEL Button")),
        (0x1334, 1) => ("Playback", Some("AF-ON Button")),
        (0x044f, 1) => ("Playback", Some("Custom Button 1")),
        (0x0451, 1) => ("Playback", Some("Custom Button 3")),
        (0x0459, 1) => ("Playback", Some("Fn Button")),
        (0x0452, 1) => ("Playback", Some("Custom Button 4")),
        (0x0457, 1) => ("Playback", Some("MOVIE Button")),
        (0x0450, 1) => ("Playback", Some("Custom Button 2")),
        (0x1a39, 1) => ("Still", Some("Illumination Button")),
        (0x1a3a, 1) => ("Movie", Some("Illumination Button")),
        (0x1a3b, 1) => ("Playback", Some("Illumination Button")),
        _ => return None,
    };
    let mut fields = Vec::with_capacity(usize::from(r.count));
    let mut field_statuses = Vec::with_capacity(usize::from(r.count));
    for (i, bytes) in r.data.chunks_exact(4).enumerate() {
        let code = u32::from_le_bytes(bytes.try_into().ok()?);
        let index = button.is_none().then_some(i as u16);
        let name = if let Some(button) = button {
            format!("Custom Key ({mode}): {button}")
        } else {
            let row = if i < 6 { "Upper" } else { "Lower" };
            format!("Fn Menu ({mode}): {row} {}", i % 6 + 1)
        };
        let (status, label) = if let Some(label) = camera_label(r.id, code) {
            (Status::Confirmed, label.to_owned())
        } else if let Some(label) = sony_reference::published_shortcut(r.id, code) {
            (Status::ProfileInference, label.to_owned())
        } else if let Some(label) = reference_label(r.id, index, r.count, code) {
            (Status::Reference, label.to_owned())
        } else {
            (Status::Unknown, format!("Unmapped shortcut (0x{code:04X})"))
        };
        fields.push((name, label));
        field_statuses.push(status);
    }
    let first = field_statuses[0];
    let status = if field_statuses.iter().all(|&s| s == first) {
        first
    } else {
        Status::Candidate
    };
    let reference_id = if field_statuses.contains(&Status::Reference) {
        shortcut_reference_id(r.id).map(|id| format!("0x{id:04X}"))
    } else {
        None
    };
    let source = match status {
        Status::Reference => REFERENCE.source.as_str(),
        Status::ProfileInference => sony_memory::PUBLIC,
        _ => SOURCE,
    };
    Some(Meaning {
        status,
        fields,
        field_statuses,
        source: source.into(),
        reference_id,
        conflict: None,
    })
}

#[cfg(test)]
mod tests {
    use super::super::{BODY, meaning};
    use super::*;

    fn scope() -> Scope<'static> {
        Scope {
            model: &BODY.model,
            file_version: &BODY.file_version,
            layout: &BODY.layout,
            section: 0,
        }
    }

    fn decode(id: u16, codes: &[u32]) -> Meaning {
        let bytes: Vec<u8> = codes.iter().flat_map(|code| code.to_le_bytes()).collect();
        let r = Record {
            id,
            count: codes.len() as u16,
            size: 4,
            data: &bytes,
            offset: 0,
        };
        meaning(scope(), r, None, None)
    }

    #[test]
    fn three_photographed_banks_decode_in_screen_order() {
        let still = decode(
            0x045a,
            &[
                0x11c, 0x108, 0xd1, 0x3c9, 0xa, 0xc2, 0x117, 0x35c, 0x10f, 0x3ca, 0x121, 0x70,
            ],
        );
        let mut movie_codes = [0x372; 12];
        movie_codes[2] = 0xd2;
        let movie = decode(0x0466, &movie_codes);
        let play = decode(
            0x13c3,
            &[
                0x4b4, 0x82b, 0x9f7, 0x151, 0x14d, 0x162, 0x371, 0x15b, 0x82a, 0x158, 0x159, 0x163,
            ],
        );
        for bank in [&still, &movie, &play] {
            assert_eq!(bank.status, Status::Confirmed);
            assert_eq!(bank.field_statuses, [Status::Confirmed; 12]);
            assert!(bank.reference_id.is_none());
        }
        assert_eq!(
            still.fields[4],
            (
                "Fn Menu (Still): Upper 5".into(),
                "Image Quality Settings".into()
            )
        );
        assert_eq!(
            still.fields[11],
            (
                "Fn Menu (Still): Lower 6".into(),
                "Rec. Media Settings".into()
            )
        );
        assert_eq!(
            play.fields[6],
            (
                "Fn Menu (Playback): Lower 1".into(),
                "FTP Trans. (This Img.)".into()
            )
        );
        assert_eq!(
            play.fields[8],
            (
                "Fn Menu (Playback): Lower 3".into(),
                "Play Set of Multi Media".into()
            )
        );
        assert_eq!(movie.fields[2].1, "SteadyShot");
        assert_eq!(
            movie
                .fields
                .iter()
                .filter(|(_, v)| v == "Follow Fnct Menu")
                .count(),
            11
        );
    }

    #[test]
    fn playback_rear_and_top_assignments_keep_key_specific_codes() {
        for (id, code, key, action) in [
            (0x0456, 0x0162, "AEL Button", "Image Index"),
            (0x1334, 0x014d, "AF-ON Button", "Enlarge Image"),
            (0x044f, 0x0151, "Custom Button 1", "Rating"),
            (0x0451, 0x0150, "Custom Button 3", "Protect"),
            (0x0459, 0x09c2, "Fn Button", "Function Menu"),
            (0x0452, 0x0155, "Custom Button 4", "Delete"),
            (0x0457, 0x014d, "MOVIE Button", "Enlarge Image"),
            (0x0450, 0x036b, "Custom Button 2", "Follow Custom"),
            (0x1a3b, 0x036b, "Illumination Button", "Follow Custom"),
        ] {
            let m = decode(id, &[code]);
            assert_eq!(m.status, Status::Confirmed);
            assert_eq!(
                m.fields,
                [(format!("Custom Key (Playback): {key}"), action.to_owned())]
            );
        }
        assert_ne!(decode(0x0451, &[0x09f7]).status, Status::Confirmed);
    }

    #[test]
    fn movie_and_af_on_decode_independently_when_their_assignments_differ() {
        let movie = decode(0x0457, &[0x036b]);
        assert_eq!(
            movie.fields,
            [(
                "Custom Key (Playback): MOVIE Button".into(),
                "Follow Custom".into()
            )]
        );
        assert_eq!(movie.status, Status::ProfileInference);
        let af_on = decode(0x1334, &[0x014d]);
        assert_eq!(
            af_on.fields,
            [(
                "Custom Key (Playback): AF-ON Button".into(),
                "Enlarge Image".into()
            )]
        );
        assert_eq!(af_on.status, Status::Confirmed);
        let other = decode(0x1334, &[0x036b]);
        assert_eq!(other.status, Status::Reference);
        assert_eq!(other.reference_id.as_deref(), Some("0x1244"));
        assert_eq!(decode(0x1a3b, &[0xdeadbeef]).status, Status::Unknown);
    }

    #[test]
    fn illumination_key_keeps_the_direct_assignment_and_the_two_follow_codes_separate() {
        for (id, code, mode, action, status) in [
            (
                0x1a39,
                0x0e55,
                "Still",
                "Illumination On",
                Status::Confirmed,
            ),
            (
                0x1a3a,
                0x035d,
                "Movie",
                "Follow Custom",
                Status::ProfileInference,
            ),
            (
                0x1a3b,
                0x036b,
                "Playback",
                "Follow Custom",
                Status::Confirmed,
            ),
        ] {
            let m = decode(id, &[code]);
            assert_eq!(
                m.fields,
                [(
                    format!("Custom Key ({mode}): Illumination Button"),
                    action.to_owned()
                )]
            );
            assert_eq!(m.field_statuses, [status]);
            assert_eq!(m.status, status);
        }
        for (id, unobserved) in [(0x1a39, 0x035d), (0x1a3a, 0x036b), (0x1a3b, 0x0e55)] {
            assert_eq!(decode(id, &[unobserved]).status, Status::Unknown);
        }
    }

    #[test]
    fn changed_profiles_preserve_per_slot_evidence_without_crossing_banks_or_layouts() {
        let mut codes = [0x035c; 12];
        codes[..4].copy_from_slice(&[0x0070, 0x013a, 0x001d, 0xdeadbeef]);
        let m = decode(0x045a, &codes);
        assert_eq!(m.status, Status::Candidate);
        assert_eq!(m.fields[0].1, "Rec. Media Settings");
        assert_eq!(
            m.field_statuses[..4],
            [
                Status::Confirmed,
                Status::ProfileInference,
                Status::Reference,
                Status::Unknown
            ]
        );
        assert_eq!(m.fields[3].1, "Unmapped shortcut (0xDEADBEEF)");
        assert_ne!(decode(0x0466, &codes).field_statuses[0], Status::Confirmed);
        let bytes = [0u8; 48];
        let r = Record {
            id: 0x045a,
            count: 12,
            size: 4,
            data: &bytes,
            offset: 0,
        };
        for other in [
            Scope {
                section: 1,
                ..scope()
            },
            Scope {
                layout: "other",
                ..scope()
            },
            Scope {
                model: "ILCE-1M2",
                ..scope()
            },
            Scope {
                file_version: "other",
                ..scope()
            },
        ] {
            assert!(record(other, r).is_none());
        }
        assert!(
            record(
                scope(),
                Record {
                    count: 6,
                    size: 8,
                    ..r
                }
            )
            .is_none()
        );
        assert!(
            record(
                scope(),
                Record {
                    data: &bytes[..44],
                    ..r
                }
            )
            .is_none()
        );
    }
}
