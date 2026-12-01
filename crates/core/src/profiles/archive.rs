//! The shared index reserves one shoot-relative filename per content digest.
//! A reservation is never evidence of a completed backup: check the file itself.

use super::{Backup, Status};
use crate::{
    copies::{self, CopyFile},
    send,
};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

pub(super) fn fingerprint(file: impl Read, cancel: &AtomicBool) -> Result<String, String> {
    let mut reader = BufReader::with_capacity(64 * 1024, file);
    let mut digest = Sha256::new();
    loop {
        copies::cancelled(cancel)?;
        let bytes = reader.fill_buf().map_err(|e| e.to_string())?;
        if bytes.is_empty() {
            break;
        }
        let n = bytes.len();
        digest.update(bytes);
        reader.consume(n);
    }
    Ok(format!("{:x}", digest.finalize()))
}

/// Only paths generated for profile versions receive special Send handling.
pub(crate) fn archive_digest(path: &Path) -> Option<&str> {
    let dir = path.parent()?;
    let digest = dir.file_name()?.to_str()?;
    let profile = dir.parent()?;
    if profile.file_name()? != "profile"
        || send::shoot_date(profile.parent()?).is_err()
        || digest.len() != 64
        || !digest
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    {
        return None;
    }
    Some(digest)
}

fn index_path(digest: &str) -> PathBuf {
    Path::new(".card-intake/profile-index").join(digest)
}

fn reservation(root: &Path, digest: &str) -> Result<Option<PathBuf>, String> {
    let index = index_path(digest);
    copies::inspect(root, &index)?;
    let mut text = String::new();
    match File::open(root.join(&index)) {
        Ok(f) => f
            .take(4096)
            .read_to_string(&mut text)
            .map_err(|e| e.to_string())?,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{}: {e}", root.join(index).display())),
    };
    let path = PathBuf::from(text);
    if archive_digest(&path) != Some(digest) {
        return Err(format!(
            "Invalid profile backup location in {}.",
            index.display()
        ));
    }
    copies::inspect(root, &path)?;
    Ok(Some(path))
}

pub(super) fn temporary(root: &Path, relative: &Path) -> Result<tempfile::NamedTempFile, String> {
    copies::inspect(root, relative)?;
    let parent = root.join(relative.parent().ok_or("Missing profile folder")?);
    fs::create_dir_all(&parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    copies::inspect(root, relative)?;
    tempfile::Builder::new()
        .prefix(".card-intake-")
        .suffix(".part")
        .tempfile_in(parent)
        .map_err(|e| e.to_string())
}

/// Compare all bytes, even when size and timestamp agree. Reads use a bounded
/// buffer for an unusually large or damaged settings file.
fn identical(
    root: &Path,
    relative: &Path,
    file: &CopyFile,
    cancel: &AtomicBool,
) -> Result<Option<bool>, String> {
    copies::inspect(root, relative)?;
    let target = root.join(relative);
    let meta = match fs::symlink_metadata(&target) {
        Ok(meta) => meta,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{}: {e}", target.display())),
    };
    if !meta.is_file() || copies::is_link(&meta) {
        return Err(copies::conflict(&target));
    }
    if meta.len() != file.size {
        return Ok(Some(false));
    }
    let mut source = BufReader::with_capacity(64 * 1024, copies::open(&file.source)?);
    let mut other = copies::open(&target)?;
    let mut buffer = vec![0; source.capacity()];
    loop {
        copies::cancelled(cancel)?;
        let bytes = source.fill_buf().map_err(|e| e.to_string())?;
        if bytes.is_empty() {
            break;
        }
        let n = bytes.len();
        other
            .read_exact(&mut buffer[..n])
            .map_err(|e| e.to_string())?;
        if bytes != &buffer[..n] {
            return Ok(Some(false));
        }
        source.consume(n);
    }
    copies::unchanged(file)?;
    Ok(Some(
        other.read(&mut buffer[..1]).map_err(|e| e.to_string())? == 0,
    ))
}

pub(super) fn publish(
    root: &Path,
    relative: &Path,
    source: &CopyFile,
    digest: &str,
    replace: bool,
    cancel: &AtomicBool,
) -> Result<bool, String> {
    copies::cancelled(cancel)?;
    copies::unchanged(source)?;
    match identical(root, relative, source, cancel)? {
        Some(true) => return Ok(false),
        Some(false) if !replace => return Err(copies::conflict(&root.join(relative))),
        _ => {}
    }
    let mut temp = temporary(root, relative)?;
    copies::stream(
        &mut copies::open(&source.source)?,
        Some(temp.as_file_mut()),
        source.size,
        cancel,
        |_| {},
    )?;
    copies::unchanged(source)?;
    temp.as_file().sync_all().map_err(|e| e.to_string())?;
    if fingerprint(temp.reopen().map_err(|e| e.to_string())?, cancel)? != digest {
        return Err(format!(
            "{} changed or its profile copy failed verification.",
            source.source.display()
        ));
    }
    copies::cancelled(cancel)?;
    copies::inspect(root, relative)?;
    let target = root.join(relative);
    let published = if replace {
        temp.persist(&target)
    } else {
        temp.persist_noclobber(&target)
    };
    match published {
        Ok(_) => Ok(true),
        Err(e)
            if e.error.kind() == io::ErrorKind::AlreadyExists
                && identical(root, relative, source, cancel)? == Some(true) =>
        {
            Ok(false)
        }
        Err(e) => Err(format!("Couldn't save {}: {e}", target.display())),
    }
}

pub(crate) fn existing_archive(
    root: &Path,
    digest: &str,
    source: &CopyFile,
    cancel: &AtomicBool,
) -> Result<Option<PathBuf>, String> {
    let Some(path) = reservation(root, digest)? else {
        return Ok(None);
    };
    match identical(root, &path, source, cancel)? {
        Some(true) => Ok(Some(path)),
        Some(false) => Err(copies::conflict(&root.join(path))),
        None => Ok(None),
    }
}

pub(crate) fn archive(
    root: &Path,
    proposed: &Path,
    source: &CopyFile,
    cancel: &AtomicBool,
) -> Result<Backup, String> {
    let digest = archive_digest(proposed).ok_or("Invalid profile version path.")?;
    copies::cancelled(cancel)?;
    if fingerprint(copies::open(&source.source)?, cancel)? != digest {
        return Err(format!(
            "{} no longer matches the saved camera profile.",
            source.source.display()
        ));
    }
    let path = match reservation(root, digest)? {
        Some(path) => path,
        None => {
            let index = index_path(digest);
            let mut temp = temporary(root, &index)?;
            // Slash-separated paths are readable by all computers using the share.
            let text = proposed
                .to_str()
                .ok_or("Invalid profile filename")?
                .replace('\\', "/");
            temp.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
            temp.as_file().sync_all().map_err(|e| e.to_string())?;
            match temp.persist_noclobber(root.join(&index)) {
                Ok(_) => proposed.to_path_buf(),
                Err(e) if e.error.kind() == io::ErrorKind::AlreadyExists => {
                    reservation(root, digest)?.ok_or("The profile index changed during backup.")?
                }
                Err(e) => return Err(format!("Couldn't reserve the profile backup location: {e}")),
            }
        }
    };
    let copied = publish(root, &path, source, digest, false, cancel)?;
    Ok(Backup {
        root: root.to_owned(),
        path,
        status: if copied {
            Status::Archived
        } else {
            Status::Unchanged
        },
    })
}
