# Arkadea world generation

## Design rule
The first world-generation layer represents real-world geographic systems. Fantasy geography is a separate future layer and must not contaminate the baseline climate, drainage, coast, or biome simulation.

## Current geographic pipeline
1. **Continental field:** seeded fractal noise creates broad landmasses. Low-frequency domain warping bends the field so continents and shelves do not look like repeated circular noise blobs.
2. **Relief:** a second erosion field adds regional variation, while a ridged uplift term creates mountain chains.
3. **Climate:** temperature combines a broad latitude gradient, seeded variation, and altitude cooling. Moisture is sampled independently.
4. **Drainage:** Priority-Flood fills enclosed depressions for drainage analysis, records a downstream parent for each cell, then flow accumulation estimates watershed size.
5. **Lakes and rivers:** inland basins are selected from topographic depressions; river channels follow the drainage network and widen with accumulated flow. Ocean water uses a common sea level.
6. **Biome classification:** water bodies take precedence; land biomes use temperature, moisture, elevation, and coastal proximity.
7. **Voxel realization:** chunk generation samples the shared geographic map. Chunk boundaries therefore do not alter the location of a river, coastline, or biome.
8. **Vegetation:** tree species and woodland/meadow flowers use independent deterministic fields. Flower patches are tied to broad noise zones, with rarer species as accents.

## Real-world biomes currently represented
- Ocean and coastal beach
- Temperate meadow
- Temperate deciduous/mixed forest
- Mountain and alpine meadow
- Tundra
- River and lake corridors

The current forest palette includes oak, birch, and pine silhouettes plus bluebells, wood anemones, primroses, wild garlic, foxgloves, lily-of-the-valley, violets, snowdrops, and buttercups. Meadow accents include daisies, poppies, and lavender.

## Rendering architecture
The renderer currently uses greedy meshing for coplanar faces of matching block type, crossed flower billboards batched into the chunk terrain mesh, a separate water mesh/material pass, background world generation, parallel chunk mesh construction from one immutable world snapshot, and a per-frame cap on completed mesh uploads.

The design borrows general performance principles visible in projects such as Sodium, C2ME, and Noisium, but the implementation in Arkadea is independently written for Bevy/Rust.

## Known limits and next work
The geographic field is currently a finite 256 × 256 sample domain and the playable region is a finite 9 × 9 chunk window. It is not an infinite-world solution yet. The drainage model is a useful stylized approximation, not a calibrated physical watershed solver. It does not yet simulate rainfall, infiltration, seasonal discharge, sediment transport, or full hydraulic/thermal erosion.

Next milestones: add terrain/river regression fixtures across multiple seeds; profile CPU/GPU time, memory and mesh sizes; add view-distance prioritization, frustum-aware chunk scheduling and LOD; move dirty-chunk rebuilds to worker tasks with generation/version checks; replace the finite geographic field with deterministic region/tile sampling that preserves cross-tile drainage continuity; add sediment-aware erosion and better river-mouth/delta/coastal shelf treatment; then add fantasy geography as a post-process layer.
