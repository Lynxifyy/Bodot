//! Engine-wide memory budgeting and telemetry (`EngineMemoryBudget`).
//!
//! Bodot tracks CPU and GPU allocations per subsystem so mobile builds can run
//! under a hard cap (the 3 GB profile) and degrade gracefully instead of
//! crashing with an OOM.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::RwLock;

/// Subsystems that report memory to the budget.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum MemorySubsystem {
    Textures,
    Meshes,
    TerrainChunks,
    ShaderCache,
    UndoHistory,
    Audio,
    Scene,
    Scripts,
    Physics,
    Other,
}

impl MemorySubsystem {
    pub fn name(self) -> &'static str {
        match self {
            MemorySubsystem::Textures => "textures",
            MemorySubsystem::Meshes => "meshes",
            MemorySubsystem::TerrainChunks => "terrain_chunks",
            MemorySubsystem::ShaderCache => "shader_cache",
            MemorySubsystem::UndoHistory => "undo_history",
            MemorySubsystem::Audio => "audio",
            MemorySubsystem::Scene => "scene",
            MemorySubsystem::Scripts => "scripts",
            MemorySubsystem::Physics => "physics",
            MemorySubsystem::Other => "other",
        }
    }

    pub const ALL: [MemorySubsystem; 10] = [
        MemorySubsystem::Textures,
        MemorySubsystem::Meshes,
        MemorySubsystem::TerrainChunks,
        MemorySubsystem::ShaderCache,
        MemorySubsystem::UndoHistory,
        MemorySubsystem::Audio,
        MemorySubsystem::Scene,
        MemorySubsystem::Scripts,
        MemorySubsystem::Physics,
        MemorySubsystem::Other,
    ];
}

/// Memory pressure level driving the low-memory fallbacks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MemoryPressure {
    Normal,
    High,
    Critical,
}

pub const GIB: u64 = 1024 * 1024 * 1024;
pub const MIB: u64 = 1024 * 1024;

/// A point-in-time memory report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemorySnapshot {
    pub total_budget: u64,
    pub headroom: u64,
    pub used: u64,
    pub peak: u64,
    pub pressure: MemoryPressure,
    pub per_subsystem: BTreeMap<&'static str, u64>,
}

pub struct EngineMemoryBudget {
    total: u64,
    headroom: u64,
    used: AtomicU64,
    peak: AtomicU64,
    per_subsystem: RwLock<BTreeMap<MemorySubsystem, u64>>,
}

impl EngineMemoryBudget {
    /// Budget with an explicit cap and OS/driver headroom reserved out of it.
    pub fn new(total: u64, headroom: u64) -> Self {
        Self {
            total,
            headroom,
            used: AtomicU64::new(0),
            peak: AtomicU64::new(0),
            per_subsystem: RwLock::new(BTreeMap::new()),
        }
    }

    /// The 3 GB mobile profile: 3 GiB total with 512 MiB reserved for the OS,
    /// drivers and the Java/ART runtime on Android.
    pub fn low_memory_3gb() -> Self {
        Self::new(3 * GIB, 512 * MIB)
    }

    /// Picks a profile from detected device RAM.
    pub fn from_device_ram(ram_bytes: u64) -> Self {
        if ram_bytes <= 4 * GIB {
            Self::low_memory_3gb()
        } else if ram_bytes <= 6 * GIB {
            Self::new(4 * GIB, 768 * MIB)
        } else if ram_bytes <= 8 * GIB {
            Self::new(6 * GIB, 1 * GIB)
        } else {
            Self::new(ram_bytes.saturating_sub(2 * GIB), 1 * GIB)
        }
    }

    pub fn total(&self) -> u64 {
        self.total
    }

    pub fn headroom(&self) -> u64 {
        self.headroom
    }

    /// Bytes available to the engine (total minus OS headroom).
    pub fn capacity(&self) -> u64 {
        self.total.saturating_sub(self.headroom)
    }

    pub fn used(&self) -> u64 {
        self.used.load(Ordering::Relaxed)
    }

    pub fn available(&self) -> u64 {
        self.capacity().saturating_sub(self.used())
    }

    pub fn peak(&self) -> u64 {
        self.peak.load(Ordering::Relaxed)
    }

    /// Reserves `bytes` for `subsystem`. Returns `false` (without allocating)
    /// when the reservation would exceed the cap.
    pub fn reserve(&self, subsystem: MemorySubsystem, bytes: u64) -> bool {
        let mut current = self.used.load(Ordering::Acquire);
        loop {
            let next = current.saturating_add(bytes);
            if next > self.capacity() {
                return false;
            }
            match self
                .used
                .compare_exchange_weak(current, next, Ordering::AcqRel, Ordering::Acquire)
            {
                Ok(_) => break,
                Err(actual) => current = actual,
            }
        }
        self.peak.fetch_max(current + bytes, Ordering::Relaxed);
        let mut map = self.per_subsystem.write().unwrap_or_else(|e| e.into_inner());
        *map.entry(subsystem).or_insert(0) += bytes;
        true
    }

    /// Releases a previously reserved amount.
    pub fn release(&self, subsystem: MemorySubsystem, bytes: u64) {
        self.used.fetch_sub(bytes.min(self.used()), Ordering::AcqRel);
        let mut map = self.per_subsystem.write().unwrap_or_else(|e| e.into_inner());
        if let Some(entry) = map.get_mut(&subsystem) {
            *entry = entry.saturating_sub(bytes);
        }
    }

    /// Pressure thresholds: 80% high, 95% critical.
    pub fn pressure(&self) -> MemoryPressure {
        let capacity = self.capacity();
        if capacity == 0 {
            return MemoryPressure::Critical;
        }
        let ratio = self.used() as f64 / capacity as f64;
        if ratio >= 0.95 {
            MemoryPressure::Critical
        } else if ratio >= 0.80 {
            MemoryPressure::High
        } else {
            MemoryPressure::Normal
        }
    }

    pub fn snapshot(&self) -> MemorySnapshot {
        let map = self.per_subsystem.read().unwrap_or_else(|e| e.into_inner());
        MemorySnapshot {
            total_budget: self.total,
            headroom: self.headroom,
            used: self.used(),
            peak: self.peak(),
            pressure: self.pressure(),
            per_subsystem: map
                .iter()
                .map(|(k, v)| (k.name(), *v))
                .filter(|(_, v)| *v > 0)
                .collect(),
        }
    }

    /// A RAII reservation that releases automatically on drop.
    pub fn allocation(&self, subsystem: MemorySubsystem, bytes: u64) -> Option<MemoryAllocation<'_>> {
        if self.reserve(subsystem, bytes) {
            Some(MemoryAllocation {
                budget: self,
                subsystem,
                bytes,
            })
        } else {
            None
        }
    }
}

pub struct MemoryAllocation<'a> {
    budget: &'a EngineMemoryBudget,
    subsystem: MemorySubsystem,
    bytes: u64,
}

impl MemoryAllocation<'_> {
    pub fn bytes(&self) -> u64 {
        self.bytes
    }

    pub fn resize(&mut self, new_bytes: u64) -> bool {
        if new_bytes > self.bytes {
            let extra = new_bytes - self.bytes;
            if !self.budget.reserve(self.subsystem, extra) {
                return false;
            }
        } else {
            self.budget.release(self.subsystem, self.bytes - new_bytes);
        }
        self.bytes = new_bytes;
        true
    }
}

impl Drop for MemoryAllocation<'_> {
    fn drop(&mut self) {
        self.budget.release(self.subsystem, self.bytes);
    }
}

/// The process-wide budget used by the servers and the editor.
pub fn global_budget() -> &'static EngineMemoryBudget {
    static BUDGET: std::sync::OnceLock<EngineMemoryBudget> = std::sync::OnceLock::new();
    BUDGET.get_or_init(EngineMemoryBudget::low_memory_3gb)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_gb_profile_reserves_headroom() {
        let budget = EngineMemoryBudget::low_memory_3gb();
        assert_eq!(budget.total(), 3 * GIB);
        assert_eq!(budget.headroom(), 512 * MIB);
        assert_eq!(budget.capacity(), 3 * GIB - 512 * MIB);
        assert_eq!(budget.pressure(), MemoryPressure::Normal);
    }

    #[test]
    fn device_ram_selects_profile() {
        assert_eq!(EngineMemoryBudget::from_device_ram(3 * GIB).total(), 3 * GIB);
        assert_eq!(EngineMemoryBudget::from_device_ram(4 * GIB).total(), 3 * GIB);
        assert_eq!(EngineMemoryBudget::from_device_ram(6 * GIB).total(), 4 * GIB);
        assert_eq!(EngineMemoryBudget::from_device_ram(8 * GIB).total(), 6 * GIB);
    }

    #[test]
    fn reservations_respect_the_cap() {
        let budget = EngineMemoryBudget::low_memory_3gb();
        assert!(budget.reserve(MemorySubsystem::TerrainChunks, 1 * GIB));
        assert!(budget.reserve(MemorySubsystem::Textures, 1 * GIB));
        // The remaining capacity is 3 GiB - 512 MiB - 2 GiB = 512 MiB.
        assert!(!budget.reserve(MemorySubsystem::Meshes, 1 * GIB));
        assert_eq!(budget.used(), 2 * GIB);
        budget.release(MemorySubsystem::Textures, 1 * GIB);
        assert!(budget.reserve(MemorySubsystem::Meshes, 1 * GIB));
        assert_eq!(budget.used(), 2 * GIB);
    }

    #[test]
    fn pressure_thresholds() {
        let budget = EngineMemoryBudget::new(1000, 0);
        assert!(budget.reserve(MemorySubsystem::Scene, 700));
        assert_eq!(budget.pressure(), MemoryPressure::Normal);
        assert!(budget.reserve(MemorySubsystem::Scene, 100));
        assert_eq!(budget.pressure(), MemoryPressure::High);
        assert!(budget.reserve(MemorySubsystem::Scene, 150));
        assert_eq!(budget.pressure(), MemoryPressure::Critical);
        assert!(!budget.reserve(MemorySubsystem::Scene, 100));
    }

    #[test]
    fn raii_allocation_releases_on_drop() {
        let budget = EngineMemoryBudget::new(1000, 0);
        {
            let alloc = budget.allocation(MemorySubsystem::UndoHistory, 400).unwrap();
            assert_eq!(alloc.bytes(), 400);
            assert_eq!(budget.used(), 400);
        }
        assert_eq!(budget.used(), 0);
        assert!(budget.allocation(MemorySubsystem::Textures, 2000).is_none());
    }

    #[test]
    fn snapshot_reports_per_subsystem() {
        let budget = EngineMemoryBudget::new(10 * GIB, 0);
        budget.reserve(MemorySubsystem::Textures, 256 * MIB);
        budget.reserve(MemorySubsystem::Meshes, 128 * MIB);
        let snap = budget.snapshot();
        assert_eq!(snap.used, 384 * MIB);
        assert_eq!(snap.peak, 384 * MIB);
        assert_eq!(snap.per_subsystem["textures"], 256 * MIB);
        assert_eq!(snap.per_subsystem["meshes"], 128 * MIB);
        assert_eq!(snap.pressure, MemoryPressure::Normal);
    }

    #[test]
    fn concurrent_reservations_never_exceed_capacity() {
        let budget = std::sync::Arc::new(EngineMemoryBudget::new(1024, 0));
        let mut handles = Vec::new();
        for _ in 0..8 {
            let budget = budget.clone();
            handles.push(std::thread::spawn(move || {
                let mut granted = 0;
                for _ in 0..100 {
                    if budget.reserve(MemorySubsystem::Other, 64) {
                        granted += 1;
                    }
                }
                granted
            }));
        }
        let total: u64 = handles.into_iter().map(|h| h.join().unwrap()).sum();
        assert_eq!(total, 16); // 16 * 64 == 1024
        assert_eq!(budget.used(), 1024);
    }
}
