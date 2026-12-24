# Arkadea — Production Vision

## Product identity

Arkadea is an original first-person voxel sandbox about exploring and reshaping a discoverable world. The world begins with recognizable geography and real-world biome families. Fantasy geography is a later, separate layer—not a substitute for a convincing natural baseline.

## Design pillars

### 1. Creative freedom
Block placement, removal, selection, and later building tools should feel immediate and predictable.

### 2. Geography before spectacle
Continents, coastlines, mountain ranges, drainage, lakes, rivers, forests, and meadows must connect into one readable landscape. A random collection of hills and blue stripes is not a world generator.

### 3. Natural variation
Forests should vary by species, canopy silhouette, density, understory, and light gaps. Flowers should form patches associated with appropriate habitats rather than a uniform scatter.

### 4. A dependable world
World data must not depend on render meshes. Generation must be deterministic for a seed. Saving and version migration will be treated as core systems.

## Technical direction

- **Language:** Rust.
- **Engine:** Bevy 0.20.1, pinned until a deliberate upgrade is tested.
- **Voxel storage:** chunked block data, separate from render geometry.
- **Geography:** deterministic continentalness, erosion detail, uplift, temperature, and moisture fields.
- **Hydrology:** Priority-Flood depression analysis, downstream routing, flow accumulation, river carving, ocean filling, and seeded inland basins.
- **Biomes:** climate- and altitude-based real-world families in the current phase.
- **Vegetation:** biome-filtered trees and habitat-specific flower patches.
- **Rendering:** greedy chunk meshing, separate water geometry, and batched plant billboards.
- **Scheduling:** background world generation and chunk meshing through Bevy's asynchronous compute pool.
- **Persistence:** versioned world data, metadata, autosaves, and recovery.
- **Fantasy layer:** deferred until natural landforms and biome transitions are validated.

## Current prototype

The current build has a bounded 9 × 9 chunk region. The terrain field is larger than the loaded area so the initial region can sample coherent coastlines and watersheds. Chunks are 16 × 16 × 96 voxels.

The generation pipeline produces oceans, river corridors, inland lake basins, beaches, meadows, temperate forests, mountains, alpine meadows, and tundra. Forest vegetation includes oak, birch, and pine silhouettes with real-world woodland flower families.

The current hydrology is a procedural approximation, not a scientific climate or watershed simulator. It has no rainfall simulation, seasonal snowmelt, sediment transport, river delta deposition, or full hydraulic erosion yet. The lake basins are deterministic glacial/tectonic-style bowls layered over the elevation field. These limitations must remain visible in production notes.

## Production sequence

1. Make the current code compile and pass tests on supported desktop targets.
2. Add unit and integration tests for face merging, chunk borders, water surfaces, and deterministic biome maps.
3. Profile world generation, mesh construction, GPU submission, frame time, and memory.
4. Add frustum culling, render-distance control, and level-of-detail terrain.
5. Improve watershed outlets, coastal erosion, river meanders, lake outlets, soil profiles, and forest ecology.
6. Build chunk streaming, then inventory, crafting, construction tools, and world persistence.
7. Add caves and further real-world biomes.
8. Add fantasy geography—floating islands, impossible cliffs, and other anomalies—as a separate optional generation pass.

## Scope discipline

A feature should ship only when it strengthens exploration, creation, or world reliability and can be added without coupling voxel storage to rendering and input.
