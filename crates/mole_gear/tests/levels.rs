//! The shop prices that ship with the levels must load as equipment.

use mole_gear::balance::GearBalance;

#[test]
fn the_shipped_equipment_file_is_accepted() {
    let balance = GearBalance::from_json(mole_levels::EQUIPMENT_JSON);
    assert!(balance.is_ok(), "{balance:?}");
}
