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

