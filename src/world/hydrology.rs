use std::{
    cmp::Reverse,
    collections::{BinaryHeap, VecDeque},
};

use super::{biome::Biome, noise};

pub const MAP_SIZE: usize = 256;
pub const MAP_ORIGIN: i32 = -(MAP_SIZE as i32 / 2);
pub const SEA_LEVEL: i16 = 24;

#[derive(Clone)]
pub struct HydrologyMap {
    ground: Vec<i16>,
    water_surface: Vec<i16>,
    biomes: Vec<Biome>,
}

impl HydrologyMap {
    pub fn generate(seed: u32) -> Self {
        let area = MAP_SIZE * MAP_SIZE;
        let mut raw = vec![0_i16; area];
        let mut climate_temperature = vec![0.0_f32; area];
        let mut climate_moisture = vec![0.0_f32; area];

        for z in 0..MAP_SIZE {
            for x in 0..MAP_SIZE {
                let world_x = MAP_ORIGIN + x as i32;
                let world_z = MAP_ORIGIN + z as i32;
                let index = Self::index(x, z);

                // Domain warping breaks the rounded appearance of plain
                // fractal noise and creates irregular continental shelves.
                let warp_x = noise::fbm(
                    world_x as f32 * 0.0028,
                    world_z as f32 * 0.0028,
                    seed ^ 0xD04A_1A01,
                ) * 24.0;
                let warp_z = noise::fbm(
                    world_x as f32 * 0.0028,
                    world_z as f32 * 0.0028,
                    seed ^ 0xD04A_1A02,
                ) * 24.0;
                let continentalness = noise::fbm(
                    (world_x as f32 + warp_x) * 0.0065,
                    (world_z as f32 + warp_z) * 0.0065,
                    seed ^ 0xC017_1A7E,
                );
                let erosion = noise::fbm(
                    world_x as f32 * 0.026,
                    world_z as f32 * 0.026,
                    seed ^ 0xE205_10A5,
                );
                let ridge_source = noise::fbm(
                    world_x as f32 * 0.012,
                    world_z as f32 * 0.012,
                    seed ^ 0xA11C_E123,
                );
                let ridge = (1.0 - ridge_source.abs()).powf(2.4);
                let uplift = continentalness.max(0.0) * ridge * 90.0;
                let elevation = SEA_LEVEL as f32
                    + continentalness * 31.0
                    + erosion * 4.5
                    + uplift;
                raw[index] = elevation.round().clamp(3.0, 82.0) as i16;

                let latitude = (world_z.abs() as f32 / (MAP_SIZE as f32 * 0.5)).min(1.0);
                climate_temperature[index] = (0.64
                    - latitude * 0.48
                    + noise::fbm(
                        world_x as f32 * 0.009,
                        world_z as f32 * 0.009,
                        seed ^ 0x7E4D_0001,
                    ) * 0.18)
                    .clamp(0.0, 1.0);
                climate_moisture[index] = noise::fbm(
                    world_x as f32 * 0.014,
                    world_z as f32 * 0.014,
                    seed ^ 0xA015_7EED,
                );
            }
        }

        let (filled, downstream, order) = priority_flood(&raw);
        let accumulation = flow_accumulation(&downstream, &order, area);

        let mut ground = raw.clone();
        let mut water_surface = vec![-1_i16; area];

        // Oceans are a continuous sea-level body, not randomly scattered water
        // patches. The underlying seabed remains part of the terrain height map.
        for index in 0..area {
            if raw[index] <= SEA_LEVEL {
                water_surface[index] = SEA_LEVEL;
            }
        }

        // Add seed-driven glacial/tectonic basins where this height field has
        // suitable inland elevations. These are broad, coherent lake bowls,
        // not random water splashes. The basin centers are deterministic.
        add_basin_lakes(&raw, &mut ground, &mut water_surface, seed);

        // Depressions that collect enough area become actual inland lakes.
        let lake_candidates: Vec<bool> = (0..area)
            .map(|i| {
                raw[i] > SEA_LEVEL
                    && filled[i] >= raw[i] + 2
                    && filled[i] <= SEA_LEVEL + 9
            })
            .collect();
        mark_lakes(
            &lake_candidates,
            &filled,
            &raw,
            &mut water_surface,
        );

        // Carve streams from the D8 drainage network. The accumulation value
        // controls channel depth and width; the seed controls the landscape,
        // never the order in which cells are visited.
        let river_threshold = 100_u32;
        let mut river_cells = vec![false; area];
        for index in 0..area {
            river_cells[index] = accumulation[index] >= river_threshold
                && raw[index] > SEA_LEVEL + 1
                && water_surface[index] < 0;
        }

        let mut widened = river_cells.clone();
        for z in 1..MAP_SIZE - 1 {
            for x in 1..MAP_SIZE - 1 {
                let index = Self::index(x, z);
                if !river_cells[index] || accumulation[index] < river_threshold * 4 {
                    continue;
                }

                for dz in -1_i32..=1 {
                    for dx in -1_i32..=1 {
                        let neighbor = Self::index(
                            (x as i32 + dx) as usize,
                            (z as i32 + dz) as usize,
                        );
                        if raw[neighbor] > SEA_LEVEL + 1 && water_surface[neighbor] < 0 {
                            widened[neighbor] = true;
                        }
                    }
                }
            }
        }

        for index in 0..area {
            if !widened[index] || raw[index] <= SEA_LEVEL {
                continue;
            }

            let ratio = (accumulation[index].max(river_threshold) / river_threshold) as f32;
            let depth = (2.0 + ratio.log2().max(0.0) * 0.75).round() as i16;
            ground[index] = (raw[index] - depth).max(2);
            water_surface[index] = raw[index];
        }

        // Climate + altitude + coast determine terrestrial biomes. Water
        // bodies take precedence over climate classification.
        let mut biomes = vec![Biome::Meadow; area];
        for z in 0..MAP_SIZE {
            for x in 0..MAP_SIZE {
                let index = Self::index(x, z);
                if raw[index] <= SEA_LEVEL {
                    biomes[index] = Biome::Ocean;
                    continue;
                }

                if water_surface[index] > ground[index] {
                    biomes[index] = if river_cells[index] || widened[index] {
                        Biome::River
                    } else {
                        Biome::Lake
                    };
                    continue;
                }

                // Elevation cools the local climate. This produces natural
                // treelines and alpine transitions instead of assigning cold
                // biomes from latitude alone.
                let altitude = ground[index];
                let altitude_cooling =
                    ((altitude - SEA_LEVEL).max(0) as f32 * 0.0085).min(0.42);
                let temperature =
                    (climate_temperature[index] - altitude_cooling).clamp(0.0, 1.0);
                let moisture = climate_moisture[index];

                if altitude >= 65 || (altitude >= 55 && temperature < 0.38) {
                    biomes[index] = Biome::AlpineMeadow;
                } else if altitude >= 48 {
                    biomes[index] = Biome::Mountain;
                } else if is_near_ocean(&raw, x, z) {
                    biomes[index] = Biome::Beach;
                } else if temperature < 0.22 {
                    biomes[index] = Biome::Tundra;
                } else if moisture > -0.04 && temperature > 0.28 {
                    biomes[index] = Biome::TemperateForest;
                } else {
                    biomes[index] = Biome::Meadow;
                }
            }
        }

        Self {
            ground,
            water_surface,
            biomes,
        }
    }

    #[inline]
    fn index(x: usize, z: usize) -> usize {
        z * MAP_SIZE + x
    }

    #[inline]
    fn offset(x: i32, z: i32) -> Option<(usize, usize)> {
        let local_x = x - MAP_ORIGIN;
        let local_z = z - MAP_ORIGIN;
        if local_x < 0
            || local_z < 0
            || local_x >= MAP_SIZE as i32
            || local_z >= MAP_SIZE as i32
        {
            return None;
        }
        Some((local_x as usize, local_z as usize))
    }

    pub fn ground_height(&self, x: i32, z: i32) -> i16 {
        Self::offset(x, z)
            .map(|(x, z)| self.ground[Self::index(x, z)])
            .unwrap_or(SEA_LEVEL)
    }

    pub fn water_surface(&self, x: i32, z: i32) -> Option<i16> {
        Self::offset(x, z).and_then(|(x, z)| {
            let value = self.water_surface[Self::index(x, z)];
            (value >= 0).then_some(value)
        })
    }

    pub fn biome(&self, x: i32, z: i32) -> Biome {
        Self::offset(x, z)
            .map(|(x, z)| self.biomes[Self::index(x, z)])
            .unwrap_or(Biome::Ocean)
    }
}

fn priority_flood(raw: &[i16]) -> (Vec<i16>, Vec<usize>, Vec<usize>) {
    let mut filled = vec![i16::MAX; raw.len()];
    let mut downstream = vec![usize::MAX; raw.len()];
    let mut visited = vec![false; raw.len()];
    let mut heap = BinaryHeap::new();
    let mut order = Vec::with_capacity(raw.len());

    let mut seed_cell = |index: usize| {
        if !visited[index] {
            visited[index] = true;
            filled[index] = raw[index];
            heap.push(Reverse((filled[index], index)));
        }
    };

    for z in 0..MAP_SIZE {
        for x in 0..MAP_SIZE {
            let index = z * MAP_SIZE + x;
            if x == 0
                || z == 0
                || x == MAP_SIZE - 1
                || z == MAP_SIZE - 1
                || raw[index] <= SEA_LEVEL
            {
                seed_cell(index);
            }
        }
    }

    while let Some(Reverse((elevation, index))) = heap.pop() {
        order.push(index);
        let x = index % MAP_SIZE;
        let z = index / MAP_SIZE;

        for dz in -1_i32..=1 {
            for dx in -1_i32..=1 {
                if dx == 0 && dz == 0 {
                    continue;
                }

                let nx = x as i32 + dx;
                let nz = z as i32 + dz;
                if nx < 0 || nz < 0 || nx >= MAP_SIZE as i32 || nz >= MAP_SIZE as i32 {
                    continue;
                }

                let neighbor = nz as usize * MAP_SIZE + nx as usize;
                if visited[neighbor] {
                    continue;
                }

                visited[neighbor] = true;
                filled[neighbor] = raw[neighbor].max(elevation);
                downstream[neighbor] = index;
                heap.push(Reverse((filled[neighbor], neighbor)));
            }
        }
    }

    (filled, downstream, order)
}

fn flow_accumulation(downstream: &[usize], order: &[usize], area: usize) -> Vec<u32> {
    let mut accumulation = vec![1_u32; area];

    // Parents are visited before children during Priority-Flood; reverse
    // traversal therefore pushes each cell's accumulated area downstream.
    for &index in order.iter().rev() {
        let parent = downstream[index];
        if parent != usize::MAX {
            accumulation[parent] = accumulation[parent].saturating_add(accumulation[index]);
        }
    }

    accumulation
}

fn mark_lakes(
    candidates: &[bool],
    filled: &[i16],
    raw: &[i16],
    water_surface: &mut [i16],
) {
    let mut visited = vec![false; candidates.len()];
    let mut queue = VecDeque::new();

    for start in 0..candidates.len() {
        if !candidates[start] || visited[start] {
            continue;
        }

        visited[start] = true;
        queue.push_back(start);
        let mut component = Vec::new();

        while let Some(index) = queue.pop_front() {
            component.push(index);
            let x = index % MAP_SIZE;
            let z = index / MAP_SIZE;

            for (dx, dz) in [(1_i32, 0_i32), (-1, 0), (0, 1), (0, -1)] {
                let nx = x as i32 + dx;
                let nz = z as i32 + dz;
                if nx < 0 || nz < 0 || nx >= MAP_SIZE as i32 || nz >= MAP_SIZE as i32 {
                    continue;
                }

                let neighbor = nz as usize * MAP_SIZE + nx as usize;
                if candidates[neighbor] && !visited[neighbor] {
                    visited[neighbor] = true;
                    queue.push_back(neighbor);
                }
            }
        }

        if component.len() >= 8 {
            for index in component {
                if filled[index] > raw[index] {
                    water_surface[index] = filled[index];
                }
            }
        }
    }
}

fn add_basin_lakes(
    raw: &[i16],
    ground: &mut [i16],
    water_surface: &mut [i16],
    seed: u32,
) {
    const GRID: i32 = 64;
    let half_map = MAP_SIZE as i32 / 2;
    let min_cell = (-half_map).div_euclid(GRID) - 1;
    let max_cell = (half_map - 1).div_euclid(GRID) + 1;

    for grid_z in min_cell..=max_cell {
        for grid_x in min_cell..=max_cell {
            if noise::hash01(grid_x, grid_z, seed ^ 0x1A6E_5EED) > 0.42 {
                continue;
            }

            let center_x = grid_x * GRID
                + (noise::hash01(grid_x, grid_z, seed ^ 0x1A6E_0001) * GRID as f32) as i32;
            let center_z = grid_z * GRID
                + (noise::hash01(grid_x, grid_z, seed ^ 0x1A6E_0002) * GRID as f32) as i32;

            let local_x = center_x - MAP_ORIGIN;
            let local_z = center_z - MAP_ORIGIN;
            if local_x < 2
                || local_z < 2
                || local_x >= MAP_SIZE as i32 - 2
                || local_z >= MAP_SIZE as i32 - 2
            {
                continue;
            }

            let center_index = SelfIndex::index(local_x as usize, local_z as usize);
            let center_elevation = raw[center_index];
            if !(SEA_LEVEL + 4..=SEA_LEVEL + 34).contains(&center_elevation) {
                continue;
            }

            let radius_x = 6.0
                + noise::hash01(grid_x, grid_z, seed ^ 0x1A6E_0003) * 4.0;
            let radius_z = 5.0
                + noise::hash01(grid_x, grid_z, seed ^ 0x1A6E_0004) * 4.0;
            let water_level = center_elevation - 1;

            let start_x = (center_x - radius_x.ceil() as i32 - 1).max(MAP_ORIGIN);
            let end_x = (center_x + radius_x.ceil() as i32 + 1)
                .min(MAP_ORIGIN + MAP_SIZE as i32 - 1);
            let start_z = (center_z - radius_z.ceil() as i32 - 1).max(MAP_ORIGIN);
            let end_z = (center_z + radius_z.ceil() as i32 + 1)
                .min(MAP_ORIGIN + MAP_SIZE as i32 - 1);

            for z in start_z..=end_z {
                for x in start_x..=end_x {
                    let dx = (x - center_x) as f32 / radius_x;
                    let dz = (z - center_z) as f32 / radius_z;
                    let distance = dx * dx + dz * dz;
                    if distance > 1.0 {
                        continue;
                    }

                    let index = SelfIndex::index(
                        (x - MAP_ORIGIN) as usize,
                        (z - MAP_ORIGIN) as usize,
                    );
                    if raw[index] <= SEA_LEVEL || water_surface[index] == SEA_LEVEL {
                        continue;
                    }

                    let depth = (1.5 + (1.0 - distance) * 4.0).round() as i16;
                    ground[index] = ground[index].min(water_level - depth);
                    water_surface[index] = water_surface[index].max(water_level);
                }
            }
        }
    }
}

struct SelfIndex;

impl SelfIndex {
    #[inline]
    fn index(x: usize, z: usize) -> usize {
        z * MAP_SIZE + x
    }
}

fn is_near_ocean(raw: &[i16], x: usize, z: usize) -> bool {
    for dz in -3_i32..=3 {
        for dx in -3_i32..=3 {
            let nx = x as i32 + dx;
            let nz = z as i32 + dz;
            if nx < 0 || nz < 0 || nx >= MAP_SIZE as i32 || nz >= MAP_SIZE as i32 {
                continue;
            }
            if raw[nz as usize * MAP_SIZE + nx as usize] <= SEA_LEVEL {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::{HydrologyMap, MAP_ORIGIN, MAP_SIZE, SEA_LEVEL};

    #[test]
    fn terrain_and_climate_are_deterministic() {
        let first = HydrologyMap::generate(0xA17A_DEA1);
        let second = HydrologyMap::generate(0xA17A_DEA1);
        for z in -48..48 {
            for x in -48..48 {
                assert_eq!(first.ground_height(x, z), second.ground_height(x, z));
                assert_eq!(first.water_surface(x, z), second.water_surface(x, z));
                assert_eq!(first.biome(x, z), second.biome(x, z));
            }
        }
    }

    #[test]
    fn generated_map_has_ocean_and_land() {
        let map = HydrologyMap::generate(0xA17A_DEA1);
        let mut has_ocean = false;
        let mut has_land = false;
        for z in MAP_ORIGIN..MAP_ORIGIN + MAP_SIZE as i32 {
            for x in MAP_ORIGIN..MAP_ORIGIN + MAP_SIZE as i32 {
                if map.water_surface(x, z).is_some_and(|water| water == SEA_LEVEL) {
                    if map.ground_height(x, z) <= SEA_LEVEL {
                        has_ocean = true;
                    }
                } else {
                    has_land = true;
                }
            }
        }
        assert!(has_ocean);
        assert!(has_land);

        let has_lake = (MAP_ORIGIN..MAP_ORIGIN + MAP_SIZE as i32)
            .any(|z| {
                (MAP_ORIGIN..MAP_ORIGIN + MAP_SIZE as i32)
                    .any(|x| map.biome(x, z) == super::Biome::Lake)
            });
        assert!(has_lake, "the fixed reference seed should produce at least one inland lake");
    }
}
