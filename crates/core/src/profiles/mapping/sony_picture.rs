//! Eight factory-numbered picture profiles exposed their current parameters in
//! ordinary A. Six parameters had distinguishing values across those presets.
use super::{Meaning, Record, Scope, Status, records};
use std::collections::BTreeMap;

const SLOTS: [usize; 8] = [1, 2, 3, 4, 5, 6, 10, 11];
// Every tested parameter appears in three equally shaped tables. Their values
// matched during selection. Selection alone cannot distinguish the copies' roles.
const BANKS: [u16; 3] = [0, 0x16, 0x2c];
const FIELDS: [(u16, u16, &str); 6] = [
    (0x0540, 1, "Gamma"),
    (0x0606, 1, "Knee mode"),
    (0x06cc, 4, "Manual knee point"),
    (0x070e, 4, "Manual knee slope"),
    (0x0750, 1, "Color mode"),
    (0x09a2, 4, "Detail level"),
];
const SOURCE: &str = "Read-only USB comparison of PP1–6, PP10 and PP11 on the α7R VI. The three stored copies matched the observed changes between presets. Their individual roles are unresolved.";
// Raw values by SLOTS from the eight-preset readback. Requiring the whole
// signature avoids naming an MR table from one common default.
const OBSERVED: [[i64; 8]; 6] = [
    [0, 1, 7, 7, 3, 4, 13, 2],
    [0, 0, 0, 0, 0, 0, 1, 0],
    [9500, 9500, 9500, 9500, 9500, 9500, 10000, 9500],
    [0, 5, 0, 0, 5, 5, 5, 0],
    [0, 1, 4, 5, 3, 3, 10, 2],
    [0, 0, 0, 0, 0, 0, 0, -5],
];

// These 13 controls were also read on the camera, but their values never
// varied between the eight presets. Their positions remain cross-model leads.
const REFERENCE_FIELDS: [(u16, u16, &str); 13] = [
    (0x04fe, 4, "Black level"),
    (0x0582, 1, "Black gamma range"),
    (0x05c4, 4, "Black gamma level"),
    (0x0648, 4, "Auto knee maximum point"),
    (0x068a, 1, "Auto knee sensitivity"),
    (0x0792, 4, "Saturation"),
    (0x07d4, 4, "Color phase"),
    (0x09e4, 1, "Detail adjust mode"),
    (0x0a26, 4, "Detail V/H balance"),
    (0x0a68, 1, "Detail B/W balance"),
    (0x0aaa, 4, "Detail limit"),
    (0x0aec, 4, "Detail crispening"),
    (0x0b2e, 4, "Highlight detail"),
];

fn label(base: u16, n: i64) -> Option<&'static str> {
    Some(match (base, n) {
        (0x0540 | 0x0750, 0) => "Movie",
        (0x0540 | 0x0750, 1) => "Still",
        (0x0540 | 0x0750, 2) => "S-Cinetone",
        (0x0540, 3) => "Cine1",
        (0x0540, 4) => "Cine2",
        (0x0540, 7) => "ITU709",
        (0x0540, 13) => "HLG2",
        (0x0750, 3) => "Cinema",
        (0x0750, 4) => "Pro",
        (0x0750, 5) => "ITU709 Matrix",
        (0x0750, 10) => "BT.2020",
        (0x0606, 0) => "Auto",
        (0x0606, 1) => "Manual",
        (0x06cc, 9500) => "95%",
        (0x06cc, 10000) => "100%",
        (0x070e | 0x09a2, 0) => "0",
        (0x070e, 5) => "5",
        (0x09a2, -5) => "-5",
        _ => return None,
    })
}

fn word(r: Record<'_>, slot: usize) -> Option<i64> {
    let bytes = r.data.chunks_exact(usize::from(r.size)).nth(slot - 1)?;
    records::signed(bytes)
}

fn meaning(name: String, value: String, status: Status) -> Meaning {
    Meaning {
        status,
        fields: vec![(name, value)],
        source: SOURCE.into(),
        ..Meaning::default()
    }
}

pub(super) fn record(scope: Scope<'_>, r: Record<'_>) -> Option<Meaning> {
    if !scope.matches_body() || scope.section > 40 || r.count != 11 {
        return None;
    }
    let i = FIELDS.iter().position(|&(base, size, _)| {
        size == r.size && BANKS.iter().any(|offset| base + offset == r.id)
    })?;
    let (base, _, name) = FIELDS[i];
    if scope.section != 0
        && !SLOTS
            .iter()
            .zip(OBSERVED[i])
            .all(|(&slot, n)| word(r, slot) == Some(n))
    {
        return None;
    }
    let bank = BANKS.iter().position(|offset| base + offset == r.id)? + 1;
    let mut status = Status::ProfileInference;
    let mut lines = Vec::with_capacity(SLOTS.len());
    for slot in SLOTS {
        let n = word(r, slot)?;
        let value = match label(base, n) {
            Some(s) => s.to_owned(),
            None => {
                status = Status::Candidate;
                format!("Untested value ({n})")
            }
        };
        lines.push(format!("PP{slot} · {value}"));
    }
    let mut result = meaning(
        format!("Picture Profile · {name} (table {bank})"),
        lines.join("\n"),
        status,
    );
    if scope.section != 0 {
        result.status = Status::GlobalMatch;
        result.source = "All eight named presets in this memory table match the α7R VI global readback signature. Which copy the camera uses on recall is unresolved.".into();
    }
    Some(result)
}

fn common_word(rows: &[Record<'_>], base: u16, width: u16, slot: usize) -> Option<i64> {
    let mut result = None;
    for offset in BANKS {
        let mut matches = rows
            .iter()
            .filter(|r| (r.id, r.size, r.count) == (base + offset, width, 11));
        let n = word(*matches.next()?, slot)?;
        if matches.next().is_some() || result.is_some_and(|v| v != n) {
            return None;
        }
        result = Some(n);
    }
    result
}

fn common(rows: &[Record<'_>], base: u16, width: u16, slot: usize) -> Option<&'static str> {
    label(base, common_word(rows, base, width, slot)?)
}

fn reference_value(base: u16, width: u16, slot: usize, n: i64) -> Option<String> {
    match base {
        0x0648 if (9000..=10000).contains(&n) && n % 100 == 0 => Some(format!("{}%", n / 100)),
        0x04fe if (-15..=15).contains(&n) => Some(n.to_string()),
        0x0792 if (-32..=32).contains(&n) => Some(n.to_string()),
        0x05c4 | 0x07d4 if (-7..=7).contains(&n) => Some(n.to_string()),
        0x0a26 if (-2..=2).contains(&n) => Some(n.to_string()),
        0x0aaa | 0x0aec if (0..=7).contains(&n) => Some(n.to_string()),
        0x0b2e if (0..=4).contains(&n) => Some(n.to_string()),
        0x0582 | 0x068a | 0x09e4 | 0x0a68 => {
            let old = super::sony_reference::aligned_id(base)?;
            let rule = super::REFERENCE
                .rules
                .get(&(false, old, width, 11))?
                .iter()
                .find(|r| r.index == Some((slot - 1) as u16))?;
            super::REFERENCE.tables[rule.table]
                .iter()
                .find(|(v, _)| *v == n)
                .map(|(_, label)| label.clone())
        }
        _ => None,
    }
}

pub(in crate::profiles) fn reference_details(
    scope: Scope<'_>,
    rows: &[Record<'_>],
) -> BTreeMap<String, Vec<(String, String)>> {
    let mut out = BTreeMap::new();
    if scope.matches_body_global() {
        for slot in SLOTS {
            let fields: Vec<_> = REFERENCE_FIELDS
                .iter()
                .filter_map(|&(base, width, name)| {
                    let n = common_word(rows, base, width, slot)?;
                    Some((name.into(), reference_value(base, width, slot, n)?))
                })
                .collect();
            if !fields.is_empty() {
                out.insert(format!("PP{slot}"), fields);
            }
        }
    }
    out
}

pub(in crate::profiles) fn details(
    scope: Scope<'_>,
    rows: &[Record<'_>],
) -> BTreeMap<String, Vec<(String, String)>> {
    let mut out = BTreeMap::new();
    if scope.matches_body_global() {
        for slot in SLOTS {
            let fields: Vec<_> = FIELDS
                .iter()
                .filter_map(|&(base, width, name)| {
                    Some((name.to_owned(), common(rows, base, width, slot)?.to_owned()))
                })
                .collect();
            if !fields.is_empty() {
                out.insert(format!("PP{slot}"), fields);
            }
        }
    }
    out
}

pub(in crate::profiles) fn presets(scope: Scope<'_>, rows: &[Record<'_>]) -> Option<Meaning> {
    if !scope.matches_body_global() {
        return None;
    }
    let presets: Vec<_> = SLOTS
        .into_iter()
        .filter_map(|slot| {
            Some(format!(
                "PP{slot} · {} / {}",
                common(rows, 0x0540, 1, slot)?,
                common(rows, 0x0750, 1, slot)?
            ))
        })
        .collect();
    (!presets.is_empty()).then(|| {
        meaning(
            "Stored Picture Profiles · gamma / color mode".into(),
            presets.join("\n"),
            Status::ProfileInference,
        )
    })
}

#[cfg(test)]
mod tests {
    use super::super::BODY;
    use super::*;
    #[test]
    fn only_named_slots_and_agreeing_tables_contribute_to_the_overview() {
        let scope = Scope {
            model: &BODY.model,
            file_version: &BODY.file_version,
            layout: &BODY.layout,
            section: 0,
        };
        let r = |id, data| Record {
            id,
            size: 1,
            count: 11,
            data,
            offset: 0,
        };
        let gamma = [0, 1, 7, 7, 3, 4, 15, 10, 10, 13, 2];
        let color = [0, 1, 4, 5, 3, 3, 11, 8, 9, 10, 2];
        let mut rows = vec![
            r(0x540, &gamma),
            r(0x556, &gamma),
            r(0x56c, &gamma),
            r(0x750, &color),
            r(0x766, &color),
            r(0x77c, &color),
        ];
        let value = presets(scope, &rows).unwrap().fields.remove(0).1;
        assert!(value.contains("PP10 · HLG2 / BT.2020"));
        assert!(!value.contains("PP7"));
        let mut disagree = gamma;
        disagree[9] = 0;
        rows[1] = r(0x556, &disagree);
        assert!(!presets(scope, &rows).unwrap().fields[0].1.contains("PP10"));
        assert_eq!(
            details(scope, &rows)["PP10"],
            vec![("Color mode".into(), "BT.2020".into())]
        );
        let knee: Vec<_> = (0..11).flat_map(|_| 9500i32.to_le_bytes()).collect();
        rows.extend(BANKS.map(|offset| Record {
            id: 0x06cc + offset,
            size: 4,
            count: 11,
            data: &knee,
            offset: 0,
        }));
        rows.extend(BANKS.map(|offset| r(0x0582 + offset, &[1; 11])));
        assert_eq!(
            reference_details(scope, &rows)["PP6"],
            [("Black gamma range".into(), "Middle".into())]
        );
        rows.push(r(0x0582, &[0; 11]));
        assert!(reference_details(scope, &rows).is_empty());
        assert_eq!(
            reference_value(0x0648, 4, 1, 10000).as_deref(),
            Some("100%")
        );
        assert_eq!(reference_value(0x0648, 4, 1, 10001), None);
        assert!(
            details(scope, &rows)["PP10"].contains(&("Manual knee point".into(), "95%".into()))
        );
        assert!(
            details(
                Scope {
                    section: 1,
                    ..scope
                },
                &rows
            )
            .is_empty()
        );
        let memory = Scope {
            section: 1,
            ..scope
        };
        assert_eq!(record(memory, rows[0]).unwrap().status, Status::GlobalMatch);
        assert!(record(memory, rows[1]).is_none());
    }
}
