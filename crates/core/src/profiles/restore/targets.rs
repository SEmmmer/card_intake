use crate::{
    backup, card_details,
    ledger::CardRecord,
    nas, offline,
    storage::{self, DriveIdentity},
    volume_info::{self, VolumeInfo},
    volumes,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardId {
    pub root: PathBuf,
    pub id: String,
    pub serial: Option<String>,
}

#[derive(Serialize)]
pub struct Target {
    #[serde(flatten)]
    pub card: CardId,
    pub label: String,
}

fn eligible(info: &VolumeInfo, drive: &DriveIdentity, known: bool, camera_folders: bool) -> bool {
    let looks_like_card = |product: &str| {
        let s = product.to_ascii_uppercase();
        s.contains("CFEXPRESS")
            || s.contains("XQD")
            || s.contains("CEA-")
            || s.contains("CEB-")
            || s.contains("MRW-G")
    };
    camera_folders
        || known
        || info.removable
        || matches!(
            drive.bus.as_deref().or(info.bus.as_deref()),
            Some("SD" | "MMC" | "Secure Digital")
        )
        || drive.product.as_deref().is_some_and(looks_like_card)
        || info.reader.as_deref().is_some_and(looks_like_card)
}

// Only called with roots returned by the operating system. Empty, freshly
// formatted cards have no DCIM directory and have a newly assigned volume ID.
fn target(root: &Path, cards: &[CardRecord]) -> Option<Target> {
    if volumes::volume_root(root).as_deref() != Some(root)
        || offline::system_volume(root)
        || !matches!(nas::location(root), Some(nas::Location::Local(_)))
    {
        return None;
    }
    let volume = volume_info::volume_info(root);
    if !volume
        .filesystem
        .as_deref()?
        .to_ascii_uppercase()
        .contains("FAT")
        || !backup::marker_folders(root).ok()?.is_empty()
    {
        return None;
    }
    let id = volume.id.as_deref()?;
    if card_details::volume_serial_on_card(root).is_some_and(|own| own != id) {
        return None;
    }
    let drive = storage::identify(root);
    let known = cards.iter().find(|c| {
        c.registered
            && match (drive.card_serial.as_ref(), c.hardware_serial.as_ref()) {
                (Some(actual), Some(expected)) => actual == expected,
                _ => c.current_volume_id() == id,
            }
    });
    if !eligible(
        &volume,
        &drive,
        known.is_some(),
        volumes::camera_card(root).is_some(),
    ) {
        return None;
    }
    let label = known
        .and_then(|c| c.name.clone())
        .or(volume.name)
        .or(drive.product)
        .or(volume.reader)
        .unwrap_or_else(|| "Camera card".into());
    Some(Target {
        card: CardId {
            root: root.into(),
            id: id.into(),
            serial: drive.card_serial,
        },
        label,
    })
}

pub fn targets(cards: &[CardRecord]) -> Vec<Target> {
    volumes::mount_points()
        .iter()
        .filter_map(|root| target(root, cards))
        .collect()
}

pub fn check_target(expected: &CardId, cards: &[CardRecord]) -> Result<(), String> {
    if !volumes::mount_points().contains(&expected.root)
        || target(&expected.root, cards).is_none_or(|actual| actual.card != *expected)
    {
        return Err("The selected card was removed, reformatted or replaced. Select the inserted card again.".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn empty_removable_media_and_fixed_cfexpress_can_be_selected() {
        let mut volume = VolumeInfo::default();
        let mut drive = DriveIdentity {
            bus: Some("NVMe".into()),
            ..Default::default()
        };
        assert!(!eligible(&volume, &drive, false, false));
        assert!(eligible(&volume, &drive, true, false));
        assert!(eligible(&volume, &drive, false, true));
        drive.product = Some("CEA-G240T".into());
        assert!(eligible(&volume, &drive, false, false));
        volume.removable = true;
        assert!(eligible(&volume, &DriveIdentity::default(), false, false));
    }
}
