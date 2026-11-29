use super::{CardRecord, Ledger};
use crate::import::ImportResult;
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Serialize)]
pub struct CardMatch {
    pub card_key: String,
    pub shared_cameras: Vec<String>,
    pub same_capacity: bool,
}

impl CardRecord {
    pub(super) fn could_be_sd(&self) -> bool {
        self.health.is_empty()
            && self.bus.as_deref() != Some("NVMe")
            && (self.sd_class.is_some()
                || matches!(self.bus.as_deref(), Some("SD" | "MMC"))
                // Older records and some readers only report a mounted volume.
                || (self.hardware_serial.is_none()
                    && matches!(self.bus.as_deref(), None | Some("USB"))))
    }

    fn can_merge_into(&self, target: &Self) -> bool {
        fn conflict<T: PartialEq>(a: Option<T>, b: Option<T>) -> bool {
            matches!((a, b), (Some(a), Some(b)) if a != b)
        }
        self.id != target.id
            && target.registered
            && self.could_be_sd()
            && target.could_be_sd()
            && !conflict(
                self.hardware_serial.as_ref(),
                target.hardware_serial.as_ref(),
            )
            && !conflict(self.sd_class.as_ref(), target.sd_class.as_ref())
            && !conflict(self.media_bytes, target.media_bytes)
    }
}

pub(super) fn remember_import_camera(cards: &mut [CardRecord], import: &ImportResult) {
    let Some(model) = import.camera.as_deref() else {
        return;
    };
    let mut owners = cards.iter_mut().filter(|c| match &import.card_key {
        Some(key) => c.id == *key,
        None => import
            .card_id
            .as_deref()
            .is_some_and(|v| c.current_volume_id() == v || c.id == v),
    });
    if let Some(card) = owners.next()
        && owners.next().is_none()
    {
        card.remember_camera(Some(model));
    }
}

impl Ledger {
    /// Suggestions are presented for a person's choice. They never change how an
    /// inserted card is identified, even when only one saved card matches.
    pub fn card_matches(&self) -> BTreeMap<String, Vec<CardMatch>> {
        let mut by_card = BTreeMap::new();
        for source in self.cards.iter().filter(|c| c.could_be_sd()) {
            let mut matches: Vec<_> = self
                .cards
                .iter()
                .filter(|c| source.can_merge_into(c))
                .map(|target| CardMatch {
                    card_key: target.id.clone(),
                    shared_cameras: source
                        .camera_models
                        .iter()
                        .filter(|m| target.camera_models.contains(m))
                        .cloned()
                        .collect(),
                    same_capacity: source.media_bytes.is_some()
                        && source.media_bytes == target.media_bytes
                        || source.capacity_bytes.is_some()
                            && source.capacity_bytes == target.capacity_bytes,
                })
                .collect();
            // Ties keep the ledger's most-recently-seen order.
            matches.sort_by_key(|m| (m.shared_cameras.is_empty(), !m.same_capacity));
            if !matches.is_empty() {
                by_card.insert(source.id.clone(), matches);
            }
        }
        by_card
    }

    /// Joins a new or previously registered sighting to the saved card the user chose.
    pub fn merge_sd_cards(
        &mut self,
        source_key: &str,
        target_key: &str,
    ) -> Result<(), &'static str> {
        let index = |key: &str| {
            self.cards
                .iter()
                .position(|c| c.id == key)
                .ok_or("This card record is no longer available. Choose a card again.")
        };
        let (from, into) = (index(source_key)?, index(target_key)?);
        if !self.cards[from].can_merge_into(&self.cards[into]) {
            return Err("Choose a compatible saved SD card to merge into.");
        }
        let source_is_current = self.cards[from].last_seen >= self.cards[into].last_seen;
        self.fold_into(from, into, source_is_current);
        self.cards.sort_by_key(|c| std::cmp::Reverse(c.last_seen));
        Ok(())
    }
}
