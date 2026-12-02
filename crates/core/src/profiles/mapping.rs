use super::records::{self, Record};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::Path;
use std::sync::LazyLock;
pub(super) mod editor;
pub(super) mod sony_looks;
pub(super) mod sony_memory;
pub(super) mod sony_picture;
mod sony_reference;
mod sony_shortcuts;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Documented,
    Confirmed,
    Inferred,
    ProfileInference,
    GlobalMatch,
    Reference,
    Linked,
    Candidate,
    Unknown,
}

#[derive(Debug, Serialize)]
pub struct Meaning {
    pub status: Status,
    pub fields: Vec<(String, String)>,
    /// When a shortcut record mixes evidence, each status belongs to the field at the same index.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub field_statuses: Vec<Status>,
    pub source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reference_id: Option<String>,
}

impl Default for Meaning {
    fn default() -> Self {
        Self {
            status: Status::Unknown,
            fields: Vec::new(),
            field_statuses: Vec::new(),
            source: String::new(),
            reference_id: None,
        }
    }
}

#[derive(Deserialize)]
struct BodyMap {
    model: String,
    file_version: String,
    layout: String,
    global: Vec<BodyRule>,
    usb_source: String,
    usb_groups: Vec<UsbGroup>,
}
#[derive(Default, Deserialize)]
struct UsbGroup {
    name: String,
    ptp: Option<String>,
    ids: Vec<u16>,
    #[serde(default)]
    linked_ids: Vec<u16>,
    note: Option<String>,
    source_url: Option<String>,
    inference_source: Option<String>,
    #[serde(default)]
    shapes: BTreeMap<u16, (u16, u16)>,
    values: BTreeMap<String, String>,
    #[serde(default)]
    inferred: BTreeMap<String, String>,
    #[serde(default)]
    from_profiles: BTreeMap<String, String>,
    #[serde(default)]
    unlabeled: BTreeMap<String, String>,
    scale: Option<Scale>,
    #[serde(default)]
    flags: Vec<String>,
}

#[derive(Deserialize)]
struct Scale {
    min: i64,
    max: i64,
    unit: String,
}

impl UsbGroup {
    fn records<'a>(&self, rows: &[Record<'a>]) -> Option<Vec<Record<'a>>> {
        self.ids
            .iter()
            .map(|id| {
                let mut matches = rows.iter().copied().filter(|r| r.id == *id);
                let record = matches.next()?;
                (matches.next().is_none() && self.matches(record)).then_some(record)
            })
            .collect()
    }

    fn source(&self) -> String {
        let mut source = self.ptp.as_ref().map_or_else(
            || BODY.usb_source.clone(),
            |id| format!("{} · PTP {id}", BODY.usb_source),
        );
        for detail in self.note.iter().chain(&self.source_url) {
            source.push_str(" · ");
            source.push_str(detail);
        }
        source
    }

    fn matches(&self, r: Record<'_>) -> bool {
        self.ids.contains(&r.id)
            && (r.size, r.count) == self.shapes.get(&r.id).copied().unwrap_or((1, 1))
    }

    fn observation(&self, bytes: &[u8]) -> Meaning {
        let key = records::hex(bytes);
        let (status, value) = if let Some(value) = self.values.get(&key) {
            (Status::Confirmed, value.clone())
        } else if let Some(value) = self.inferred.get(&key) {
            (Status::Inferred, value.clone())
        } else if let Some(value) = self.from_profiles.get(&key) {
            (Status::ProfileInference, value.clone())
        } else if let Some(code) = self.unlabeled.get(&key) {
            (
                Status::Candidate,
                format!("USB value {code} · menu label unverified"),
            )
        } else if !self.flags.is_empty()
            && self.flags.len() == bytes.len()
            && bytes.iter().all(|b| *b <= 1)
            && bytes.contains(&1)
        {
            let selected = self
                .flags
                .iter()
                .zip(bytes)
                .filter(|(_, b)| **b == 1)
                .map(|(flag, _)| flag.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            (Status::ProfileInference, selected)
        } else if let Some(scale) = &self.scale
            && self.ids.len() == 1
            && let Some(number) = records::signed(bytes)
            && (scale.min..=scale.max).contains(&number)
        {
            (Status::Inferred, format!("{number}{}", scale.unit))
        } else {
            (Status::Candidate, format!("Untested combination ({key})"))
        };
        Meaning {
            status,
            fields: vec![(self.name.clone(), value)],
            source: if self.from_profiles.contains_key(&key) && status == Status::ProfileInference {
                self.inference_source
                    .as_deref()
                    .unwrap_or(sony_memory::PUBLIC)
                    .into()
            } else if status == Status::ProfileInference {
                format!(
                    "{} · individual flags measured independently",
                    self.source()
                )
            } else {
                self.source()
            },
            ..Meaning::default()
        }
    }
}
#[derive(Deserialize)]
struct BodyRule {
    id: u16,
    size: u16,
    count: u16,
    name: String,
    encoding: Encoding,
    status: Status,
    source: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Encoding {
    Text,
    Slots,
}
static BODY: LazyLock<BodyMap> = LazyLock::new(|| {
    let mut body: BodyMap = serde_json::from_str(include_str!("mapping/ilce-7rm6-1.00.json"))
        .expect("bundled α7R VI mapping");
    let ordinary_a: Vec<UsbGroup> =
        serde_json::from_str(include_str!("mapping/ilce-7rm6-a-mode.json"))
            .expect("bundled α7R VI shooting controls");
    body.usb_groups.extend(ordinary_a);
    body
});

#[derive(Deserialize)]
struct ReferenceData {
    source: String,
    tables: Vec<Vec<(i64, String)>>,
    rules: Vec<ReferenceRule>,
}
#[derive(Deserialize)]
struct ReferenceRule {
    id: u16,
    size: u16,
    count: u16,
    name: String,
    table: usize,
    index: Option<u16>,
    #[serde(default)]
    in_set: bool,
    #[serde(default)]
    shared: bool,
}
struct Reference {
    source: String,
    tables: Vec<Vec<(i64, String)>>,
    rules: HashMap<(bool, u16, u16, u16), Vec<ReferenceRule>>,
}
static REFERENCE: LazyLock<Reference> = LazyLock::new(|| {
    let data: ReferenceData = serde_json::from_str(include_str!("mapping/ilce-1m2-4.00.json"))
        .expect("bundled α1 II mapping");
    let mut rules = HashMap::<_, Vec<_>>::new();
    for rule in data.rules {
        rules
            .entry((rule.in_set, rule.id, rule.size, rule.count))
            .or_default()
            .push(rule);
    }
    Reference {
        source: data.source,
        tables: data.tables,
        rules,
    }
});

#[derive(Clone, Copy)]
pub(super) struct Scope<'a> {
    pub model: &'a str,
    pub file_version: &'a str,
    pub layout: &'a str,
    pub section: usize,
}

impl Scope<'_> {
    pub fn key(self, r: Record<'_>, occurrence: usize) -> String {
        format!(
            "{}/{}/{}/section-{}/0x{:04X}/{}x{}/{}",
            self.model,
            self.file_version,
            self.layout,
            self.section,
            r.id,
            r.size,
            r.count,
            occurrence
        )
    }

    fn matches_body_global(self) -> bool {
        self.section == 0 && self.matches_body()
    }

    fn matches_body(self) -> bool {
        self.model == BODY.model
            && self.file_version == BODY.file_version
            && self.layout == BODY.layout
    }
}

pub(super) fn built_in(scope: Scope<'_>, r: Record<'_>) -> Option<Meaning> {
    if !scope.matches_body_global() {
        return None;
    }
    let rule = BODY
        .global
        .iter()
        .find(|v| (v.id, v.size, v.count) == (r.id, r.size, r.count))?;
    let value = match rule.encoding {
        Encoding::Text => records::text(r.data).unwrap_or("—").to_owned(),
        Encoding::Slots => r
            .data
            .chunks_exact(r.size as usize)
            .enumerate()
            .map(|(i, b)| format!("MR{} · {}", i + 1, records::text(b).unwrap_or("—")))
            .collect::<Vec<_>>()
            .join("\n"),
    };
    Some(Meaning {
        status: rule.status,
        fields: vec![(rule.name.clone(), value)],
        source: rule.source.clone(),
        ..Meaning::default()
    })
}

/// Each tested control changed several bytes in separate global records.
/// Only the complete observed combination identifies a tested value.
pub(super) fn usb_groups(scope: Scope<'_>, rows: &[Record<'_>]) -> Vec<Meaning> {
    if !scope.matches_body_global() {
        return Vec::new();
    }
    BODY.usb_groups
        .iter()
        .filter_map(|group| {
            let bytes: Vec<u8> = group
                .records(rows)?
                .iter()
                .flat_map(|r| r.data.iter().copied())
                .collect();
            Some(group.observation(&bytes))
        })
        .collect()
}

/// On this layout a repeated ID can have different meanings in a memory and in
/// the global setup. Offer an encoding match only when at least two distinct
/// complete tuples in this file were both measured on the global controls.
pub(super) fn memory_matches(
    scope: Scope<'_>,
    sections: &[Vec<Record<'_>>],
) -> HashMap<u16, Meaning> {
    let mut out = HashMap::new();
    if scope.section == 0 || !scope.matches_body() {
        return out;
    }
    let by_section: Vec<_> = sections
        .iter()
        .skip(1)
        .map(|rows| {
            let mut lookup = HashMap::new();
            for &r in rows {
                lookup
                    .entry(r.id)
                    .and_modify(|hit| *hit = None)
                    .or_insert(Some(r));
            }
            lookup
        })
        .collect();
    for group in &BODY.usb_groups {
        let tuple = |section: &HashMap<u16, Option<Record<'_>>>| {
            let mut bytes = Vec::new();
            for id in &group.ids {
                let r = section.get(id).copied().flatten()?;
                if !group.matches(r) {
                    return None;
                }
                bytes.extend_from_slice(r.data);
            }
            Some(records::hex(&bytes))
        };
        let Some(selected) = by_section.get(scope.section - 1).and_then(&tuple) else {
            continue;
        };
        let Some(label) = group.values.get(&selected) else {
            continue;
        };
        if !by_section
            .iter()
            .filter_map(tuple)
            .any(|other| other != selected && group.values.contains_key(&other))
        {
            continue;
        }
        for &id in &group.ids {
            out.entry(id).or_insert_with(|| Meaning {
                status: Status::GlobalMatch,
                fields: vec![(group.name.clone(),label.clone())],
                source: "At least two memory values in this file match complete encodings measured in still-photo A. The function in this memory is unverified.".into(),
                ..Meaning::default()
            });
        }
    }
    out
}

fn usb_member(scope: Scope<'_>, r: Record<'_>) -> Option<Meaning> {
    if !scope.matches_body_global() {
        return None;
    }
    let Some(group) = BODY.usb_groups.iter().find(|g| g.matches(r)) else {
        let group = BODY.usb_groups.iter().find(|g| {
            g.linked_ids.contains(&r.id)
                && g.shapes.get(&r.id).copied().unwrap_or((1, 1)) == (r.size, r.count)
        })?;
        return Some(Meaning {
            status: Status::Linked,
            fields: vec![(
                group.name.clone(),
                "Changing this setting also changed this record. Its individual role is unverified.".into(),
            )],
            source: group.source(),
            ..Meaning::default()
        });
    };
    if group.ids.len() == 1 {
        return Some(group.observation(r.data));
    }
    let ids = group
        .ids
        .iter()
        .map(|id| format!("0x{id:04X}"))
        .collect::<Vec<_>>()
        .join(", ");
    Some(Meaning {
        status: Status::Linked,
        fields: vec![(
            format!("{} (linked global record)", group.name),
            format!("Observed together in {ids}. The role of each record is unverified."),
        )],
        source: group.source(),
        ..Meaning::default()
    })
}

fn reference(scope: Scope<'_>, r: Record<'_>) -> Option<Meaning> {
    let exact =
        scope.model == "ILCE-1M2" && scope.file_version == "4.00" && scope.layout == records::A1II;
    let memory = scope.section != 0;
    let aligned = scope.matches_body();
    let id = if aligned {
        sony_reference::aligned_id(r.id)?
    } else {
        r.id
    };
    let key = |memory| (memory, id, r.size, r.count);
    let memory_specific = memory && REFERENCE.rules.contains_key(&key(true));
    // These α1 II global assignments refer to a physical C5 button absent on the α7R VI.
    if scope.model == BODY.model && !memory_specific && matches!(id, 0x0413 | 0x042d | 0x043e) {
        return None;
    }
    let rules = REFERENCE.rules.get(&key(memory_specific))?;
    let mut fields = Vec::new();
    let mut seen_value = true;
    for rule in rules {
        if memory && !memory_specific && !rule.shared {
            continue;
        }
        // A name from a different body is only a lead. Don't transfer byte offsets,
        // composite fields or interpretations of an unlisted numeric value.
        if !exact && !aligned && (r.count != 1 || r.size > 8 || rule.index.is_some()) {
            continue;
        }
        if aligned && rule.index.is_some_and(|index| index >= 0x8000) {
            continue;
        }
        let number = match rule.index {
            Some(i) if i >= 0x8000 => {
                let at = usize::from(i - 0x8000);
                r.data.get(at..at + 2).and_then(records::signed)
            }
            Some(i) => {
                let width = usize::from(r.size);
                let at = usize::from(i) * width;
                r.data.get(at..at + width).and_then(records::signed)
            }
            None if r.count == 1 => records::signed(r.data),
            _ => None,
        };
        let options = &REFERENCE.tables[rule.table];
        let value = match number {
            Some(n) => match options.iter().find(|v| v.0 == n) {
                Some((_, label)) => label.clone(),
                None if aligned && options.is_empty() => format!("Raw signed value {n}"),
                None if !exact => continue,
                None if options.is_empty() => n.to_string(),
                None => {
                    seen_value = false;
                    format!("Unmapped value ({n})")
                }
            },
            None if exact => {
                seen_value = false;
                "See raw data".into()
            }
            None => continue,
        };
        let name = match rule.index {
            Some(i) if aligned && r.count > 1 && i < r.count => {
                format!("{} · element {}", rule.name, i + 1)
            }
            _ => rule.name.clone(),
        };
        fields.push((name, value));
    }
    if fields.is_empty() {
        return None;
    }
    Some(Meaning {
        status: if !exact {
            Status::Reference
        } else if seen_value {
            Status::Documented
        } else {
            Status::Candidate
        },
        fields,
        source: REFERENCE.source.clone(),
        reference_id: aligned.then(|| format!("0x{id:04X}")),
        ..Meaning::default()
    })
}

pub(super) const FLASH_LABEL_CONFLICT: &str = "Local mapping conflicts with the α7R VI flash compensation test. Record 0x0359 stayed at 01 while 0x036E tracked −3, 0 and +3 EV.";

pub(super) fn meaning(
    scope: Scope<'_>,
    record: Record<'_>,
    owner: Option<&Entry>,
    memory_match: Option<Meaning>,
) -> Meaning {
    if let Some(entry) = owner {
        let mapped = entry.values.get(&value_key(record.data));
        if scope.matches_body_global()
            && (record.id, record.size, record.count) == (0x0359, 1, 1)
            && entry.name.eq_ignore_ascii_case("Flash compensation")
            && let Some(value) = mapped
        {
            return Meaning {
                status: Status::Candidate,
                fields: vec![(entry.name.clone(), value.clone())],
                source: FLASH_LABEL_CONFLICT.into(),
                ..Meaning::default()
            };
        }
        // Keep verified decoders for other values of the same record.
        if mapped.is_none()
            && let Some(known) = built_in(scope, record)
                .or_else(|| usb_member(scope, record).filter(|m| m.status == Status::Confirmed))
                .or_else(|| {
                    sony_shortcuts::record(scope, record).filter(|m| m.status == Status::Confirmed)
                })
        {
            return known;
        }
        return Meaning {
            status: if mapped.is_some() {
                Status::Confirmed
            } else {
                Status::Candidate
            },
            fields: vec![(
                entry.name.clone(),
                mapped
                    .cloned()
                    .unwrap_or_else(|| "New raw value · please confirm".into()),
            )],
            source: "Local mapping".into(),
            ..Meaning::default()
        };
    }
    built_in(scope, record)
        .or_else(|| usb_member(scope, record))
        .or_else(|| sony_looks::record(scope, record))
        .or_else(|| sony_picture::record(scope, record))
        .or_else(|| sony_memory::record(scope, record))
        .or_else(|| sony_shortcuts::record(scope, record))
        .or_else(|| sony_reference::from_published_profile(scope, record))
        .or(memory_match)
        .or_else(|| reference(scope, record))
        .unwrap_or_default()
}

fn value_key(data: &[u8]) -> String {
    if data.len() <= 32 {
        records::hex(data)
    } else {
        format!("sha256:{:x}", Sha256::digest(data))
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub(super) struct Entry {
    name: String,
    values: BTreeMap<String, String>,
}
#[derive(Debug, Serialize, Deserialize)]
pub(super) struct LocalMap {
    version: u8,
    pub entries: BTreeMap<String, Entry>,
}
impl LocalMap {
    pub(super) fn load(root: &Path) -> Result<Self, String> {
        let file = match File::open(root.join("mapping.json")) {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                return Ok(Self {
                    version: 1,
                    entries: BTreeMap::new(),
                });
            }
            Err(e) => return Err(e.to_string()),
        };
        let map: Self = serde_json::from_reader(file)
            .map_err(|e| format!("Couldn't read profile mapping: {e}"))?;
        if map.version != 1 {
            return Err("Unsupported profile mapping version.".into());
        }
        Ok(map)
    }
}

pub(super) fn confirm(
    root: &Path,
    key: String,
    raw: &[u8],
    name: &str,
    value: &str,
) -> Result<(), String> {
    let (name, value) = (name.trim(), value.trim());
    if name.is_empty()
        || value.is_empty()
        || name.len() > 240
        || value.len() > 4096
        || name.chars().any(char::is_control)
    {
        return Err(
            "Enter the menu setting and its observed value (up to 240 and 4096 bytes).".into(),
        );
    }
    fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let guard = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(root.join("mapping.lock"))
        .map_err(|e| e.to_string())?;
    guard.lock().map_err(|e| e.to_string())?;
    let mut map = LocalMap::load(root)?;
    let entry = map.entries.entry(key).or_insert_with(|| Entry {
        name: name.into(),
        values: BTreeMap::new(),
    });
    entry.name = name.into();
    entry.values.insert(value_key(raw), value.into());
    let mut tmp = tempfile::NamedTempFile::new_in(root).map_err(|e| e.to_string())?;
    serde_json::to_writer_pretty(&mut tmp, &map).map_err(|e| e.to_string())?;
    tmp.write_all(b"\n")
        .and_then(|_| tmp.as_file().sync_all())
        .map_err(|e| e.to_string())?;
    tmp.persist(root.join("mapping.json"))
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_old_flash_annotation_cannot_override_the_measured_control() {
        let scope = Scope {
            model: &BODY.model,
            file_version: &BODY.file_version,
            layout: &BODY.layout,
            section: 0,
        };
        let row = Record {
            id: 0x0359,
            size: 1,
            count: 1,
            data: &[1],
            offset: 0,
        };
        let mut owner = Entry {
            name: "Flash Compensation".into(),
            values: BTreeMap::from([("01".into(), "-2.7 EV".into())]),
        };
        assert_eq!(
            meaning(scope, row, Some(&owner), None).status,
            Status::Candidate
        );
        let measured = meaning(
            scope,
            Record {
                id: 0x036e,
                data: &[12],
                ..row
            },
            None,
            None,
        );
        assert_eq!(measured.fields[0].1, "0 EV");
        assert_eq!(
            meaning(
                Scope {
                    section: 1,
                    ..scope
                },
                row,
                Some(&owner),
                None
            )
            .status,
            Status::Confirmed
        );
        owner.name = "Another setting".into();
        assert_eq!(
            meaning(scope, row, Some(&owner), None).status,
            Status::Confirmed
        );
    }

    #[test]
    fn movie_format_and_active_frame_rate_decode_independently_of_the_stored_rate() {
        let scope = Scope {
            model: &BODY.model,
            file_version: &BODY.file_version,
            layout: &BODY.layout,
            section: 0,
        };
        let rows = [
            Record {
                id: 0x0216,
                size: 1,
                count: 1,
                data: &[5],
                offset: 0,
            },
            Record {
                id: 0x18c5,
                size: 4,
                count: 1,
                data: &[5, 0, 0, 0],
                offset: 0,
            },
            Record {
                id: 0x021e,
                size: 1,
                count: 1,
                data: &[0],
                offset: 0,
            },
            Record {
                id: 0x16ad,
                size: 4,
                count: 1,
                data: &[8, 0, 0, 0],
                offset: 0,
            },
        ];
        let decoded = usb_groups(scope, &rows);
        for (setting, value) in [
            ("Movie file format", "XAVC HS 8K"),
            ("Recording frame rate", "24p"),
            ("Stored frame rate for XAVC S HD", "60p"),
        ] {
            assert!(
                decoded.iter().any(|m| m.status == Status::Confirmed
                    && m.fields[0] == (setting.into(), value.into()))
            );
        }
        assert_eq!(usb_member(scope, rows[3]).unwrap().status, Status::Linked);
        assert!(
            usb_member(
                scope,
                Record {
                    size: 1,
                    count: 4,
                    ..rows[3]
                }
            )
            .is_none()
        );
    }

    #[test]
    fn bundled_controls_assign_each_record_once_and_keep_value_provenance_disjoint() {
        let mut assigned = std::collections::BTreeSet::new();
        for group in &BODY.usb_groups {
            let mut raw_values = std::collections::BTreeSet::new();
            for id in group.ids.iter().chain(&group.linked_ids) {
                assert!(assigned.insert(id), "duplicate record {id:04X}");
            }
            for table in [
                &group.values,
                &group.inferred,
                &group.from_profiles,
                &group.unlabeled,
            ] {
                for key in table.keys() {
                    assert!(
                        raw_values.insert(key),
                        "{} has conflicting evidence for {key}",
                        group.name
                    );
                }
            }
        }
    }

    #[test]
    fn wide_values_use_the_measured_shape_and_the_interval_within_its_endpoints() {
        let scope = Scope {
            model: &BODY.model,
            file_version: &BODY.file_version,
            layout: &BODY.layout,
            section: 0,
        };
        let record = |data| Record {
            id: 0x1188,
            size: 4,
            count: 1,
            data,
            offset: 0,
        };
        let measured = usb_member(scope, record(&[0x2b, 1, 0, 0])).unwrap();
        assert_eq!(
            (measured.status, measured.fields[0].1.as_str()),
            (Status::Confirmed, "299 shots")
        );
        let estimated = usb_member(scope, record(&[0x64, 0, 0, 0])).unwrap();
        assert_eq!(
            (estimated.status, estimated.fields[0].1.as_str()),
            (Status::Inferred, "100 shots")
        );
        assert_eq!(
            usb_member(scope, record(&[0x2c, 1, 0, 0])).unwrap().status,
            Status::Candidate
        );
        assert!(
            usb_member(
                scope,
                Record {
                    size: 1,
                    count: 4,
                    ..record(&[3, 0, 0, 0])
                }
            )
            .is_none()
        );
    }

    #[test]
    fn memory_encoding_matches_require_multiple_tested_tuples_and_unambiguous_ids() {
        let scope = Scope {
            model: &BODY.model,
            file_version: &BODY.file_version,
            layout: &BODY.layout,
            section: 7,
        };
        let r = |data| Record {
            id: 0x02f1,
            size: 1,
            count: 1,
            data,
            offset: 0,
        };
        let mut sections = vec![vec![r(&[1])]; 8];
        assert!(memory_matches(scope, &sections).is_empty());
        sections[1][0].data = &[0];
        let m = memory_matches(scope, &sections).remove(&0x02f1).unwrap();
        assert_eq!(
            (m.status, m.fields[0].1.as_str()),
            (Status::GlobalMatch, "Electronic")
        );
        sections[7].push(r(&[0]));
        assert!(memory_matches(scope, &sections).is_empty());
        sections[7].pop();
        sections[1][0].data = &[254];
        assert!(memory_matches(scope, &sections).is_empty());
        assert!(
            memory_matches(
                Scope {
                    layout: "other",
                    ..scope
                },
                &sections
            )
            .is_empty()
        );
    }

    #[test]
    fn a_scale_prediction_keeps_its_provenance_until_measured_on_camera() {
        let group = UsbGroup {
            name: "Scale".into(),
            ids: vec![1],
            values: BTreeMap::from([("00".into(), "Low".into())]),
            inferred: BTreeMap::from([("00".into(), "Low".into()), ("01".into(), "Middle".into())]),
            ..UsbGroup::default()
        };
        assert_eq!(group.observation(&[0]).status, Status::Confirmed);
        assert_eq!(group.observation(&[1]).status, Status::Inferred);
        assert_eq!(group.observation(&[2]).status, Status::Candidate);
    }

    #[test]
    fn usb_observations_require_the_whole_global_group_in_the_tested_layout() {
        let scope = Scope {
            model: "ILCE-7RM6",
            file_version: "1.00",
            layout: &BODY.layout,
            section: 0,
        };
        let mut rows = [
            (0x0349, &[0][..]),
            (0x0e2c, &[0]),
            (0x1037, &[0x1e]),
            (0x1039, &[0x1e]),
        ]
        .map(|(id, data)| Record {
            id,
            data,
            size: 1,
            count: 1,
            offset: 0,
        });
        let summary = usb_groups(scope, &rows);
        assert_eq!(summary.len(), 1);
        assert_eq!(summary[0].status, Status::Confirmed);
        assert_eq!(summary[0].fields[0].1, "Auto");
        let member = meaning(scope, rows[0], None, None);
        assert_eq!(member.status, Status::Linked);
        assert!(member.fields[0].0.contains("linked global record"));

        rows[0].data = &[0x0e];
        assert_eq!(usb_groups(scope, &rows)[0].status, Status::Candidate);
        assert!(usb_groups(scope, &rows[..3]).is_empty());
        let mut ambiguous = rows.to_vec();
        ambiguous.push(rows[0]);
        assert!(usb_groups(scope, &ambiguous).is_empty());
        for other in [
            Scope {
                section: 1,
                ..scope
            },
            Scope {
                file_version: "1.01",
                ..scope
            },
            Scope {
                model: "ILCE-1M2",
                ..scope
            },
            Scope {
                layout: "unverified",
                ..scope
            },
        ] {
            assert!(usb_groups(other, &rows).is_empty());
            assert!(usb_member(other, rows[0]).is_none());
        }
    }

    #[test]
    fn spot_metering_uses_the_remembered_size_only_when_spot_is_selected() {
        let scope = Scope {
            model: "ILCE-7RM6",
            file_version: "1.00",
            layout: &BODY.layout,
            section: 0,
        };
        let ids = [0x0365, 0x0e40, 0x0e42, 0x04e9, 0x0e44, 0x0e46];
        for (values, label) in [
            ([0, 0, 0, 0, 0, 0], "Multi"),
            ([0, 0, 0, 1, 1, 1], "Multi"),
            ([2, 2, 2, 0, 0, 0], "Spot: Standard"),
            ([2, 2, 2, 1, 1, 1], "Spot: Large"),
        ] {
            let rows: Vec<_> = ids
                .iter()
                .zip(&values)
                .map(|(&id, v)| Record {
                    id,
                    size: 1,
                    count: 1,
                    offset: 0,
                    data: std::slice::from_ref(v),
                })
                .collect();
            let group = usb_groups(scope, &rows);
            assert_eq!(group[0].status, Status::Confirmed);
            assert_eq!(group[0].fields[0].1, label);
        }
    }

    #[test]
    fn owner_verified_text_fields_decode_new_values_only_on_the_verified_body_and_layout() {
        let scope = Scope {
            model: "ILCE-7RM6",
            file_version: "1.00",
            layout: &BODY.layout,
            section: 0,
        };
        let r = Record {
            id: 0x0b70,
            size: 4,
            count: 1,
            data: b"NEW\0",
            offset: 72,
        };
        let v = built_in(scope, r).unwrap();
        assert_eq!(v.status, Status::Confirmed);
        assert_eq!(v.fields[0].1, "NEW");
        assert!(
            built_in(
                Scope {
                    section: 1,
                    ..scope
                },
                r
            )
            .is_none()
        );
        assert!(
            built_in(
                Scope {
                    file_version: "2.00",
                    ..scope
                },
                r
            )
            .is_none()
        );
        assert!(
            built_in(
                Scope {
                    layout: "new layout",
                    ..scope
                },
                r
            )
            .is_none()
        );
        let mut names = [0; 100];
        names[20..24].copy_from_slice(b"Surf");
        let v = built_in(
            scope,
            Record {
                id: 0x1a67,
                size: 10,
                count: 10,
                data: &names,
                offset: 100,
            },
        )
        .unwrap();
        assert!(v.fields[0].1.contains("MR3 · Surf"));
        assert!(v.fields[0].1.ends_with("MR10 · —"));
    }
    #[test]
    fn the_public_definition_is_authoritative_only_for_its_exact_layout() {
        let exact = Scope {
            model: "ILCE-1M2",
            file_version: "4.00",
            layout: records::A1II,
            section: 0,
        };
        let r = Record {
            id: 0x02dd,
            size: 1,
            count: 1,
            data: &[2],
            offset: 72,
        };
        let known = reference(exact, r).unwrap();
        assert_eq!(known.status, Status::Documented);
        assert_eq!(known.fields[0].1, "Electronic Shutter");
        assert_eq!(
            reference(
                Scope {
                    layout: "other",
                    ..exact
                },
                r
            )
            .unwrap()
            .status,
            Status::Reference
        );
        assert!(
            reference(
                Scope {
                    layout: "other",
                    ..exact
                },
                Record { data: &[254], ..r }
            )
            .is_none()
        );
        let mut block = [0; 320];
        block[288..290].copy_from_slice(&280i16.to_le_bytes());
        let v = reference(
            Scope {
                section: 1,
                ..exact
            },
            Record {
                id: 0x0180,
                size: 320,
                count: 1,
                data: &block,
                offset: 0,
            },
        )
        .unwrap();
        assert!(
            v.fields
                .iter()
                .any(|(name, value)| name == "Aperture (F-number)" && value == "F2.8")
        );
    }

    #[test]
    fn aligned_numeric_fields_keep_their_reference_name_and_raw_units() {
        let scope = Scope {
            model: &BODY.model,
            file_version: &BODY.file_version,
            layout: &BODY.layout,
            section: 0,
        };
        let r = Record {
            id: 0x04fe,
            size: 4,
            count: 11,
            data: &[0; 44],
            offset: 0,
        };
        let m = reference(scope, r).unwrap();
        assert_eq!(m.status, Status::Reference);
        assert_eq!(m.reference_id.as_deref(), Some("0x04E9"));
        assert_eq!(m.fields.len(), 11);
        assert_eq!(
            m.fields[0],
            (
                "Black Level · element 1".into(),
                "Raw signed value 0".into()
            )
        );
        assert!(
            reference(
                Scope {
                    layout: "unrelated",
                    ..scope
                },
                r
            )
            .is_none()
        );
    }
}
