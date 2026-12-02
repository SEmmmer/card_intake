//! A fixed Creative Look has one signed 32-bit value in each of eight arrays.
//! The selector's code and the array index use different orders.
use super::{Meaning, Record, Scope, Status};

struct Look {
    name: &'static str,
    code: u8,
    word: usize,
    observed: [i32; 8],
}

const fn look(name: &'static str, code: u8, word: usize, observed: [i32; 8]) -> Look {
    Look {
        name,
        code,
        word,
        observed,
    }
}

const NEUTRAL: [i32; 8] = [0, 0, 0, 0, 0, 4, 3, 1];
const LOOKS: [Look; 12] = [
    look("ST", 0, 0, NEUTRAL),
    look("PT", 1, 1, [0, 0, 0, 0, 0, 3, 3, 0]),
    look("NT", 2, 2, NEUTRAL),
    look("VV", 3, 3, NEUTRAL),
    look("VV2", 4, 4, [0, 0, 0, 0, 0, 4, 3, 8]),
    look("FL", 5, 5, NEUTRAL),
    look("IN", 8, 6, [0, 0, 0, 3, 0, 4, 3, 1]),
    look("SH", 9, 7, [0, 0, 0, 6, 0, 4, 3, 1]),
    look("BW", 10, 8, NEUTRAL),
    look("SE", 11, 9, NEUTRAL),
    look("FL2", 6, 16, [0, 0, 0, 1, 0, 4, 3, 1]),
    look("FL3", 7, 17, [0, 0, 0, 1, 0, 4, 3, 1]),
];
// The samples for ST include the endpoints and a middle reading of each scale.
const CONTROLS: [(u16, &str, &[i32]); 8] = [
    (0x0cf8, "Contrast", &[-9, 0, 9]),
    (0x0d1c, "Highlights", &[-9, 0, 9]),
    (0x0d40, "Shadows", &[-9, 0, 9]),
    (0x0d64, "Fade", &[0, 4, 9]),
    (0x0d88, "Saturation", &[-9, 0, 9]),
    (0x0dac, "Sharpness", &[0, 4, 9]),
    (0x0dd0, "Sharpness range", &[1, 3, 5]),
    (0x0df4, "Clarity", &[0, 1, 4, 9]),
];
const SOURCE: &str = "USB readback of eight adjustments for each of 12 named fixed Creative Looks. Array positions were identified by matching readbacks and isolated contrast changes.";

fn read(r: Record<'_>, index: usize, look: &Look) -> Option<(Status, i32)> {
    if (r.id, r.size, r.count) != (CONTROLS[index].0, 4, 18) {
        return None;
    }
    let at = 4 * look.word;
    let n = i32::from_le_bytes(r.data.get(at..at + 4)?.try_into().ok()?);
    let measured = CONTROLS[index].2;
    let witnessed = n == look.observed[index]
        || (look.word == 0 && measured.contains(&n))
        || (index == 0 && n == 1 && matches!(look.word, 2 | 3 | 4 | 5 | 8 | 9 | 16));
    let status = if witnessed {
        Status::Confirmed
    } else if (measured[0]..=*measured.last()?).contains(&n) {
        Status::Inferred
    } else {
        Status::Candidate
    };
    Some((status, n))
}

fn summary(
    scope: Scope<'_>,
    name: String,
    values: impl Iterator<Item = (String, Status, i32)>,
) -> Option<Meaning> {
    let mut status = Status::Confirmed;
    let mut lines = Vec::new();
    for (label, level, n) in values {
        let suffix = match level {
            Status::Candidate => {
                status = level;
                " (untested value)"
            }
            Status::Inferred => {
                if status == Status::Confirmed {
                    status = level;
                }
                " (inferred)"
            }
            _ => "",
        };
        lines.push(format!("{label} · {n}{suffix}"));
    }
    (!lines.is_empty()).then(|| Meaning {
        status: if scope.section > 0 && status != Status::Candidate { Status::GlobalMatch } else { status },
        fields: vec![(name, lines.join("\n"))],
        source: if scope.section == 0 { SOURCE } else {
            "This memory's own eight arrays use the fixed-style positions measured on the global controls. Independent α7R VI memories include distinct settings for BW and FL3."
        }.into(),
        ..Meaning::default()
    })
}

pub(super) fn bindings(rows: &[Record<'_>]) -> Vec<super::editor::Binding> {
    let mut bindings = Vec::new();
    for (i, &(id, name, limits)) in CONTROLS.iter().enumerate() {
        let Some(&row) = rows.iter().find(|r| r.id == id) else {
            continue;
        };
        for look in &LOOKS {
            if let Some((Status::Confirmed | Status::Inferred, n)) = read(row, i, look) {
                bindings.push(super::editor::Binding::look(
                    format!("{} · {name}", look.name),
                    row.offset + look.word * 4,
                    n,
                    limits[0],
                    limits[limits.len() - 1],
                ));
            }
        }
    }
    bindings
}

pub(super) fn record(scope: Scope<'_>, r: Record<'_>) -> Option<Meaning> {
    if !scope.matches_body() || scope.section > 40 {
        return None;
    }
    let i = CONTROLS.iter().position(|&(id, _, _)| id == r.id)?;
    summary(
        scope,
        format!("Creative Look · {} by style", CONTROLS[i].1),
        LOOKS.iter().filter_map(|look| {
            let (status, n) = read(r, i, look)?;
            Some((look.name.into(), status, n))
        }),
    )
}

pub(in crate::profiles) fn active(scope: Scope<'_>, rows: &[Record<'_>]) -> Option<Meaning> {
    if !scope.matches_body() || scope.section > 40 {
        return None;
    }
    let unique = |id| {
        let mut found = rows.iter().filter(|r| r.id == id);
        let only = *found.next()?;
        found.next().is_none().then_some(only)
    };
    let selector = unique(0x0386)?;
    if (selector.size, selector.count) != (1, 1) {
        return None;
    }
    let look = LOOKS.iter().find(|look| selector.data == [look.code])?;
    summary(
        scope,
        format!("Creative Look · {} adjustments", look.name),
        CONTROLS
            .iter()
            .enumerate()
            .filter_map(|(i, &(id, name, _))| {
                let (status, n) = read(unique(id)?, i, look)?;
                Some((name.into(), status, n))
            }),
    )
}

#[cfg(test)]
mod tests {
    use super::super::BODY;
    use super::*;

    #[test]
    fn fixed_looks_use_their_own_columns_and_leave_unnamed_columns_unassigned() {
        let scope = Scope {
            model: &BODY.model,
            file_version: &BODY.file_version,
            layout: &BODY.layout,
            section: 0,
        };
        let mut words = [0u8; 72];
        words[40..44].copy_from_slice(&9i32.to_le_bytes());
        words[64..68].copy_from_slice(&(-5i32).to_le_bytes());
        let control = Record {
            id: 0x0cf8,
            size: 4,
            count: 18,
            data: &words,
            offset: 0,
        };
        let mut selector = Record {
            id: 0x0386,
            size: 1,
            count: 1,
            data: &[6],
            offset: 0,
        };
        let m = active(scope, &[selector, control]).unwrap();
        assert_eq!(
            m.fields[0],
            (
                "Creative Look · FL2 adjustments".into(),
                "Contrast · -5 (inferred)".into()
            )
        );
        let row = record(scope, control).unwrap();
        assert_eq!(row.fields[0].1.lines().count(), 12);
        assert!(!row.fields[0].1.contains(" · 9"));
        let memory = Scope {
            section: 13,
            ..scope
        };
        let saved = active(memory, &[selector, control]).unwrap();
        assert_eq!(saved.status, Status::GlobalMatch);
        assert_eq!(saved.fields, m.fields);
        assert_eq!(record(memory, control).unwrap().status, Status::GlobalMatch);
        assert!(
            record(
                Scope {
                    layout: "other",
                    ..memory
                },
                control
            )
            .is_none()
        );
        assert!(
            record(
                scope,
                Record {
                    count: 17,
                    ..control
                }
            )
            .is_none()
        );
        selector.data = &[0x80];
        assert!(active(scope, &[selector, control]).is_none());
    }
}
