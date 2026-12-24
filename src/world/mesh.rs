use bevy::{
    asset::RenderAssetUsages,
    mesh::Indices,
    prelude::{IVec3, Mesh},
    render::render_resource::PrimitiveTopology,
};

use super::{
    chunk::{ChunkCoord, CHUNK_SIZE},
    VoxelWorld,
};

const FACES: [([i32; 3], [[f32; 3]; 4], [f32; 3], f32); 6] = [
    (
        [0, 1, 0],
        [[0.0, 1.0, 0.0], [0.0, 1.0, 1.0], [1.0, 1.0, 1.0], [1.0, 1.0, 0.0]],
        [0.0, 1.0, 0.0],
        1.0,
    ),
    (
        [0, -1, 0],
        [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0], [0.0, 0.0, 1.0]],
        [0.0, -1.0, 0.0],
        0.55,
    ),
    (
        [1, 0, 0],
        [[1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [1.0, 1.0, 1.0], [1.0, 0.0, 1.0]],
        [1.0, 0.0, 0.0],
        0.78,
    ),
    (
        [-1, 0, 0],
        [[0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 1.0], [0.0, 1.0, 0.0]],
        [-1.0, 0.0, 0.0],
        0.72,
    ),
    (
        [0, 0, 1],
        [[0.0, 0.0, 1.0], [1.0, 0.0, 1.0], [1.0, 1.0, 1.0], [0.0, 1.0, 1.0]],
        [0.0, 0.0, 1.0],
        0.82,
    ),
    (
        [0, 0, -1],
        [[0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 1.0, 0.0], [1.0, 0.0, 0.0]],
        [0.0, 0.0, -1.0],
        0.74,
    ),
];

/// Creates one mesh per chunk and omits every face touching another solid
/// voxel. This is the baseline chunk mesher; greedy face merging can replace
/// it without changing world storage or gameplay code.
pub fn build_chunk_mesh(world: &VoxelWorld, coord: ChunkCoord) -> Mesh {
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut colors: Vec<[f32; 4]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    for y in 0..super::chunk::CHUNK_HEIGHT {
        for z in 0..CHUNK_SIZE {
            for x in 0..CHUNK_SIZE {
                let world_x = coord.x * CHUNK_SIZE + x;
                let world_z = coord.z * CHUNK_SIZE + z;
                let block = world.get_block(IVec3::new(world_x, y, world_z));

                if !block.is_solid() {
                    continue;
                }

                for (neighbor, corners, normal, shade) in FACES {
                    let neighbor_position = IVec3::new(
                        world_x + neighbor[0],
                        y + neighbor[1],
                        world_z + neighbor[2],
                    );

                    if world.get_block(neighbor_position).is_solid() {
                        continue;
                    }

                    let first_vertex = positions.len() as u32;
                    let base = block.base_color();
                    let variation = 0.96
                        + super::generation::hash01(world_x, world_z, y as u32) * 0.08;

                    for corner in corners {
                        positions.push([
                            x as f32 + corner[0],
                            y as f32 + corner[1],
                            z as f32 + corner[2],
                        ]);
                        normals.push(normal);
                        colors.push([
                            base[0] * shade * variation,
                            base[1] * shade * variation,
                            base[2] * shade * variation,
                            1.0,
                        ]);
                    }

                    indices.extend_from_slice(&[
                        first_vertex,
                        first_vertex + 1,
                        first_vertex + 2,
                        first_vertex,
                        first_vertex + 2,
                        first_vertex + 3,
                    ]);
                }
            }
        }
    }

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}
