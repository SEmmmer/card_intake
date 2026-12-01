//! Reversible edits on the measured α7R VI layout. The UI supplies menu values, never offsets.
use super::{BODY, Encoding, Record, Scope, Status, UsbGroup, records};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::ops::Range;

#[derive(Clone, Serialize)]
pub struct NumberRange {
    pub min: i64,
    pub max: i64,
    pub unit: String,
}

#[derive(Serialize)]
pub struct Control {
    pub name: String,
    pub value: String,
    pub choices: Vec<String>,
    pub range: Option<NumberRange>,
    pub text_limit: Option<usize>,
}

pub(in crate::profiles) struct Binding {
    pub control: Control,
    spans: Vec<Range<usize>>,
    encodings: BTreeMap<String, Vec<u8>>,
}

impl Binding {
    pub(super) fn look(name: String, offset: usize, current: i32, min: i32, max: i32) -> Self {
        Self {
            control: Control {
                name,
                value: current.to_string(),
                choices: Vec::new(),
                text_limit: None,
                range: Some(NumberRange {
                    min: min.into(),
                    max: max.into(),
                    unit: String::new(),
                }),
            },
            spans: std::iter::once(offset..offset + 4).collect(),
            encodings: BTreeMap::new(),
        }
    }
    fn group(group: &UsbGroup, rows: &[Record<'_>]) -> Option<Self> {
        let fields = group.records(rows)?;
        let old: Vec<_> = fields.iter().flat_map(|r| r.data.iter().copied()).collect();
        let meaning = group.observation(&old);
        let mut encodings: BTreeMap<String, Vec<u8>> = BTreeMap::new();
        let mut choices = Vec::new();
        let writable = group.linked_ids.is_empty() && meaning.status != Status::Candidate;
        if writable {
            for (hex, label) in group.values.iter().chain(&group.inferred) {
                if hex.len() != old.len() * 2 || !hex.is_ascii() {
                    continue;
                }
                let bytes = (0..hex.len())
                    .step_by(2)
                    .map(|i| u8::from_str_radix(&hex[i..i + 2], 16))
                    .collect::<Result<Vec<_>, _>>()
                    .ok()?;
                let distance = |v: &[u8]| old.iter().zip(v).filter(|(a, b)| a != b).count();
                if let Some(prior) = encodings.get(label) {
                    // Several observed tuples may denote the same value (e.g. Auto ISO).
                    // Prefer the tuple that preserves the most of this particular export.
                    if distance(prior) <= distance(&bytes) {
                        continue;
                    }
                } else {
                    choices.push(label.clone());
                }
                encodings.insert(label.clone(), bytes);
            }
        }
        let value = meaning.fields.into_iter().next()?.1;
        let range = group
            .scale
            .as_ref()
            .filter(|_| writable && fields.len() == 1)
            .map(|s| NumberRange {
                min: s.min,
                max: s.max,
                unit: s.unit.clone(),
            });
        Some(Self {
            control: Control {
                name: group.name.clone(),
                value,
                choices,
                range,
                text_limit: None,
            },
            spans: fields
                .iter()
                .map(|r| r.offset..r.offset + r.data.len())
                .collect(),
            encodings,
        })
    }

    fn text(name: String, start: usize, field: &[u8]) -> Self {
        Self {
            control: Control {
                name,
                value: records::text(field).unwrap_or_default().to_owned(),
                choices: Vec::new(),
                range: None,
                text_limit: Some(field.len() - 1),
            },
            spans: std::iter::once(start..start + field.len()).collect(),
            encodings: BTreeMap::new(),
        }
    }

    pub fn apply(&self, file: &mut [u8], value: &str) -> Result<(), String> {
        let field = &self.control;
        let width: usize = self.spans.iter().map(Range::len).sum();
        let encoded = if let Some(limit) = field.text_limit {
            let prefix = field.name == "Still photo filename prefix";
            if value.len() > limit
                || !value.bytes().all(|b| b == b' ' || b.is_ascii_graphic())
                || (prefix
                    && (value.len() != 3
                        || value.starts_with('_')
                        || !value
                            .bytes()
                            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')))
            {
                return Err(format!("Invalid characters or length for {}.", field.name));
            }
            let mut bytes = vec![0; width];
            bytes[..value.len()].copy_from_slice(value.as_bytes());
            bytes
        } else if let Some(bytes) = self.encodings.get(value) {
            bytes.clone()
        } else if let Some(scale) = &field.range {
            let n = value
                .strip_suffix(&scale.unit)
                .and_then(|s| s.parse::<i64>().ok())
                .filter(|n| {
                    (scale.min..=scale.max).contains(n) && format!("{n}{}", scale.unit) == value
                })
                .ok_or_else(|| format!("Choose a value within the range for {}.", field.name))?;
            let bytes = n
                .to_le_bytes()
                .get(..width)
                .ok_or("Invalid numeric field width.")?
                .to_vec();
            if records::signed(&bytes) != Some(n) {
                return Err("Value does not fit the record.".into());
            }
            bytes
        } else {
            return Err(format!(
                "No verified encoding for {} at this value.",
                field.name
            ));
        };
        if encoded.len() != width {
            return Err("The encoded value does not fit the record.".into());
        }
        let mut pos = 0;
        for span in &self.spans {
            let end = pos + span.len();
            file.get_mut(span.clone())
                .ok_or("Invalid record position.")?
                .copy_from_slice(&encoded[pos..end]);
            pos = end;
        }
        Ok(())
    }
}

// The six format-only exports all had these same 64 stored format settings.
// A format change also changed the active cadence and a 32-bit format companion.
const MOVIE_PRESETS: [(&str, u8, u32, u32, &str); 6] = [
    ("XAVC S HD", 8, 1, 1, "60p"),
    ("XAVC S 4K", 7, 8, 1, "60p"),
    ("XAVC HS 8K", 5, 8, 3, "30p"),
    ("XAVC HS 4K", 6, 8, 7, "120p"),
    ("XAVC S-I 4K", 9, 8, 1, "60p"),
    ("XAVC S-I HD", 10, 1, 1, "60p"),
];
pub(in crate::profiles) fn movie_rate(format: &str) -> Option<&'static str> {
    MOVIE_PRESETS.iter().find(|p| p.0 == format).map(|p| p.4)
}
fn movie_preset_binding(binding: &mut Binding, rows: &[Record<'_>]) {
    let mut hash = Sha256::new();
    for r in rows.iter().filter(|r| (0x0218..=0x0296).contains(&r.id)) {
        hash.update(r.id.to_le_bytes());
        hash.update(r.data);
    }
    if format!("{:x}", hash.finalize())
        != "a9ef850b05156d2746aa8c8220aafb3b3a972e603bd0839fcbfe9b749fc5cbf3"
    {
        return;
    }
    let Some(records) = [(0x0216, 1), (0x16ad, 4), (0x18c5, 4)]
        .iter()
        .map(|&(id, width)| {
            rows.iter()
                .find(|r| (r.id, r.size, r.count) == (id, width, 1))
        })
        .collect::<Option<Vec<_>>>()
    else {
        return;
    };
    let observed: Vec<_> = records
        .iter()
        .flat_map(|r| r.data.iter().copied())
        .collect();
    let encodings: BTreeMap<_, _> = MOVIE_PRESETS
        .iter()
        .map(|&(name, id, companion, rate, _)| {
            let mut bytes = vec![id];
            bytes.extend(companion.to_le_bytes());
            bytes.extend(rate.to_le_bytes());
            (name.to_owned(), bytes)
        })
        .collect();
    if encodings.get(&binding.control.value) != Some(&observed) {
        return;
    }
    binding.spans = records
        .iter()
        .map(|r| r.offset..r.offset + r.data.len())
        .collect();
    binding.control.choices = MOVIE_PRESETS.iter().map(|p| p.0.to_owned()).collect();
    binding.encodings = encodings;
}

pub(in crate::profiles) fn bindings(
    scope: Scope<'_>,
    rows: &[Record<'_>],
    ntsc: bool,
) -> Result<Vec<Binding>, String> {
    if !scope.matches_body_global() {
        return Err("Editing is available for the mapped α7R VI CAMSET layout.".into());
    }
    let mut bindings: Vec<_> = BODY
        .usb_groups
        .iter()
        .filter_map(|g| Binding::group(g, rows))
        .collect();
    let format = bindings
        .iter()
        .find(|b| b.control.name == "Movie file format")
        .map(|b| b.control.value.as_str());
    let active_hd = ntsc && format == Some("XAVC S HD");
    for b in &mut bindings {
        if b.control.name == "Movie file format" && ntsc {
            movie_preset_binding(b, rows);
        }
        if b.control.name == "Recording frame rate" && !active_hd
            || !ntsc
                && (b.control.name.contains("XAVC S HD")
                    || b.control.name == "S&Q capture frame rate")
        {
            b.control.choices.clear();
            b.encodings.clear();
        }
    }
    bindings.extend(super::sony_looks::bindings(rows));
    for rule in &BODY.global {
        let Some(record) = rows
            .iter()
            .find(|r| (r.id, r.size, r.count) == (rule.id, rule.size, rule.count))
        else {
            continue;
        };
        match rule.encoding {
            Encoding::Text => {
                bindings.push(Binding::text(rule.name.clone(), record.offset, record.data))
            }
            Encoding::Slots => {
                let kind = if rule.id == 0x1a5d { "Still" } else { "Movie" };
                for (i, field) in record
                    .data
                    .chunks_exact(usize::from(record.size))
                    .enumerate()
                {
                    bindings.push(Binding::text(
                        format!("{kind} MR{} title", i + 1),
                        record.offset + i * field.len(),
                        field,
                    ));
                }
            }
        }
    }
    Ok(bindings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scattered_edits_preserve_neighbor_bytes_and_prefer_the_nearest_observed_alias() {
        let group = UsbGroup {
            name: "Example".into(),
            ids: vec![1, 2],
            values: [
                ("0102", "Initial"),
                ("0103", "Alternate"),
                ("0000", "Alternate"),
            ]
            .into_iter()
            .map(|(key, value)| (key.into(), value.into()))
            .collect(),
            ..Default::default()
        };
        let first = Record {
            id: 1,
            size: 1,
            count: 1,
            offset: 1,
            data: &[1],
        };
        let second = Record {
            id: 2,
            size: 1,
            count: 1,
            offset: 4,
            data: &[2],
        };
        let binding = Binding::group(&group, &[second, first]).unwrap();
        let mut bytes = [42, 1, 43, 44, 2, 45];
        assert!(binding.apply(&mut bytes, "Unknown").is_err());
        binding.apply(&mut bytes, "Alternate").unwrap();
        assert_eq!(bytes, [42, 1, 43, 44, 3, 45]);
        assert!(Binding::group(&group, &[first, second, first]).is_none());
        assert!(Binding::group(&group, &[first, Record { count: 2, ..second }]).is_none());
    }

    #[test]
    fn title_and_filename_edits_stay_within_their_own_ascii_field() {
        let title = Binding::text("Movie MR5 title".into(), 2, &[0; 10]);
        let mut bytes = [0x55_u8; 14];
        title.apply(&mut bytes, "Night").unwrap();
        assert_eq!(&bytes[2..12], b"Night\0\0\0\0\0");
        assert_eq!([bytes[1], bytes[12]], [0x55; 2]);
        assert!(title.apply(&mut bytes, "夜景").is_err());
        assert!(title.apply(&mut bytes, "1234567890").is_err());
        let prefix = Binding::text("Still photo filename prefix".into(), 3, &[0; 4]);
        for invalid in ["_EM", "em_", "XY", "EM X"] {
            assert!(prefix.apply(&mut bytes, invalid).is_err());
        }
        prefix.apply(&mut bytes, "EM_").unwrap();
        assert_eq!(&bytes[3..7], b"EM_\0");
    }
}
