use bevy::{
    asset::RenderAssetUsages,
    mesh::Indices,
    prelude::{IVec3, Mesh},
    render::render_resource::PrimitiveTopology,
};

use super::{
    block::BlockId,
    chunk::{ChunkCoord, CHUNK_HEIGHT, CHUNK_SIZE},
    noise,
    VoxelWorld,
};

const DIMS: [i32; 3] = [CHUNK_SIZE, CHUNK_HEIGHT, CHUNK_SIZE];

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct MeshBuildStats {
    pub(super) quads: u64,
    pub(super) vertices: u64,
    pub(super) indices: u64,
}

pub(super) struct MeshBuild {
    pub(super) mesh: Mesh,
    pub(super) stats: MeshBuildStats,
}

/// Greedy meshing merges adjacent coplanar faces with the same block material
/// into one quad. The world is queried across chunk borders, so shared faces
/// are culled consistently even when a neighbor is edited.
pub(super) fn build_chunk_mesh(world: &VoxelWorld, coord: ChunkCoord) -> MeshBuild {
    let mut builder = MeshBuilder::default();
    let Some(chunk) = world.chunks.get(&coord) else {
        return builder.finish();
    };

    for axis in 0..3 {
        let u_axis = (axis + 1) % 3;
        let v_axis = (axis + 2) % 3;
        let u_size = DIMS[u_axis] as usize;
        let v_size = DIMS[v_axis] as usize;

        for sign in [-1_i32, 1_i32] {
            let mut mask = vec![None; u_size * v_size];

            for layer in 0..DIMS[axis] {
                mask.fill(None);

                for v in 0..DIMS[v_axis] {
                    for u in 0..DIMS[u_axis] {
                        let mut local = [0_i32; 3];
                        local[axis] = layer;
                        local[u_axis] = u;
                        local[v_axis] = v;

                        let block = chunk.get(local[0], local[1], local[2]);
                        if !block.is_solid() {
                            continue;
                        }

                        let mut neighbor_local = local;
                        neighbor_local[axis] += sign;
                        let neighbor = neighbor_block(world, chunk, coord, neighbor_local);
                        if neighbor.is_solid() || neighbor.is_water() {
                            continue;
                        }

                        mask[v as usize * u_size + u as usize] = Some(block);
                    }
                }

                merge_face_mask(
                    &mut builder,
                    &mut mask,
                    coord,
                    axis,
                    sign,
                    layer,
                    u_axis,
                    v_axis,
                    u_size,
                    v_size,
                );
            }
        }
    }

    // Flowers are non-colliding crossed billboards, not cube geometry. They
    // are batched into the same chunk mesh and therefore do not create one
    // render entity per plant.
    append_flowers(&mut builder, chunk);
    builder.finish()
}

/// Water has its own translucent material. Only exposed surfaces are emitted,
/// and adjacent water cells share no internal faces.
pub(super) fn build_water_mesh(world: &VoxelWorld, coord: ChunkCoord) -> MeshBuild {
    let mut builder = MeshBuilder::default();
    let Some(chunk) = world.chunks.get(&coord) else {
        return builder.finish();
    };

    // Greedily merge exposed horizontal water surfaces. Oceans commonly cover
    // most of a chunk at one height, so this turns hundreds of tiny quads into
    // a handful of large surfaces.
    let mut top_mask = vec![false; (CHUNK_SIZE * CHUNK_SIZE) as usize];
    for y in 0..CHUNK_HEIGHT {
        top_mask.fill(false);
        for z in 0..CHUNK_SIZE {
            for x in 0..CHUNK_SIZE {
                if chunk.get(x, y, z).is_water() {
                    let above = neighbor_block(world, chunk, coord, [x, y + 1, z]);
                    if !above.is_water() && !above.is_solid() {
                        top_mask[(z * CHUNK_SIZE + x) as usize] = true;
                    }
                }
            }
        }
        merge_water_top_mask(&mut builder, &mut top_mask, y);
    }

    // Merge exposed vertical banks as well. A mask is built for each
    // horizontal plane and direction, so a long flat riverbank becomes a
    // small number of quads instead of one quad per water voxel.
    for axis in [0_usize, 2_usize] {
        let u_axis = if axis == 0 { 2 } else { 0 };
        let u_size = CHUNK_SIZE as usize;
        let v_size = CHUNK_HEIGHT as usize;

        for sign in [-1_i32, 1_i32] {
            let mut side_mask = vec![false; u_size * v_size];

            // Rebuild one compact mask per plane. This keeps faces belonging to
            // different world-space planes from being merged into one polygon.
            for plane in 0..CHUNK_SIZE {
                side_mask.fill(false);
                for y in 0..CHUNK_HEIGHT {
                    for u in 0..CHUNK_SIZE {
                        let mut local = [0_i32; 3];
                        local[axis] = plane;
                        local[u_axis] = u;
                        local[1] = y;

                        if !chunk.get(local[0], local[1], local[2]).is_water() {
                            continue;
                        }

                        let mut neighbor_local = local;
                        neighbor_local[axis] += sign;
                        let neighbor = neighbor_block(world, chunk, coord, neighbor_local);
                        if !neighbor.is_water() && !neighbor.is_solid() {
                            side_mask[y as usize * u_size + u as usize] = true;
                        }
                    }
                }

                let mut base = [0.0_f32; 3];
                base[axis] = if sign > 0 {
                    (plane + 1) as f32
                } else {
                    plane as f32
                };
                merge_water_side_mask(
                    &mut builder,
                    &mut side_mask,
                    base,
                    axis,
                    sign,
                    u_axis,
                    1,
                    u_size,
                    v_size,
                );
            }
        }
    }

    builder.finish()
}

fn neighbor_block(
    world: &VoxelWorld,
    chunk: &super::chunk::ChunkData,
    coord: ChunkCoord,
    local: [i32; 3],
) -> BlockId {
    if (0..CHUNK_SIZE).contains(&local[0])
        && (0..CHUNK_HEIGHT).contains(&local[1])
        && (0..CHUNK_SIZE).contains(&local[2])
    {
        return chunk.get(local[0], local[1], local[2]);
    }

    world.get_block(IVec3::new(
        coord.x * CHUNK_SIZE + local[0],
        local[1],
        coord.z * CHUNK_SIZE + local[2],
    ))
}

fn merge_water_side_mask(
    builder: &mut MeshBuilder,
    mask: &mut [bool],
    plane_base: [f32; 3],
    normal_axis: usize,
    sign: i32,
    u_axis: usize,
    v_axis: usize,
    u_size: usize,
    v_size: usize,
) {
    for v in 0..v_size {
        let mut u = 0;
        while u < u_size {
            let index = v * u_size + u;
            if !mask[index] {
                u += 1;
                continue;
            }

            let mut width = 1;
            while u + width < u_size && mask[index + width] {
                width += 1;
            }

            let mut height = 1;
            'height: while v + height < v_size {
                for offset in 0..width {
                    if !mask[(v + height) * u_size + u + offset] {
                        break 'height;
                    }
                }
                height += 1;
            }

            for row in 0..height {
                for column in 0..width {
                    mask[(v + row) * u_size + u + column] = false;
                }
            }

            let mut base = plane_base;
            base[u_axis] += u as f32;
            base[v_axis] += v as f32;

            let mut along_u = [0.0_f32; 3];
            let mut along_v = [0.0_f32; 3];
            along_u[u_axis] = width as f32;
            along_v[v_axis] = height as f32;

            let p0 = base;
            let p1 = add_vec(base, along_u);
            let p2 = add_vec(p1, along_v);
            let p3 = add_vec(base, along_v);

            // X-facing masks use Z × Y, while Z-facing masks use X × Y.
            // Reverse the vertex order when that cross product opposes normal.
            let winding_matches = if normal_axis == 0 {
                sign < 0
            } else {
                sign > 0
            };
            let positions = if winding_matches {
                [p0, p1, p2, p3]
            } else {
                [p0, p3, p2, p1]
            };

            let mut normal = [0.0_f32; 3];
            normal[normal_axis] = sign as f32;
            builder.quad(positions, normal, [0.78, 0.91, 1.0, 0.78], false);

            u += width;
        }
    }
}

fn merge_water_top_mask(builder: &mut MeshBuilder, mask: &mut [bool], y: i32) {
    let size = CHUNK_SIZE as usize;
    for z in 0..size {
        let mut x = 0;
        while x < size {
            let index = z * size + x;
            if !mask[index] {
                x += 1;
                continue;
            }

            let mut width = 1;
            while x + width < size && mask[index + width] {
                width += 1;
            }

            let mut depth = 1;
            'depth: while z + depth < size {
                for offset in 0..width {
                    if !mask[(z + depth) * size + x + offset] {
                        break 'depth;
                    }
                }
                depth += 1;
            }

            for row in 0..depth {
                for column in 0..width {
                    mask[(z + row) * size + x + column] = false;
                }
            }

            let x0 = x as f32;
            let z0 = z as f32;
            let x1 = (x + width) as f32;
            let z1 = (z + depth) as f32;
            let top = y as f32 + 1.0;
            builder.quad(
                [
                    [x0, top, z0],
                    [x0, top, z1],
                    [x1, top, z1],
                    [x1, top, z0],
                ],
                [0.0, 1.0, 0.0],
                [0.78, 0.91, 1.0, 0.78],
                false,
            );

            x += width;
        }
    }
}

fn merge_face_mask(
    builder: &mut MeshBuilder,
    mask: &mut [Option<BlockId>],
    coord: ChunkCoord,
    axis: usize,
    sign: i32,
    layer: i32,
    u_axis: usize,
    v_axis: usize,
    u_size: usize,
    v_size: usize,
) {
    for v in 0..v_size {
        let mut u = 0;
        while u < u_size {
            let index = v * u_size + u;
            let Some(block) = mask[index] else {
                u += 1;
                continue;
            };

            let mut width = 1;
            while u + width < u_size && mask[index + width] == Some(block) {
                width += 1;
            }

            let mut height = 1;
            'height: while v + height < v_size {
                for offset in 0..width {
                    if mask[(v + height) * u_size + u + offset] != Some(block) {
                        break 'height;
                    }
                }
                height += 1;
            }

            for row in 0..height {
                for column in 0..width {
                    mask[(v + row) * u_size + u + column] = None;
                }
            }

            let mut base = [0.0_f32; 3];
            base[axis] = if sign > 0 {
                (layer + 1) as f32
            } else {
                layer as f32
            };
            base[u_axis] = u as f32;
            base[v_axis] = v as f32;

            let mut along_u = [0.0_f32; 3];
            let mut along_v = [0.0_f32; 3];
            along_u[u_axis] = width as f32;
            along_v[v_axis] = height as f32;

            let p0 = base;
            let p1 = add_vec(base, along_u);
            let p2 = add_vec(p1, along_v);
            let p3 = add_vec(base, along_v);
            let positions = if sign > 0 {
                [p0, p1, p2, p3]
            } else {
                [p0, p3, p2, p1]
            };

            let world_x = coord.x * CHUNK_SIZE + base[0] as i32;
            let world_z = coord.z * CHUNK_SIZE + base[2] as i32;
            let variation = 0.96
                + noise::hash01(world_x, world_z, layer as u32 ^ block as u32) * 0.08;
            let mut color = block.base_color();
            let shade = face_shade(axis, sign);
            color[0] *= variation * shade;
            color[1] *= variation * shade;
            color[2] *= variation * shade;

            let mut normal = [0.0_f32; 3];
            normal[axis] = sign as f32;
            builder.quad(
                positions,
                normal,
                [color[0], color[1], color[2], 1.0],
                false,
            );

            u += width;
        }
    }
}

fn append_flowers(builder: &mut MeshBuilder, chunk: &super::chunk::ChunkData) {
    for y in 0..CHUNK_HEIGHT {
        for z in 0..CHUNK_SIZE {
            for x in 0..CHUNK_SIZE {
                let block = chunk.get(x, y, z);
                if !block.is_flower() {
                    continue;
                }

                let height = block.flower_height();
                let center_x = x as f32 + 0.5;
                let center_z = z as f32 + 0.5;
                let stem_top = y as f32 + height * 0.66;
                let flower_top = y as f32 + height;

                let stem_color = [0.16, 0.34, 0.12, 1.0];
                let stem_width = 0.035;
                let stem_a = [
                    [center_x - stem_width, y as f32, center_z],
                    [center_x - stem_width, stem_top, center_z],
                    [center_x + stem_width, stem_top, center_z],
                    [center_x + stem_width, y as f32, center_z],
                ];
                builder.quad(stem_a, [0.0, 0.0, 1.0], stem_color, true);

                let bloom = block.base_color();
                let bloom_color = [bloom[0], bloom[1], bloom[2], 1.0];
                let lower = stem_top - 0.035;
                let petals = [
                    [
                        [x as f32 + 0.17, lower, z as f32 + 0.17],
                        [x as f32 + 0.17, flower_top, z as f32 + 0.17],
                        [x as f32 + 0.83, flower_top, z as f32 + 0.83],
                        [x as f32 + 0.83, lower, z as f32 + 0.83],
                    ],
                    [
                        [x as f32 + 0.83, lower, z as f32 + 0.17],
                        [x as f32 + 0.83, flower_top, z as f32 + 0.17],
                        [x as f32 + 0.17, flower_top, z as f32 + 0.83],
                        [x as f32 + 0.17, lower, z as f32 + 0.83],
                    ],
                ];

                for petal_plane in petals {
                    builder.quad(petal_plane, [0.0, 0.0, 1.0], bloom_color, true);
                }
            }
        }
    }
}

#[inline]
fn add_vec(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline]
fn face_shade(axis: usize, sign: i32) -> f32 {
    match (axis, sign) {
        (1, 1) => 1.0,
        (1, -1) => 0.56,
        (0, 1) => 0.80,
        (0, -1) => 0.74,
        (2, 1) => 0.84,
        _ => 0.76,
    }
}

#[derive(Default)]
struct MeshBuilder {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
    quad_count: u64,
}

impl MeshBuilder {
    fn quad(
        &mut self,
        positions: [[f32; 3]; 4],
        normal: [f32; 3],
        color: [f32; 4],
        double_sided: bool,
    ) {
        let first = self.positions.len() as u32;
        self.quad_count = self.quad_count.saturating_add(1);
        self.positions.extend_from_slice(&positions);
        self.normals.extend([normal; 4]);
        self.colors.extend([color; 4]);

        self.indices.extend_from_slice(&[
            first,
            first + 1,
            first + 2,
            first,
            first + 2,
            first + 3,
        ]);

        if double_sided {
            self.indices.extend_from_slice(&[
                first + 2,
                first + 1,
                first,
                first + 3,
                first + 2,
                first,
            ]);
        }
    }

    fn finish(self) -> MeshBuild {
        let stats = MeshBuildStats {
            quads: self.quad_count,
            vertices: self.positions.len() as u64,
            indices: self.indices.len() as u64,
        };
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.colors);
        mesh.insert_indices(Indices::U32(self.indices));
        MeshBuild { mesh, stats }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        build_chunk_mesh, build_water_mesh, merge_face_mask, merge_water_side_mask,
        merge_water_top_mask, neighbor_block, MeshBuilder,
    };
    use crate::world::{
        block::BlockId,
        chunk::{ChunkCoord, ChunkData},
        VoxelWorld,
    };


    #[test]
    fn neighbor_sampling_uses_chunk_data_and_crosses_borders() {
        let mut world = VoxelWorld::default();
        let coord = ChunkCoord { x: 0, z: 0 };
        let mut current = ChunkData::new();
        current.set(15, 4, 7, BlockId::Grass);
        let mut east = ChunkData::new();
        east.set(0, 4, 7, BlockId::Stone);
        world.chunks.insert(coord, current);
        world.chunks.insert(ChunkCoord { x: 1, z: 0 }, east);

        let chunk = world.chunks.get(&coord).unwrap();
        assert_eq!(neighbor_block(&world, chunk, coord, [15, 4, 7]), BlockId::Grass);
        assert_eq!(neighbor_block(&world, chunk, coord, [16, 4, 7]), BlockId::Stone);
    }

    #[test]
    fn builder_emits_two_triangles_for_a_quad() {
        let mut builder = MeshBuilder::default();
        builder.quad(
            [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]],
            [0.0, 0.0, 1.0],
            [1.0, 1.0, 1.0, 1.0],
            false,
        );
        assert_eq!(builder.positions.len(), 4);
        assert_eq!(builder.indices.len(), 6);
    }


    #[test]
    fn greedy_meshing_merges_a_coplanar_two_by_two_block_face() {
        let mut builder = MeshBuilder::default();
        let mut mask = vec![Some(BlockId::Grass); 4];
        merge_face_mask(
            &mut builder,
            &mut mask,
            ChunkCoord { x: 0, z: 0 },
            1,
            1,
            0,
            0,
            2,
            2,
            2,
        );
        assert_eq!(builder.positions.len(), 4);
        assert_eq!(builder.indices.len(), 6);
    }

    #[test]
    fn a_flat_water_bank_merges_into_one_quad_with_outward_normal() {
        let mut builder = MeshBuilder::default();
        let mut mask = vec![true; 2 * 2];

        merge_water_side_mask(
            &mut builder,
            &mut mask,
            [1.0, 0.0, 0.0],
            0,
            1,
            2,
            1,
            2,
            2,
        );

        assert_eq!(builder.positions.len(), 4);
        assert_eq!(builder.indices.len(), 6);
        assert!(builder.normals.iter().all(|normal| *normal == [1.0, 0.0, 0.0]));
        assert!(mask.iter().all(|visible| !visible));
    }

    #[test]
    fn water_bank_winding_matches_all_horizontal_face_normals() {
        let cases = [
            (0, -1, 2, [0.0, 0.0, 0.0], [ -1.0, 0.0, 0.0]),
            (0, 1, 2, [1.0, 0.0, 0.0], [1.0, 0.0, 0.0]),
            (2, -1, 0, [0.0, 0.0, 0.0], [0.0, 0.0, -1.0]),
            (2, 1, 0, [0.0, 0.0, 1.0], [0.0, 0.0, 1.0]),
        ];

        for (normal_axis, sign, u_axis, base, expected_normal) in cases {
            let mut builder = MeshBuilder::default();
            let mut mask = vec![true; 4];

            merge_water_side_mask(
                &mut builder,
                &mut mask,
                base,
                normal_axis,
                sign,
                u_axis,
                1,
                2,
                2,
            );

            let a = builder.positions[1];
            let b = builder.positions[0];
            let c = builder.positions[2];
            let ab = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
            let bc = [c[0] - b[0], c[1] - b[1], c[2] - b[2]];
            let cross = [
                ab[1] * bc[2] - ab[2] * bc[1],
                ab[2] * bc[0] - ab[0] * bc[2],
                ab[0] * bc[1] - ab[1] * bc[0],
            ];
            let dot = cross[0] * expected_normal[0]
                + cross[1] * expected_normal[1]
                + cross[2] * expected_normal[2];

            assert!(dot > 0.0, "water face winding opposes its outward normal");
            assert!(builder.normals.iter().all(|normal| *normal == expected_normal));
        }
    }

    #[test]
    fn a_full_water_surface_merges_into_one_quad() {
        let mut builder = MeshBuilder::default();
        let mut mask = vec![true; 16 * 16];
        merge_water_top_mask(&mut builder, &mut mask, 24);
        assert_eq!(builder.positions.len(), 4);
        assert_eq!(builder.indices.len(), 6);
        assert!(mask.iter().all(|visible| !visible));
    }

    #[test]
    fn isolated_solid_block_reports_six_visible_quads() {
        let mut world = VoxelWorld::default();
        let coord = ChunkCoord { x: 0, z: 0 };
        let mut chunk = ChunkData::new();
        chunk.set(4, 12, 4, BlockId::Stone);
        world.chunks.insert(coord, chunk);

        let built = build_chunk_mesh(&world, coord);
        assert_eq!(built.stats.quads, 6);
        assert_eq!(built.stats.vertices, 24);
        assert_eq!(built.stats.indices, 36);
    }

    #[test]
    fn isolated_water_voxel_reports_one_top_and_four_bank_quads() {
        let mut world = VoxelWorld::default();
        let coord = ChunkCoord { x: 0, z: 0 };
        let mut chunk = ChunkData::new();
        chunk.set(4, 12, 4, BlockId::Water);
        world.chunks.insert(coord, chunk);

        let built = build_water_mesh(&world, coord);
        assert_eq!(built.stats.quads, 5);
        assert_eq!(built.stats.vertices, 20);
        assert_eq!(built.stats.indices, 30);
    }

    #[test]
    fn flower_quad_is_double_sided() {
        let mut builder = MeshBuilder::default();
        builder.quad(
            [[0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 1.0, 1.0], [1.0, 0.0, 1.0]],
            [0.0, 0.0, 1.0],
            [1.0, 1.0, 1.0, 1.0],
            true,
        );
        assert_eq!(builder.indices.len(), 12);
    }
}
