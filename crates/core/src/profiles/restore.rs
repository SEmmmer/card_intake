//! Restore an imported profile to the path the camera used on the card.
mod targets;
#[cfg(test)]
mod tests;
use super::{archive, archive_digest, library};
use crate::{copies, import::ImportResult};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Seek, Write},
    path::{Component, Path, PathBuf},
    sync::atomic::AtomicBool,
};
pub use targets::{CardId, Target, check_target, targets};

fn origin_path(key: &Path, digest: &str) -> Option<PathBuf> {
    (digest.len() == 64
        && digest
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()))
    .then(|| {
        Path::new("sources")
            .join(digest)
            .join(key)
            .with_extension("json")
    })
}

// The cache shares one Sony slot across SD and CFexpress. Only the recorded
// source retains PRIVATE/ and the original casing used by the camera.
pub(super) fn validate_source(key: &Path, source: &Path) -> Result<(), String> {
    let valid = |p: &Path| {
        p.components().all(|c| matches!(c, Component::Normal(s) if !s.to_string_lossy().contains([':', '\\', '\0'])))
    };
    let slot = |p: &Path| {
        let path = p.to_string_lossy().replace('\\', "/").to_ascii_uppercase();
        match path.strip_prefix("PRIVATE/") {
            Some(sony) if sony.starts_with("SONY/") => sony.to_owned(),
            _ => path,
        }
    };
    let (cached, _, _) = library::identity(key).ok_or("Choose a cached camera profile.")?;
    if !valid(key) || !valid(source) || slot(source) != slot(&cached) {
        return Err("The recorded card path does not match this camera profile.".into());
    }
    Ok(())
}

pub(super) fn remember_source(
    root: &Path,
    key: &Path,
    digest: &str,
    source: &Path,
) -> Result<(), String> {
    validate_source(key, source)?;
    let relative = origin_path(key, digest).ok_or("Invalid profile digest.")?;
    copies::inspect(root, &relative)?;
    let path = root.join(&relative);
    let bytes = serde_json::to_vec(source).map_err(|e| e.to_string())?;
    match fs::read(&path) {
        Ok(old) if old == bytes => return Ok(()),
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e.to_string()),
        _ => {}
    }
    let mut temp = archive::temporary(root, &relative)?;
    temp.write_all(&bytes)
        .and_then(|()| temp.as_file().sync_all())
        .map_err(|e| e.to_string())?;
    temp.persist(path).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn recorded_source(
    root: &Path,
    key: &Path,
    digest: &str,
    imports: &[ImportResult],
) -> Result<Option<PathBuf>, String> {
    copies::inspect(&root.join("current"), key)?;
    let Some(relative) = origin_path(key, digest) else {
        return Ok(None);
    };
    copies::inspect(root, &relative)?;
    let path = root.join(&relative);
    match fs::read(&path) {
        Ok(bytes) => {
            let source: PathBuf =
                serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
            validate_source(key, &source)?;
            return Ok(Some(source));
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.to_string()),
    }
    let current = root.join("current").join(key);
    // Preserve the original path from older installs before their history rolls off.
    let Some(saved) = imports.iter().flat_map(|i| &i.profiles).find(|s| {
        s.current.as_ref() == Some(&current) && archive_digest(&s.backup.path) == Some(digest)
    }) else {
        return Ok(None);
    };
    validate_source(key, &saved.profile.source)?;
    // Read-only caches can still use the path from history.
    let _ = remember_source(root, key, digest, &saved.profile.source);
    Ok(Some(saved.profile.source.clone()))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileCheck {
    pub bytes: u64,
    pub xxh64: String,
}

impl FileCheck {
    fn new(bytes: u64, hash: u64) -> Self {
        Self {
            bytes,
            xxh64: format!("{hash:016x}"),
        }
    }
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Outcome {
    Written { path: PathBuf, check: FileCheck },
    Identical { path: PathBuf, check: FileCheck },
    Conflict { path: PathBuf, existing: FileCheck },
}

#[derive(Deserialize)]
pub struct Selection {
    pub key: PathBuf,
    pub digest: String,
    pub source: PathBuf,
    pub replace: Option<FileCheck>,
}

fn destination(
    root: &Path,
    source: &Path,
    cancel: &AtomicBool,
) -> Result<Option<FileCheck>, String> {
    copies::inspect(root, source)?;
    let path = root.join(source);
    let meta = match fs::symlink_metadata(&path) {
        Ok(m) if m.is_file() && !copies::is_link(&m) => m,
        Ok(_) => return Err(format!("{} is not a regular file.", path.display())),
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    Ok(Some(FileCheck::new(
        meta.len(),
        copies::hash(&path, meta.len(), cancel)?,
    )))
}

/// The caller supplies the independently resolved origin and revalidates the
/// selected physical volume before staging, publishing, and reporting success.
pub fn write(
    root: &Path,
    selection: &Selection,
    recorded: &Path,
    card: &Path,
    cancel: &AtomicBool,
    check_card: impl Fn() -> Result<(), String>,
) -> Result<Outcome, String> {
    validate_source(&selection.key, recorded)?;
    if recorded != selection.source {
        return Err("The original card path changed. Refresh the profile.".into());
    }
    let file = copies::file(&root.join("current"), selection.key.clone())?;
    write_copy(
        &file,
        &selection.digest,
        selection.replace.as_ref(),
        card,
        recorded,
        cancel,
        check_card,
    )
}

pub(super) fn write_copy(
    file: &copies::CopyFile,
    digest: &str,
    replace: Option<&FileCheck>,
    card: &Path,
    recorded: &Path,
    cancel: &AtomicBool,
    check_card: impl Fn() -> Result<(), String>,
) -> Result<Outcome, String> {
    let mut input = copies::open(&file.source)?;
    if archive::fingerprint(&mut input, cancel)? != digest {
        return Err("The current profile changed. Refresh it before writing.".into());
    }
    input.rewind().map_err(|e| e.to_string())?;
    check_card()?;
    let path = card.join(recorded);
    let existing = destination(card, recorded, cancel)?;
    if let Some(check) = &existing {
        let hash = copies::stream(&mut input, None, file.size, cancel, |_| {})?;
        copies::unchanged(file)?;
        check_card()?;
        if *check == FileCheck::new(file.size, hash) {
            return Ok(Outcome::Identical {
                path,
                check: check.clone(),
            });
        }
        if replace != Some(check) {
            return Ok(Outcome::Conflict {
                path,
                existing: check.clone(),
            });
        }
        input.rewind().map_err(|e| e.to_string())?;
    } else if replace.is_some() {
        return Err("The file selected for replacement disappeared. Check the card again.".into());
    }
    let mut temp = archive::temporary(card, recorded)?;
    let hash = copies::stream(
        &mut input,
        Some(temp.as_file_mut()),
        file.size,
        cancel,
        |_| {},
    )?;
    copies::unchanged(file)?;
    temp.as_file().sync_all().map_err(|e| e.to_string())?;
    let staged = temp.reopen().map_err(|e| e.to_string())?;
    if archive::fingerprint(staged, cancel)? != digest {
        return Err("The staged card file failed verification. Retry the write.".into());
    }
    check_card()?;
    let now = destination(card, recorded, cancel)?;
    if now != existing {
        return Err("The file on the card changed during the write. Check it again.".into());
    }
    copies::cancelled(cancel)?;
    let published = if existing.is_some() {
        temp.persist(&path)
    } else {
        temp.persist_noclobber(&path)
    };
    drop(published.map_err(|e| format!("Couldn't save {}: {e}", path.display()))?);
    // After publication always finish the final-path readback, even on cancellation.
    let check = FileCheck::new(file.size, hash);
    if destination(card, recorded, &AtomicBool::new(false))?.as_ref() != Some(&check) {
        return Err(format!(
            "{} failed xxHash64 readback. Check the card and retry.",
            path.display()
        ));
    }
    check_card()?;
    Ok(Outcome::Written { path, check })
}
