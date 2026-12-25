/// Somebody of your family who can help you in a fight. The shop sells their help.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Relative {
    Grandpa,
    Son,
}

impl Relative {
    /// In the order in which they come into the shop.
    pub const ALL: [Self; 2] = [Self::Grandpa, Self::Son];

    /// Stable id used in saved games and in the shop. Never change one after release.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Grandpa => "grandpa",
            Self::Son => "son",
        }
    }

    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|one| one.id() == id)
    }
}
