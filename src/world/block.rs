#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum BlockId {
    #[default]
    Air = 0,
    Grass = 1,
    Dirt = 2,
    Stone = 3,
    Sand = 4,
    Water = 5,
    Wood = 6,
    Leaves = 7,
    BirchWood = 8,
    BirchLeaves = 9,
    PineWood = 10,
    PineLeaves = 11,
    Snow = 12,
    Bluebell = 13,
    WoodAnemone = 14,
    Primrose = 15,
    Foxglove = 16,
    WildGarlic = 17,
    LilyOfTheValley = 18,
    Daisy = 19,
    Poppy = 20,
    Lavender = 21,
    Violet = 22,
    Snowdrop = 23,
    Buttercup = 24,
}

impl BlockId {
    #[inline]
    pub const fn is_flower(self) -> bool {
        matches!(
            self,
            Self::Bluebell
                | Self::WoodAnemone
                | Self::Primrose
                | Self::Foxglove
                | Self::WildGarlic
                | Self::LilyOfTheValley
                | Self::Daisy
                | Self::Poppy
                | Self::Lavender
                | Self::Violet
                | Self::Snowdrop
                | Self::Buttercup
        )
    }

    #[inline]
    pub const fn is_water(self) -> bool {
        matches!(self, Self::Water)
    }

    /// Blocks which collide with the player. Water and ground flora are
    /// traversable; leaves and trunks remain solid in this prototype.
    #[inline]
    pub const fn is_solid(self) -> bool {
        !matches!(self, Self::Air | Self::Water)
            && !self.is_flower()
    }

    #[inline]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Air => "Air",
            Self::Grass => "Grass",
            Self::Dirt => "Dirt",
            Self::Stone => "Stone",
            Self::Sand => "Sand",
            Self::Water => "Water",
            Self::Wood => "Wood",
            Self::Leaves => "Leaves",
            Self::BirchWood => "Birch Wood",
            Self::BirchLeaves => "Birch Leaves",
            Self::PineWood => "Pine Wood",
            Self::PineLeaves => "Pine Needles",
            Self::Snow => "Snow",
            Self::Bluebell => "Bluebell",
            Self::WoodAnemone => "Wood Anemone",
            Self::Primrose => "Primrose",
            Self::Foxglove => "Foxglove",
            Self::WildGarlic => "Wild Garlic",
            Self::LilyOfTheValley => "Lily of the Valley",
            Self::Daisy => "Daisy",
            Self::Poppy => "Poppy",
            Self::Lavender => "Lavender",
            Self::Violet => "Woodland Violet",
            Self::Snowdrop => "Snowdrop",
            Self::Buttercup => "Buttercup",
        }
    }

    /// Linear vertex color. Textures can replace this palette without
    /// changing voxel storage or terrain-generation rules.
    pub const fn base_color(self) -> [f32; 3] {
        match self {
            Self::Air => [0.0, 0.0, 0.0],
            Self::Grass => [0.30, 0.52, 0.22],
            Self::Dirt => [0.39, 0.27, 0.18],
            Self::Stone => [0.46, 0.49, 0.52],
            Self::Sand => [0.76, 0.68, 0.47],
            Self::Water => [0.12, 0.43, 0.72],
            Self::Wood => [0.37, 0.23, 0.12],
            Self::Leaves => [0.17, 0.39, 0.16],
            Self::BirchWood => [0.76, 0.72, 0.56],
            Self::BirchLeaves => [0.35, 0.55, 0.24],
            Self::PineWood => [0.31, 0.20, 0.12],
            Self::PineLeaves => [0.12, 0.31, 0.22],
            Self::Snow => [0.88, 0.93, 0.97],
            Self::Bluebell => [0.38, 0.40, 0.88],
            Self::WoodAnemone => [0.93, 0.92, 0.82],
            Self::Primrose => [0.96, 0.78, 0.27],
            Self::Foxglove => [0.62, 0.35, 0.76],
            Self::WildGarlic => [0.91, 0.94, 0.88],
            Self::LilyOfTheValley => [0.94, 0.95, 0.88],
            Self::Daisy => [0.95, 0.92, 0.73],
            Self::Poppy => [0.85, 0.14, 0.11],
            Self::Lavender => [0.58, 0.43, 0.76],
            Self::Violet => [0.43, 0.30, 0.68],
            Self::Snowdrop => [0.91, 0.95, 0.92],
            Self::Buttercup => [0.98, 0.82, 0.16],
        }
    }

    pub const fn flower_height(self) -> f32 {
        match self {
            Self::Bluebell => 0.72,
            Self::WoodAnemone => 0.42,
            Self::Primrose => 0.36,
            Self::Foxglove => 0.92,
            Self::WildGarlic => 0.62,
            Self::LilyOfTheValley => 0.48,
            Self::Daisy => 0.52,
            Self::Poppy => 0.58,
            Self::Lavender => 0.67,
            Self::Violet => 0.32,
            Self::Snowdrop => 0.40,
            Self::Buttercup => 0.46,
            _ => 0.0,
        }
    }
}
