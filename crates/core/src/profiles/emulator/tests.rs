use super::*;

const KEY: &str = "model-7RM6/SONY/SETTING/7RM6/CAMSET/CAMSET01.DAT";
const ORIGIN: &str = "PRIVATE/SONY/SETTING/7RM6/CAMSET/CAMSET01.DAT";

fn revision_fixture(root: &Path) -> (Base, Revision) {
    let key = Path::new(KEY);
    let orig = root.join("current").join(key);
    fs::create_dir_all(orig.parent().unwrap()).unwrap();
    fs::write(&orig, b"camera original").unwrap();
    let record = Revision {
        id: Uuid::new_v4(),
        label: "Night".into(),
        created: Local::now().naive_local(),
        key: key.into(),
        parent: None,
        base_digest: sha(b"camera original"),
        digest: sha(b"edited"),
        source: Some(ORIGIN.into()),
        changes: vec![Change {
            name: "Grid line display".into(),
            before: "Off".into(),
            after: "On".into(),
        }],
    };
    let base = Base {
        key: key.into(),
        version: Some(record.id),
        digest: record.digest.clone(),
    };
    persist_revision(root, b"edited", record.clone(), false).unwrap();
    (base, record)
}

#[test]
fn revision_publication_never_replaces_a_camera_original_or_an_earlier_copy() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    let (base, rev) = revision_fixture(root);
    assert_eq!(
        persist_revision(root, b"edited", rev.clone(), false)
            .unwrap()
            .id,
        rev.id
    );
    let other = Revision {
        digest: sha(b"different"),
        ..rev.clone()
    };
    assert!(persist_revision(root, b"different", other, false).is_err());
    assert_eq!(
        fs::read(root.join("current").join(&base.key)).unwrap(),
        b"camera original"
    );
    let local = location(root, rev.id)
        .unwrap()
        .join("current")
        .join(&base.key);
    assert_eq!(fs::read(&local).unwrap(), b"edited");
    fs::remove_file(root.join("current").join(&base.key)).unwrap();
    assert_eq!(saved_copies(root).unwrap()[0].id, rev.id);
    assert_eq!(
        matching_saved(root, &rev.digest).unwrap().unwrap().id,
        rev.id
    );
    fs::write(local, b"broken").unwrap();
    assert!(persist_revision(root, b"edited", rev, false).is_err());
}

#[test]
fn edited_card_copies_reserve_camera_originals_skip_duplicates_and_reject_a_changed_or_full_card() {
    let root = tempfile::tempdir().unwrap();
    let card = tempfile::tempdir().unwrap();
    let root = root.path();
    let card = card.path();
    let (base, rev) = revision_fixture(root);
    // This original belongs to the same body and is cached locally, but not on the empty card.
    fs::write(
        root.join("current")
            .join(KEY)
            .with_file_name("CAMSET02.DAT"),
        b"other original",
    )
    .unwrap();
    let slot = card_path(root, &base, card).unwrap();
    assert_eq!(slot, Path::new(ORIGIN).with_file_name("CAMSET03.DAT"));
    let cancel = AtomicBool::new(false);
    assert!(matches!(
        write(root, &base, card, &slot, &cancel, || Ok(())).unwrap(),
        restore::Outcome::Written { .. }
    ));
    assert_eq!(fs::read(card.join(&slot)).unwrap(), b"edited");
    assert!(matches!(
        write(root, &base, card, &slot, &cancel, || Ok(())).unwrap(),
        restore::Outcome::Identical { .. }
    ));
    fs::write(card.join(&slot), b"existing changed").unwrap();
    assert!(write(root, &base, card, &slot, &cancel, || Ok(())).is_err());
    assert_eq!(fs::read(card.join(&slot)).unwrap(), b"existing changed");
    let free = card_path(root, &base, card).unwrap();
    fs::write(
        location(root, rev.id).unwrap().join("current").join(KEY),
        b"damaged",
    )
    .unwrap();
    assert!(write(root, &base, card, &free, &cancel, || Ok(())).is_err());
    assert!(!card.join(free).exists());
    for i in 1..=10 {
        fs::write(
            card.join(&slot).with_file_name(format!("CAMSET{i:02}.DAT")),
            b"occupied",
        )
        .unwrap();
    }
    assert!(card_path(root, &base, card).is_err());
}

#[test]
fn dependent_values_are_explicit_in_the_diff_and_incompatible_inputs_are_rejected() {
    let map = |pairs: &[(&str, &str)]| {
        pairs
            .iter()
            .map(|&(a, b)| (a.to_owned(), b.to_owned()))
            .collect::<BTreeMap<_, _>>()
    };
    let current = map(&[
        (SWITCH, "JPEG"),
        (FORMAT, "RAW + JPEG"),
        (DRIVE, "Single"),
        (SPEED, "Lo"),
        (RATE, "60p"),
        (HD_RATE, "60p"),
        ("Movie file format", "XAVC S HD"),
        ("Auto ISO lower limit", "ISO 100"),
        ("Auto ISO upper limit", "ISO 3200"),
    ]);
    let mut edits = map(&[
        (SWITCH, "HEIF (4:2:2)"),
        (DRIVE, "Continuous Hi"),
        ("Movie file format", "XAVC HS 8K"),
    ]);
    dependencies(&current, &mut edits).unwrap();
    assert_eq!(edits[FORMAT], "RAW + HEIF");
    assert_eq!(edits[SPEED], "Hi");
    assert_eq!(edits[RATE], "30p");
    assert!(!edits.contains_key(HD_RATE));
    assert!(dependencies(&current, &mut map(&[("Auto ISO lower limit", "ISO 32000")])).is_err());
    assert!(
        dependencies(
            &current,
            &mut map(&[(SWITCH, "HEIF (4:2:2)"), (FORMAT, "JPEG")])
        )
        .is_err()
    );
}
