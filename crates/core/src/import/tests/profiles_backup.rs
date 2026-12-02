use super::*;
use crate::profiles::Status;

const SETTINGS: &str = "SONY/SETTING/7RM6/CAMSET/BIRDS.DAT";

fn read(path: &Path) -> Vec<u8> {
    fs::read(path).unwrap()
}

#[test]
fn manual_save_uses_the_current_slots_and_records_the_exact_card_paths() {
    let f = Fixture::new();
    let root = &f.request.root;
    let cache = f.request.profile_cache.as_ref().unwrap();
    let cancel = AtomicBool::new(false);
    let save = || {
        profiles::save_from_card(
            root,
            cache,
            Some("ILCE-7RM6"),
            Some("1234"),
            &cancel,
            || Ok(()),
        )
        .unwrap()
    };
    assert!(save().keys.is_empty());
    assert!(!cache.exists());

    let original = format!("PRIVATE/{SETTINGS}");
    f.add(&original, b"first");
    f.add("PRIVATE/SONY/SETTING/7RM6/CAMPRO01.DAT", b"memory");
    f.add("SONY/LUT/BIRDS.DAT", b"unrelated");
    let first = save();
    assert!(first.error.is_none());
    assert_eq!((first.updated, first.keys.len()), (2, 2));
    let key = Path::new("7RM6-1234").join(SETTINGS);
    assert_eq!(first.keys[0], key);
    let current = first.directory.join(&key);
    let view = profiles::library::read(cache, &key, 0).unwrap();
    assert_eq!(view.path, current);
    assert_eq!(
        profiles::restore::recorded_source(cache, &key, &view.digest, &[]).unwrap(),
        Some(PathBuf::from(&original))
    );
    let modified = fs::metadata(&current).unwrap().modified().unwrap();
    let again = save();
    assert_eq!((again.updated, again.keys), (0, first.keys));
    assert_eq!(
        fs::metadata(&current).unwrap().modified().unwrap(),
        modified
    );
    f.add(&original, b"later");
    assert_eq!(save().updated, 1);
    assert_eq!(read(&current), b"later");
    assert_eq!(profiles::library::list(cache).unwrap().len(), 2);
    assert_eq!(fs::read_dir(&f.request.nas_root).unwrap().count(), 0);
    assert!(!first.directory.join("DCIM").exists());

    f.add(SETTINGS, b"second layout");
    let both = save();
    assert_eq!((both.updated, both.keys.len()), (2, 3));
    assert_eq!(read(&current), b"second layout");
    let private = Path::new("7RM6-1234").join(&original);
    assert_eq!(read(&both.directory.join(&private)), b"later");
    assert_eq!(profiles::library::list(cache).unwrap().len(), 3);
    assert_eq!(save().updated, 0);
}

#[test]
fn manual_save_reports_completed_files_if_the_card_is_replaced_partway() {
    let f = Fixture::new();
    f.add(SETTINGS, b"original");
    f.add("SONY/SETTING/7RM6/CAMPRO01.DAT", b"memory");
    let cache = f.request.profile_cache.as_ref().unwrap();
    let save = |cancel: &AtomicBool| {
        profiles::save_from_card(&f.request.root, cache, None, None, cancel, || {
            if cache.join("current").exists() {
                Err("card changed".into())
            } else {
                Ok(())
            }
        })
    };
    assert!(save(&AtomicBool::new(true)).is_err());
    assert!(!cache.exists());
    let partial = save(&AtomicBool::new(false)).unwrap();
    assert_eq!(partial.error.as_deref(), Some("card changed"));
    assert_eq!((partial.updated, partial.keys.len()), (1, 1));
    let cached = profiles::library::list(cache).unwrap();
    assert_eq!(cached.len(), 1);
    assert_eq!(cached[0].key, partial.keys[0]);
    assert_eq!(read(&cached[0].path), b"original");
}

#[test]
fn sony_preview_reads_named_memories_only_from_a_checked_record() {
    let f = Fixture::new();
    let mut bytes = vec![0u8; 60];
    bytes[..14].copy_from_slice(b"SONY1ILCE-7RM6");
    bytes[21..36].copy_from_slice(b"20261104_162300");
    bytes[54] = 1;
    bytes[56] = 1;
    bytes[57] = bytes[..57]
        .iter()
        .enumerate()
        .map(|(i, b)| u32::from(*b) << (i % 8))
        .sum::<u32>() as u8;
    bytes.extend_from_slice(&1u32.to_le_bytes());
    bytes.extend_from_slice(&[0x5d, 0x1a, 0xcf, 0x02, 10, 0, 10, 0]);
    let mut slots = [0; 100];
    slots[..7].copy_from_slice(b"Wild AF");
    slots[90..94].copy_from_slice(b"Dive");
    bytes.extend_from_slice(&slots);
    let sum = bytes[60..].iter().map(|b| u32::from(*b)).sum::<u32>();
    bytes.extend_from_slice(&sum.to_le_bytes());
    f.add(SETTINGS, &bytes);
    let profile = profiles::on_card(&f.request.root).unwrap().pop().unwrap();
    let fields: BTreeMap<_, _> = profile.fields.into_iter().collect();
    assert_eq!(profile.model.as_deref(), Some("ILCE-7RM6"));
    assert_eq!(fields["Video system"], "PAL");
    assert_eq!(fields["Saved in camera"], "2026-11-04 16:23:00");
    assert_eq!(fields["MR1"], "Wild AF");
    assert_eq!(fields["MR10"], "Dive");
    *bytes.last_mut().unwrap() ^= 1;
    f.add(SETTINGS, &bytes);
    let r = f.run();
    assert_eq!(r.status, ImportStatus::Complete, "{:?}", r.error);
    let saved = &r.profiles[0];
    assert!(
        saved
            .profile
            .fields
            .iter()
            .all(|(label, _)| !label.starts_with("MR"))
    );
    assert_eq!(read(&saved.backup.root.join(&saved.backup.path)), bytes);
}

#[test]
fn current_and_nas_versions_follow_content_across_shoots_and_restore_a_missing_copy() {
    let mut f = Fixture::new();
    f.request.verify = false;
    f.request.camera_serial = Some("1234".into());
    f.add(SETTINGS, b"first");
    f.add("SONY/LUT/BIRDS.DAT", b"not camera settings");
    f.add("PRIVATE/M4ROOT/MEDIAPRO.XML", b"camera database");
    let first = f.run();
    assert_eq!(first.status, ImportStatus::Complete, "{:?}", first.error);
    assert_eq!(first.profiles.len(), 1);
    let saved = &first.profiles[0];
    assert_eq!(saved.backup.status, Status::Archived);
    let current = saved.current.as_ref().unwrap();
    let archive = saved.backup.root.join(&saved.backup.path);
    assert!(archive.starts_with(f.folder().join("profile")));
    assert!(
        current.starts_with(
            f.request
                .profile_cache
                .as_ref()
                .unwrap()
                .join("current/7RM6-1234")
        )
    );
    assert_eq!(read(current), b"first");
    assert_eq!(read(&archive), b"first");
    let modified = |path: &Path| fs::metadata(path).unwrap().modified().unwrap();
    let before = (modified(current), modified(&archive));

    f.request.shoots[0].name = "another shoot".into();
    f.add("DCIM/100SONY/new.ARW", &crate::exif::tests::sample(true));
    let again = f.run();
    assert_eq!(again.profiles[0].backup.status, Status::Unchanged);
    assert_eq!(again.profiles[0].backup.path, saved.backup.path);
    let other = f.request.nas_root.join("2026/2026-11-06_another-shoot");
    assert!(other.join("new.ARW").is_file());
    assert!(!other.join("profile").exists());
    assert_eq!((modified(current), modified(&archive)), before);

    // Same name, size and source mtime. Only the contents changed.
    let card_file = f.request.root.join(SETTINGS);
    let card_time = modified(&card_file);
    f.add(SETTINGS, b"later");
    File::options()
        .write(true)
        .open(&card_file)
        .unwrap()
        .set_modified(card_time)
        .unwrap();
    let changed = f.run();
    let version = &changed.profiles[0].backup;
    let later = version.root.join(&version.path);
    assert_eq!(version.status, Status::Archived);
    assert!(later.starts_with(other.join("profile")));
    assert_eq!(read(&later), b"later");
    assert_eq!(read(current), b"later");
    assert_eq!(read(&archive), b"first");
    fs::remove_file(&later).unwrap();
    assert_eq!(f.run().profiles[0].backup.status, Status::Archived);
    assert_eq!(read(&later), b"later");

    f.add(SETTINGS, b"first");
    assert_eq!(f.run().profiles[0].backup.path, saved.backup.path);
    assert_eq!(read(current), b"first");
    fs::remove_file(current).unwrap();
    assert_eq!(f.run().profiles[0].backup.status, Status::Unchanged);
    assert_eq!(read(current), b"first");
}

#[test]
fn a_card_with_only_settings_can_import_and_ftp_skipping_every_photo_keeps_profiles() {
    let mut f = Fixture::new();
    f.add("NCSET010.BIN", b"Nikon menu");
    f.request.skip = vec![PathBuf::from("DCIM/100SONY/DSC00001.ARW")];
    let ftp = f.run();
    assert_eq!(ftp.status, ImportStatus::Complete, "{:?}", ftp.error);
    assert_eq!(ftp.total_files, 0);
    assert_eq!(ftp.profiles[0].profile.model.as_deref(), Some("Nikon Z 9"));
    assert!(!f.folder().join("DSC00001.ARW").exists());
    fs::remove_dir_all(f.request.root.join("DCIM")).unwrap();
    f.request.skip.clear();
    let profiles = profiles::on_card(&f.request.root).unwrap();
    f.request.shoots[0].date = profiles::settings_only_shoot(&profiles).unwrap().date;
    assert!(crate::volumes::camera_card(&f.request.root).is_some());
    let only = f.run();
    assert_eq!(only.status, ImportStatus::Complete, "{:?}", only.error);
    assert_eq!(only.profiles[0].backup.status, Status::Unchanged);
}

#[test]
fn the_newest_selected_shoot_gets_one_archive_even_for_a_second_filename() {
    let mut f = Fixture::new();
    f.add(SETTINGS, b"settings");
    f.add("PRIVATE/SONY/SETTING/7RM6/CAMSET/CUSTOM.DAT", b"settings");
    f.add("M4ROOT/CLIP/C0001.MP4", b"clip");
    f.add(
        "M4ROOT/CLIP/C0001M01.XML",
        br#"<CreationDate value="2026-11-08T11:00:00+09:00"/>"#,
    );
    f.request.shoots.push(ShootSelection {
        date: NaiveDate::from_ymd_opt(2026, 11, 8).unwrap(),
        name: "second".into(),
    });
    let r = f.run();
    assert_eq!(r.status, ImportStatus::Complete, "{:?}", r.error);
    assert_eq!(r.profiles.len(), 2);
    assert_eq!(r.profiles[0].backup.status, Status::Archived);
    assert_eq!(r.profiles[1].backup.status, Status::Unchanged);
    assert_eq!(r.profiles[0].backup.path, r.profiles[1].backup.path);
    assert!(
        r.profiles[0]
            .backup
            .path
            .starts_with("2026/2026-11-08_second/profile")
    );
    assert!(!f.folder().join("profile").exists());
    assert_ne!(r.profiles[0].current, r.profiles[1].current);
    let cache = f.request.profile_cache.as_ref().unwrap();
    let digest = profiles::archive_digest(&r.profiles[0].backup.path).unwrap();
    for saved in &r.profiles {
        let key = saved
            .current
            .as_ref()
            .unwrap()
            .strip_prefix(cache.join("current"))
            .unwrap();
        assert_eq!(
            profiles::restore::recorded_source(cache, key, digest, &[]).unwrap(),
            Some(saved.profile.source.clone())
        );
    }
    // Before source receipts existed, both filenames shared the first NAS archive.
    // Recover each original card path from its own current slot in the ledger.
    fs::rename(cache.join("sources"), cache.join("saved-sources")).unwrap();
    for saved in &r.profiles {
        let key = saved
            .current
            .as_ref()
            .unwrap()
            .strip_prefix(cache.join("current"))
            .unwrap();
        assert_eq!(
            profiles::restore::recorded_source(cache, key, digest, std::slice::from_ref(&r))
                .unwrap(),
            Some(saved.profile.source.clone())
        );
        assert_eq!(
            profiles::restore::recorded_source(cache, key, digest, &[]).unwrap(),
            Some(saved.profile.source.clone())
        );
        assert_eq!(
            profiles::restore::recorded_source(
                cache,
                key,
                &"0".repeat(64),
                std::slice::from_ref(&r)
            )
            .unwrap(),
            None
        );
    }
}

#[test]
fn relay_can_eject_before_the_profile_upload_and_keep_current_after_cleanup() {
    let mut f = Fixture::new();
    let (laptop, nas) = through_laptop(&mut f);
    f.add(SETTINGS, b"offline snapshot");
    let r = run_engine(
        &f.request,
        false,
        false,
        None,
        &AtomicBool::new(false),
        |snapshot| {
            let backup = &snapshot.profiles[0].backup;
            assert_eq!(backup.status, Status::Staged);
            assert!(
                snapshot
                    .local_files
                    .iter()
                    .any(|f| f.relative == backup.path)
            );
            assert_eq!(read(&laptop.join(&backup.path)), b"offline snapshot");
            fs::rename(&f.request.root, f._dir.path().join("ejected")).unwrap();
            Ok(())
        },
        |_| {},
        Default::default(),
    );
    assert_eq!(r.status, ImportStatus::Complete, "{:?}", r.error);
    assert!(r.laptop_deleted);
    let p = &r.profiles[0];
    assert_eq!(p.backup.status, Status::Archived);
    assert_eq!(read(&nas.join(&p.backup.path)), b"offline snapshot");
    assert_eq!(read(p.current.as_ref().unwrap()), b"offline snapshot");
    assert!(!laptop.join(&p.backup.path).exists());
}

#[test]
fn offline_send_uses_the_imported_version_even_after_current_changes_and_detects_damage() {
    let mut f = Fixture::new();
    let (_, nas) = through_laptop(&mut f);
    f.request.relay_to = None;
    f.add(SETTINGS, b"version one");
    let r = f.run();
    assert_eq!(r.status, ImportStatus::Complete, "{:?}", r.error);
    let staged = &r.profiles[0].backup.path;
    assert_eq!(r.profiles[0].backup.status, Status::Staged);
    assert!(r.local_files.iter().any(|f| &f.relative == staged));
    let manifest = send::Manifest {
        offline_root: r.nas_root.clone(),
        shoots: r.shoots.clone(),
        files: r
            .local_files
            .iter()
            .map(|f| send::VerifiedFile {
                relative: f.relative.clone(),
                size: f.size,
                modified: f.modified,
            })
            .collect(),
    };
    let send = || send::send_import(&manifest, &[], &nas, false, &AtomicBool::new(false), |_| {});
    fs::write(r.profiles[0].current.as_ref().unwrap(), b"version two").unwrap();
    fs::write(r.nas_root.join(staged), b"bad version").unwrap();
    assert_eq!(send().status, ImportStatus::Failed);
    assert!(!nas.join(staged).exists());
    fs::write(r.nas_root.join(staged), b"version one").unwrap();
    let sent = send();
    assert_eq!(sent.status, ImportStatus::Complete, "{:?}", sent.error);
    assert_eq!(
        read(&nas.join(&sent.profile_backups[staged].path)),
        b"version one"
    );
    assert_eq!(send().profile_backups[staged].status, Status::Unchanged);
}

#[test]
fn simultaneous_nas_imports_claim_a_single_version() {
    let f = Fixture::new();
    f.add(SETTINGS, b"same profile");
    let source = copies::file(&f.request.root, SETTINGS.into()).unwrap();
    let paths = ["first", "second"].map(|name| {
        use sha2::{Digest, Sha256};
        naming::shoot_dir(f.request.shoots[0].date, name)
            .join("profile")
            .join(format!("{:x}", Sha256::digest(b"same profile")))
            .join("BIRDS.DAT")
    });
    let ready = std::sync::Barrier::new(2);
    let cancel = AtomicBool::new(false);
    let save = |path: &Path| {
        ready.wait();
        profiles::archive(&f.request.nas_root, path, &source, &cancel).unwrap()
    };
    let (left, right) = std::thread::scope(|scope| {
        let other = scope.spawn(|| save(&paths[1]));
        (save(&paths[0]), other.join().unwrap())
    });
    assert_eq!(left.path, right.path);
    assert_ne!(left.status, right.status);
    assert_eq!(
        paths
            .iter()
            .filter(|p| f.request.nas_root.join(p).is_file())
            .count(),
        1
    );
}

#[test]
fn a_failed_profile_upload_is_recoverable_without_the_card() {
    let mut f = Fixture::new();
    let (laptop, nas) = through_laptop(&mut f);
    f.add(SETTINGS, b"card settings");
    let cancel = AtomicBool::new(false);
    let r = run_engine(
        &f.request,
        false,
        false,
        None,
        &cancel,
        |_| {
            fs::write(nas.join(".card-intake"), b"unavailable index").unwrap();
            fs::rename(&f.request.root, f._dir.path().join("ejected")).unwrap();
            Ok(())
        },
        |_| {},
        Default::default(),
    );
    assert_eq!(r.status, ImportStatus::Failed);
    assert!(r.offline && r.local_complete && !r.laptop_deleted);
    assert_eq!(r.profiles[0].backup.status, Status::Staged);
    fs::remove_file(nas.join(".card-intake")).unwrap();
    let sent = send::send(&laptop, &r.shoots, &[], &nas, false, &cancel, |_| {});
    assert_eq!(sent.status, ImportStatus::Complete, "{:?}", sent.error);
    assert_eq!(
        read(&nas.join(&sent.profile_backups[&r.profiles[0].backup.path].path)),
        b"card settings"
    );
}
