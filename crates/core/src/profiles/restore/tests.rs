use super::*;
use sha2::{Digest, Sha256};
use std::cell::Cell;
use tempfile::tempdir;
use xxhash_rust::xxh64::xxh64;

const DATA: &[u8] = b"original camera export";

fn current(root: &Path, source: &str) -> Selection {
    let key = Path::new("body").join(source.strip_prefix("PRIVATE/").unwrap_or(source));
    let file = root.join("current").join(&key);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, DATA).unwrap();
    let digest = format!("{:x}", Sha256::digest(DATA));
    remember_source(root, &key, &digest, source.as_ref()).unwrap();
    Selection {
        key,
        digest,
        source: source.into(),
        replace: None,
    }
}

#[test]
fn restores_the_original_layout_and_reads_an_identical_file_without_replacing_it() {
    for source in [
        "PRIVATE/SONY/SETTING/7RM6/CAMSET/CAMSET01.DAT",
        "SONY/SETTING/7RM6/CAMPRO01.DAT",
        "NCSET012.BIN",
    ] {
        let cache = tempdir().unwrap();
        let card = tempdir().unwrap();
        let s = current(cache.path(), source);
        let recorded = recorded_source(cache.path(), &s.key, &s.digest, &[])
            .unwrap()
            .unwrap();
        assert_eq!(recorded, Path::new(source));
        let write = || {
            write(
                cache.path(),
                &s,
                &recorded,
                card.path(),
                &AtomicBool::new(false),
                || Ok(()),
            )
            .unwrap()
        };
        let path = card.path().join(source);
        let check = FileCheck::new(DATA.len() as u64, xxh64(DATA, 0));
        assert_eq!(
            write(),
            Outcome::Written {
                path: path.clone(),
                check: check.clone()
            }
        );
        assert_eq!(fs::read(&path).unwrap(), DATA);
        let stamp = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
        fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(stamp)
            .unwrap();
        let stamp = fs::metadata(&path).unwrap().modified().unwrap();
        assert_eq!(
            write(),
            Outcome::Identical {
                path: path.clone(),
                check
            }
        );
        assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), stamp);
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
    }
}

#[test]
fn replacement_matches_the_specific_file_confirmed_on_the_card() {
    let cache = tempdir().unwrap();
    let card = tempdir().unwrap();
    let mut s = current(cache.path(), "NCSET012.BIN");
    let path = card.path().join(&s.source);
    let write = |s: &Selection| {
        write(
            cache.path(),
            s,
            &s.source,
            card.path(),
            &AtomicBool::new(false),
            || Ok(()),
        )
        .unwrap()
    };
    fs::write(&path, b"one").unwrap();
    let Outcome::Conflict { existing, .. } = write(&s) else {
        panic!("expected conflict")
    };
    assert_eq!(fs::read(&path).unwrap(), b"one");
    s.replace = Some(existing);
    fs::write(&path, b"two").unwrap();
    let Outcome::Conflict { existing, .. } = write(&s) else {
        panic!("expected updated conflict")
    };
    assert_eq!(fs::read(&path).unwrap(), b"two");
    s.replace = Some(existing);
    assert!(matches!(write(&s), Outcome::Written { .. }));
    assert_eq!(fs::read(&path).unwrap(), DATA);
}

#[test]
fn stale_selection_cancellation_and_card_swap_leave_the_destination_untouched() {
    let cache = tempdir().unwrap();
    let card = tempdir().unwrap();
    let mut s = current(cache.path(), "PRIVATE/SONY/CAMSET/SAVED.DAT");
    let source = s.source.clone();
    let write = |s: &Selection, cancel, guard: &dyn Fn() -> Result<(), String>| {
        write(
            cache.path(),
            s,
            &source,
            card.path(),
            &AtomicBool::new(cancel),
            guard,
        )
    };
    assert!(write(&s, true, &|| Ok(())).is_err());
    s.source = "../out.DAT".into();
    assert!(write(&s, false, &|| Ok(())).is_err());
    assert!(validate_source(&s.key, &s.source).is_err());
    s.source.clone_from(&source);
    let calls = Cell::new(0);
    assert!(
        write(&s, false, &|| {
            calls.set(calls.get() + 1);
            if calls.get() == 2 {
                Err("card changed".into())
            } else {
                Ok(())
            }
        })
        .is_err()
    );
    assert_eq!(
        fs::read_dir(card.path().join(source.parent().unwrap()))
            .unwrap()
            .count(),
        0
    );
    fs::write(
        cache.path().join("current").join(&s.key),
        b"replaced current bytes",
    )
    .unwrap();
    assert!(
        write(&s, false, &|| Ok(()))
            .unwrap_err()
            .contains("current profile changed")
    );
    assert!(!card.path().join(source).exists());
}
