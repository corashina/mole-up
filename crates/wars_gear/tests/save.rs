//! Saves must survive damage, updates and full storage.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use wars_gear::progress::{HouseResult, Progress};
use wars_gear::save::{
    Loaded, MemoryStore, SaveDocument, SaveError, SaveStore, StoreError, load, save,
};

const KEY: &str = "neighbor-wars.progress";
const BACKUP: &str = "neighbor-wars.progress.backup";

/// Stores JSON the way an earlier or later version of the game would have.
fn put(store: &mut MemoryStore, key: &str, json: &str) {
    let sum = json.bytes().fold(0x811c_9dc5_u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    });
    store.write(key, &format!("{sum:08x} {json}")).unwrap();
}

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
    before.tools.insert("plane".to_owned(), 2);
    before.at_home.insert("plane".to_owned());
    before.finish_house(HouseResult {
        house_id: "brick_cottage",
        completed: true,
        collapsed: 0.83,
        payout: 120,
    });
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
    put(&mut store, KEY, r#"{"version":1}"#);
    assert_eq!(load::<Progress>(&store), Ok(Loaded::Damaged));
}

#[test]
fn newer_save_is_neither_loaded_nor_overwritten() {
    let mut store = MemoryStore::default();
    put(&mut store, KEY, r#"{"version":99,"data":{"coins":7}}"#);
    let newer = store.read(KEY).unwrap();
    assert_eq!(load::<Progress>(&store), Ok(Loaded::Newer));
    assert_eq!(save(&mut store, &progress(1)), Err(SaveError::Newer));
    assert_eq!(store.read(KEY).unwrap(), newer);
}

#[test]
fn newer_backup_is_not_overwritten_either() {
    let mut store = MemoryStore::default();
    put(&mut store, BACKUP, r#"{"version":99,"data":{}}"#);
    store.write(KEY, "garbage").unwrap();
    assert_eq!(save(&mut store, &progress(1)), Err(SaveError::Newer));
}

#[test]
fn no_flipped_bit_goes_unnoticed() {
    let mut store = MemoryStore::default();
    save(&mut store, &progress(77)).unwrap();
    let good = store.read(KEY).unwrap().unwrap();
    for bit in 0..good.len() * 8 {
        let mut bytes = good.clone().into_bytes();
        bytes[bit / 8] ^= 1 << (bit % 8);
        // Storage can only hold text, so other flips can't happen.
        let Ok(text) = String::from_utf8(bytes) else {
            continue;
        };
        store.write(KEY, &text).unwrap();
        assert_eq!(load::<Progress>(&store), Ok(Loaded::Damaged), "bit {bit}");
    }
}

#[test]
fn unreadable_save_is_set_aside_before_it_is_replaced() {
    let mut store = MemoryStore::default();
    store.write(KEY, "garbage").unwrap();
    save(&mut store, &progress(1)).unwrap();
    let kept = store.read("neighbor-wars.progress.damaged").unwrap();
    assert_eq!(kept.as_deref(), Some("garbage"));
}

#[test]
fn missing_fields_get_their_starting_values() {
    let mut store = MemoryStore::default();
    put(&mut store, KEY, r#"{"version":1,"data":{"money":40}}"#);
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

#[test]
fn save_under_the_old_name_of_the_game_still_loads() {
    let mut store = MemoryStore::default();
    put(
        &mut store,
        "fence-feud.progress",
        r#"{"version":2,"data":{"money":620}}"#,
    );
    let old = store.read("fence-feud.progress").unwrap();
    assert_eq!(load(&store), Ok(Loaded::Latest(progress(620))));

    save(&mut store, &progress(700)).unwrap();
    assert_eq!(load(&store), Ok(Loaded::Latest(progress(700))));
    assert_eq!(store.read("fence-feud.progress").unwrap(), old);
}

#[test]
fn old_name_never_stands_in_for_a_damaged_save() {
    let mut store = MemoryStore::default();
    put(
        &mut store,
        "fence-feud.progress",
        r#"{"version":2,"data":{"money":620}}"#,
    );
    store.write(KEY, "garbage").unwrap();
    assert_eq!(load::<Progress>(&store), Ok(Loaded::Damaged));
}

/// Every save shape ever released must keep loading. Add one line per version.
#[test]
fn released_saves_still_load() {
    let released = [
        r#"{"version":1,"data":{"money":620,"houses":{"brick_cottage":{"completed":true,"best_collapse_percent":83}}}}"#,
        r#"{"version":2,"data":{"money":620,"houses":{"brick_cottage":{"completed":true,"best_collapse_percent":83}},"tools":{"plane":2},"at_home":["plane"]}}"#,
    ];
    for text in released {
        let mut store = MemoryStore::default();
        put(&mut store, KEY, text);
        let Ok(Loaded::Latest(progress)) = load::<Progress>(&store) else {
            panic!("no longer loads: {text}");
        };
        assert_eq!(progress.money, 620);
        assert!(progress.house("brick_cottage").is_some_and(|r| r.completed));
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
    put(&mut store, "pet", r#"{"version":1,"data":{"name":"Rex"}}"#);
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
    put(&mut store, "pet", r#"{"version":0,"data":{}}"#);
    assert_eq!(load::<Pet>(&store), Ok(Loaded::Damaged));
}
