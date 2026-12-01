use super::records::{self, Record};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::Path;
use std::sync::LazyLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Documented,
    Confirmed,
    Candidate,
    Unknown,
}

#[derive(Debug, Serialize)]
pub struct Meaning {
    pub status: Status,
    pub fields: Vec<(String, String)>,
    pub source: String,
}

impl Default for Meaning {
    fn default() -> Self {
        Self {
            status: Status::Unknown,
            fields: Vec::new(),
            source: String::new(),
        }
    }
}

#[derive(Deserialize)]
struct BodyMap {
    model: String,
    firmware: String,
    layout: String,
    global: Vec<BodyRule>,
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
    serde_json::from_str(include_str!("mapping/ilce-7rm6-1.00.json"))
        .expect("bundled α7R VI mapping")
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
    pub firmware: &'a str,
    pub layout: &'a str,
    pub section: usize,
}

impl Scope<'_> {
    pub fn key(self, r: Record<'_>, occurrence: usize) -> String {
        format!(
            "{}/{}/{}/section-{}/0x{:04X}/{}x{}/{}",
            self.model, self.firmware, self.layout, self.section, r.id, r.size, r.count, occurrence
        )
    }
}

pub(super) fn built_in(scope: Scope<'_>, r: Record<'_>) -> Option<Meaning> {
    if scope.section != 0
        || scope.model != BODY.model
        || scope.firmware != BODY.firmware
        || scope.layout != BODY.layout
    {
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
    })
}

fn reference(scope: Scope<'_>, r: Record<'_>) -> Option<Meaning> {
    let exact =
        scope.model == "ILCE-1M2" && scope.firmware == "4.00" && scope.layout == records::A1II;
    let memory = scope.section != 0;
    let key = |memory| (memory, r.id, r.size, r.count);
    let memory_specific = memory && REFERENCE.rules.contains_key(&key(true));
    let rules = REFERENCE.rules.get(&key(memory_specific))?;
    let mut fields = Vec::new();
    let mut seen_value = true;
    for rule in rules {
        if memory && !memory_specific && !rule.shared {
            continue;
        }
        // A name from a different body is only a lead. Don't transfer byte offsets,
        // composite fields or interpretations of an unlisted numeric value.
        if !exact && (r.count != 1 || r.size > 8 || rule.index.is_some()) {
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
        fields.push((rule.name.clone(), value));
    }
    if fields.is_empty() {
        return None;
    }
    Some(Meaning {
        status: if exact && seen_value {
            Status::Documented
        } else {
            Status::Candidate
        },
        fields,
        source: REFERENCE.source.clone(),
    })
}

pub(super) fn meaning(scope: Scope<'_>, record: Record<'_>, owner: Option<&Entry>) -> Meaning {
    if let Some(entry) = owner {
        let mapped = entry.values.get(&value_key(record.data));
        // A personal observation of one value does not invalidate a verified
        // text or slot decoder when the photographer later renames it.
        if mapped.is_none()
            && let Some(known) = built_in(scope, record)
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
        };
    }
    built_in(scope, record)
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
    fn owner_verified_text_fields_decode_new_values_only_on_the_verified_body_and_layout() {
        let scope = Scope {
            model: "ILCE-7RM6",
            firmware: "1.00",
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
                    firmware: "2.00",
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
            firmware: "4.00",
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
            Status::Candidate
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
}
