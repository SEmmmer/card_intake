//! Immutable edited Sony profiles, kept outside the camera-import cache.
#[cfg(test)]
mod tests;
use super::{library, mapping, records, restore};
use crate::copies;
use chrono::{Local, NaiveDateTime};
pub use mapping::editor::Control;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};
use uuid::Uuid;

#[derive(Clone, Deserialize)]
pub struct Base {
    pub key: PathBuf,
    pub version: Option<Uuid>,
    pub digest: String,
}

#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct Edit {
    pub name: String,
    pub value: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Change {
    pub name: String,
    pub before: String,
    pub after: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Revision {
    pub id: Uuid,
    pub label: String,
    pub created: NaiveDateTime,
    pub key: PathBuf,
    pub parent: Option<Uuid>,
    pub base_digest: String,
    pub digest: String,
    pub source: Option<PathBuf>,
    pub changes: Vec<Change>,
}

#[derive(Serialize)]
pub struct Memory {
    pub name: String,
    pub estimated_position: bool,
    pub observation: Option<mapping::MemoryObservation>,
    pub focus_area_limits: Vec<Reading>,
    pub menu_readings: Vec<Reading>,
    pub fields: Vec<(String, String)>,
    pub matches: BTreeMap<String, String>,
}

#[derive(Serialize)]
pub struct Reading {
    pub id: u16,
    pub origin: &'static str,
    pub fields: Vec<(String, String)>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub field_statuses: Vec<mapping::Status>,
}

impl Reading {
    fn from_meaning(id: u16, meaning: mapping::Meaning) -> Option<Self> {
        use mapping::Status;
        let origin = match meaning.status {
            Status::Confirmed if !meaning.field_statuses.is_empty() => "camera",
            Status::ProfileInference if !meaning.field_statuses.is_empty() => "same_model",
            Status::Candidate | Status::Unknown if !meaning.field_statuses.is_empty() => {
                "unverified"
            }
            Status::Confirmed if meaning.source == "Local mapping" => "local",
            Status::Reference => "reference",
            Status::GlobalMatch => "memory",
            Status::ProfileInference if meaning.reference_id.is_some() => "same_model",
            _ => return None,
        };
        Some(Self {
            id,
            origin,
            fields: meaning.fields,
            field_statuses: meaning.field_statuses,
        })
    }
}

#[derive(Serialize)]
pub struct Menu {
    pub controls: Vec<Control>,
    pub versions: Vec<Revision>,
    pub memories: Vec<Memory>,
    pub other_banks_unregistered: bool,
    pub picture_profiles: Vec<(String, String)>,
    pub picture_details: BTreeMap<String, Vec<(String, String)>>,
    pub picture_reference_details: BTreeMap<String, Vec<(String, String)>>,
    pub readings: Vec<Reading>,
    pub mapping_notice: Option<String>,
    pub path: PathBuf,
}

fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn location(root: &Path, id: Uuid) -> Result<PathBuf, String> {
    let path = Path::new("edited").join(id.to_string());
    copies::inspect(root, &path)?;
    Ok(root.join(path))
}

fn read_revision(root: &Path, id: Uuid) -> Result<Revision, String> {
    let dir = location(root, id)?;
    let name = Path::new("revision.json");
    copies::inspect(&dir, name)?;
    let record: Revision =
        serde_json::from_slice(&fs::read(dir.join(name)).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    if record.id != id {
        return Err("The saved copy ID changed.".into());
    }
    if let Some(ref source) = record.source {
        restore::validate_source(&record.key, source)?;
    }
    Ok(record)
}

fn revision(root: &Path, id: Uuid, key: &Path) -> Result<Revision, String> {
    let r = read_revision(root, id)?;
    if r.key != key {
        return Err("The saved copy does not belong to this camera profile.".into());
    }
    Ok(r)
}

fn versions(root: &Path, include: impl Fn(&Revision) -> bool) -> Result<Vec<Revision>, String> {
    copies::inspect(root, Path::new("edited"))?;
    let entries = match fs::read_dir(root.join("edited")) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        other => other.map_err(|e| e.to_string())?,
    };
    let mut list = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        if let Ok(id) = Uuid::parse_str(&entry.file_name().to_string_lossy()) {
            let record = read_revision(root, id)?;
            if include(&record) {
                list.push(record);
            }
        }
    }
    list.sort_by(|a, b| b.created.cmp(&a.created).then_with(|| b.id.cmp(&a.id)));
    Ok(list)
}

pub fn matching_saved(root: &Path, digest: &str) -> Result<Option<Revision>, String> {
    Ok(versions(root, |r| r.digest == digest)?.into_iter().next())
}

pub fn saved_copies(root: &Path) -> Result<Vec<Revision>, String> {
    if matches!(fs::symlink_metadata(root),Err(e) if e.kind()==std::io::ErrorKind::NotFound) {
        return Ok(Vec::new());
    }
    versions(root, |_| true)
}

fn base_file(root: &Path, base: &Base) -> Result<(super::Profile, Vec<u8>, PathBuf), String> {
    let dir = if let Some(id) = base.version {
        let record = revision(root, id, &base.key)?;
        if record.digest != base.digest {
            return Err("The selected saved copy changed.".into());
        }
        location(root, id)?
    } else {
        root.to_owned()
    };
    let (profile, bytes) = library::settings_file(&dir, &base.key)?;
    if sha(&bytes) != base.digest {
        return Err("The base profile changed. Reopen it before saving.".into());
    }
    Ok((profile, bytes, dir.join("current").join(&base.key)))
}

pub fn open(root: &Path, base: &Base) -> Result<Menu, String> {
    let (profile, bytes, path) = base_file(root, base)?;
    let doc = records::parse(&bytes)?;
    let global = library::scope(&profile, &doc, 0);
    let mut controls: Vec<_> = mapping::editor::bindings(global, &doc.sections[0], bytes[56] == 0)?
        .into_iter()
        .map(|b| b.control)
        .collect();
    // The selector switches the whole camera; the header says which system it is on.
    if let Some(system) = ["NTSC", "PAL"].get(usize::from(bytes[56])) {
        controls.push(mapping::editor::Control {
            name: "Video system".into(),
            value: (*system).into(),
            choices: Vec::new(),
            range: None,
            text_limit: None,
        });
    }
    let (local, mapping_notice) = match mapping::LocalMap::load(root) {
        Ok(map) => (Some(map), None),
        Err(error) => (None, Some(error)),
    };
    let memories = doc
        .sections
        .iter()
        .enumerate()
        .skip(1)
        .filter_map(|(i, rows)| {
            let name = mapping::sony_memory::section_name(global, &doc.sections[0], i)?;
            let scope = library::scope(&profile, &doc, i);
            let observation = local.as_ref().and_then(|m| m.memory(&base.digest, i));
            let mut fields = Vec::new();
            let mut matches = BTreeMap::new();
            let mut focus_area_limits = Vec::new();
            let mut menu_readings = Vec::new();
            let highlights = if observation.is_none_or(|m| m.registered) {
                mapping::sony_memory::highlights(scope, &doc.sections[0], rows)
            } else {
                Vec::new()
            };
            for m in highlights {
                if m.status == mapping::Status::GlobalMatch {
                    matches.extend(m.fields);
                } else {
                    fields.extend(m.fields);
                }
            }
            if !fields.is_empty() || !matches.is_empty() {
                let memory_matches = mapping::memory_matches(scope, &doc.sections);
                let mut occurrences = BTreeMap::<u16, usize>::new();
                for &r in rows {
                    let limits = mapping::sony_focus_limits::is_flag(r.id);
                    if !limits && !mapping::sony_reference::has_memory_menu_evidence(r.id) {
                        continue;
                    }
                    let occurrence = occurrences.entry(r.id).or_default();
                    let owner = local
                        .as_ref()
                        .and_then(|map| map.entries.get(&scope.key(r, *occurrence)));
                    *occurrence += 1;
                    let m = mapping::meaning(scope, r, owner, memory_matches.get(&r.id).cloned());
                    if let Some(reading) = Reading::from_meaning(r.id, m) {
                        if limits {
                            focus_area_limits.push(reading);
                        } else {
                            menu_readings.push(reading);
                        }
                    }
                }
                matches.extend(
                    memory_matches
                        .into_values()
                        .flat_map(|m| m.fields)
                        .filter(|(name, _)| !fields.iter().any(|(known, _)| known == name)),
                );
            }
            Some(Memory {
                name: name.split(" (section ").next().unwrap_or(&name).to_owned(),
                estimated_position: mapping::sony_memory::estimated_position(i),
                observation,
                focus_area_limits,
                menu_readings,
                fields,
                matches,
            })
        })
        .collect();
    let picture_profiles = mapping::sony_picture::presets(global, &doc.sections[0])
        .map(|m| m.fields)
        .unwrap_or_default();
    let mut occurrences = BTreeMap::<u16, usize>::new();
    let mut readings = Vec::new();
    for &record in &doc.sections[0] {
        let occurrence = occurrences.entry(record.id).or_default();
        let owner = local
            .as_ref()
            .and_then(|map| map.entries.get(&global.key(record, *occurrence)));
        *occurrence += 1;
        let mut meaning = mapping::meaning(global, record, owner, None);
        if meaning.conflict.is_some()
            && let Some((_, old_value)) = meaning.fields.pop()
        {
            readings.push(Reading {
                id: record.id,
                origin: "conflict",
                fields: vec![("Flash compensation".into(), old_value)],
                field_statuses: Vec::new(),
            });
            meaning.field_statuses.pop();
        }
        if let Some(reading) = Reading::from_meaning(record.id, meaning) {
            readings.push(reading);
        }
    }
    Ok(Menu {
        controls,
        versions: saved_copies(root)?,
        memories,
        other_banks_unregistered: local.as_ref().is_some_and(|map| {
            (7..=12)
                .chain(27..=40)
                .all(|i| map.memory(&base.digest, i).is_some_and(|o| !o.registered))
        }),
        picture_profiles,
        picture_details: mapping::sony_picture::details(global, &doc.sections[0]),
        picture_reference_details: mapping::sony_picture::reference_details(
            global,
            &doc.sections[0],
        ),
        readings,
        mapping_notice,
        path,
    })
}

const SWITCH: &str = "JPEG/HEIF switch";
const FORMAT: &str = "Still image file format";
const DRIVE: &str = "Drive mode";
const SPEED: &str = "Stored continuous shooting speed";
const RATE: &str = "Recording frame rate";
const HD_RATE: &str = "Stored frame rate for XAVC S HD";

fn related(
    current: &BTreeMap<String, String>,
    edits: &mut BTreeMap<String, String>,
    name: &str,
    value: &str,
) -> Result<(), String> {
    if let Some(explicit) = edits.get(name) {
        if explicit != value {
            return Err(format!("Choose compatible values for {name} ({value})."));
        }
    } else if current.get(name).is_some_and(|v| v != value) {
        edits.insert(name.into(), value.into());
    }
    Ok(())
}

fn dependencies(
    current: &BTreeMap<String, String>,
    edits: &mut BTreeMap<String, String>,
) -> Result<(), String> {
    if edits.contains_key(SWITCH) || edits.contains_key(FORMAT) {
        let switch = edits
            .get(SWITCH)
            .or_else(|| current.get(SWITCH))
            .ok_or("JPEG/HEIF switch unavailable.")?
            .clone();
        let format = edits
            .get(FORMAT)
            .or_else(|| current.get(FORMAT))
            .ok_or("File format unavailable.")?
            .clone();
        if format != "RAW" {
            let family = if switch == "JPEG" { "JPEG" } else { "HEIF" };
            if !format.ends_with(family) {
                if edits.contains_key(SWITCH) {
                    let target = if format.starts_with("RAW + ") {
                        format!("RAW + {family}")
                    } else {
                        family.into()
                    };
                    related(current, edits, FORMAT, &target)?;
                } else {
                    related(
                        current,
                        edits,
                        SWITCH,
                        if format.ends_with("JPEG") {
                            "JPEG"
                        } else {
                            "HEIF (4:2:0)"
                        },
                    )?;
                }
            }
        }
    }
    if let Some(speed) = edits
        .get(DRIVE)
        .and_then(|v| v.strip_prefix("Continuous "))
        .map(str::to_owned)
    {
        related(current, edits, SPEED, &speed)?;
    } else if let Some(speed) = edits.get(SPEED)
        && current
            .get(DRIVE)
            .is_some_and(|v| v.starts_with("Continuous "))
        && !edits.contains_key(DRIVE)
    {
        let mode = format!("Continuous {speed}");
        related(current, edits, DRIVE, &mode)?;
    }
    if let Some(format) = edits.get("Movie file format") {
        let rate = mapping::editor::movie_rate(format).ok_or("Unknown movie format preset.")?;
        related(current, edits, RATE, rate)?;
        if edits.contains_key(HD_RATE) {
            return Err("Change the stored HD frame rate separately from the movie format.".into());
        }
    } else if current
        .get("Movie file format")
        .is_some_and(|v| v == "XAVC S HD")
    {
        if let Some(rate) = edits.get(RATE).cloned() {
            related(current, edits, HD_RATE, &rate)?;
        } else if let Some(rate) = edits.get(HD_RATE).cloned() {
            related(current, edits, RATE, &rate)?;
        }
    }
    let iso = |name: &str| {
        edits
            .get(name)
            .or_else(|| current.get(name))?
            .strip_prefix("ISO ")?
            .parse::<u32>()
            .ok()
    };
    if (edits.contains_key("Auto ISO lower limit") || edits.contains_key("Auto ISO upper limit"))
        && matches!((iso("Auto ISO lower limit"),iso("Auto ISO upper limit")),(Some(lo),Some(hi)) if lo>hi)
    {
        return Err("The Auto ISO lower limit must fit below or equal to the upper limit.".into());
    }
    Ok(())
}

fn compile(root: &Path, base: &Base, requests: &[Edit]) -> Result<(Vec<u8>, Vec<Change>), String> {
    let (profile, mut bytes, _) = base_file(root, base)?;
    let doc = records::parse(&bytes)?;
    let fields = mapping::editor::bindings(
        library::scope(&profile, &doc, 0),
        &doc.sections[0],
        bytes[56] == 0,
    )?;
    let layout = doc.layout;
    let mut edits = BTreeMap::new();
    for e in requests {
        if edits.insert(e.name.clone(), e.value.clone()).is_some() {
            return Err("A setting occurs twice in this edit.".into());
        }
    }
    let current = fields
        .iter()
        .map(|b| (b.control.name.clone(), b.control.value.clone()))
        .collect::<BTreeMap<_, _>>();
    for name in edits.keys() {
        if !current.contains_key(name) {
            return Err(format!("Unknown setting: {name}"));
        }
    }
    edits.retain(|k, v| current.get(k) != Some(v));
    dependencies(&current, &mut edits)?;
    let mut changes = Vec::new();
    for binding in fields {
        let Some(value) = edits.get(&binding.control.name) else {
            continue;
        };
        if *value == binding.control.value {
            continue;
        }
        if binding.control.name != RATE || !edits.contains_key("Movie file format") {
            binding.apply(&mut bytes, value)?;
        }
        changes.push(Change {
            name: binding.control.name,
            before: binding.control.value,
            after: value.clone(),
        });
    }
    let footer = bytes.len() - 4;
    let sum = records::checksum(&bytes[60..footer]);
    bytes[footer..].copy_from_slice(&sum.to_le_bytes());
    let readback = records::parse(&bytes)?;
    if readback.layout != layout {
        return Err("The edited layout failed verification.".into());
    }
    let decoded = mapping::editor::bindings(
        library::scope(&profile, &readback, 0),
        &readback.sections[0],
        bytes[56] == 0,
    )?;
    if decoded.len() != current.len() {
        return Err("The edited profile did not retain every readable setting.".into());
    }
    for control in decoded.into_iter().map(|b| b.control) {
        if control.name == "Movie file format"
            && edits.contains_key(&control.name)
            && control.choices.is_empty()
        {
            return Err("The selected movie format and stored recording settings have no verified combination.".into());
        }
        let expected = edits
            .get(&control.name)
            .or_else(|| current.get(&control.name));
        if expected != Some(&control.value) {
            return Err(format!("Readback differs for {}.", control.name));
        }
    }
    Ok((bytes, changes))
}

pub fn preview(root: &Path, base: &Base, edits: &[Edit]) -> Result<Vec<Change>, String> {
    compile(root, base, edits).map(|(_, changes)| changes)
}

fn put(path: &Path, data: &[u8]) -> Result<(), String> {
    let mut f = fs::File::create_new(path).map_err(|e| e.to_string())?;
    f.write_all(data)
        .and_then(|()| f.sync_all())
        .map_err(|e| e.to_string())
}

pub fn save(
    root: &Path,
    base: &Base,
    edits: &[Edit],
    label: &str,
    id: Uuid,
    original_source: Option<PathBuf>,
) -> Result<Revision, String> {
    let (bytes, changes) = compile(root, base, edits)?;
    if changes.is_empty() {
        return Err("Change a setting before saving a copy.".into());
    }
    let label = label.trim();
    if label.len() > 160 || label.chars().any(char::is_control) {
        return Err("Use a shorter copy name without control characters.".into());
    }
    let source = if let Some(parent) = base.version {
        revision(root, parent, &base.key)?.source
    } else {
        original_source
    };
    if let Some(ref source) = source {
        restore::validate_source(&base.key, source)?;
    }
    let created = Local::now().naive_local();
    let manifest = Revision {
        id,
        label: if label.is_empty() {
            format!("Edit {}", created.format("%Y-%m-%d %H.%M.%S"))
        } else {
            label.into()
        },
        created,
        key: base.key.clone(),
        parent: base.version,
        base_digest: base.digest.clone(),
        digest: sha(&bytes),
        source,
        changes,
    };
    persist_revision(root, &bytes, manifest, label.is_empty())
}

fn persist_revision(
    root: &Path,
    bytes: &[u8],
    manifest: Revision,
    automatic_label: bool,
) -> Result<Revision, String> {
    let dir = location(root, manifest.id)?;
    let retry = || {
        let old = revision(root, manifest.id, &manifest.key)?;
        if old.digest == manifest.digest
            && old.base_digest == manifest.base_digest
            && old.parent == manifest.parent
            && (automatic_label || old.label == manifest.label)
        {
            let file = copies::file(&dir.join("current"), old.key.clone())?;
            if file.size != bytes.len() as u64
                || super::archive::fingerprint(
                    copies::open(&file.source)?,
                    &AtomicBool::new(false),
                )? != old.digest
            {
                return Err("The previously saved copy failed readback.".into());
            }
            Ok(old)
        } else {
            Err("A different saved copy already has this ID.".to_string())
        }
    };
    if dir.exists() {
        return retry();
    }
    let parent = root.join("edited");
    fs::create_dir_all(&parent).map_err(|e| e.to_string())?;
    copies::inspect(root, Path::new("edited"))?;
    let stage = tempfile::Builder::new()
        .prefix(".saving-")
        .tempdir_in(parent)
        .map_err(|e| e.to_string())?;
    let relative = Path::new("current").join(&manifest.key);
    copies::inspect(stage.path(), &relative)?;
    let file = stage.path().join(relative);
    fs::create_dir_all(file.parent().ok_or("Invalid cache key.")?).map_err(|e| e.to_string())?;
    put(&file, bytes)?;
    if sha(&fs::read(&file).map_err(|e| e.to_string())?) != manifest.digest {
        return Err("The saved copy failed readback.".into());
    }
    put(
        &stage.path().join("revision.json"),
        &serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?,
    )?;
    match fs::rename(stage.path(), &dir) {
        Ok(()) => Ok(manifest),
        Err(_) if dir.exists() => retry(),
        Err(e) => Err(e.to_string()),
    }
}

pub fn card_path(root: &Path, base: &Base, card: &Path) -> Result<PathBuf, String> {
    let id = base.version.ok_or("Choose a saved edit to write.")?;
    let record = revision(root, id, &base.key)?;
    if record.digest != base.digest {
        return Err("The saved copy changed.".into());
    }
    let origin = record
        .source
        .ok_or("The original card folder was not recorded for this copy.")?;
    let folder = origin.parent().ok_or("Missing original card folder.")?;
    copies::inspect(card, folder)?;
    let mut used = BTreeSet::new();
    match fs::read_dir(card.join(folder)) {
        Ok(items) => {
            for item in items {
                let item = item.map_err(|e| e.to_string())?;
                let name = item.file_name().to_string_lossy().to_ascii_uppercase();
                if name.ends_with(".DAT") {
                    used.insert(name.clone());
                    let relative = folder.join(item.file_name());
                    if !name.eq_ignore_ascii_case(
                        &origin.file_name().unwrap_or_default().to_string_lossy(),
                    ) && copies::inspect(card, &relative).is_ok()
                        && item.file_type().is_ok_and(|t| t.is_file())
                        && item.metadata().is_ok_and(|m| m.len() <= 32 * 1024 * 1024)
                        && super::archive::fingerprint(
                            fs::File::open(item.path()).map_err(|e| e.to_string())?,
                            &AtomicBool::new(false),
                        )? == base.digest
                    {
                        return Ok(relative);
                    }
                }
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.to_string()),
    }
    if used.len() >= 10 {
        return Err("All ten camera profile slots are occupied.".into());
    }
    used.insert(
        origin
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_uppercase(),
    );
    // An edited file brought back on a later import must not displace another
    // camera-original cache slot, even if this particular card is empty.
    for slot in library::list(root)? {
        if slot.key.parent() == base.key.parent() {
            used.insert(
                slot.source
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_ascii_uppercase(),
            );
        }
    }
    (1..=10)
        .map(|n| format!("CAMSET{n:02}.DAT"))
        .find(|n| !used.contains(n))
        .map(|n| folder.join(n))
        .ok_or_else(|| "No free camera profile slot.".into())
}

pub fn write(
    root: &Path,
    base: &Base,
    card: &Path,
    expected: &Path,
    cancel: &AtomicBool,
    check: impl Fn() -> Result<(), String>,
) -> Result<restore::Outcome, String> {
    check()?;
    if card_path(root, base, card)? != expected {
        return Err("The destination changed. Review it again.".into());
    }
    let dir = location(root, base.version.ok_or("Choose a saved edit.")?)?;
    let file = copies::file(&dir.join("current"), base.key.clone())?;
    match restore::write_copy(&file, &base.digest, None, card, expected, cancel, check)? {
        restore::Outcome::Conflict { .. } => {
            Err("The destination is now occupied. Review the card again.".into())
        }
        outcome => Ok(outcome),
    }
}
