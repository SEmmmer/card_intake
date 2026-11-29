//! The cards and cameras this app has seen, kept between runs as one JSON file. Only
//! registered cards (My Cards) are saved; a new card is kept while the app runs.

use crate::health::CardHealth;
use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};
use std::io;
use std::path::Path;

mod sd;
pub use sd::CardMatch;

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ledger {
    pub cards: Vec<CardRecord>,
    pub cameras: Vec<CameraRecord>,
    #[serde(default)]
    pub imports: Vec<crate::import::ImportResult>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CardRecord {
    /// The record's key. For a card whose own serial number is known it's
    /// `sn:<serial>`, which survives formatting; otherwise the volume ID the card had
    /// when it was first seen.
    pub id: String,
    /// The volume ID the card has now. Formatting gives it a new one. Ledgers from
    /// before this field existed keep it in `id`.
    #[serde(default)]
    pub volume_id: Option<String>,
    /// A name the user gives the card, e.g. "A1-1". Not editable yet.
    pub name: Option<String>,
    /// The card's model, e.g. "CEA-G240T", when the reader shows the card itself.
    #[serde(default)]
    pub model: Option<String>,
    /// How the card was connected the last time: "NVMe", "USB", "SD"...
    #[serde(default)]
    pub bus: Option<String>,
    /// "SDHC", "SDXC"... for an SD card, from its size.
    #[serde(default)]
    pub sd_class: Option<String>,
    /// Changes of volume ID recognised by hardware serial or confirmed by the user.
    #[serde(default)]
    pub formats: u32,
    pub capacity_bytes: Option<u64>,
    /// Whole-media bytes, when reported by the reader. The volume's usable size can
    /// change with its file system.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media_bytes: Option<u64>,
    /// Camera models observed on this card, including before its first import.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub camera_models: Vec<String>,
    pub filesystem: Option<String>,
    pub reader: Option<String>,
    pub first_seen: NaiveDateTime,
    pub last_seen: NaiveDateTime,
    /// How many times the card was inserted while the app was running.
    pub insertions: u32,
    /// The card's own serial number, from its health log. Survives formatting.
    #[serde(default)]
    pub hardware_serial: Option<String>,
    /// Health log readings, oldest first.
    #[serde(default)]
    pub health: Vec<HealthReading>,
    /// Registered as one of the user's cards (My Cards). A card the app hasn't seen is
    /// new until then: it's kept while the app runs but never saved. Cards in ledgers
    /// from before registration existed are registered.
    #[serde(default = "registered")]
    pub registered: bool,
}

fn registered() -> bool {
    true
}

impl CardRecord {
    pub fn current_volume_id(&self) -> &str {
        self.volume_id.as_deref().unwrap_or(&self.id)
    }

    fn remember_camera(&mut self, model: Option<&str>) {
        if let Some(model) = model.map(str::trim).filter(|s| !s.is_empty())
            && self.could_be_sd()
            && !self.camera_models.iter().any(|s| s == model)
        {
            self.camera_models.push(model.to_owned());
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HealthReading {
    pub at: NaiveDateTime,
    pub health: CardHealth,
}

/// Health readings kept per card; older ones are dropped.
const MAX_HEALTH_READINGS: usize = 100;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CameraRecord {
    pub model: String,
    pub serial: Option<String>,
    pub firmware: Option<String>,
    pub first_seen: NaiveDateTime,
    pub last_seen: NaiveDateTime,
    /// Shutter count readings, oldest first. A reading is added only when the count changes.
    pub shutter_counts: Vec<ShutterReading>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShutterReading {
    pub at: NaiveDateTime,
    pub count: u64,
}

/// What the app learned about a card when it was inserted.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CardSighting {
    /// The volume ID, which formatting changes.
    pub volume_id: Option<String>,
    /// The card's own serial number, which formatting doesn't change.
    pub hardware_serial: Option<String>,
    pub model: Option<String>,
    pub bus: Option<String>,
    pub sd_class: Option<String>,
    pub capacity_bytes: Option<u64>,
    pub media_bytes: Option<u64>,
    pub camera_model: Option<String>,
    pub filesystem: Option<String>,
    pub reader: Option<String>,
}

/// What the app learned about a camera from the newest photo on a card.
#[derive(Debug, Clone, PartialEq)]
pub struct CameraSighting {
    pub model: String,
    pub serial: Option<String>,
    pub firmware: Option<String>,
    pub shutter_count: Option<u64>,
}

impl Ledger {
    pub fn record_import(&mut self, result: crate::import::ImportResult) {
        sd::remember_import_camera(&mut self.cards, &result);
        self.imports.retain(|r| r.started_at != result.started_at);
        self.imports.insert(0, result);
        while self.imports.len() > 100 {
            let Some(index) = self
                .imports
                .iter()
                .enumerate()
                // The newest result must stay available for Lightroom and Send,
                // even when protected offline records already fill the limit.
                .rposition(|(i, r)| i != 0 && (!r.offline || r.sent.is_some()))
            else {
                break;
            };
            self.imports.remove(index);
        }
    }

    /// Loads the ledger, or starts an empty one if the file doesn't exist yet.
    pub fn load(path: &Path) -> io::Result<Self> {
        match std::fs::read_to_string(path) {
            Ok(text) => {
                let mut ledger: Self = serde_json::from_str(&text).map_err(io::Error::other)?;
                for import in &ledger.imports {
                    sd::remember_import_camera(&mut ledger.cards, import);
                }
                Ok(ledger)
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e),
        }
    }

    /// Saves by writing a temporary file and renaming it, so a crash never leaves half a
    /// file. New cards aren't saved: only the ones registered.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        let saved = Ledger {
            cards: self
                .cards
                .iter()
                .filter(|c| c.registered)
                .cloned()
                .collect(),
            ..self.clone()
        };
        let text = serde_json::to_string_pretty(&saved).map_err(io::Error::other)?;
        std::fs::write(&tmp, text)?;
        std::fs::rename(tmp, path)
    }

    /// The record a card belongs to: by its own serial number when known, otherwise
    /// by its current volume ID (unless that record belongs to a card with another serial).
    fn find_card(&self, seen: &CardSighting) -> Option<usize> {
        if let Some(serial) = &seen.hardware_serial
            && let Some(i) = self
                .cards
                .iter()
                .position(|c| c.hardware_serial.as_ref() == Some(serial))
        {
            return Some(i);
        }
        let volume = seen.volume_id.as_deref()?;
        self.cards.iter().position(|c| {
            c.current_volume_id() == volume
                && (c.hardware_serial.is_none() || seen.hardware_serial.is_none())
        })
    }

    /// A record of the same card made when only its volume ID could be read: the card,
    /// formatted since, was inserted through a reader that couldn't reach its serial
    /// number (a USB bridge, e.g. an MRW-G3 on a plain USB port), so it looked new.
    /// `card` is the card's own record, recognised by `seen`'s serial number. A record
    /// of another size is another card.
    fn volume_only_twin(&self, card: usize, seen: &CardSighting) -> Option<usize> {
        let volume = seen.volume_id.as_deref()?;
        let own = &self.cards[card];
        if seen.hardware_serial.is_none() || own.hardware_serial != seen.hardware_serial {
            return None;
        }
        self.cards.iter().enumerate().position(|(i, c)| {
            i != card
                && c.hardware_serial.is_none()
                && c.current_volume_id() == volume
                && (c.capacity_bytes.is_none()
                    || seen.capacity_bytes.is_none()
                    || c.capacity_bytes == seen.capacity_bytes)
        })
    }

    /// Another card whose folders Windows is showing in place of this card's. After a
    /// card is swapped in a reader Windows didn't see empty, it can keep the old
    /// card's file system: the old volume ID and file names over the new card's data,
    /// while the card itself gives its own serial number. Two cards never share a
    /// volume ID otherwise.
    pub fn shown_instead(&self, seen: &CardSighting) -> Option<&CardRecord> {
        let (serial, volume) = (seen.hardware_serial.as_ref()?, seen.volume_id.as_deref()?);
        self.cards.iter().find(|c| {
            c.current_volume_id() == volume
                && c.hardware_serial
                    .as_ref()
                    .is_some_and(|other| other != serial)
        })
    }

    /// Remembers a card and returns its record's key, or `None` when there's nothing
    /// to recognise it by (no serial number and no volume ID).
    pub fn record_card(&mut self, seen: CardSighting, now: NaiveDateTime) -> Option<String> {
        // The card as it looked when its serial couldn't be read folds into its own
        // record, imports and registration included.
        let found = self
            .find_card(&seen)
            .map(|i| match self.volume_only_twin(i, &seen) {
                Some(twin) => self.fold_into(twin, i, true),
                None => i,
            });
        let key = match found {
            Some(i) => {
                let card = &mut self.cards[i];
                if let Some(volume) = seen.volume_id {
                    // Only a card recognised by its serial can come back with a new
                    // volume ID: it was formatted.
                    if card.current_volume_id() != volume {
                        card.formats += 1;
                    }
                    card.volume_id = Some(volume);
                }
                card.last_seen = now;
                card.insertions += 1;
                card.hardware_serial = seen.hardware_serial.or(card.hardware_serial.take());
                card.model = seen.model.or(card.model.take());
                card.bus = seen.bus.or(card.bus.take());
                card.sd_class = seen.sd_class.or(card.sd_class.take());
                card.capacity_bytes = seen.capacity_bytes.or(card.capacity_bytes);
                card.media_bytes = seen.media_bytes.or(card.media_bytes);
                card.remember_camera(seen.camera_model.as_deref());
                card.filesystem = seen.filesystem.or(card.filesystem.take());
                card.reader = seen.reader.or(card.reader.take());
                card.id.clone()
            }
            None => {
                let mut id = match (&seen.hardware_serial, &seen.volume_id) {
                    (Some(serial), _) => format!("sn:{serial}"),
                    (None, Some(volume)) => volume.clone(),
                    (None, None) => return None,
                };
                // A saved card may still use its first volume ID as its key after
                // formatting. A different sighting must get its own record.
                if self.cards.iter().any(|card| card.id == id) {
                    id = format!("card:{}", uuid::Uuid::new_v4());
                }
                let mut card = CardRecord {
                    id: id.clone(),
                    volume_id: seen.volume_id,
                    name: None,
                    model: seen.model,
                    bus: seen.bus,
                    sd_class: seen.sd_class,
                    formats: 0,
                    capacity_bytes: seen.capacity_bytes,
                    media_bytes: seen.media_bytes,
                    camera_models: Vec::new(),
                    filesystem: seen.filesystem,
                    reader: seen.reader,
                    first_seen: now,
                    last_seen: now,
                    insertions: 1,
                    hardware_serial: seen.hardware_serial,
                    health: Vec::new(),
                    registered: false,
                };
                card.remember_camera(seen.camera_model.as_deref());
                self.cards.push(card);
                id
            }
        };
        self.cards.sort_by_key(|c| std::cmp::Reverse(c.last_seen));
        Some(key)
    }

    /// Adds a new card to My Cards. Returns false if the card isn't known.
    pub fn register_card(&mut self, card_key: &str) -> bool {
        let card = self.cards.iter_mut().find(|c| c.id == card_key);
        card.map(|c| c.registered = true).is_some()
    }

    /// Forgets a card without changing the imports that mention it.
    pub fn remove_card(&mut self, card_key: &str) -> bool {
        let before = self.cards.len();
        self.cards.retain(|c| c.id != card_key);
        self.cards.len() != before
    }

    /// The key of the record this card belongs to, without recording anything.
    pub fn card_key(&self, seen: &CardSighting) -> Option<String> {
        self.find_card(seen).map(|i| self.cards[i].id.clone())
    }

    /// The key of the card that has this volume ID now.
    pub fn card_key_for_volume(&self, volume_id: &str) -> Option<String> {
        self.cards
            .iter()
            .find(|c| c.current_volume_id() == volume_id)
            .map(|c| c.id.clone())
    }

    /// Adds a health reading to a known card. Returns false if the card isn't known.
    pub fn record_health(
        &mut self,
        card_key: &str,
        health: CardHealth,
        now: NaiveDateTime,
    ) -> bool {
        let Some(card) = self.cards.iter_mut().find(|c| c.id == card_key) else {
            return false;
        };
        if health.serial.is_some() {
            card.hardware_serial = health.serial.clone();
        }
        card.health.push(HealthReading { at: now, health });
        if card.health.len() > MAX_HEALTH_READINGS {
            card.health.remove(0);
        }
        true
    }

    /// Adds a health reading to the card that has `volume_id` now, which learns the
    /// card's own serial number and model from it. Behind a USB bridge the serial isn't
    /// known on insertion, so a card formatted since it was last read comes in as a new
    /// record; when the ledger already knows its serial, that record folds into the
    /// card's own, and the format is counted. Returns the card's key, or `None` when the
    /// card isn't known.
    pub fn record_reading(
        &mut self,
        volume_id: Option<&str>,
        health: CardHealth,
        now: NaiveDateTime,
    ) -> Option<String> {
        let serial = health.serial.clone();
        let by_serial = serial.as_ref().and_then(|s| {
            self.cards
                .iter()
                .position(|c| c.hardware_serial.as_ref() == Some(s))
        });
        // A record without a serial first: when the card's own record already has this
        // volume ID too, that one is the card as inserted and folds in.
        let by_volume = volume_id.and_then(|volume| {
            let on_volume = |c: &CardRecord| c.current_volume_id() == volume;
            self.cards
                .iter()
                .position(|c| on_volume(c) && c.hardware_serial.is_none())
                .or_else(|| {
                    self.cards
                        .iter()
                        .position(|c| on_volume(c) && c.hardware_serial == serial)
                })
        });
        let index = match (by_serial, by_volume) {
            (Some(card), Some(sighting)) if card != sighting => {
                self.fold_into(sighting, card, true)
            }
            (Some(i), _) | (None, Some(i)) => i,
            (None, None) => return None,
        };
        let card = &mut self.cards[index];
        card.model = health.model.clone().or(card.model.take());
        let key = card.id.clone();
        self.record_health(&key, health, now);
        self.cards.sort_by_key(|c| std::cmp::Reverse(c.last_seen));
        Some(key)
    }

    /// Keeps the chosen record's key and moves both histories to it. A live hardware
    /// reading identifies the current volume; for manual merges the latest sighting does.
    fn fold_into(&mut self, from: usize, into: usize, source_is_current: bool) -> usize {
        let source = &self.cards[from];
        let target = &self.cards[into];
        // An old import may only have a volume ID. Claim it only if no other card
        // also has that volume. Keep the volume recorded by the import itself.
        let volumes = [
            &source.id,
            source.current_volume_id(),
            &target.id,
            target.current_volume_id(),
        ];
        let volumes: Vec<&str> = volumes
            .into_iter()
            .filter(|v| {
                !self.cards.iter().enumerate().any(|(i, c)| {
                    i != from && i != into && (c.current_volume_id() == *v || c.id == *v)
                })
            })
            .collect();
        for import in &mut self.imports {
            let belongs = match import.card_key.as_deref() {
                Some(key) => key == source.id,
                None => import
                    .card_id
                    .as_deref()
                    .is_some_and(|id| volumes.contains(&id)),
            };
            if belongs {
                import.card_key = Some(target.id.clone());
            }
        }
        let seen = self.cards.remove(from);
        let into = if from < into { into - 1 } else { into };
        let card = &mut self.cards[into];
        card.formats +=
            seen.formats + u32::from(card.current_volume_id() != seen.current_volume_id());
        if source_is_current {
            card.volume_id = Some(seen.current_volume_id().to_string());
        }
        // A registered card stays registered whichever way it was recognised.
        card.registered |= seen.registered;
        card.insertions += seen.insertions;
        card.first_seen = card.first_seen.min(seen.first_seen);
        card.last_seen = card.last_seen.max(seen.last_seen);
        card.name = card.name.take().or(seen.name);
        card.hardware_serial = card.hardware_serial.take().or(seen.hardware_serial);
        card.model = card.model.take().or(seen.model);
        card.media_bytes = card.media_bytes.or(seen.media_bytes);
        card.sd_class = card.sd_class.take().or(seen.sd_class);
        fn latest<T>(target: Option<T>, source: Option<T>, source_is_current: bool) -> Option<T> {
            if source_is_current {
                source.or(target)
            } else {
                target.or(source)
            }
        }
        card.bus = latest(card.bus.take(), seen.bus, source_is_current);
        card.capacity_bytes = latest(card.capacity_bytes, seen.capacity_bytes, source_is_current);
        card.filesystem = latest(card.filesystem.take(), seen.filesystem, source_is_current);
        card.reader = latest(card.reader.take(), seen.reader, source_is_current);
        for model in &seen.camera_models {
            card.remember_camera(Some(model));
        }
        card.health.extend(seen.health);
        card.health.sort_by_key(|r| r.at);
        let excess = card.health.len().saturating_sub(MAX_HEALTH_READINGS);
        card.health.drain(..excess);
        into
    }

    pub fn record_camera(&mut self, seen: CameraSighting, now: NaiveDateTime) {
        let existing = self
            .cameras
            .iter_mut()
            .find(|c| c.model == seen.model && c.serial == seen.serial);
        let camera = match existing {
            Some(camera) => {
                camera.last_seen = now;
                camera.firmware = seen.firmware.or(camera.firmware.take());
                camera
            }
            None => {
                self.cameras.push(CameraRecord {
                    model: seen.model,
                    serial: seen.serial,
                    firmware: seen.firmware,
                    first_seen: now,
                    last_seen: now,
                    shutter_counts: Vec::new(),
                });
                self.cameras.last_mut().unwrap()
            }
        };
        if let Some(count) = seen.shutter_count
            && camera.shutter_counts.last().map(|r| r.count) != Some(count)
        {
            camera
                .shutter_counts
                .push(ShutterReading { at: now, count });
        }
        self.cameras.sort_by_key(|c| std::cmp::Reverse(c.last_seen));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recording_the_final_result_replaces_its_uploading_recovery_entry() {
        let mut ledger = Ledger::default();
        let mut record = import_from("card");
        record.offline = true;
        record.local_complete = true;
        record.uploading = true;
        ledger.record_import(record.clone());
        record.offline = false;
        record.uploading = false;
        ledger.record_import(record.clone());
        assert_eq!(ledger.imports, vec![record]);
    }

    #[test]
    fn trimming_keeps_unsent_offline_imports_even_when_more_than_one_hundred() {
        let mut ledger = Ledger::default();
        for i in 0..105 {
            let mut r = import_from(&format!("card-{i}"));
            r.offline = true;
            r.started_at += chrono::Duration::seconds(i);
            ledger.record_import(r);
        }
        assert_eq!(ledger.imports.len(), 105);
        let mut nas = import_from("NAS");
        nas.started_at += chrono::Duration::seconds(105);
        ledger.record_import(nas);
        assert_eq!(ledger.imports.len(), 106);
        assert_eq!(ledger.imports.iter().filter(|r| r.offline).count(), 105);
        assert_eq!(ledger.imports[0].card_id.as_deref(), Some("NAS"));
        let mut old = import_from("old NAS");
        old.offline = false;
        old.started_at -= chrono::Duration::seconds(1);
        ledger.imports.push(old);
        let mut new = import_from("new NAS");
        new.started_at += chrono::Duration::seconds(106);
        ledger.record_import(new);
        assert_eq!(ledger.imports.len(), 106);
        assert_eq!(ledger.imports.iter().filter(|r| r.offline).count(), 105);
        assert_eq!(ledger.imports[0].card_id.as_deref(), Some("new NAS"));
    }

    #[test]
    fn old_history_defaults_to_nas_and_sent_offline_imports_can_be_trimmed() {
        let old = import_from("old");
        assert!(!old.offline);
        assert!(old.sent.is_none());
        let mut sent = old.clone();
        sent.offline = true;
        sent.sent = Some(crate::send::Sent {
            at: chrono::Utc::now(),
            nas_root: sent.nas_root.clone(),
            counts: Default::default(),
            sources: Vec::new(),
            kept_sidecars: Vec::new(),
            found_in: Vec::new(),
        });
        let mut ledger = Ledger::default();
        ledger.record_import(sent);
        for i in 1..=100 {
            let mut entry = old.clone();
            entry.started_at += chrono::Duration::seconds(i);
            ledger.record_import(entry);
        }
        assert_eq!(ledger.imports.len(), 100);
        assert!(ledger.imports.iter().all(|r| !r.offline));
    }

    fn at(s: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap()
    }

    fn card(id: &str) -> CardSighting {
        CardSighting {
            volume_id: Some(id.into()),
            capacity_bytes: Some(240_000_000_000),
            filesystem: Some("ExFAT".into()),
            reader: Some("MRW-G3".into()),
            ..CardSighting::default()
        }
    }

    fn cfexpress(volume: &str, serial: &str) -> CardSighting {
        CardSighting {
            hardware_serial: Some(serial.into()),
            model: Some("CEA-G240T".into()),
            bus: Some("NVMe".into()),
            ..card(volume)
        }
    }

    fn camera(count: Option<u64>) -> CameraSighting {
        CameraSighting {
            model: "ILCE-7RM6".into(),
            serial: Some("03506694".into()),
            firmware: Some("1.00".into()),
            shutter_count: count,
        }
    }

    #[test]
    fn counts_insertions_and_keeps_newest_card_first() {
        let mut ledger = Ledger::default();
        ledger.record_card(card("A"), at("2026-11-01 10:00"));
        ledger.record_card(card("B"), at("2026-11-02 10:00"));
        ledger.record_card(card("A"), at("2026-11-03 10:00"));

        assert_eq!(ledger.cards.len(), 2);
        assert_eq!(ledger.cards[0].id, "A");
        assert_eq!(ledger.cards[0].insertions, 2);
        assert_eq!(ledger.cards[0].first_seen, at("2026-11-01 10:00"));
    }

    #[test]
    fn adds_shutter_readings_only_when_the_count_changes() {
        let mut ledger = Ledger::default();
        ledger.record_camera(camera(Some(100)), at("2026-11-01 10:00"));
        ledger.record_camera(camera(Some(100)), at("2026-11-02 10:00"));
        ledger.record_camera(camera(None), at("2026-11-03 10:00"));
        ledger.record_camera(camera(Some(250)), at("2026-11-04 10:00"));

        assert_eq!(ledger.cameras.len(), 1);
        let counts: Vec<_> = ledger.cameras[0]
            .shutter_counts
            .iter()
            .map(|r| r.count)
            .collect();
        assert_eq!(counts, [100, 250]);
        assert_eq!(ledger.cameras[0].last_seen, at("2026-11-04 10:00"));
    }

    #[test]
    fn saves_and_loads() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested/ledger.json");
        assert_eq!(Ledger::load(&path).unwrap(), Ledger::default());

        let mut ledger = Ledger::default();
        ledger.record_card(card("A"), at("2026-11-01 10:00"));
        assert!(ledger.register_card("A"));
        ledger.record_camera(camera(Some(100)), at("2026-11-01 10:00"));
        ledger.save(&path).unwrap();

        assert_eq!(Ledger::load(&path).unwrap(), ledger);
    }

    #[test]
    fn a_new_card_is_kept_while_the_app_runs_and_saved_once_registered() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ledger.json");
        let mut ledger = Ledger::default();
        let key = ledger
            .record_card(card("NEW"), at("2026-11-07 10:00"))
            .unwrap();
        assert!(!ledger.cards[0].registered);
        ledger.record_card(card("NEW"), at("2026-11-07 11:00"));
        assert_eq!(ledger.cards[0].insertions, 2);
        ledger.record_import(import_from(&key));
        ledger.save(&path).unwrap();
        let saved = Ledger::load(&path).unwrap();
        assert!(saved.cards.is_empty());
        // The import is history and stays, whatever its card.
        assert_eq!(saved.imports.len(), 1);

        assert!(ledger.register_card(&key));
        assert!(!ledger.register_card("UNKNOWN"));
        ledger.save(&path).unwrap();
        let saved = Ledger::load(&path).unwrap();
        assert_eq!(saved.cards.len(), 1);
        assert!(saved.cards[0].registered);
        assert_eq!(saved.cards[0].insertions, 2);
    }

    #[test]
    fn removing_a_card_keeps_its_imports_and_sees_it_as_new_next_time() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ledger.json");
        let mut ledger = Ledger::default();
        let key = ledger
            .record_card(cfexpress("A", "SERIAL"), at("2026-11-01 10:00"))
            .unwrap();
        ledger.register_card(&key);
        ledger.record_import(import_from(&key));
        assert!(ledger.remove_card(&key));
        assert!(!ledger.remove_card(&key));
        ledger.save(&path).unwrap();
        let mut ledger = Ledger::load(&path).unwrap();
        assert!(ledger.cards.is_empty());
        assert_eq!(ledger.imports[0].card_key.as_deref(), Some(key.as_str()));
        assert_eq!(
            ledger.record_card(cfexpress("B", "SERIAL"), at("2026-11-07 10:00")),
            Some(key)
        );
        assert!(!ledger.cards[0].registered);
        assert_eq!(ledger.cards[0].insertions, 1);
        assert_eq!(ledger.cards[0].first_seen, at("2026-11-07 10:00"));
    }

    #[test]
    fn a_card_known_by_its_serial_survives_formatting() {
        let mut ledger = Ledger::default();
        let key = ledger
            .record_card(cfexpress("E2F0-8E6E", "BF7F0763"), at("2026-11-01 10:00"))
            .unwrap();
        assert_eq!(key, "sn:BF7F0763");
        // Formatted in the camera: new volume ID, same card.
        let again = ledger
            .record_card(cfexpress("1234-ABCD", "BF7F0763"), at("2026-11-02 10:00"))
            .unwrap();
        assert_eq!(again, key);
        assert_eq!(ledger.cards.len(), 1);
        assert_eq!(ledger.cards[0].formats, 1);
        assert_eq!(ledger.cards[0].volume_id.as_deref(), Some("1234-ABCD"));
        assert_eq!(
            ledger.card_key_for_volume("1234-ABCD").as_deref(),
            Some(key.as_str())
        );
        assert_eq!(ledger.card_key_for_volume("E2F0-8E6E"), None);
        // A second card of the same model is a different record, even if a volume ID
        // happens to repeat.
        ledger.record_card(cfexpress("1234-ABCD", "OTHER"), at("2026-11-03 10:00"));
        assert_eq!(ledger.cards.len(), 2);
    }

    #[test]
    fn an_old_record_gains_the_serial_and_a_card_without_any_id_is_not_recorded() {
        let mut ledger = Ledger::default();
        let old = ledger
            .record_card(card("E2F0-8E6E"), at("2026-11-01 10:00"))
            .unwrap();
        assert_eq!(old, "E2F0-8E6E");
        let key = ledger
            .record_card(cfexpress("E2F0-8E6E", "BF7F0763"), at("2026-11-02 10:00"))
            .unwrap();
        assert_eq!(key, old);
        assert_eq!(ledger.cards[0].hardware_serial.as_deref(), Some("BF7F0763"));
        assert_eq!(ledger.cards[0].formats, 0);
        assert_eq!(
            ledger.record_card(CardSighting::default(), at("2026-11-02 10:00")),
            None
        );
    }

    #[test]
    fn records_health_and_the_cards_own_serial() {
        let mut ledger = Ledger::default();
        let health = CardHealth {
            serial: Some("ABC123".into()),
            percentage_used: Some(2),
            ..CardHealth::default()
        };
        assert!(!ledger.record_health("A", health.clone(), at("2026-11-01 10:00")));

        ledger.record_card(card("A"), at("2026-11-01 10:00"));
        assert!(ledger.record_health("A", health, at("2026-11-01 10:05")));
        assert_eq!(ledger.cards[0].hardware_serial.as_deref(), Some("ABC123"));
        assert_eq!(ledger.cards[0].health.len(), 1);
    }

    #[test]
    fn a_card_under_another_cards_volume_id_is_the_other_cards_folders() {
        let mut ledger = Ledger::default();
        ledger.record_card(cfexpress("02BE-8994", "SN-ONE"), at("2026-11-23 13:18"));
        ledger.record_card(cfexpress("72A5-5856", "SN-TWO"), at("2026-11-23 13:20"));
        // The second card, swapped in while Windows still shows the first one's folders.
        let stale = cfexpress("02BE-8994", "SN-TWO");
        assert_eq!(
            ledger
                .shown_instead(&stale)
                .unwrap()
                .hardware_serial
                .as_deref(),
            Some("SN-ONE")
        );
        // Each card under its own volume ID, formatted or new, is itself.
        assert!(
            ledger
                .shown_instead(&cfexpress("02BE-8994", "SN-ONE"))
                .is_none()
        );
        assert!(
            ledger
                .shown_instead(&cfexpress("72A5-5856", "SN-TWO"))
                .is_none()
        );
        assert!(
            ledger
                .shown_instead(&cfexpress("AAAA-0001", "SN-TWO"))
                .is_none()
        );
        assert!(
            ledger
                .shown_instead(&cfexpress("02BE-8994-x", "SN-NEW"))
                .is_none()
        );
        // Without the card's own serial there is nothing to tell by.
        assert!(ledger.shown_instead(&card("02BE-8994")).is_none());
    }

    /// A card behind a USB bridge: only its volume ID is known on insertion.
    fn bridged(volume: &str) -> CardSighting {
        CardSighting {
            bus: Some("USB".into()),
            reader: None,
            ..card(volume)
        }
    }

    fn reading(serial: &str, used: u64) -> CardHealth {
        CardHealth {
            serial: Some(serial.into()),
            model: Some("CHIPFANCIER CFE Platinum".into()),
            percentage_used: Some(used),
            bridge: Some("JMicron JMS583".into()),
            ..CardHealth::default()
        }
    }

    fn import_from(card_key: &str) -> crate::import::ImportResult {
        serde_json::from_value(serde_json::json!({
            "started_at": "2026-11-01T10:00:00", "finished_at": "2026-11-01T10:10:00",
            "root": "E:\\", "nas_root": "\\\\NAS\\photos", "card_id": card_key,
            "card_key": card_key, "status": "complete", "total_files": 1, "total_bytes": 1,
            "copied_files": 1, "skipped_files": 0, "verified_files": 1, "completed_bytes": 1,
            "shoots": [], "error": null, "warnings": [], "ejected": false
        }))
        .unwrap()
    }

    #[test]
    fn a_reading_through_a_bridge_learns_the_cards_serial_and_model() {
        let mut ledger = Ledger::default();
        let key = ledger
            .record_card(bridged("1111-AAAA"), at("2026-11-01 10:00"))
            .unwrap();
        assert_eq!(
            ledger.record_reading(
                Some("1111-AAAA"),
                reading("P640", 0),
                at("2026-11-01 10:01")
            ),
            Some(key.clone())
        );
        let card = &ledger.cards[0];
        assert_eq!(card.hardware_serial.as_deref(), Some("P640"));
        assert_eq!(card.model.as_deref(), Some("CHIPFANCIER CFE Platinum"));
        assert_eq!(card.health.len(), 1);
        // An unknown card gets no reading.
        assert_eq!(
            ledger.record_reading(
                Some("2222-BBBB"),
                reading("OTHER", 0),
                at("2026-11-01 10:02")
            ),
            None
        );
    }

    #[test]
    fn a_formatted_card_read_through_a_bridge_folds_back_into_its_own_record() {
        let mut ledger = Ledger::default();
        let key = ledger
            .record_card(bridged("1111-AAAA"), at("2026-11-01 10:00"))
            .unwrap();
        ledger.register_card(&key);
        ledger.record_reading(
            Some("1111-AAAA"),
            reading("P640", 0),
            at("2026-11-01 10:01"),
        );
        // Formatted in the camera: the bridge can't say whose card it is on insertion.
        let as_inserted = ledger
            .record_card(bridged("3333-CCCC"), at("2026-11-05 09:00"))
            .unwrap();
        assert_ne!(as_inserted, key);
        ledger.record_import(import_from(&as_inserted));
        assert_eq!(ledger.cards.len(), 2);

        // Reading its health finds the card's own record by serial.
        assert_eq!(
            ledger.record_reading(
                Some("3333-CCCC"),
                reading("P640", 1),
                at("2026-11-05 09:02")
            ),
            Some(key.clone())
        );
        assert_eq!(ledger.cards.len(), 1);
        let card = &ledger.cards[0];
        // The card as inserted looked new; it's the registered card.
        assert!(card.registered);
        assert_eq!(card.formats, 1);
        assert_eq!(card.insertions, 2);
        assert_eq!(card.volume_id.as_deref(), Some("3333-CCCC"));
        assert_eq!(card.first_seen, at("2026-11-01 10:00"));
        assert_eq!(card.last_seen, at("2026-11-05 09:00"));
        let used: Vec<_> = card
            .health
            .iter()
            .map(|r| r.health.percentage_used)
            .collect();
        assert_eq!(used, [Some(0), Some(1)]);
        assert_eq!(ledger.imports[0].card_key.as_deref(), Some(key.as_str()));
        assert_eq!(
            ledger.card_key_for_volume("3333-CCCC").as_deref(),
            Some(key.as_str())
        );
    }

    #[test]
    fn a_card_read_without_its_serial_folds_back_once_its_serial_is_read_on_insertion() {
        let mut ledger = Ledger::default();
        let key = ledger
            .record_card(cfexpress("0E44-0B28", "BF7F0763"), at("2026-11-23 21:18"))
            .unwrap();
        ledger.register_card(&key);
        // Formatted in the camera, then inserted in an MRW-G3 on a plain USB port: only
        // the volume ID is known, so it looks new, and was registered and imported.
        let as_inserted = ledger
            .record_card(bridged("3B97-0C92"), at("2026-11-27 17:33"))
            .unwrap();
        assert_ne!(as_inserted, key);
        ledger.register_card(&as_inserted);
        ledger.record_import(import_from(&as_inserted));
        // Back in a USB4 port the card is on the NVMe bus and gives its serial.
        assert_eq!(
            ledger.record_card(cfexpress("3B97-0C92", "BF7F0763"), at("2026-11-28 10:00")),
            Some(key.clone())
        );
        assert_eq!(ledger.cards.len(), 1);
        let card = &ledger.cards[0];
        assert!(card.registered);
        assert_eq!(card.formats, 1);
        assert_eq!(card.insertions, 3);
        assert_eq!(card.volume_id.as_deref(), Some("3B97-0C92"));
        assert_eq!(card.bus.as_deref(), Some("NVMe"));
        assert_eq!(card.first_seen, at("2026-11-23 21:18"));
        assert_eq!(card.last_seen, at("2026-11-28 10:00"));
        assert_eq!(ledger.imports[0].card_key.as_deref(), Some(key.as_str()));
        assert_eq!(
            ledger.card_key_for_volume("3B97-0C92").as_deref(),
            Some(key.as_str())
        );
    }

    #[test]
    fn a_record_of_another_size_under_the_same_volume_id_stays_its_own() {
        let mut ledger = Ledger::default();
        ledger.record_card(cfexpress("0E44-0B28", "BF7F0763"), at("2026-11-23 21:18"));
        let other = ledger
            .record_card(
                CardSighting {
                    capacity_bytes: Some(64_000_000_000),
                    ..bridged("3B97-0C92")
                },
                at("2026-11-27 17:33"),
            )
            .unwrap();
        ledger.record_card(cfexpress("3B97-0C92", "BF7F0763"), at("2026-11-28 10:00"));
        assert_eq!(ledger.cards.len(), 2);
        assert!(ledger.cards.iter().any(|c| c.id == other));
    }

    #[test]
    fn a_reading_folds_in_the_card_as_inserted_when_both_records_have_its_volume_id() {
        let mut ledger = Ledger::default();
        let key = ledger
            .record_card(cfexpress("0E44-0B28", "P640"), at("2026-11-23 21:18"))
            .unwrap();
        let as_inserted = ledger
            .record_card(bridged("3B97-0C92"), at("2026-11-27 17:33"))
            .unwrap();
        ledger.record_import(import_from(&as_inserted));
        // As a ledger saved before insertions folded the card as inserted in left it.
        let own = ledger.cards.iter_mut().find(|c| c.id == key).unwrap();
        own.volume_id = Some("3B97-0C92".into());
        own.last_seen = at("2026-11-28 10:00");
        ledger.cards.sort_by_key(|c| std::cmp::Reverse(c.last_seen));
        assert_eq!(
            ledger.record_reading(
                Some("3B97-0C92"),
                reading("P640", 1),
                at("2026-11-28 10:01")
            ),
            Some(key.clone())
        );
        assert_eq!(ledger.cards.len(), 1);
        assert_eq!(ledger.imports[0].card_key.as_deref(), Some(key.as_str()));
    }

    #[test]
    fn remembers_an_sd_cards_class_and_old_ledgers_load_without_one() {
        let mut ledger = Ledger::default();
        let sd = CardSighting {
            sd_class: Some("SDXC".into()),
            ..card("0B35-ECD9")
        };
        ledger.record_card(sd, at("2026-11-07 05:00"));
        // A later sighting that couldn't tell keeps what was known.
        ledger.record_card(card("0B35-ECD9"), at("2026-11-07 06:00"));
        assert_eq!(ledger.cards[0].sd_class.as_deref(), Some("SDXC"));

        let old = r#"{"cards":[{"id":"A","name":null,"capacity_bytes":1,"filesystem":null,
            "reader":null,"first_seen":"2026-11-06T22:49:40","last_seen":"2026-11-06T22:49:40",
            "insertions":1}],"cameras":[]}"#;
        let ledger: Ledger = serde_json::from_str(old).unwrap();
        assert_eq!(ledger.cards[0].sd_class, None);
    }

    fn sd(volume: &str, camera: Option<&str>) -> CardSighting {
        CardSighting {
            sd_class: Some("SDXC".into()),
            capacity_bytes: Some(255_861_194_752),
            media_bytes: Some(255_869_321_216),
            camera_model: camera.map(str::to_owned),
            ..bridged(volume)
        }
    }

    #[test]
    fn confirmed_sd_merge_keeps_both_imports_and_suggests_the_card_after_another_format() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ledger.json");
        let mut ledger = Ledger::default();
        let first = at("2026-11-20 00:08");
        let last = at("2026-11-29 11:00");
        let measured_seconds = 0.0000128_f64.next_up();
        // Older saved cards only have the camera in their import history.
        for (volume, time) in [("OLD", first), ("CURRENT", last)] {
            let mut known = sd(volume, None);
            known.media_bytes = None;
            ledger.record_card(known, time);
            ledger.register_card(volume);
            let mut import = import_from(volume);
            import.started_at = time;
            import.timings.nas_sidecar_seconds = measured_seconds;
            import.camera = Some("PP-101".into());
            if volume == "OLD" {
                import.card_key = None;
            }
            // A ledger written before per-card camera models existed.
            ledger.imports.insert(0, import);
        }
        ledger.save(&path).unwrap();
        let mut ledger = Ledger::load(&path).unwrap();
        assert_eq!(
            ledger.imports[0].timings.nas_sidecar_seconds,
            measured_seconds
        );
        let candidate = &ledger.card_matches()["CURRENT"][0];
        assert_eq!(candidate.card_key, "OLD");
        assert_eq!(candidate.shared_cameras, ["PP-101"]);
        assert!(candidate.same_capacity);
        let mut expected = ledger.imports.clone();
        for import in &mut expected {
            import.card_key = Some("OLD".into());
        }

        ledger.merge_sd_cards("CURRENT", "OLD").unwrap();
        ledger.save(&path).unwrap();
        let mut ledger = Ledger::load(&path).unwrap();
        assert_eq!(ledger.imports, expected);
        assert_eq!(ledger.cards.len(), 1);
        let merged = &ledger.cards[0];
        assert_eq!(
            (merged.id.as_str(), merged.current_volume_id()),
            ("OLD", "CURRENT")
        );
        assert_eq!((merged.first_seen, merged.last_seen), (first, last));
        assert_eq!((merged.insertions, merged.formats), (2, 1));
        assert_eq!(
            ledger.card_key_for_volume("CURRENT").as_deref(),
            Some("OLD")
        );
        assert_eq!(
            ledger.card_key(&sd("CURRENT", None)).as_deref(),
            Some("OLD")
        );

        // Even after the import history has aged out, a fresh scan supplies a reason.
        ledger.imports.clear();
        ledger.record_card(
            sd("REFORMATTED", Some("PP-101")),
            last + chrono::Duration::days(1),
        );
        let candidates = ledger.card_matches();
        assert_eq!(candidates["REFORMATTED"][0].shared_cameras, ["PP-101"]);
        assert_eq!(ledger.cards.len(), 2);
        assert!(!ledger.cards[0].registered);
        ledger.merge_sd_cards("REFORMATTED", "OLD").unwrap();
        assert_eq!(ledger.cards[0].formats, 2);
        assert_eq!(ledger.cards[0].current_volume_id(), "REFORMATTED");
        assert!(ledger.cards[0].registered);
        // Old volume numbers can recur without taking the saved record's stable key.
        let other = ledger
            .record_card(sd("OLD", None), last + chrono::Duration::days(2))
            .unwrap();
        assert_ne!(other, "OLD");
        assert_eq!(ledger.card_key_for_volume("OLD"), Some(other));
    }

    #[test]
    fn choosing_the_newer_sd_record_keeps_its_current_volume_and_all_format_counts() {
        let mut ledger = Ledger::default();
        let old = at("2026-11-01 10:00");
        let new = at("2026-11-20 10:00");
        let mut known = sd("OLD", Some("Camera A"));
        known.hardware_serial = Some("CARD-SN".into());
        ledger.record_card(known, old);
        ledger.register_card("sn:CARD-SN");
        ledger.record_card(sd("NEW", Some("Camera B")), new);
        ledger.register_card("NEW");
        ledger.cards[0].formats = 2;
        ledger.cards[1].formats = 3;
        ledger.merge_sd_cards("sn:CARD-SN", "NEW").unwrap();
        let card = &ledger.cards[0];
        assert_eq!(card.current_volume_id(), "NEW");
        assert_eq!(card.formats, 6);
        assert_eq!(card.hardware_serial.as_deref(), Some("CARD-SN"));
        assert_eq!(card.camera_models, ["Camera B", "Camera A"]);
    }

    #[test]
    fn sd_suggestions_rank_camera_matches_and_reject_conflicting_hardware() {
        let mut ledger = Ledger::default();
        let time = at("2026-11-29 11:00");
        for (vol, cam) in [
            ("SAME-SIZE", "Other"),
            ("SAME-CAMERA", "PP-101"),
            ("NEW", "PP-101"),
        ] {
            ledger.record_card(sd(vol, Some(cam)), time);
            if vol != "NEW" {
                ledger.register_card(vol);
            }
        }
        let matches = ledger.card_matches();
        assert_eq!(matches["NEW"][0].card_key, "SAME-CAMERA");
        assert_eq!(matches["NEW"][1].card_key, "SAME-SIZE");
        assert!(matches["NEW"][1].shared_cameras.is_empty());
        assert!(ledger.merge_sd_cards("NEW", "NEW").is_err());
        assert!(ledger.merge_sd_cards("SAME-CAMERA", "NEW").is_err());
        let cf = ledger.record_card(cfexpress("CF", "CFE"), time).unwrap();
        ledger.register_card(&cf);
        for (volume, mut sighting) in [
            ("OTHER-SIZE", sd("OTHER-SIZE", Some("PP-101"))),
            ("OTHER-CLASS", sd("OTHER-CLASS", Some("PP-101"))),
        ] {
            if volume == "OTHER-SIZE" {
                sighting.media_bytes = Some(128_000_000_000);
            } else {
                sighting.sd_class = Some("SDHC".into());
            }
            ledger.record_card(sighting, time);
            ledger.register_card(volume);
        }
        for incompatible in [cf.as_str(), "OTHER-SIZE", "OTHER-CLASS"] {
            assert!(ledger.merge_sd_cards("NEW", incompatible).is_err());
        }
        for volume in ["NEW", "SAME-CAMERA"] {
            let card = ledger.cards.iter_mut().find(|c| c.id == volume).unwrap();
            card.hardware_serial = Some(volume.into());
        }
        let before = ledger.clone();
        assert!(ledger.merge_sd_cards("NEW", "SAME-CAMERA").is_err());
        assert_eq!(ledger, before);
    }

    #[test]
    fn loads_a_ledger_saved_before_health_existed() {
        let old = r#"{"cards":[{"id":"A","name":null,"capacity_bytes":1,"filesystem":null,
            "reader":null,"first_seen":"2026-11-06T22:49:40","last_seen":"2026-11-06T22:49:40",
            "insertions":1}],"cameras":[]}"#;
        let ledger: Ledger = serde_json::from_str(old).unwrap();
        assert!(ledger.cards[0].health.is_empty());
        assert_eq!(ledger.cards[0].hardware_serial, None);
        // Saved before registration existed: one of the user's cards.
        assert!(ledger.cards[0].registered);
    }
}
