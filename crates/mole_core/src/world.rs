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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_side_is_the_other_of_the_other() {
        for (i, owner) in Owner::BOTH.into_iter().enumerate() {
            assert_eq!(owner.index(), i);
            assert_eq!(owner.other().other(), owner);
            assert_eq!(Owner::of_side(owner.sign()), owner);
        }
    }
}
