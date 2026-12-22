//! Saves must survive damage, updates and full storage.

use mole_gear::progress::{HouseResult, Progress};
use mole_gear::save::{
    Loaded, MemoryStore, SaveDocument, SaveError, SaveStore, StoreError, load, save,
};
use mole_gear::{Equipment, GearBalance, shop};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const KEY: &str = "mole-up.progress";
const BACKUP: &str = "mole-up.progress.backup";

fn progress(money: u32) -> Progress {
    Progress {
        money,
        ..Progress::default()
    }
}

#[test]
fn first_visit_finds_nothing() {
    assert_eq!(
        load::<Progress>(&MemoryStore::default()),
        Ok(Loaded::Nothing)
    );
}

#[test]
fn everything_comes_back_after_a_reload() {
    let mut before = progress(500);
    before.finish_house(HouseResult {
        house_id: "garden_shed",
        completed: true,
        collapsed: 0.83,
        payout: 120,
    });
    shop::buy(&GearBalance::placeholder(), &mut before, Equipment::Map).unwrap();
    let mut store = MemoryStore::default();
    save(&mut store, &before).unwrap();
    assert_eq!(load(&store), Ok(Loaded::Latest(before)));
}

#[test]
fn cut_off_save_falls_back_to_the_one_before() {
    let mut store = MemoryStore::default();
    save(&mut store, &progress(1)).unwrap();
    save(&mut store, &progress(2)).unwrap();
    store.write(KEY, "{\"version\":1,\"da").unwrap();
    assert_eq!(load(&store), Ok(Loaded::Backup(progress(1))));
}

#[test]
fn damaged_save_never_replaces_a_good_backup() {
    let mut store = MemoryStore::default();
    save(&mut store, &progress(1)).unwrap();
    save(&mut store, &progress(2)).unwrap();
    store.write(KEY, "garbage").unwrap();
    save(&mut store, &progress(3)).unwrap();
    store.write(KEY, "garbage").unwrap();
    assert_eq!(load(&store), Ok(Loaded::Backup(progress(1))));
}

#[test]
fn save_without_data_counts_as_damaged() {
    let mut store = MemoryStore::default();
    store.write(KEY, "{\"version\":1}").unwrap();
    assert_eq!(load::<Progress>(&store), Ok(Loaded::Damaged));
}

#[test]
fn newer_save_is_neither_loaded_nor_overwritten() {
    let newer = r#"{"version":99,"data":{"coins":7}}"#;
    let mut store = MemoryStore::default();
    store.write(KEY, newer).unwrap();
    assert_eq!(load::<Progress>(&store), Ok(Loaded::Newer));
    assert_eq!(save(&mut store, &progress(1)), Err(SaveError::Newer));
    assert_eq!(store.read(KEY).unwrap().as_deref(), Some(newer));
}

#[test]
fn missing_fields_get_their_starting_values() {
    let mut store = MemoryStore::default();
    store
        .write(KEY, r#"{"version":1,"data":{"money":40}}"#)
        .unwrap();
    assert_eq!(load(&store), Ok(Loaded::Latest(progress(40))));
}

#[test]
fn full_storage_keeps_the_old_save() {
    struct Full(MemoryStore);
    impl SaveStore for Full {
        fn read(&self, key: &str) -> Result<Option<String>, StoreError> {
            self.0.read(key)
        }
        fn write(&mut self, _: &str, _: &str) -> Result<(), StoreError> {
            Err(StoreError("quota exceeded".into()))
        }
    }
    let mut inner = MemoryStore::default();
    save(&mut inner, &progress(1)).unwrap();
    let mut full = Full(inner);
    assert!(matches!(
        save(&mut full, &progress(2)),
        Err(SaveError::Store(_))
    ));
    assert_eq!(load(&full), Ok(Loaded::Latest(progress(1))));
}

#[test]
fn backup_key_is_stable() {
    let mut store = MemoryStore::default();
    save(&mut store, &progress(1)).unwrap();
    save(&mut store, &progress(2)).unwrap();
    assert!(store.read(BACKUP).unwrap().is_some());
}

/// Every save shape ever released must keep loading. Add one line per version.
#[test]
fn released_saves_still_load() {
    let released = [
        r#"{"version":1,"data":{"money":620,"loadout":{"claws":2,"sonar":1,"map":1,"vibration_sensor":0,"quiet_paws":0,"explosives":0},"houses":{"garden_shed":{"completed":true,"best_collapse_percent":83}}}}"#,
    ];
    for text in released {
        let mut store = MemoryStore::default();
        store.write(KEY, text).unwrap();
        let Ok(Loaded::Latest(progress)) = load::<Progress>(&store) else {
            panic!("no longer loads: {text}");
        };
        assert_eq!(progress.loadout.level(Equipment::Claws), 2);
    }
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Pet {
    name: String,
    legs: u8,
    hungry: bool,
}

impl SaveDocument for Pet {
    const KEY: &'static str = "pet";
    const VERSION: u64 = 3;

    fn migrate(from: u64, mut data: Value) -> Option<Value> {
        match from {
            1 => data["legs"] = json!(4),
            2 => data["hungry"] = json!(true),
            _ => return None,
        }
        Some(data)
    }
}

#[test]
fn old_save_goes_through_every_step() {
    let mut store = MemoryStore::default();
    store
        .write("pet", r#"{"version":1,"data":{"name":"Rex"}}"#)
        .unwrap();
    let rex = Pet {
        name: "Rex".into(),
        legs: 4,
        hungry: true,
    };
    assert_eq!(load(&store), Ok(Loaded::Latest(rex)));
}

#[test]
fn version_zero_without_a_step_counts_as_damaged() {
    let mut store = MemoryStore::default();
    store.write("pet", r#"{"version":0,"data":{}}"#).unwrap();
    assert_eq!(load::<Pet>(&store), Ok(Loaded::Damaged));
}
