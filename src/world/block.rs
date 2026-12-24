#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum BlockId {
    #[default]
    Air = 0,
    Grass = 1,
    Dirt = 2,
    Stone = 3,
    Sand = 4,
    Wood = 5,
    Leaves = 6,
}

impl BlockId {
    #[inline]
    pub const fn is_solid(self) -> bool {
        !matches!(self, Self::Air)
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Air => "Air",
            Self::Grass => "Grass",
            Self::Dirt => "Dirt",
            Self::Stone => "Stone",
            Self::Sand => "Sand",
            Self::Wood => "Wood",
            Self::Leaves => "Leaves",
        }
    }

    /// Linear vertex color. Lighting and face orientation are applied by the
    /// chunk mesher, so block data remains independent from rendering.
    pub const fn base_color(self) -> [f32; 3] {
        match self {
            Self::Air => [0.0, 0.0, 0.0],
            Self::Grass => [0.34, 0.62, 0.27],
            Self::Dirt => [0.43, 0.29, 0.18],
            Self::Stone => [0.48, 0.51, 0.54],
            Self::Sand => [0.78, 0.69, 0.46],
            Self::Wood => [0.43, 0.27, 0.13],
            Self::Leaves => [0.20, 0.48, 0.22],
        }
    }
}
