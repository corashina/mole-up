//! The body and the voice of whoever lives in a house. Their habits are in `mole_rival`.

use mole_audio::Person;
use mole_render::Kind;

/// By the id of the house, in the order in which they are fought.
const PEOPLE: [(&str, Kind, Person); 10] = [
    ("garden_shed", Kind::Homeowner, Person::Homeowner),
    ("holiday_cabin", Kind::Camper, Person::Camper),
    ("brick_cottage", Kind::Pensioner, Person::Pensioner),
    ("bungalow", Kind::DogOwner, Person::DogOwner),
    ("beach_house", Kind::Surfer, Person::Surfer),
    ("garden_villa", Kind::Gardener, Person::Gardener),
    ("town_house", Kind::TvFan, Person::TvFan),
    ("farmhouse", Kind::Farmer, Person::Farmer),
    ("glass_villa", Kind::Millionaire, Person::Millionaire),
    (
        "grand_mansion",
        Kind::PestController,
        Person::PestController,
    ),
];

#[must_use]
pub fn body(house: &str) -> Kind {
    let found = PEOPLE.iter().find(|one| one.0 == house);
    found.map_or(Kind::Homeowner, |one| one.1)
}

#[must_use]
pub fn voice(house: &str) -> Person {
    let found = PEOPLE.iter().find(|one| one.0 == house);
    found.map_or(Person::default(), |one| one.2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_house_has_somebody_of_its_own() {
        let campaign = mole_levels::campaign().expect("the levels load");
        let houses = campaign.houses.iter().map(|house| house.id.as_str());
        assert!(houses.eq(PEOPLE.map(|one| one.0)));
        assert_eq!(PEOPLE.map(|one| one.1), Kind::NEIGHBOURS);
        assert_eq!(PEOPLE.map(|one| one.2), Person::ALL);
    }
}
