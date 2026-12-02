//! Camera settings saved on a card, independent of its photos and capture dates.

mod archive;
mod decode;
pub mod emulator;
pub mod library;
mod mapping;
mod records;
pub mod restore;
pub(crate) use archive::{archive, archive_digest, existing_archive};

use crate::copies::{self, CopyFile};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    /// Original card-relative path, including the filename the camera expects.
    pub source: PathBuf,
    pub kind: String,
    pub size: u64,
    pub modified: chrono::NaiveDateTime,
    pub model: Option<String>,
    pub fields: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Archived,
    Unchanged,
    Staged,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Backup {
    pub root: PathBuf,
    pub path: PathBuf,
    pub status: Status,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Saved {
    pub profile: Profile,
    pub current: Option<PathBuf>,
    pub backup: Backup,
}

fn numbered(name: &str, prefix: &str) -> bool {
    name.strip_prefix(prefix)
        .is_some_and(|s| s.len() == 2 && s.bytes().all(|b| b.is_ascii_digit()))
}

fn classify(parts: &[&str], at_root: bool) -> Option<(&'static str, Option<String>)> {
    let (kind, model) = match parts {
        [name] if at_root => {
            let id = name.strip_prefix("NCSET")?.strip_suffix(".BIN")?;
            if id.len() != 3 || !id.bytes().all(|b| b.is_ascii_alphanumeric()) {
                return None;
            }
            let model = match id {
                "010" => Some("Nikon Z 9"),
                "012" => Some("Nikon Z 8"),
                "013" => Some("Nikon Z f"),
                _ => None,
            };
            ("Nikon menu settings", model)
        }
        ["SONY", "CAMSET", name] if name.ends_with(".DAT") => ("Sony camera settings", None),
        ["SONY", "SETTING", model, "CAMSET", name] if name.ends_with(".DAT") => {
            ("Sony camera settings", Some(*model))
        }
        ["SONY", "SETTING", model, name] => {
            let stem = name.strip_suffix(".DAT")?;
            if numbered(stem, "CAMPRO") {
                ("Sony memory recall", Some(*model))
            } else if numbered(stem, "CAMSET") {
                ("Sony camera settings", Some(*model))
            } else {
                return None;
            }
        }
        _ => return None,
    };
    Some((kind, model.map(str::to_owned)))
}

/// Only descend into camera settings directories. Polling for an inserted card
/// stops at the first match without opening any profile.
fn discover(root: &Path, first_only: bool) -> Result<Vec<Profile>, String> {
    let mut pending = vec![PathBuf::new()];
    let mut found = Vec::new();
    while let Some(relative) = pending.pop() {
        let dir = root.join(&relative);
        let entries = fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        for entry in entries {
            let entry = entry.map_err(|e| e.to_string())?;
            let name = entry.file_name();
            if name.to_string_lossy().starts_with('.') {
                continue;
            }
            let path = relative.join(&name);
            let parts = path
                .to_string_lossy()
                .replace('\\', "/")
                .to_ascii_uppercase();
            let sony = parts.strip_prefix("PRIVATE/").unwrap_or(&parts);
            let parts: Vec<_> = sony.split('/').collect();
            let directory = matches!(
                parts.as_slice(),
                ["PRIVATE"]
                    | ["SONY"]
                    | ["SONY", "SETTING" | "CAMSET"]
                    | ["SONY", "SETTING", _]
                    | ["SONY", "SETTING", _, "CAMSET"]
            );
            let kind = classify(&parts, relative.as_os_str().is_empty());
            if !directory && kind.is_none() {
                continue;
            }
            let meta = fs::symlink_metadata(entry.path()).map_err(|e| e.to_string())?;
            if copies::is_link(&meta) {
                continue;
            }
            if meta.is_dir() && directory {
                pending.push(path);
            } else if meta.is_file()
                && let Some((kind, model)) = kind
            {
                found.push(Profile {
                    source: path,
                    kind: kind.into(),
                    model,
                    size: meta.len(),
                    modified: chrono::DateTime::<chrono::Local>::from(
                        meta.modified().map_err(|e| e.to_string())?,
                    )
                    .naive_local(),
                    fields: Vec::new(),
                });
                if first_only {
                    return Ok(found);
                }
            }
        }
    }
    found.sort_by(|a, b| a.source.cmp(&b.source));
    Ok(found)
}

pub(crate) fn has_profiles(root: &Path) -> bool {
    discover(root, true).is_ok_and(|p| !p.is_empty())
}

pub fn on_card(root: &Path) -> Result<Vec<Profile>, String> {
    let mut found = discover(root, false)?;
    for profile in &mut found {
        if profile.kind == "Sony camera settings" {
            // Bound the optional decoder only. Backup streams the full original.
            let mut bytes = Vec::new();
            copies::open(&root.join(&profile.source))?
                .take(2 * 1024 * 1024)
                .read_to_end(&mut bytes)
                .map_err(|e| e.to_string())?;
            decode::sony(profile, &bytes);
        } else if profile.kind == "Nikon menu settings" {
            let mut header = Vec::new();
            copies::open(&root.join(&profile.source))?
                .take(32)
                .read_to_end(&mut header)
                .map_err(|e| e.to_string())?;
            decode::nikon(profile, &header);
        } else if profile.kind == "Sony memory recall"
            && let Some(slot) = profile
                .source
                .file_stem()
                .and_then(|s| s.to_str())
                .and_then(|s| s.get(6..))
                .and_then(|s| s.parse::<u8>().ok())
        {
            profile
                .fields
                .push(("Memory slot".into(), format!("M{slot}")));
        }
    }
    Ok(found)
}

/// A card with just settings still needs a dated destination.
pub fn settings_only_shoot(profiles: &[Profile]) -> Option<crate::grouping::ShootGroup> {
    let last = profiles.iter().map(|p| p.modified).max()?;
    Some(crate::grouping::ShootGroup {
        date: last.date(),
        first: last,
        last,
        photos: 0,
        photo_bytes: 0,
        videos: 0,
        video_bytes: 0,
    })
}

/// The SD and CFexpress layouts describe the same model/slot. A body serial,
/// when reported for this model, separates two bodies of the same model.
fn cache_key(
    profile: &Profile,
    on_card: &[Profile],
    camera: Option<&str>,
    serial: Option<&str>,
) -> PathBuf {
    let model_key = |s: &str| {
        s.trim_start_matches("ILCE-")
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .flat_map(char::to_uppercase)
            .collect::<String>()
    };
    let mut key = PathBuf::new();
    if let (Some(model), Some(camera), Some(serial)) = (&profile.model, camera, serial)
        && model_key(model) == model_key(camera)
        && !serial.is_empty()
        && serial.len() <= 80
        && serial
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        key.push(format!("{}-{serial}", model_key(camera)));
    } else if let Some(model) = &profile.model {
        key.push(format!("model-{}", model_key(model)));
    }
    let mut parts = profile.source.components();
    if parts.next().is_some_and(|c| c.as_os_str().eq_ignore_ascii_case("PRIVATE"))
        // If a single card contains both layouts, retain both named originals.
        && !on_card.iter().any(|p| p.source.as_os_str().eq_ignore_ascii_case(parts.as_path().as_os_str()))
    {
        return key.join(parts.as_path());
    }
    key.join(&profile.source)
}

fn profile_file(
    card: &Path,
    profile: &Profile,
    cancel: &AtomicBool,
) -> Result<(CopyFile, String), String> {
    let source = copies::file(card, profile.source.clone())?;
    let digest = archive::fingerprint(copies::open(&source.source)?, cancel)?;
    copies::unchanged(&source)?;
    Ok((source, digest))
}

fn save_current(
    cache: &Path,
    key: &Path,
    source: &CopyFile,
    digest: &str,
    cancel: &AtomicBool,
) -> Result<bool, String> {
    fs::create_dir_all(cache).map_err(|e| format!("{}: {e}", cache.display()))?;
    // Publish the bytes only once their matching card path is durable.
    restore::remember_source(cache, key, digest, &source.relative)?;
    archive::publish(
        cache,
        &Path::new("current").join(key),
        source,
        digest,
        true,
        cancel,
    )
}

#[derive(Debug, Serialize)]
pub struct LocalSave {
    pub directory: PathBuf,
    /// Full camera settings first, newest on the card first within each kind.
    pub keys: Vec<PathBuf>,
    pub updated: usize,
    pub error: Option<String>,
}

/// Save only the card's profiles, using the same current slots as a media import.
pub fn save_from_card(
    card: &Path,
    cache: &Path,
    camera: Option<&str>,
    serial: Option<&str>,
    cancel: &AtomicBool,
    check_card: impl Fn() -> Result<(), String>,
) -> Result<LocalSave, String> {
    copies::cancelled(cancel)?;
    check_card()?;
    let mut profiles = on_card(card)?;
    if profiles.is_empty() {
        check_card()?;
    }
    profiles.sort_by_key(|p| {
        (
            p.kind == "Sony memory recall",
            std::cmp::Reverse(p.modified),
        )
    });
    let mut result = LocalSave {
        directory: cache.join("current"),
        keys: Vec::new(),
        updated: 0,
        error: None,
    };
    for profile in &profiles {
        let key = cache_key(profile, &profiles, camera, serial);
        let saved = profile_file(card, profile, cancel).and_then(|(source, digest)| {
            check_card()?;
            save_current(cache, &key, &source, &digest, cancel)
        });
        match saved {
            Ok(updated) => {
                result.updated += usize::from(updated);
                result.keys.push(key);
            }
            Err(error) if result.keys.is_empty() => return Err(error),
            Err(error) => {
                result.error = Some(error);
                break;
            }
        }
    }
    Ok(result)
}

/// Returns the durable local files to include in the offline recovery manifest.
pub(crate) fn capture(
    request: &crate::import::ImportRequest,
    profiles: &[Profile],
    shoot: &Path,
    cancel: &AtomicBool,
    saved: &mut Vec<Saved>,
    check_volumes: impl Fn() -> Result<(), String>,
) -> Result<Vec<CopyFile>, String> {
    let mut staged = std::collections::BTreeMap::new();
    for profile in profiles {
        copies::cancelled(cancel)?;
        check_volumes()?;
        let (source, digest) = profile_file(&request.root, profile, cancel)?;
        let current = if let Some(cache) = &request.profile_cache {
            let key = cache_key(
                profile,
                profiles,
                request.camera.as_deref(),
                request.camera_serial.as_deref(),
            );
            save_current(cache, &key, &source, &digest, cancel)?;
            Some(cache.join("current").join(key))
        } else {
            None
        };
        let proposed = shoot
            .join("profile")
            .join(&digest)
            .join(profile.source.file_name().unwrap());
        let backup = if !request.offline {
            archive(&request.nas_root, &proposed, &source, cancel)?
        } else if let Some(nas) = &request.relay_to
            && let Ok(Some(path)) = existing_archive(nas, &digest, &source, cancel)
        {
            Backup {
                root: nas.clone(),
                path,
                status: Status::Unchanged,
            }
        } else {
            archive::publish(
                &request.nas_root,
                &proposed,
                &source,
                &digest,
                false,
                cancel,
            )?;
            staged.insert(
                proposed.clone(),
                copies::file(&request.nas_root, proposed.clone())?,
            );
            Backup {
                root: request.nas_root.clone(),
                path: proposed,
                status: Status::Staged,
            }
        };
        saved.push(Saved {
            profile: profile.clone(),
            current,
            backup,
        });
    }
    Ok(staged.into_values().collect())
}
