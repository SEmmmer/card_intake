use super::mapping::Status;
use super::*;
use std::path::Path;

fn sony(sections: &[Vec<(u16, u16, &[u8])>]) -> Vec<u8> {
    let mut file = vec![0; 60];
    file[..5].copy_from_slice(b"SONY1");
    file[5..14].copy_from_slice(b"ILCE-7RM6");
    file[21..36].copy_from_slice(b"20261201_121314");
    file[54] = 1;
    file[57] = file[..57].iter().enumerate().fold(0u8, |s, (i, v)| {
        s.wrapping_add(v.wrapping_shl((i % 8) as u32))
    });
    for section in sections {
        file.extend((section.len() as u32).to_le_bytes());
        for &(id, width, data) in section {
            for h in [id, 0x02cf, width, (data.len() / usize::from(width)) as u16] {
                file.extend(h.to_le_bytes());
            }
            file.extend(data);
        }
    }
    let sum = file[60..].iter().map(|x| u32::from(*x)).sum::<u32>();
    file.extend(sum.to_le_bytes());
    file
}

fn save(root: &Path, key: &str, data: &[u8]) {
    let file = root.join("current").join(key);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, data).unwrap();
}
const KEY: &str = "model-7RM6/SONY/SETTING/7RM6/CAMSET/TEST.DAT";

#[test]
fn comparisons_isolate_raw_changes_in_every_section_and_reject_incompatible_exports() {
    let t = tempfile::tempdir().unwrap();
    let old = "model-7RM6/SONY/SETTING/7RM6/CAMSET/BEFORE.DAT";
    let create = |v, m| {
        sony(&[
            vec![(0x0123, 1, &[v])],
            vec![(0x0123, 1, &[m])],
            vec![(0x0123, 1, &[0])],
        ])
    };
    save(t.path(), KEY, &create(1, 3));
    save(t.path(), old, &create(0, 1));
    let v = read(t.path(), KEY.as_ref(), 1).unwrap();
    let d = compare(t.path(), KEY.as_ref(), old.as_ref(), &v.digest, 1).unwrap();
    assert_eq!(d.counts, [1, 1, 0]);
    assert_eq!(d.previous.get(&v.rows[0].offset).unwrap(), "01");
    let mut later = create(1, 3);
    later[35] = b'5';
    later[57] = later[..57].iter().enumerate().fold(0u8, |s, (i, v)| {
        s.wrapping_add(v.wrapping_shl((i % 8) as u32))
    });
    save(t.path(), old, &later);
    assert_eq!(
        compare(t.path(), KEY.as_ref(), old.as_ref(), &v.digest, 0)
            .unwrap()
            .counts,
        [0, 0, 0]
    );
    save(t.path(), old, &sony(&[vec![(0x0124, 1, &[1])]]));
    assert!(compare(t.path(), KEY.as_ref(), old.as_ref(), &v.digest, 0).is_err());
    assert!(compare(t.path(), KEY.as_ref(), old.as_ref(), "stale", 0).is_err());
}

#[test]
fn current_slots_are_read_offline_and_all_sections_and_raw_records_are_preserved() {
    let t = tempfile::tempdir().unwrap();
    assert!(list(t.path()).unwrap().is_empty());
    let file = sony(&[
        vec![(0x02dd, 1, &[1]), (0xdeaf, 2, &[0, 0, 255, 255])],
        vec![(0x02dd, 1, &[0])],
    ]);
    save(t.path(), KEY, &file);
    let old = "model-7RM6/SONY/SETTING/7RM6/CAMSET/OLDER.DAT";
    save(t.path(), old, &file);
    fs::File::options()
        .write(true)
        .open(t.path().join("current").join(old))
        .unwrap()
        .set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000))
        .unwrap();
    save(
        t.path(),
        "model-7RM6/SONY/SETTING/7RM6/CAMSET/.card-intake-test.part",
        &file,
    );
    let list = list(t.path()).unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].key, Path::new(KEY));
    let p = read(t.path(), KEY.as_ref(), 0).unwrap();
    assert_eq!(p.profile.model.as_deref(), Some("ILCE-7RM6"));
    assert!(
        p.profile
            .fields
            .contains(&("CAMSET header version".into(), "1.00".into()))
    );
    assert_eq!(p.total, 3);
    assert_eq!(p.sections.len(), 2);
    assert_eq!(p.rows[0].meaning.status, Status::Reference);
    assert_eq!(p.rows[1].meaning.status, Status::Unknown);
    assert_eq!(p.rows[1].raw, "0000FFFF");
    let mem = read(t.path(), KEY.as_ref(), 1).unwrap();
    assert_eq!(mem.rows.len(), 1);
    assert_eq!(mem.rows[0].raw, "00");
    assert!(read(t.path(), Path::new("../private/CAMSET01.DAT"), 0).is_err());
    assert!(read(t.path(), KEY.as_ref(), 2).is_err());
    assert_eq!(fs::read(t.path().join("current").join(KEY)).unwrap(), file);
}

#[test]
fn memory_comparison_groups_full_bytes_by_shape_and_occurrence_and_excludes_global() {
    let root = tempfile::tempdir().unwrap();
    let mut other = [0x41; 30];
    other[29] = 0x42;
    let a = [0x41; 30];
    let file = sony(&[
        vec![(10, 1, &[9]), (55, 1, &[1])],
        vec![(10, 1, &[0]), (10, 1, &[1]), (20, 1, &a), (30, 1, &[0])],
        vec![
            (10, 1, &[0]),
            (10, 1, &[2]),
            (20, 1, &other),
            (30, 2, &[0, 0]),
        ],
        vec![(10, 1, &[0]), (10, 1, &[1]), (20, 1, &a)],
    ]);
    save(root.path(), KEY, &file);
    let global = read(root.path(), KEY.as_ref(), 0).unwrap();
    let summary = global.memory_summary.unwrap();
    assert_eq!(
        (summary.sections, summary.records, summary.varying),
        (3, 5, 4)
    );
    assert!(global.rows.iter().all(|row| row.memory_values.is_none()));
    let view = read(root.path(), KEY.as_ref(), 1).unwrap();
    assert!(view.rows[0].memory_values.is_none());
    let duplicates = view.rows[1].memory_values.as_ref().unwrap();
    assert_eq!(
        (&*duplicates[0].raw, &duplicates[0].sections[..]),
        ("01", &[1, 3][..])
    );
    assert_eq!(
        (&*duplicates[1].raw, &duplicates[1].sections[..]),
        ("02", &[2][..])
    );
    let long = view.rows[2].memory_values.as_ref().unwrap();
    assert_ne!(long[0].raw, long[1].raw);
    assert!(long.iter().all(|v| v.raw.contains("SHA-256")));
    let missing = view.rows[3].memory_values.as_ref().unwrap();
    assert_eq!(
        (&*missing[0].raw, &missing[0].sections[..]),
        ("00", &[1][..])
    );
    assert_eq!(
        (&*missing[1].raw, &missing[1].sections[..]),
        ("Absent", &[2, 3][..])
    );
}

#[test]
fn confirmations_survive_reload_and_bind_to_the_layout_section_occurrence_and_raw_value() {
    let t = tempfile::tempdir().unwrap();
    let make = |v| {
        sony(&[
            vec![(0xdeaf, 1, &[0]), (0xdeaf, 1, &[v])],
            vec![(0xdeaf, 1, &[1])],
        ])
    };
    save(t.path(), KEY, &make(1));
    let view = read(t.path(), KEY.as_ref(), 0).unwrap();
    let change = |v: &View| Confirmation {
        key: KEY.into(),
        digest: v.digest.clone(),
        section: 0,
        offset: v.rows[1].offset,
        name: "Menu setting".into(),
        value: "On".into(),
    };
    let local = serde_json::json!({"version":1, "entries":{},
        "memory_observations":{(view.digest.clone()):{"1":{"registered":true,"selectable":false}}}});
    fs::write(
        t.path().join("mapping.json"),
        serde_json::to_vec(&local).unwrap(),
    )
    .unwrap();
    confirm(t.path(), change(&view)).unwrap();
    let observed = read(t.path(), KEY.as_ref(), 1)
        .unwrap()
        .memory_observation
        .unwrap();
    assert!(observed.registered);
    assert_eq!(observed.selectable, Some(false));
    let updated = read(t.path(), KEY.as_ref(), 0).unwrap();
    assert_eq!(updated.rows[0].meaning.status, Status::Unknown);
    assert_eq!(updated.rows[1].meaning.status, Status::Confirmed);
    assert_eq!(updated.rows[1].meaning.fields[0].1, "On");
    assert_eq!(
        read(t.path(), KEY.as_ref(), 1).unwrap().rows[0]
            .meaning
            .status,
        Status::Unknown
    );
    save(t.path(), KEY, &make(2));
    assert!(
        confirm(t.path(), change(&view))
            .unwrap_err()
            .contains("changed")
    );
    assert_eq!(
        read(t.path(), KEY.as_ref(), 0).unwrap().rows[1]
            .meaning
            .status,
        Status::Candidate
    );
    save(
        t.path(),
        KEY,
        &sony(&[vec![(0xdeaf, 1, &[0]), (0xdeaf, 1, &[1]), (23, 1, &[0])]]),
    );
    assert_eq!(
        read(t.path(), KEY.as_ref(), 0).unwrap().rows[1]
            .meaning
            .status,
        Status::Unknown
    );
}

#[test]
fn unsupported_and_damaged_files_retain_all_bytes_without_semantic_guesses() {
    let t = tempfile::tempdir().unwrap();
    let mut data = sony(&[vec![(0x02dd, 1, &[1])]]);
    *data.last_mut().unwrap() ^= 1;
    save(t.path(), KEY, &data);
    let v = read(t.path(), KEY.as_ref(), 0).unwrap();
    assert!(v.notice.unwrap().contains("checksum"));
    assert_eq!(v.raw_pages, 1);
    assert_eq!(
        v.rows.iter().map(|r| r.raw.as_str()).collect::<String>(),
        records::hex(&data)
    );
    let key = "NCSET010.BIN";
    let mut data = vec![0; 4100];
    data[..8].copy_from_slice(b"NIKON\0\0\0");
    data[8..11].copy_from_slice(b"Z 9");
    data[16..20].copy_from_slice(&4100u32.to_le_bytes());
    data[24..29].copy_from_slice(b"05.30");
    data[4096..].copy_from_slice(&[1, 2, 3, 4]);
    save(t.path(), key, &data);
    let p = read(t.path(), key.as_ref(), 1).unwrap();
    assert_eq!(p.profile.model.as_deref(), Some("Nikon Z 9"));
    assert_eq!(p.raw_pages, 2);
    assert_eq!(p.rows[0].raw, "01020304");
}

#[test]
fn a_damaged_local_mapping_leaves_the_profile_readable_and_preserves_the_existing_map() {
    let t = tempfile::tempdir().unwrap();
    save(t.path(), KEY, &sony(&[vec![(0xaaaa, 1, &[0])]]));
    let path = t.path().join("mapping.json");
    fs::write(&path, b"{broken").unwrap();
    let view = read(t.path(), KEY.as_ref(), 0).unwrap();
    assert!(view.notice.as_deref().unwrap().contains("mapping"));
    assert_eq!(view.rows[0].raw, "00");
    assert!(
        confirm(
            t.path(),
            Confirmation {
                key: KEY.into(),
                digest: view.digest,
                section: 0,
                offset: view.rows[0].offset,
                name: "Menu".into(),
                value: "Off".into()
            }
        )
        .is_err()
    );
    assert_eq!(fs::read(path).unwrap(), b"{broken");
}
