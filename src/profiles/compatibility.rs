//! Profiles and imports are tested only under newly created disposable roots.

use super::*;
use crate::career::scratch;

#[test]
fn import_once_with_a_rebuildable_index() {
    scratch(|root| {
        let v1 = include_bytes!("../../tests/fixtures/apex-0.1.0.json");
        fs::write(root.join("career.json"), v1).unwrap();
        fs::write(root.join(ARCHIVE), v1).unwrap();
        let list = catalog(root, Level::Hard).unwrap();
        assert_eq!(list.entries.len(), 2);
        assert_eq!(list.first(), Some(CareerId(1)));
        assert_eq!(fs::read(slot(root, CareerId(1)).join(BEFORE)).unwrap(), v1);
        assert_eq!(fs::read(root.join("career.json")).unwrap(), v1);
        fs::write(root.join("profiles.json"), b"broken").unwrap();
        let list = catalog(root, Level::Easy).unwrap();
        assert_eq!(list.entries.len(), 2);
        let rebuilt: Vec<Profile> = serde_json::from_slice(&fs::read(root.join("profiles.json")).unwrap()).unwrap();
        assert_eq!(rebuilt.len(), 2);
        assert_eq!(resume(root, CareerId(1)).unwrap().1.level, Level::Hard);
        assert!(resume(root, CareerId(2)).is_err());
        assert!(rename(root, CareerId(2), "changed").is_err());
        assert!(delete(root, CareerId(2)).is_err());
        assert!(recover(root, CareerId(2)).is_err());
        delete(root, CareerId(1)).unwrap();
        assert!(catalog(root, Level::Normal).unwrap().first().is_none());
    });
}

#[test]
fn duplicate_names_are_labels_and_copies_are_independent() {
    scratch(|root| {
        let name = "../北極/Zoë";
        let mut c = Career::new(37);
        let (mut owner, mut one) = create(root, name, Level::Normal, &c).unwrap();
        let (other, two) = create(root, name, Level::Normal, &c).unwrap();
        assert_ne!(one.id, two.id);
        assert!(!root.join("北極").exists());
        assert!(resume(root, one.id).is_err());
        assert!(delete(root, one.id).is_err());
        assert!(rename(root, one.id, "busy").is_err());
        difficulty(&owner, &mut one, Level::Hard).unwrap();
        c.credits = 99;
        owner.save(&c, true).unwrap();
        assert_eq!(Career::load(&other.dir).unwrap().credits, 600);
        drop((owner,other));
        rename(root, one.id, "Már").unwrap();
        let (_, updated, read) = resume(root, one.id).unwrap();
        assert_eq!(updated.name, "Már");
        assert_eq!(updated.level, Level::Hard);
        assert_eq!(read.credits, 99);
        assert_eq!(resume(root, two.id).unwrap().1.level, Level::Normal);
        recover(root, one.id).unwrap();
        assert_eq!(resume(root, one.id).unwrap().2.credits, 600);
        assert!(recover(root, two.id).is_err());
        assert!(rename(root, two.id, "  ").is_err());
        assert!(resume(root, CareerId(1)).is_err());
    });
}

#[test]
fn unreadable_and_future_pilots_never_become_blank_careers() {
    scratch(|root| {
        let future = br#"{"version":99}"#;
        fs::write(root.join("career.json"), future).unwrap();
        assert!(catalog(root, Level::Easy).unwrap().notice.unwrap().contains("newer"));
        for (bytes, status) in [(future.as_slice(), Status::Newer), (b"{".as_slice(), Status::Damaged)] {
            let (w, p) = create(root, "A", Level::Easy, &Career::new(1)).unwrap();
            let path = w.dir.join("career.json");
            drop(w);
            fs::write(&path, bytes).unwrap();
            let list = catalog(root, Level::Easy).unwrap();
            assert!(list.first().is_none());
            assert_eq!(list.entries.iter().find(|e| e.profile.id == p.id).unwrap().status, status);
            assert!(resume(root, p.id).is_err());
            assert!(delete(root, p.id).is_err());
            assert_eq!(fs::read(path).unwrap(), bytes);
        }
    });
}

#[test]
fn odd_folders_and_oversized_metadata_never_become_pilots() {
    scratch(|root| {
        let (w, p) = create(root, "A", Level::Easy, &Career::new(1)).unwrap();
        let metadata = w.dir.join("metadata.json");
        drop(w);
        let parent = root.join("careers");
        for odd in ["0000000000000000", "00000000000000AA", "aa", ".new-9-9", ".deleted-9"] { fs::create_dir(parent.join(odd)).unwrap(); }
        std::os::unix::fs::symlink(slot(root, p.id), slot(root, CareerId(77))).unwrap();
        let list = catalog(root, Level::Easy).unwrap();
        assert_eq!(list.entries.iter().map(|e| e.profile.id).collect::<Vec<_>>(), [p.id]);
        assert!(resume(root, CareerId(77)).is_err());
        assert!(delete(root, CareerId(77)).is_err());
        let mut bytes = fs::read(&metadata).unwrap();
        bytes.resize(4097, b' ');
        fs::write(&metadata, bytes).unwrap();
        let list = catalog(root, Level::Easy).unwrap();
        assert_eq!((list.entries[0].status, list.entries[0].backup), (Status::Damaged, false));
        assert!(resume(root, p.id).is_err());
    });
}

#[test]
fn damaged_index_cannot_hide_a_pilot_or_expand_the_name_limit() {
    scratch(|root| {
        let (w, mut profile) = create(root, "Test", Level::Normal, &Career::new(1)).unwrap();
        profile.name = format!("{}Zoë", " ".repeat(64));
        save_meta(&w.dir, &profile).unwrap();
        drop(w);
        fs::create_dir(root.join("profiles.json")).unwrap();
        let list = catalog(root, Level::Easy).unwrap();
        assert!(list.notice.is_some());
        assert_eq!(list.first(), Some(profile.id));
        assert_eq!(list.entries[0].profile.name, "Zoë");
        assert_eq!(resume(root, profile.id).unwrap().2.seed, 1);
    });
}
