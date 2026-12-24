use std::collections::{HashMap, HashSet};

use bevy::prelude::{IVec3, Resource};

use super::block::BlockId;

pub const CHUNK_SIZE: i32 = 16;
pub const CHUNK_HEIGHT: i32 = 96;
const CHUNK_VOLUME: usize =
    (CHUNK_SIZE as usize) * (CHUNK_SIZE as usize) * (CHUNK_HEIGHT as usize);

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ChunkCoord {
    pub x: i32,
    pub z: i32,
}

#[derive(Clone)]
pub struct ChunkData {
    voxels: Vec<BlockId>,
}

impl ChunkData {
    pub fn new() -> Self {
        Self {
            voxels: vec![BlockId::Air; CHUNK_VOLUME],
        }
    }

    #[inline]
    fn index(x: i32, y: i32, z: i32) -> usize {
        ((y * CHUNK_SIZE + z) * CHUNK_SIZE + x) as usize
    }

    #[inline]
    pub fn get(&self, x: i32, y: i32, z: i32) -> BlockId {
        if !(0..CHUNK_SIZE).contains(&x)
            || !(0..CHUNK_HEIGHT).contains(&y)
            || !(0..CHUNK_SIZE).contains(&z)
        {
            return BlockId::Air;
        }

        self.voxels[Self::index(x, y, z)]
    }

    #[inline]
    pub fn set(&mut self, x: i32, y: i32, z: i32, block: BlockId) {
        if (0..CHUNK_SIZE).contains(&x)
            && (0..CHUNK_HEIGHT).contains(&y)
            && (0..CHUNK_SIZE).contains(&z)
        {
            let index = Self::index(x, y, z);
            self.voxels[index] = block;
        }
    }
}

#[derive(Resource, Clone)]
pub struct VoxelWorld {
    pub(crate) chunks: HashMap<ChunkCoord, ChunkData>,
    pub(crate) dirty_chunks: HashSet<ChunkCoord>,
    pub seed: u32,
}

impl Default for VoxelWorld {
    fn default() -> Self {
        Self {
            chunks: HashMap::new(),
            dirty_chunks: HashSet::new(),
            seed: 0xA17A_DEA1,
        }
    }
}

impl VoxelWorld {
    #[inline]
    pub fn get_block(&self, position: IVec3) -> BlockId {
        if !(0..CHUNK_HEIGHT).contains(&position.y) {
            return BlockId::Air;
        }

        let coord = ChunkCoord {
            x: position.x.div_euclid(CHUNK_SIZE),
            z: position.z.div_euclid(CHUNK_SIZE),
        };
        let Some(chunk) = self.chunks.get(&coord) else {
            return BlockId::Air;
        };

        chunk.get(
            position.x.rem_euclid(CHUNK_SIZE),
            position.y,
            position.z.rem_euclid(CHUNK_SIZE),
        )
    }

    pub fn set_block(&mut self, position: IVec3, block: BlockId) -> bool {
        if !(0..CHUNK_HEIGHT).contains(&position.y) {
            return false;
        }

        let local_x = position.x.rem_euclid(CHUNK_SIZE);
        let local_z = position.z.rem_euclid(CHUNK_SIZE);
        let coord = ChunkCoord {
            x: position.x.div_euclid(CHUNK_SIZE),
            z: position.z.div_euclid(CHUNK_SIZE),
        };

        let Some(chunk) = self.chunks.get_mut(&coord) else {
            return false;
        };

        if chunk.get(local_x, position.y, local_z) == block {
            return false;
        }

        chunk.set(local_x, position.y, local_z, block);
        self.dirty_chunks.insert(coord);

        if local_x == 0 {
            self.dirty_chunks.insert(ChunkCoord {
                x: coord.x - 1,
                z: coord.z,
            });
        } else if local_x == CHUNK_SIZE - 1 {
            self.dirty_chunks.insert(ChunkCoord {
                x: coord.x + 1,
                z: coord.z,
            });
        }

        if local_z == 0 {
            self.dirty_chunks.insert(ChunkCoord {
                x: coord.x,
                z: coord.z - 1,
            });
        } else if local_z == CHUNK_SIZE - 1 {
            self.dirty_chunks.insert(ChunkCoord {
                x: coord.x,
                z: coord.z + 1,
            });
        }

        true
    }

    /// Copies only the chunk data needed to build the requested meshes:
    /// each target chunk plus its four horizontal neighbors for border-face
    /// visibility. This keeps dirty-remesh snapshots proportional to the
    /// edited area rather than the size of the entire world.
    pub(crate) fn mesh_snapshot(&self, targets: &[ChunkCoord]) -> Self {
        let mut required = HashSet::with_capacity(targets.len().saturating_mul(5));
        for &coord in targets {
            required.insert(coord);
            required.insert(ChunkCoord { x: coord.x - 1, z: coord.z });
            required.insert(ChunkCoord { x: coord.x + 1, z: coord.z });
            required.insert(ChunkCoord { x: coord.x, z: coord.z - 1 });
            required.insert(ChunkCoord { x: coord.x, z: coord.z + 1 });
        }

        let chunks = required
            .into_iter()
            .filter_map(|coord| self.chunks.get(&coord).cloned().map(|chunk| (coord, chunk)))
            .collect();

        Self {
            chunks,
            dirty_chunks: HashSet::new(),
            seed: self.seed,
        }
    }

    pub fn highest_solid_y(&self, x: i32, z: i32) -> Option<i32> {
        (0..CHUNK_HEIGHT)
            .rev()
            .find(|&y| self.get_block(IVec3::new(x, y, z)).is_solid())
    }

    /// Returns the highest terrain/tree support block while ignoring water,
    /// ground flowers, and leaf canopies.
    pub fn highest_ground_y(&self, x: i32, z: i32) -> Option<i32> {
        (0..CHUNK_HEIGHT).rev().find(|&y| {
            let block = self.get_block(IVec3::new(x, y, z));
            block.is_solid()
                && !matches!(
                    block,
                    BlockId::Leaves | BlockId::BirchLeaves | BlockId::PineLeaves
                )
        })
    }
}

#[cfg(test)]
mod tests {
    use bevy::prelude::IVec3;

    use super::{ChunkCoord, ChunkData, VoxelWorld};
    use crate::world::BlockId;

    #[test]
    fn negative_world_coordinates_use_euclidean_chunk_mapping() {
        let mut world = VoxelWorld::default();
        world.chunks.insert(
            ChunkCoord { x: -1, z: -1 },
            ChunkData::new(),
        );

        let position = IVec3::new(-1, 3, -1);
        assert!(world.set_block(position, BlockId::Stone));
        assert_eq!(world.get_block(position), BlockId::Stone);
        assert_eq!(world.get_block(IVec3::new(0, 3, -1)), BlockId::Air);
    }

    #[test]
    fn flowers_and_water_do_not_block_player_movement() {
        assert!(!BlockId::Bluebell.is_solid());
        assert!(!BlockId::Water.is_solid());
        assert!(BlockId::BirchWood.is_solid());
    }

    #[test]
    fn mesh_snapshot_contains_target_and_cardinal_neighbors_only() {
        let mut world = VoxelWorld::default();
        for x in -2..=2 {
            for z in -2..=2 {
                world.chunks.insert(ChunkCoord { x, z }, ChunkData::new());
            }
        }

        let snapshot = world.mesh_snapshot(&[ChunkCoord { x: 0, z: 0 }]);

        assert_eq!(snapshot.chunks.len(), 5);
        assert!(snapshot.chunks.contains_key(&ChunkCoord { x: 0, z: 0 }));
        assert!(snapshot.chunks.contains_key(&ChunkCoord { x: -1, z: 0 }));
        assert!(snapshot.chunks.contains_key(&ChunkCoord { x: 1, z: 0 }));
        assert!(snapshot.chunks.contains_key(&ChunkCoord { x: 0, z: -1 }));
        assert!(snapshot.chunks.contains_key(&ChunkCoord { x: 0, z: 1 }));
        assert!(!snapshot.chunks.contains_key(&ChunkCoord { x: 1, z: 1 }));
    }

    #[test]
    fn editing_a_chunk_edge_marks_the_neighbor_for_remeshing() {
        let mut world = VoxelWorld::default();
        world.chunks.insert(
            ChunkCoord { x: 0, z: 0 },
            ChunkData::new(),
        );
        world.chunks.insert(
            ChunkCoord { x: -1, z: 0 },
            ChunkData::new(),
        );

        assert!(world.set_block(IVec3::new(0, 5, 5), BlockId::Grass));
        assert!(world.dirty_chunks.contains(&ChunkCoord { x: 0, z: 0 }));
        assert!(world.dirty_chunks.contains(&ChunkCoord { x: -1, z: 0 }));
    }
}
