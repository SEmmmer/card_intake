//! Browse the latest copy in each cache slot without a connected card or NAS.
mod memories;
#[cfg(test)]
mod tests;
use super::{Profile, classify, decode, mapping, records};
use crate::copies;
use chrono::{DateTime, Local, NaiveDateTime};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};

pub use super::mapping::{Meaning, Status};
pub use memories::{MemorySummary, MemoryValue};
const RAW_SECTION: usize = 4096;
const MAX_DECODE: u64 = 32 * 1024 * 1024;

#[derive(Debug, Serialize)]
pub struct Cached {
    pub key: PathBuf,
    pub source: PathBuf,
    pub path: PathBuf,
    pub modified: NaiveDateTime,
    pub size: u64,
}

pub(super) fn identity(key: &Path) -> Option<(PathBuf, &'static str, Option<String>)> {
    let mut tail = key.components();
    tail.next()?;
    for candidate in [key, tail.as_path()] {
        let path = candidate.to_str()?.replace('\\', "/").to_ascii_uppercase();
        let path = path.strip_prefix("PRIVATE/").unwrap_or(&path);
        let parts: Vec<_> = path.split('/').collect();
        if let Some((kind, model)) = classify(&parts, candidate.components().count() == 1) {
            return Some((candidate.to_owned(), kind, model));
        }
    }
    None
}

fn modified(meta: &fs::Metadata) -> Result<NaiveDateTime, String> {
    Ok(DateTime::<Local>::from(meta.modified().map_err(|e| e.to_string())?).naive_local())
}

pub fn list(root: &Path) -> Result<Vec<Cached>, String> {
    let current = root.join("current");
    match fs::symlink_metadata(&current) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e.to_string()),
        Ok(_) => copies::inspect(&current, Path::new(""))?,
    }
    let mut out = Vec::new();
    let walk = walkdir::WalkDir::new(&current)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| {
            !e.file_name().to_string_lossy().starts_with('.')
                && !e.path_is_symlink()
                && !e.metadata().is_ok_and(|m| copies::is_link(&m))
        });
    for entry in walk {
        let e = entry.map_err(|e| e.to_string())?;
        if !e.file_type().is_file() {
            continue;
        }
        let key = e.path().strip_prefix(&current).map_err(|e| e.to_string())?;
        if let Some((source, _, _)) = identity(key) {
            let meta = e.metadata().map_err(|e| e.to_string())?;
            out.push(Cached {
                key: key.to_owned(),
                source,
                path: e.path().to_owned(),
                modified: modified(&meta)?,
                size: meta.len(),
            });
        }
    }
    out.sort_by(|a, b| b.modified.cmp(&a.modified).then_with(|| a.key.cmp(&b.key)));
    Ok(out)
}

#[derive(Debug, Serialize)]
pub struct Section {
    pub name: String,
    pub count: usize,
}
#[derive(Debug, Serialize)]
pub struct Row {
    pub id: String,
    pub offset: usize,
    pub size: u16,
    pub count: u16,
    pub raw: String,
    pub preview: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memory_values: Option<Vec<MemoryValue>>,
    #[serde(flatten)]
    pub meaning: Meaning,
}
#[derive(Debug, Serialize)]
pub struct View {
    pub profile: Profile,
    /// Exact card-relative destination recorded when these bytes were imported.
    pub card_source: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edited_copy: Option<super::emulator::Revision>,
    pub path: PathBuf,
    pub mapping_path: PathBuf,
    pub reference_license: &'static str,
    pub digest: String,
    pub layout: String,
    pub sections: Vec<Section>,
    pub memory_summary: Option<MemorySummary>,
    pub section: usize,
    pub total: usize,
    pub highlights: Vec<Meaning>,
    pub memory_highlights: Vec<Meaning>,
    pub memory_observation: Option<mapping::MemoryObservation>,
    pub rows: Vec<Row>,
    pub notice: Option<String>,
    pub raw_pages: usize,
}

fn open(root: &Path, key: &Path) -> Result<(fs::File, Profile), String> {
    let current = root.join("current");
    copies::inspect(&current, key)?;
    let (source, kind, model) = identity(key).ok_or("Choose a cached camera profile.")?;
    let file = fs::File::open(current.join(key)).map_err(|e| e.to_string())?;
    let meta = file.metadata().map_err(|e| e.to_string())?;
    if !meta.is_file() {
        return Err("Choose a regular camera profile file.".into());
    }
    Ok((
        file,
        Profile {
            source,
            kind: kind.into(),
            model,
            size: meta.len(),
            modified: modified(&meta)?,
            fields: Vec::new(),
        },
    ))
}

fn section_name(exact_a1: bool, index: usize) -> String {
    if index == 0 {
        return "Global settings".into();
    }
    if exact_a1 && index <= 12 {
        return format!(
            "{} memory {}",
            ["Still", "Movie", "S&Q", "Time-lapse"][(index - 1) / 3],
            (index - 1) % 3 + 1
        );
    }
    format!("Memory section {index}")
}

pub(super) fn scope<'a>(
    profile: &'a Profile,
    doc: &'a records::Document<'_>,
    section: usize,
) -> mapping::Scope<'a> {
    mapping::Scope {
        model: profile.model.as_deref().unwrap_or("Unknown"),
        file_version: profile
            .fields
            .iter()
            .find(|v| v.0 == decode::SONY_VERSION_FIELD)
            .map(|v| v.1.as_str())
            .unwrap_or("Unknown"),
        layout: &doc.layout,
        section,
    }
}

fn preview(r: records::Record<'_>) -> String {
    if r.count == 1
        && let Some(n) = records::signed(r.data)
    {
        return n.to_string();
    }
    if let Some(s) = records::text(r.data)
        && s.len() >= 3
        && s.len() <= 100
    {
        return s.to_owned();
    }
    let width = usize::from(r.size);
    if matches!(width, 1 | 2 | 4 | 8) {
        let mut values = r
            .data
            .chunks_exact(width)
            .take(8)
            .filter_map(records::signed)
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join(", ");
        if r.count > 8 {
            values.push_str(", …");
        }
        return values;
    }
    format!("{} bytes", r.data.len())
}

fn header(profile: &mut Profile, bytes: &[u8]) {
    if profile.kind == "Nikon menu settings" {
        decode::nikon(profile, bytes.get(..32).unwrap_or_default());
    } else if profile.kind == "Sony camera settings" {
        decode::sony(profile, bytes);
    } else if let Some(n) = profile
        .source
        .file_stem()
        .and_then(|s| s.to_str())
        .and_then(|s| s.get(6..))
        .and_then(|s| s.parse::<u8>().ok())
    {
        profile.fields.push(("Memory slot".into(), format!("M{n}")));
    }
}

fn raw_page(v: &mut View, bytes: &[u8], page: usize, notice: &str) -> Result<(), String> {
    let total = usize::try_from(v.profile.size)
        .map_err(|_| "File exceeds this computer's address range.")?;
    let pages = total.div_ceil(RAW_SECTION).max(1);
    if page >= pages {
        return Err("This raw page is no longer in the file.".into());
    }
    v.raw_pages = pages;
    v.notice = Some(format!(
        "{notice} The original bytes are available by offset."
    ));
    v.rows = bytes
        .chunks(32)
        .enumerate()
        .map(|(i, data)| {
            let offset = page * RAW_SECTION + i * 32;
            Row {
                id: format!("@0x{offset:X}"),
                offset,
                size: 1,
                count: data.len() as u16,
                raw: records::hex(data),
                preview: String::new(),
                memory_values: None,
                meaning: Meaning::default(),
            }
        })
        .collect();
    Ok(())
}

pub fn read(root: &Path, key: &Path, section: usize) -> Result<View, String> {
    let (mut file, profile) = open(root, key)?;
    let mut view = View {
        path: root.join("current").join(key),
        mapping_path: root.join("mapping.json"),
        reference_license: include_str!("mapping/LICENSE-camset.txt"),
        profile,
        card_source: None,
        edited_copy: None,
        digest: String::new(),
        layout: String::new(),
        sections: Vec::new(),
        memory_summary: None,
        section,
        total: 0,
        highlights: Vec::new(),
        memory_highlights: Vec::new(),
        memory_observation: None,
        rows: Vec::new(),
        notice: None,
        raw_pages: 0,
    };
    if view.profile.size > MAX_DECODE {
        view.digest =
            super::archive::fingerprint(&mut file, &std::sync::atomic::AtomicBool::new(false))?;
        file.rewind().map_err(|e| e.to_string())?;
        let offset = section
            .checked_mul(RAW_SECTION)
            .ok_or("Invalid raw page.")?;
        if offset as u64 >= view.profile.size {
            return Err("Invalid raw page.".into());
        }
        let mut h = Vec::new();
        (&mut file)
            .take(60)
            .read_to_end(&mut h)
            .map_err(|e| e.to_string())?;
        header(&mut view.profile, &h);
        file.seek(SeekFrom::Start(offset as u64))
            .map_err(|e| e.to_string())?;
        let mut page = Vec::new();
        file.take(RAW_SECTION as u64)
            .read_to_end(&mut page)
            .map_err(|e| e.to_string())?;
        raw_page(
            &mut view,
            &page,
            section,
            "This file exceeds the structured reader's 32 MiB limit.",
        )?;
        return Ok(view);
    }
    let mut bytes = Vec::new();
    file.take(MAX_DECODE + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 != view.profile.size {
        return Err("The cached profile changed. Refresh the list.".into());
    }
    header(&mut view.profile, &bytes);
    view.digest = format!("{:x}", Sha256::digest(&bytes));
    let doc = match records::parse(&bytes) {
        Ok(doc) if view.profile.kind == "Sony camera settings" => doc,
        result => {
            let why = if bytes.starts_with(b"SONY1") {
                result.err().unwrap_or("Unknown profile format.")
            } else {
                "The menu record layout for this format is not documented here."
            };
            let offset = section
                .checked_mul(RAW_SECTION)
                .ok_or("Invalid raw page.")?;
            let page = bytes.get(offset..).ok_or("Invalid raw page.")?;
            raw_page(
                &mut view,
                &page[..page.len().min(RAW_SECTION)],
                section,
                why,
            )?;
            return Ok(view);
        }
    };
    let rows = doc
        .sections
        .get(section)
        .ok_or("This section is no longer in the file.")?;
    let global = scope(&view.profile, &doc, 0);
    let selected = mapping::Scope { section, ..global };
    let memories = memories::Memories::new(&doc.sections);
    view.memory_summary = memories.as_ref().map(memories::Memories::summary);
    let local = match mapping::LocalMap::load(root) {
        Ok(map) => Some(map),
        Err(error) => {
            view.notice = Some(format!("{error} Showing the bundled mapping."));
            None
        }
    };
    view.highlights = doc.sections[0]
        .iter()
        .filter_map(|&r| mapping::built_in(global, r))
        .collect();
    view.highlights
        .extend(mapping::usb_groups(global, &doc.sections[0]));
    view.highlights
        .extend(mapping::sony_looks::active(global, &doc.sections[0]));
    view.highlights
        .extend(mapping::sony_picture::presets(global, &doc.sections[0]));
    view.memory_observation = local
        .as_ref()
        .and_then(|m| m.memory(&view.digest, selected.section));
    if view.memory_observation.is_none_or(|m| m.registered) {
        view.memory_highlights = mapping::sony_memory::highlights(selected, &doc.sections[0], rows);
    }
    let mut matched = mapping::memory_matches(selected, &doc.sections);
    let mut occurrences = HashMap::<u16, usize>::new();
    for &r in rows {
        let occurrence = occurrences.entry(r.id).or_default();
        let owner = local
            .as_ref()
            .filter(|m| !m.entries.is_empty())
            .and_then(|m| m.entries.get(&selected.key(r, *occurrence)));
        view.rows.push(Row {
            id: format!("0x{:04X}", r.id),
            offset: r.offset,
            size: r.size,
            count: r.count,
            raw: records::hex(r.data),
            preview: preview(r),
            memory_values: if section > 0 {
                memories.as_ref().and_then(|m| m.variants(r, *occurrence))
            } else {
                None
            },
            meaning: mapping::meaning(selected, r, owner, matched.remove(&r.id)),
        });
        *occurrence += 1;
    }
    let known_a1 = global.model == "ILCE-1M2"
        && global.file_version == "4.00"
        && global.layout == records::A1II;
    view.sections = doc
        .sections
        .iter()
        .enumerate()
        .map(|(i, s)| Section {
            name: mapping::sony_memory::section_name(global, &doc.sections[0], i)
                .unwrap_or_else(|| section_name(known_a1, i)),
            count: s.len(),
        })
        .collect();
    view.total = view.sections.iter().map(|s| s.count).sum();
    view.layout = doc.layout;
    Ok(view)
}

#[derive(Debug, Deserialize)]
pub struct Confirmation {
    pub key: PathBuf,
    pub digest: String,
    pub section: usize,
    pub offset: usize,
    pub name: String,
    pub value: String,
}

pub(super) fn settings_file(root: &Path, key: &Path) -> Result<(Profile, Vec<u8>), String> {
    let (file, mut profile) = open(root, key)?;
    if profile.size > MAX_DECODE || profile.kind != "Sony camera settings" {
        return Err("This format has no identified menu record boundaries.".into());
    }
    let mut bytes = Vec::new();
    file.take(MAX_DECODE + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 != profile.size {
        return Err("The current profile changed. Refresh and try again.".into());
    }
    header(&mut profile, &bytes);
    Ok((profile, bytes))
}

#[derive(Debug, Serialize)]
pub struct Difference {
    pub counts: Vec<usize>,
    pub previous: std::collections::BTreeMap<usize, String>,
}

/// Compare section data only so a new save time or checksum never becomes a menu change.
pub fn compare(
    root: &Path,
    key: &Path,
    before: &Path,
    digest: &str,
    section: usize,
) -> Result<Difference, String> {
    let (now, bytes) = settings_file(root, key)?;
    if format!("{:x}", Sha256::digest(&bytes)) != digest {
        return Err("The current profile changed. Refresh and try again.".into());
    }
    let (old, old_bytes) = settings_file(root, before)?;
    let current = records::parse(&bytes)?;
    let previous = records::parse(&old_bytes)?;
    if now.model != old.model
        || bytes[54..56] != old_bytes[54..56]
        || current.layout != previous.layout
    {
        return Err(
            "Choose an export with the same camera model, CAMSET header version and record layout."
                .into(),
        );
    }
    if section >= current.sections.len() {
        return Err("Unknown profile section.".into());
    }
    let mut diff = Difference {
        counts: Vec::new(),
        previous: Default::default(),
    };
    for (i, (a, b)) in current.sections.iter().zip(&previous.sections).enumerate() {
        let mut count = 0;
        for (r, old) in a.iter().zip(b) {
            if r.data != old.data {
                count += 1;
                if i == section {
                    diff.previous.insert(r.offset, records::hex(old.data));
                }
            }
        }
        diff.counts.push(count);
    }
    Ok(diff)
}

pub fn confirm(root: &Path, input: Confirmation) -> Result<(), String> {
    let (profile, bytes) = settings_file(root, &input.key)?;
    if input.digest != format!("{:x}", Sha256::digest(&bytes)) {
        return Err(
            "The current profile changed. Reload it before confirming this setting.".into(),
        );
    }
    let doc = records::parse(&bytes)?;
    let rows = doc
        .sections
        .get(input.section)
        .ok_or("Unknown profile section.")?;
    let index = rows
        .iter()
        .position(|r| r.offset == input.offset)
        .ok_or("Unknown profile entry.")?;
    let r = rows[index];
    let occurrence = rows[..index].iter().filter(|v| v.id == r.id).count();
    let key = scope(&profile, &doc, input.section).key(r, occurrence);
    mapping::confirm(root, key, r.data, &input.name, &input.value)
}
