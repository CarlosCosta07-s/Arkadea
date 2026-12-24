use bevy::prelude::IVec3;

use super::{
    biome::Biome,
    block::BlockId,
    chunk::{ChunkCoord, ChunkData, CHUNK_HEIGHT, CHUNK_SIZE},
    hydrology::HydrologyMap,
    noise,
    VoxelWorld,
};

const WORLD_RADIUS: i32 = 4;

/// Generates the starting region from one shared geographic field. The
/// hydrology map is sampled independently of chunk boundaries, so the same
/// seed produces the same rivers and terrain even when chunk order changes.
pub fn generate_world(world: &mut VoxelWorld) {
    let hydro = HydrologyMap::generate(world.seed);

    // Allocate every chunk before placing vegetation. This allows tree crowns
    // and river banks to cross chunk borders without special-case generation.
    for chunk_z in -WORLD_RADIUS..=WORLD_RADIUS {
        for chunk_x in -WORLD_RADIUS..=WORLD_RADIUS {
            let coord = ChunkCoord {
                x: chunk_x,
                z: chunk_z,
            };
            world.chunks.insert(coord, ChunkData::new());
        }
    }

    for chunk_z in -WORLD_RADIUS..=WORLD_RADIUS {
        for chunk_x in -WORLD_RADIUS..=WORLD_RADIUS {
            let coord = ChunkCoord {
                x: chunk_x,
                z: chunk_z,
            };
            let chunk = world.chunks.get_mut(&coord).expect("chunk allocated");
            for local_z in 0..CHUNK_SIZE {
                for local_x in 0..CHUNK_SIZE {
                    let world_x = chunk_x * CHUNK_SIZE + local_x;
                    let world_z = chunk_z * CHUNK_SIZE + local_z;
                    let biome = hydro.biome(world_x, world_z);
                    let ground_y = (hydro.ground_height(world_x, world_z) as i32)
                        .clamp(2, CHUNK_HEIGHT - 10);
                    let surface = surface_block(biome);

                    for y in 0..=ground_y {
                        let depth = ground_y - y;
                        let block = if depth == 0 {
                            surface
                        } else if depth <= 3 && surface != BlockId::Stone {
                            if surface == BlockId::Sand {
                                BlockId::Sand
                            } else {
                                BlockId::Dirt
                            }
                        } else {
                            BlockId::Stone
                        };
                        chunk.set(local_x, y, local_z, block);
                    }

                    if let Some(water_y) = hydro.water_surface(world_x, world_z) {
                        let water_y = (water_y as i32).min(CHUNK_HEIGHT - 1);
                        for y in ground_y + 1..=water_y {
                            chunk.set(local_x, y, local_z, BlockId::Water);
                        }
                    }
                }
            }
        }
    }

    generate_trees(world, &hydro);
    generate_forest_floor(world, &hydro);
    world.dirty_chunks.clear();
}

fn surface_block(biome: Biome) -> BlockId {
    match biome {
        Biome::Ocean | Biome::Beach | Biome::River | Biome::Lake => BlockId::Sand,
        Biome::Mountain => BlockId::Stone,
        Biome::AlpineMeadow | Biome::Tundra => BlockId::Snow,
        Biome::Meadow | Biome::TemperateForest => BlockId::Grass,
    }
}

fn generate_trees(world: &mut VoxelWorld, hydro: &HydrologyMap) {
    let min = -WORLD_RADIUS * CHUNK_SIZE;
    let max = (WORLD_RADIUS + 1) * CHUNK_SIZE;

    for z in min..max {
        for x in min..max {
            if x.abs() < 8 && z.abs() < 8 {
                continue;
            }

            if hydro.biome(x, z) != Biome::TemperateForest {
                continue;
            }

            let density_noise = noise::fbm(
                x as f32 * 0.075,
                z as f32 * 0.075,
                world.seed ^ 0x71EE_5EED,
            );
            let placement = noise::hash01(x, z, world.seed ^ 0xA11C_E123);
            if density_noise < -0.05 || placement > 0.038 {
                continue;
            }

            // The hydrology field already stores the exact surface height.
            // Avoid scanning up to CHUNK_HEIGHT voxels for every tree candidate.
            let ground_y = hydro.ground_height(x, z) as i32;
            let ground = world.get_block(IVec3::new(x, ground_y, z));
            if ground != BlockId::Grass
                || world.get_block(IVec3::new(x, ground_y + 1, z)) != BlockId::Air
            {
                continue;
            }

            let species = noise::hash01(x, z, world.seed ^ 0xB17C_0001);
            let tree = if species < 0.24 {
                TreeKind::Birch
            } else if species < 0.38 {
                TreeKind::Pine
            } else {
                TreeKind::Oak
            };

            grow_tree(world, x, ground_y, z, tree, world.seed);
        }
    }
}

#[derive(Clone, Copy)]
enum TreeKind {
    Oak,
    Birch,
    Pine,
}

fn grow_tree(world: &mut VoxelWorld, x: i32, ground_y: i32, z: i32, kind: TreeKind, seed: u32) {
    let height = match kind {
        TreeKind::Oak => 5 + (noise::hash01(x, z, seed ^ 0x0A0A_0001) * 3.0) as i32,
        TreeKind::Birch => 6 + (noise::hash01(x, z, seed ^ 0xB1AC_0002) * 4.0) as i32,
        TreeKind::Pine => 8 + (noise::hash01(x, z, seed ^ 0x91AE_0003) * 4.0) as i32,
    };

    let (trunk, foliage) = match kind {
        TreeKind::Oak => (BlockId::Wood, BlockId::Leaves),
        TreeKind::Birch => (BlockId::BirchWood, BlockId::BirchLeaves),
        TreeKind::Pine => (BlockId::PineWood, BlockId::PineLeaves),
    };

    for dy in 1..=height {
        world.set_block(IVec3::new(x, ground_y + dy, z), trunk);
    }

    match kind {
        TreeKind::Pine => {
            // Layered conifer silhouette: broad low branches taper to a point.
            for layer in 0..=height - 2 {
                let radius = ((height - 2 - layer) as f32 / 3.1).ceil() as i32;
                let y = ground_y + height - layer;
                for dz in -radius..=radius {
                    for dx in -radius..=radius {
                        if dx.abs() + dz.abs() > radius * 2 {
                            continue;
                        }
                        let position = IVec3::new(x + dx, y, z + dz);
                        if world.get_block(position) == BlockId::Air {
                            world.set_block(position, foliage);
                        }
                    }
                }
            }
        }
        TreeKind::Oak | TreeKind::Birch => {
            // Broadleaf crowns use overlapping tiers rather than a cube.
            for dy in -2_i32..=2 {
                let radius = if dy.abs() == 2 { 1 } else { 2 };
                for dz in -radius..=radius {
                    for dx in -radius..=radius {
                        if dx * dx + dz * dz > radius * radius + 1 {
                            continue;
                        }
                        let position = IVec3::new(
                            x + dx,
                            ground_y + height + dy,
                            z + dz,
                        );
                        if world.get_block(position) == BlockId::Air {
                            world.set_block(position, foliage);
                        }
                    }
                }
            }
        }
    }
}

fn generate_forest_floor(world: &mut VoxelWorld, hydro: &HydrologyMap) {
    let min = -WORLD_RADIUS * CHUNK_SIZE;
    let max = (WORLD_RADIUS + 1) * CHUNK_SIZE;

    for z in min..max {
        for x in min..max {
            if x.abs() < 8 && z.abs() < 8 {
                continue;
            }

            let biome = hydro.biome(x, z);
            // Reuse the geographic height field instead of vertically scanning
            // the voxel column for a support block already known to generation.
            let ground_y = hydro.ground_height(x, z) as i32;
            if world.get_block(IVec3::new(x, ground_y, z)) != BlockId::Grass
                || world.get_block(IVec3::new(x, ground_y + 1, z)) != BlockId::Air
            {
                continue;
            }

            let patch = noise::fbm(
                x as f32 * 0.085,
                z as f32 * 0.085,
                world.seed ^ 0xF10A_3EED,
            );
            let roll = noise::hash01(x, z, world.seed ^ 0xF10A_0001);
            let flower = match biome {
                Biome::TemperateForest => forest_flower(patch, roll),
                Biome::Meadow => meadow_flower(patch, roll),
                _ => None,
            };

            if let Some(flower) = flower {
                world.set_block(IVec3::new(x, ground_y + 1, z), flower);
            }
        }
    }
}

fn forest_flower(patch: f32, roll: f32) -> Option<BlockId> {
    // Flower species occupy distinct moisture/light niches. Roll bands avoid
    // broad rules shadowing rarer woodland species later in the chain.
    if patch < -0.34 && roll < 0.035 {
        Some(BlockId::Snowdrop)
    } else if patch < -0.28 && (0.035..0.075).contains(&roll) {
        Some(BlockId::WildGarlic)
    } else if patch < -0.22 && (0.075..0.13).contains(&roll) {
        Some(BlockId::Violet)
    } else if patch < -0.12 && (0.13..0.34).contains(&roll) {
        Some(BlockId::WoodAnemone)
    } else if patch > 0.24 && roll < 0.055 {
        Some(BlockId::Buttercup)
    } else if patch > 0.35 && (0.055..0.10).contains(&roll) {
        Some(BlockId::Foxglove)
    } else if patch > 0.20 && (0.10..0.40).contains(&roll) {
        Some(BlockId::Bluebell)
    } else if patch > -0.15 && patch < 0.10 && (0.075..0.13).contains(&roll) {
        Some(BlockId::LilyOfTheValley)
    } else if patch > -0.05 && patch < 0.22 && (0.13..0.23).contains(&roll) {
        Some(BlockId::Primrose)
    } else {
        None
    }
}

fn meadow_flower(patch: f32, roll: f32) -> Option<BlockId> {
    if patch > 0.25 && roll < 0.10 {
        Some(BlockId::Daisy)
    } else if patch < -0.22 && roll < 0.045 {
        Some(BlockId::Poppy)
    } else if patch > -0.08 && patch < 0.28 && roll < 0.025 {
        Some(BlockId::Lavender)
    } else {
        None
    }
}


#[cfg(test)]
mod flower_tests {
    use super::{forest_flower, meadow_flower};
    use crate::world::BlockId;

    #[test]
    fn woodland_species_are_reachable_in_their_intended_microhabitats() {
        assert_eq!(forest_flower(-0.5, 0.02), Some(BlockId::Snowdrop));
        assert_eq!(forest_flower(-0.4, 0.05), Some(BlockId::WildGarlic));
        assert_eq!(forest_flower(-0.25, 0.09), Some(BlockId::Violet));
        assert_eq!(forest_flower(-0.2, 0.20), Some(BlockId::WoodAnemone));
        assert_eq!(forest_flower(0.3, 0.03), Some(BlockId::Buttercup));
        assert_eq!(forest_flower(0.4, 0.07), Some(BlockId::Foxglove));
        assert_eq!(forest_flower(0.3, 0.20), Some(BlockId::Bluebell));
        assert_eq!(forest_flower(0.0, 0.10), Some(BlockId::LilyOfTheValley));
        assert_eq!(forest_flower(0.0, 0.16), Some(BlockId::Primrose));
    }

    #[test]
    fn meadow_species_remain_separate_from_woodland_species() {
        assert_eq!(meadow_flower(0.4, 0.05), Some(BlockId::Daisy));
        assert_eq!(meadow_flower(-0.4, 0.02), Some(BlockId::Poppy));
        assert_eq!(meadow_flower(0.0, 0.02), Some(BlockId::Lavender));
    }
}
