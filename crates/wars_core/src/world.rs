//! What every part of a fight must agree on.

/// How fast things fall, in metres per second squared. A little more than on Earth, because it
/// feels quicker. Nothing in the game is slowed down by the air.
pub const GRAVITY: f32 = 11.0;

/// Whose house, garden or tool something is.
///
/// The fence runs along x at z = 0. Your side is the one with positive z, so at the start you look
/// along -z, at the neighbour's front door.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Owner {
    You,
    Neighbour,
}

impl Owner {
    /// In the order of [`Owner::index`].
    pub const BOTH: [Self; 2] = [Self::You, Self::Neighbour];

    #[must_use]
    pub fn other(self) -> Self {
        match self {
            Self::You => Self::Neighbour,
            Self::Neighbour => Self::You,
        }
    }

    /// 0 or 1, for lists with something for each side.
    #[must_use]
    pub fn index(self) -> usize {
        self as usize
    }

    /// Whose garden a point is in, by its z.
    #[must_use]
    pub fn of_side(z: f32) -> Self {
        if z > 0.0 { Self::You } else { Self::Neighbour }
    }

    /// 1 on your side of the fence, -1 on the other.
    #[must_use]
    pub fn sign(self) -> f32 {
        match self {
            Self::You => 1.0,
            Self::Neighbour => -1.0,
        }
    }
}

/// Somebody in a fight: you, the neighbour, or one of your family who helps you.
///
/// Machines, gardens and coins belong to an [`Owner`]. What somebody holds, carries or does belongs
/// to a `Who`.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Who {
    You,
    Neighbour,
    /// By [`Who::family`].
    Family(u8),
}

impl Who {
    /// So many of the family can help you at once.
    pub const FAMILY: usize = crate::Relative::ALL.len();
    /// Everybody who can be in a fight, in the order of [`Who::index`].
    pub const ALL: [Self; 2 + Self::FAMILY] =
        [Self::You, Self::Neighbour, Self::Family(0), Self::Family(1)];

    /// The member of your family with this number, below [`Who::FAMILY`].
    #[must_use]
    pub fn family(number: usize) -> Self {
        Self::ALL[2 + number]
    }

    /// Whose side they are on.
    #[must_use]
    pub fn side(self) -> Owner {
        match self {
            Self::Neighbour => Owner::Neighbour,
            Self::You | Self::Family(_) => Owner::You,
        }
    }

    /// Their place in lists with something for each person.
    #[must_use]
    pub fn index(self) -> usize {
        match self {
            Self::You => 0,
            Self::Neighbour => 1,
            Self::Family(number) => 2 + number as usize,
        }
    }

    /// Whether this is you or the neighbour, and not somebody who helps.
    #[must_use]
    pub fn is_main(self) -> bool {
        !matches!(self, Self::Family(_))
    }
}

impl From<Owner> for Who {
    fn from(owner: Owner) -> Self {
        match owner {
            Owner::You => Self::You,
            Owner::Neighbour => Self::Neighbour,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_has_a_place_and_a_side() {
        for (i, who) in Who::ALL.into_iter().enumerate() {
            assert_eq!(who.index(), i);
            assert_eq!(Who::from(who.side()) == who, who.is_main());
        }
        for owner in Owner::BOTH {
            assert_eq!(Who::from(owner).index(), owner.index());
        }
        assert_eq!(Who::family(1), Who::Family(1));
        assert_eq!(Who::family(1).side(), Owner::You);
    }

    #[test]
    fn each_side_is_the_other_of_the_other() {
        for (i, owner) in Owner::BOTH.into_iter().enumerate() {
            assert_eq!(owner.index(), i);
            assert_eq!(owner.other().other(), owner);
            assert_eq!(Owner::of_side(owner.sign()), owner);
        }
    }
}
