/// Real-world biome families used by the first geographic generation pass.
/// Fantasy terrain is deliberately kept out of this classifier.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Biome {
    Ocean,
    Beach,
    #[default]
    Meadow,
    TemperateForest,
    Tundra,
    Mountain,
    AlpineMeadow,
    River,
    Lake,
}

impl Biome {
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Ocean => "Ocean",
            Self::Beach => "Coastal Beach",
            Self::Meadow => "Temperate Meadow",
            Self::TemperateForest => "Temperate Forest",
            Self::Tundra => "Tundra",
            Self::Mountain => "Mountain",
            Self::AlpineMeadow => "Alpine Meadow",
            Self::River => "River",
            Self::Lake => "Lake",
        }
    }
}
