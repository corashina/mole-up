//! The body and the voice of whoever lives in a house. Their habits are in `wars_rival`.

use wars_audio::Person;
use wars_render::Kind;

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
