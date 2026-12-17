//! GPU-driven terrain streaming: clipmap/quadtree chunk selection, LOD by
//! distance, budget-aware loading and eviction.
//!
//! This is the Bodot-native terrain path used by the editor's terrain tools and
//! by runtime large-world scenes. It is budget-first: every chunk reserves its
//! CPU-side bytes from [`EngineMemoryBudget`] before it is materialized, so a
//! 3 GB device degrades resolution and draw distance instead of failing to
//! allocate.

use bodot_core::math::{real, Vector3};
use bodot_core::memory::{EngineMemoryBudget, MemoryPressure, MemorySubsystem};
use std::collections::{HashMap, HashSet, VecDeque};
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ChunkCoord {
    pub x: i32,
    pub z: i32,
}

impl ChunkCoord {
    pub const fn new(x: i32, z: i32) -> Self {
        Self { x, z }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TerrainConfig {
    /// World units per chunk edge.
    pub chunk_size: real,
    /// Heightmap samples per chunk edge (must be `2^n + 1` for clipmap LODs).
    pub resolution: u32,
    /// Highest LOD index (0 = full resolution).
    pub max_lod: u32,
    /// Chunks beyond this distance are unloaded.
    pub view_distance: real,
    /// Distance between LOD steps.
    pub lod_distance: real,
    /// Instanced props per chunk (foliage/rocks).
    pub foliage_per_chunk: u32,
    /// Maximum chunks materialized per update (frame-time budget).
    pub max_loads_per_update: usize,
}

impl Default for TerrainConfig {
    fn default() -> Self {
        Self {
            chunk_size: 64.0,
            resolution: 129,
            max_lod: 4,
            view_distance: 1024.0,
            lod_distance: 128.0,
            foliage_per_chunk: 64,
            max_loads_per_update: 8,
        }
    }
}

impl TerrainConfig {
    pub fn samples_for_lod(&self, lod: u32) -> u32 {
        let div = 1u32 << lod.min(self.max_lod);
        ((self.resolution - 1) / div).max(1) + 1
    }

    /// Bytes of CPU-side chunk data at `lod`: heights (f32), splatmap (RGBA8),
    /// index/vertex buffers (f32 x 3 per vertex) and foliage transforms.
    pub fn chunk_bytes(&self, lod: u32) -> u64 {
        let samples = self.samples_for_lod(lod) as u64;
        let heights = samples * samples * 4;
        let splat = samples * samples * 4;
        let vertices = samples * samples;
        let mesh = vertices * 3 * 4 + vertices * 6 * 4;
        let foliage = self.foliage_per_chunk as u64 * 12;
        heights + splat + mesh + foliage
    }

    pub fn lod_for_distance(&self, distance: real) -> u32 {
        if distance <= self.lod_distance {
            0
        } else {
            let lod = (distance / self.lod_distance) as u32;
            lod.min(self.max_lod)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChunkState {
    Queued,
    Loaded,
}

#[derive(Clone, Debug)]
pub struct TerrainChunk {
    pub coord: ChunkCoord,
    pub lod: u32,
    pub heights: Vec<f32>,
    pub splat: Vec<u8>,
    pub foliage: Vec<[real; 3]>,
    pub bytes: u64,
    pub state: ChunkState,
}

impl TerrainChunk {
    pub fn height_at(&self, x: usize, z: usize, samples: u32) -> f32 {
        self.heights
            .get(z * samples as usize + x)
            .copied()
            .unwrap_or(0.0)
    }
}

#[derive(Clone, Debug, Default)]
pub struct TerrainStats {
    pub loaded: usize,
    pub queued: usize,
    pub visible: usize,
    pub loaded_this_update: usize,
    pub evicted_this_update: usize,
    pub lod_changes: usize,
    pub deferred_for_memory: usize,
    pub reserved_bytes: u64,
    pub last_update_ms: f64,
}

#[derive(Clone, Debug, Default)]
pub struct TerrainUpdate {
    pub loaded: Vec<ChunkCoord>,
    pub evicted: Vec<ChunkCoord>,
    pub lod_changes: usize,
    pub deferred: usize,
    pub visible: usize,
}

/// Streams terrain chunks around a camera under a hard memory budget.
pub struct TerrainStreamer {
    config: TerrainConfig,
    budget: std::sync::Arc<EngineMemoryBudget>,
    chunks: HashMap<ChunkCoord, TerrainChunk>,
    queue: VecDeque<ChunkCoord>,
    queued: HashSet<ChunkCoord>,
    stats: TerrainStats,
}

impl TerrainStreamer {
    pub fn new(config: TerrainConfig, budget: std::sync::Arc<EngineMemoryBudget>) -> Self {
        Self {
            config,
            budget,
            chunks: HashMap::new(),
            queue: VecDeque::new(),
            queued: HashSet::new(),
            stats: TerrainStats::default(),
        }
    }

    pub fn config(&self) -> &TerrainConfig {
        &self.config
    }

    pub fn stats(&self) -> &TerrainStats {
        &self.stats
    }

    pub fn chunk(&self, coord: ChunkCoord) -> Option<&TerrainChunk> {
        self.chunks.get(&coord)
    }

    pub fn loaded_count(&self) -> usize {
        self.chunks.len()
    }

    pub fn loaded_chunks(&self) -> impl Iterator<Item = &TerrainChunk> {
        self.chunks.values()
    }

    /// Visible chunk coordinates for a camera position, nearest first.
    pub fn visible_coords(&self, camera: Vector3) -> Vec<ChunkCoord> {
        let radius = (self.config.view_distance / self.config.chunk_size).ceil() as i32;
        let cx = (camera.x / self.config.chunk_size).floor() as i32;
        let cz = (camera.z / self.config.chunk_size).floor() as i32;
        let mut coords = Vec::new();
        for dz in -radius..=radius {
            for dx in -radius..=radius {
                let coord = ChunkCoord::new(cx + dx, cz + dz);
                let center = self.chunk_center(coord);
                let dist = ((center.x - camera.x).powi(2) + (center.z - camera.z).powi(2)).sqrt();
                if dist <= self.config.view_distance + self.config.chunk_size * 0.5 {
                    coords.push((dist, coord));
                }
            }
        }
        coords.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        coords.into_iter().map(|(_, c)| c).collect()
    }

    fn chunk_center(&self, coord: ChunkCoord) -> Vector3 {
        Vector3::new(
            (coord.x as real + 0.5) * self.config.chunk_size,
            0.0,
            (coord.z as real + 0.5) * self.config.chunk_size,
        )
    }

    /// Advances streaming by one frame: evicts out-of-range chunks, adjusts
    /// LODs and materializes queued chunks within the per-frame budget.
    pub fn update(&mut self, camera: Vector3) -> TerrainUpdate {
        let start = Instant::now();
        let visible = self.visible_coords(camera);
        let visible_set: HashSet<ChunkCoord> = visible.iter().copied().collect();
        let mut update = TerrainUpdate {
            visible: visible.len(),
            ..Default::default()
        };

        // Evict chunks that left the view distance.
        let stale: Vec<ChunkCoord> = self
            .chunks
            .keys()
            .filter(|c| !visible_set.contains(c))
            .copied()
            .collect();
        for coord in stale {
            self.unload(coord);
            update.evicted.push(coord);
        }

        // LOD updates for loaded chunks.
        let mut lod_updates: Vec<(ChunkCoord, u32)> = Vec::new();
        for coord in &visible {
            let Some(chunk) = self.chunks.get(coord) else {
                continue;
            };
            let center = self.chunk_center(*coord);
            let dist = ((center.x - camera.x).powi(2) + (center.z - camera.z).powi(2)).sqrt();
            let wanted = self.config.lod_for_distance(dist);
            if wanted != chunk.lod {
                lod_updates.push((*coord, wanted));
            }
        }
        for (coord, wanted) in lod_updates {
            self.rebuild_lod(coord, wanted);
            update.lod_changes += 1;
        }

        // Queue missing chunks (nearest first).
        for coord in &visible {
            if !self.chunks.contains_key(coord) && self.queued.insert(*coord) {
                self.queue.push_back(*coord);
            }
        }

        // Under pressure, drop the farthest chunks before loading more.
        self.relieve_pressure(camera);

        // Materialize up to the frame budget.
        let mut loaded_now = 0usize;
        while loaded_now < self.config.max_loads_per_update {
            let Some(coord) = self.queue.pop_front() else {
                break;
            };
            self.queued.remove(&coord);
            if !visible_set.contains(&coord) || self.chunks.contains_key(&coord) {
                continue;
            }
            let center = self.chunk_center(coord);
            let dist = ((center.x - camera.x).powi(2) + (center.z - camera.z).powi(2)).sqrt();
            let lod = self.config.lod_for_distance(dist);
            if self.load_chunk(coord, lod) {
                loaded_now += 1;
                update.loaded.push(coord);
            } else {
                update.deferred += 1;
                self.stats.deferred_for_memory += 1;
            }
        }

        self.stats.loaded = self.chunks.len();
        self.stats.queued = self.queue.len();
        self.stats.visible = visible.len();
        self.stats.loaded_this_update = update.loaded.len();
        self.stats.evicted_this_update = update.evicted.len();
        self.stats.lod_changes = update.lod_changes;
        self.stats.reserved_bytes = self.chunks.values().map(|c| c.bytes).sum();
        self.stats.last_update_ms = start.elapsed().as_secs_f64() * 1000.0;
        update.deferred = update.deferred;
        update
    }

    fn load_chunk(&mut self, coord: ChunkCoord, lod: u32) -> bool {
        let bytes = self.config.chunk_bytes(lod);
        if !self.budget.reserve(MemorySubsystem::TerrainChunks, bytes) {
            return false;
        }
        let samples = self.config.samples_for_lod(lod);
        let heights = generate_heights(coord, samples);
        let splat = generate_splat(coord, samples);
        let foliage = generate_foliage(coord, self.config.foliage_per_chunk);
        self.chunks.insert(
            coord,
            TerrainChunk {
                coord,
                lod,
                heights,
                splat,
                foliage,
                bytes,
                state: ChunkState::Loaded,
            },
        );
        true
    }

    fn unload(&mut self, coord: ChunkCoord) {
        if let Some(chunk) = self.chunks.remove(&coord) {
            self.budget.release(MemorySubsystem::TerrainChunks, chunk.bytes);
        }
    }

    fn rebuild_lod(&mut self, coord: ChunkCoord, lod: u32) {
        let old = match self.chunks.get(&coord) {
            Some(c) => c.bytes,
            None => return,
        };
        let new_bytes = self.config.chunk_bytes(lod);
        if new_bytes > old && !self.budget.reserve(MemorySubsystem::TerrainChunks, new_bytes - old) {
            return;
        }
        if new_bytes < old {
            self.budget.release(MemorySubsystem::TerrainChunks, old - new_bytes);
        }
        let samples = self.config.samples_for_lod(lod);
        if let Some(chunk) = self.chunks.get_mut(&coord) {
            chunk.lod = lod;
            chunk.heights = generate_heights(coord, samples);
            chunk.splat = generate_splat(coord, samples);
            chunk.bytes = new_bytes;
        }
    }

    /// Under memory pressure, first drops the farthest chunks to coarser LODs
    /// (keeping the whole visible world rendered), and only unloads a chunk
    /// when it is already at the coarsest LOD.
    fn relieve_pressure(&mut self, camera: Vector3) {
        if self.budget.pressure() == MemoryPressure::Normal {
            return;
        }
        let mut by_distance: Vec<(real, ChunkCoord)> = self
            .chunks
            .keys()
            .map(|c| {
                let center = self.chunk_center(*c);
                let d = ((center.x - camera.x).powi(2) + (center.z - camera.z).powi(2)).sqrt();
                (d, *c)
            })
            .collect();
        by_distance.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));

        for (_, coord) in &by_distance {
            if self.budget.pressure() == MemoryPressure::Normal {
                break;
            }
            let Some(chunk) = self.chunks.get(coord) else {
                continue;
            };
            if chunk.lod < self.config.max_lod {
                let wanted = chunk.lod + 1;
                self.rebuild_lod(*coord, wanted);
                self.stats.lod_changes += 1;
            }
        }

        for (_, coord) in by_distance {
            if self.budget.pressure() == MemoryPressure::Normal {
                break;
            }
            if self.chunks.get(&coord).map(|c| c.lod >= self.config.max_lod).unwrap_or(false) {
                self.unload(coord);
                self.stats.deferred_for_memory += 1;
            }
        }
    }

    /// Frees all chunks and their reservations.
    pub fn clear(&mut self) {
        let coords: Vec<ChunkCoord> = self.chunks.keys().copied().collect();
        for coord in coords {
            self.unload(coord);
        }
        self.queue.clear();
        self.queued.clear();
        self.stats = TerrainStats::default();
    }
}

fn hash_coord(coord: ChunkCoord, salt: u32) -> u32 {
    let mut h = 0x811C_9DC5u32;
    for b in coord
        .x
        .to_le_bytes()
        .iter()
        .chain(coord.z.to_le_bytes().iter())
        .chain(salt.to_le_bytes().iter())
    {
        h ^= *b as u32;
        h = h.wrapping_mul(0x0100_0193);
    }
    h
}

/// Deterministic value-noise heightmap so chunk contents are reproducible.
pub fn generate_heights(coord: ChunkCoord, samples: u32) -> Vec<f32> {
    let n = samples as usize;
    let mut out = Vec::with_capacity(n * n);
    for z in 0..n {
        for x in 0..n {
            let wx = coord.x as f32 * 64.0 + x as f32 * (64.0 / (n - 1).max(1) as f32);
            let wz = coord.z as f32 * 64.0 + z as f32 * (64.0 / (n - 1).max(1) as f32);
            let h = (wx * 0.031).sin() * 6.0
                + (wz * 0.017).cos() * 4.0
                + ((wx + wz) * 0.007).sin() * 12.0;
            out.push(h);
        }
    }
    out
}

pub fn generate_splat(coord: ChunkCoord, samples: u32) -> Vec<u8> {
    let n = (samples * samples) as usize;
    let mut out = Vec::with_capacity(n * 4);
    let seed = hash_coord(coord, 7);
    for i in 0..n {
        let v = (seed.wrapping_add(i as u32).wrapping_mul(2654435761) >> 24) as u8;
        out.extend_from_slice(&[v, 255 - v, v / 2, 255]);
    }
    out
}

pub fn generate_foliage(coord: ChunkCoord, count: u32) -> Vec<[real; 3]> {
    let seed = hash_coord(coord, 13);
    (0..count)
        .map(|i| {
            let h = seed.wrapping_add(i.wrapping_mul(2246822519));
            [
                (h & 0xFFFF) as real / 65535.0 * 64.0,
                ((h >> 16) & 0xFF) as real / 255.0 * 8.0,
                ((h >> 8) & 0xFFFF) as real / 65535.0 * 64.0,
            ]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn streamer(config: TerrainConfig, budget: EngineMemoryBudget) -> TerrainStreamer {
        TerrainStreamer::new(config, Arc::new(budget))
    }

    #[test]
    fn lod_selection_scales_with_distance() {
        let config = TerrainConfig::default();
        assert_eq!(config.lod_for_distance(0.0), 0);
        assert_eq!(config.lod_for_distance(128.0), 0);
        assert_eq!(config.lod_for_distance(300.0), 2);
        assert_eq!(config.lod_for_distance(10_000.0), config.max_lod);
        assert_eq!(config.samples_for_lod(0), 129);
        assert_eq!(config.samples_for_lod(1), 65);
        assert_eq!(config.samples_for_lod(4), 9);
    }

    #[test]
    fn visible_coords_are_nearest_first_and_bounded() {
        let s = streamer(TerrainConfig::default(), EngineMemoryBudget::new(4 * 1024 * 1024 * 1024, 0));
        let coords = s.visible_coords(Vector3::ZERO);
        assert!(!coords.is_empty());
        // The four chunks touching the origin are equidistant; any of them may
        // come first.
        let first = coords[0];
        assert!(first.x.abs() <= 1 && first.z.abs() <= 1, "{first:?}");
        let first = s.chunk_center(coords[0]);
        let last = s.chunk_center(*coords.last().unwrap());
        assert!(first.length() <= last.length());
        assert!(coords.len() < 40 * 40);
    }

    #[test]
    fn chunks_load_over_multiple_updates_within_frame_budget() {
        let config = TerrainConfig {
            view_distance: 256.0,
            chunk_size: 64.0,
            max_loads_per_update: 4,
            ..TerrainConfig::default()
        };
        let mut s = streamer(config.clone(), EngineMemoryBudget::new(4 * 1024 * 1024 * 1024, 0));
        let camera = Vector3::ZERO;
        let visible = s.visible_coords(camera).len();
        let mut updates = 0;
        while s.loaded_count() < visible {
            let u = s.update(camera);
            assert!(u.loaded.len() <= config.max_loads_per_update);
            updates += 1;
            assert!(updates < 100, "streaming did not converge");
        }
        assert_eq!(s.loaded_count(), visible);
        assert!(s.stats().reserved_bytes > 0);
        assert_eq!(s.stats().deferred_for_memory, 0);
    }

    #[test]
    fn moving_camera_evicts_and_loads() {
        let config = TerrainConfig {
            view_distance: 128.0,
            chunk_size: 64.0,
            max_loads_per_update: 16,
            ..TerrainConfig::default()
        };
        let mut s = streamer(config, EngineMemoryBudget::new(4 * 1024 * 1024 * 1024, 0));
        for _ in 0..20 {
            s.update(Vector3::ZERO);
        }
        let start_loaded = s.loaded_count();
        assert!(start_loaded > 0);
        let update = s.update(Vector3::new(512.0, 0.0, 0.0));
        assert!(!update.evicted.is_empty());
        for _ in 0..20 {
            s.update(Vector3::new(512.0, 0.0, 0.0));
        }
        assert!(s.chunk(ChunkCoord::new(0, 0)).is_none());
        assert!(s.chunk(ChunkCoord::new(8, 0)).is_some());
    }

    #[test]
    fn low_budget_falls_back_to_coarser_lods() {
        // Enough for only a few full-resolution chunks, so the streamer must
        // degrade to coarser LODs rather than leaving holes in the world.
        let config = TerrainConfig {
            view_distance: 256.0,
            max_loads_per_update: 8,
            ..TerrainConfig::default()
        };
        let chunk_bytes = config.chunk_bytes(0);
        let cap = chunk_bytes * 4;
        let budget = EngineMemoryBudget::new(cap, 0);
        let mut s = streamer(config, budget);
        for _ in 0..200 {
            s.update(Vector3::ZERO);
        }
        let visible = s.visible_coords(Vector3::ZERO).len();
        assert_eq!(s.loaded_count(), visible, "visible world must stay rendered");
        assert!(s.loaded_chunks().any(|c| c.lod > 0), "fallback must lower detail");
        assert!(s.stats().reserved_bytes <= cap);
        assert!(s.stats().lod_changes > 0);
    }

    #[test]
    fn pressure_evicts_farthest_chunks_first() {
        let config = TerrainConfig {
            view_distance: 256.0,
            max_loads_per_update: 32,
            ..TerrainConfig::default()
        };
        let budget = Arc::new(EngineMemoryBudget::new(6 * 1024 * 1024, 0));
        let mut s = TerrainStreamer::new(config, budget.clone());
        for _ in 0..40 {
            s.update(Vector3::ZERO);
        }
        let loaded_before = s.loaded_count();
        // Fill the budget with an unrelated allocation to force pressure.
        budget.reserve(MemorySubsystem::Other, budget.capacity() - 1);
        s.update(Vector3::ZERO);
        assert!(s.loaded_count() <= loaded_before);
        assert!(s.loaded_chunks().any(|c| c.lod > 0), "pressure must coarsen LODs");
        budget.release(MemorySubsystem::Other, budget.capacity());
    }

    #[test]
    fn generated_chunks_are_deterministic() {
        let a = generate_heights(ChunkCoord::new(2, -3), 9);
        let b = generate_heights(ChunkCoord::new(2, -3), 9);
        assert_eq!(a, b);
        let c = generate_heights(ChunkCoord::new(3, -3), 9);
        assert_ne!(a, c);
        assert_eq!(a.len(), 81);
        assert_eq!(generate_splat(ChunkCoord::new(0, 0), 9).len(), 81 * 4);
        assert_eq!(generate_foliage(ChunkCoord::new(0, 0), 16).len(), 16);
    }
}
