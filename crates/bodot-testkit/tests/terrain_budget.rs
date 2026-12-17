//! Terrain stress test under a hard 3 GB mobile memory cap.
//!
//! The global allocator tracks live bytes and enforces (or records) the cap, so
//! this cannot pass silently on a high-RAM development machine.

use bodot_core::math::Vector3;
use bodot_core::memory::EngineMemoryBudget;
use bodot_scene::{TerrainConfig, TerrainStreamer};
use bodot_testkit::{CapMode, TrackingAllocator, MIB};

#[global_allocator]
static GLOBAL: TrackingAllocator = TrackingAllocator::new();

/// The two tests share the process-wide allocator state.
static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
fn terrain_streaming_stays_inside_the_3gb_cap() {
    let _guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    // Leave room for the test harness itself; the engine cap is enforced by
    // EngineMemoryBudget, and this allocator cap catches everything else.
    GLOBAL.set_cap(bodot_testkit::DEVICE_3GB_ENGINE_CAP);
    GLOBAL.set_mode(CapMode::Detect);
    GLOBAL.reset_peak();

    let budget = std::sync::Arc::new(EngineMemoryBudget::low_memory_3gb());
    let config = TerrainConfig {
        chunk_size: 64.0,
        resolution: 129,
        max_lod: 4,
        view_distance: 1024.0,
        lod_distance: 128.0,
        foliage_per_chunk: 64,
        max_loads_per_update: 16,
    };
    let mut streamer = TerrainStreamer::new(config, budget.clone());

    let mut camera = Vector3::ZERO;
    let mut worst_update_ms: f64 = 0.0;
    for step in 0..64 {
        camera = Vector3::new(step as f32 * 96.0, 0.0, step as f32 * 32.0);
        for _ in 0..6 {
            streamer.update(camera);
            worst_update_ms = worst_update_ms.max(streamer.stats().last_update_ms);
        }
        assert!(
            streamer.stats().reserved_bytes <= budget.capacity(),
            "terrain reservations must stay within the budget"
        );
        assert!(
            streamer.stats().reserved_bytes <= budget.used(),
            "terrain reservations must be tracked by the budget"
        );
    }

    // After settling, every visible chunk is materialized.
    let visible = streamer.visible_coords(camera).len();
    assert_eq!(streamer.loaded_count(), visible, "all visible chunks must render");
    assert!(streamer.stats().reserved_bytes > 0);

    // The process never exceeded the device cap and no allocation was refused.
    assert_eq!(GLOBAL.violations(), 0, "allocator cap was exceeded");
    assert!(
        GLOBAL.peak_bytes() <= bodot_testkit::DEVICE_3GB_ENGINE_CAP,
        "peak {} exceeds cap",
        GLOBAL.peak_bytes()
    );

    // Frame pacing: a chunk-streaming update must fit in a frame budget even on
    // the slow CI host.
    assert!(worst_update_ms < 250.0, "worst update took {worst_update_ms} ms");

    let snapshot = budget.snapshot();
    assert!(snapshot.used > 0);
    assert!(snapshot.used <= snapshot.total_budget - snapshot.headroom);
}

#[test]
fn low_memory_device_keeps_the_world_rendered() {
    let _guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    GLOBAL.set_cap(1024 * MIB);
    GLOBAL.reset_peak();

    // 1 GiB engine budget: the streamer must coarsen LODs, not leave holes.
    let budget = std::sync::Arc::new(EngineMemoryBudget::new((1024 * MIB) as u64, 0));
    let config = TerrainConfig {
        view_distance: 512.0,
        max_loads_per_update: 8,
        ..TerrainConfig::default()
    };
    let mut streamer = TerrainStreamer::new(config, budget.clone());
    for _ in 0..300 {
        streamer.update(Vector3::ZERO);
    }
    let visible = streamer.visible_coords(Vector3::ZERO).len();
    assert_eq!(streamer.loaded_count(), visible);
    assert!(streamer.stats().reserved_bytes <= budget.capacity());
    assert_eq!(GLOBAL.violations(), 0);
}
