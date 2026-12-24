use bevy::prelude::IVec3;

use super::{
    block::BlockId,
    chunk::{ChunkCoord, ChunkData, CHUNK_HEIGHT, CHUNK_SIZE},
    VoxelWorld,
};

const WORLD_RADIUS: i32 = 2;

/// Generates a deterministic 5x5 chunk starting area and decorates it.
/// The world seed is stored with the world data and will later drive streaming
/// and save-game regeneration.
pub fn generate_world(world: &mut VoxelWorld) {
    for chunk_z in -WORLD_RADIUS..=WORLD_RADIUS {
        for chunk_x in -WORLD_RADIUS..=WORLD_RADIUS {
            let coord = ChunkCoord {
                x: chunk_x,
                z: chunk_z,
            };
            let mut chunk = ChunkData::new();

            for local_z in 0..CHUNK_SIZE {
                for local_x in 0..CHUNK_SIZE {
                    let world_x = chunk_x * CHUNK_SIZE + local_x;
                    let world_z = chunk_z * CHUNK_SIZE + local_z;
                    let height = terrain_height(world_x, world_z, world.seed)
                        .clamp(2, CHUNK_HEIGHT - 6);
                    let surface = if height <= 7 {
                        BlockId::Sand
                    } else {
                        BlockId::Grass
                    };

                    for y in 0..=height {
                        let block = if y == height {
                            surface
                        } else if y >= height - 3 {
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
                }
            }

            world.chunks.insert(coord, chunk);
        }
    }

    generate_trees(world);
}

fn generate_trees(world: &mut VoxelWorld) {
    let min = -WORLD_RADIUS * CHUNK_SIZE;
    let max = (WORLD_RADIUS + 1) * CHUNK_SIZE;

    for z in min..max {
        for x in min..max {
            if x.abs() < 6 && z.abs() < 6 {
                continue;
            }

            if hash01(x, z, world.seed ^ 0x71EE_5EED) < 0.996 {
                continue;
            }

            let Some(ground_y) = world.highest_solid_y(x, z) else {
                continue;
            };

            if world.get_block(IVec3::new(x, ground_y, z)) != BlockId::Grass {
                continue;
            }

            let trunk_height = 4 + (hash01(x, z, world.seed ^ 0xA11C_E123) * 2.0) as i32;
            for dy in 1..=trunk_height {
                world.set_block(IVec3::new(x, ground_y + dy, z), BlockId::Wood);
            }

            let crown_y = ground_y + trunk_height;
            for dy in 0..=3 {
                let radius = if dy == 3 { 1 } else { 2 };
                for dz in -radius..=radius {
                    for dx in -radius..=radius {
                        if dx.abs() + dz.abs() > radius + 1 {
                            continue;
                        }

                        let position = IVec3::new(x + dx, crown_y + dy, z + dz);
                        if world.get_block(position) == BlockId::Air {
                            world.set_block(position, BlockId::Leaves);
                        }
                    }
                }
            }
        }
    }

    world.dirty_chunks.clear();
}

fn terrain_height(x: i32, z: i32, seed: u32) -> i32 {
    let broad = value_noise(x as f32 * 0.025, z as f32 * 0.025, seed);
    let detail = value_noise(x as f32 * 0.085, z as f32 * 0.085, seed ^ 0x9E37_79B9);
    (14.0 + broad * 7.0 + detail * 2.2).round() as i32
}

fn value_noise(x: f32, z: f32, seed: u32) -> f32 {
    let x0 = x.floor() as i32;
    let z0 = z.floor() as i32;
    let tx = smoothstep(x - x.floor());
    let tz = smoothstep(z - z.floor());

    let a = hash_signed(x0, z0, seed);
    let b = hash_signed(x0 + 1, z0, seed);
    let c = hash_signed(x0, z0 + 1, seed);
    let d = hash_signed(x0 + 1, z0 + 1, seed);

    let top = lerp(a, b, tx);
    let bottom = lerp(c, d, tx);
    lerp(top, bottom, tz)
}

fn hash_signed(x: i32, z: i32, seed: u32) -> f32 {
    let mut value = (x as u32)
        .wrapping_mul(0x8DA6_B343)
        .wrapping_add((z as u32).wrapping_mul(0xD816_3841))
        .wrapping_add(seed);

    value = (value ^ (value >> 13)).wrapping_mul(0x85EB_CA6B);
    value ^= value >> 16;
    (value as f64 / u32::MAX as f64) as f32 * 2.0 - 1.0
}

pub(super) fn hash01(x: i32, z: i32, seed: u32) -> f32 {
    (hash_signed(x, z, seed) + 1.0) * 0.5
}

#[inline]
fn smoothstep(value: f32) -> f32 {
    value * value * (3.0 - 2.0 * value)
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[cfg(test)]
mod tests {
    use super::{terrain_height, value_noise};

    #[test]
    fn generation_is_deterministic() {
        let first = terrain_height(12, -7, 42);
        let second = terrain_height(12, -7, 42);
        assert_eq!(first, second);

        let first_noise = value_noise(1.25, -4.5, 99);
        let second_noise = value_noise(1.25, -4.5, 99);
        assert_eq!(first_noise, second_noise);
    }

    #[test]
    fn terrain_stays_inside_expected_vertical_range() {
        for z in -64..64 {
            for x in -64..64 {
                let height = terrain_height(x, z, 42);
                assert!((0..48).contains(&height));
            }
        }
    }
}
