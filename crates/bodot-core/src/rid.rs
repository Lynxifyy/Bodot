//! `RID` and the generation-checked `RidAllocator`, mirroring
//! `core/templates/rid.h` and `core/templates/rid_owner.h`.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::RwLock;

/// Slot ranges reserved per owner so RIDs from different owners never collide
/// (upstream relies on pointers being unique).
const SLOTS_PER_OWNER: u32 = 1 << 20;

/// A resource ID. Layout matches upstream: 32-bit validator in the high half,
/// 32-bit slot index in the low half.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Rid(u64);

impl Rid {
    pub const fn none() -> Self {
        Self(0)
    }

    pub const fn is_valid(self) -> bool {
        self.0 != 0
    }

    pub const fn get_id(self) -> u64 {
        self.0
    }

    /// Index into the owner's slot array.
    pub const fn get_local_index(self) -> u32 {
        (self.0 & 0xFFFF_FFFF) as u32
    }

    /// Generation counter; a freed RID's validator no longer matches.
    pub const fn get_validator(self) -> u32 {
        (self.0 >> 32) as u32
    }
}

impl From<u64> for Rid {
    fn from(id: u64) -> Self {
        Self(id)
    }
}

struct Slot<T> {
    value: Option<T>,
    validator: u32,
}

/// Thread-safe owner of `RID`-addressed values (`RID_Owner`).
pub struct RidAllocator<T> {
    slots: RwLock<Vec<Slot<T>>>,
    free: RwLock<Vec<u32>>,
    base: u32,
}

impl<T> Default for RidAllocator<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> RidAllocator<T> {
    pub fn new() -> Self {
        static OWNERS: AtomicU32 = AtomicU32::new(0);
        let base = OWNERS
            .fetch_add(1, Ordering::Relaxed)
            .wrapping_mul(SLOTS_PER_OWNER);
        Self {
            slots: RwLock::new(Vec::new()),
            free: RwLock::new(Vec::new()),
            base,
        }
    }

    fn local_index(&self, rid: Rid) -> Option<usize> {
        let local = rid.get_local_index().checked_sub(self.base)?;
        (local < SLOTS_PER_OWNER).then_some(local as usize)
    }

    fn rid_for(&self, index: u32, validator: u32) -> Rid {
        Rid(((validator as u64) << 32) | (self.base as u64 + index as u64))
    }

    pub fn allocate(&self, value: T) -> Rid {
        let index = {
            let mut free = self.free.write().unwrap_or_else(|e| e.into_inner());
            free.pop()
        };
        let mut slots = self.slots.write().unwrap_or_else(|e| e.into_inner());
        match index {
            Some(idx) => {
                let slot = &mut slots[idx as usize];
                slot.value = Some(value);
                let validator = slot.validator;
                self.rid_for(idx, validator)
            }
            None => {
                let idx = slots.len() as u32;
                slots.push(Slot {
                    value: Some(value),
                    validator: 1,
                });
                self.rid_for(idx, 1)
            }
        }
    }

    pub fn free(&self, rid: Rid) -> Option<T> {
        if !rid.is_valid() {
            return None;
        }
        let idx = self.local_index(rid)?;
        let mut slots = self.slots.write().unwrap_or_else(|e| e.into_inner());
        let slot = slots.get_mut(idx)?;
        if slot.validator != rid.get_validator() {
            return None;
        }
        let value = slot.value.take();
        if value.is_some() {
            slot.validator = slot.validator.wrapping_add(1).max(1);
            self.free
                .write()
                .unwrap_or_else(|e| e.into_inner())
                .push(idx as u32);
        }
        value
    }

    pub fn get(&self, rid: Rid) -> Option<T>
    where
        T: Clone,
    {
        self.with(rid, |v| v.clone())
    }

    pub fn with<R>(&self, rid: Rid, f: impl FnOnce(&T) -> R) -> Option<R> {
        if !rid.is_valid() {
            return None;
        }
        let slots = self.slots.read().unwrap_or_else(|e| e.into_inner());
        let slot = slots.get(self.local_index(rid)?)?;
        if slot.validator != rid.get_validator() {
            return None;
        }
        slot.value.as_ref().map(f)
    }

    pub fn with_mut<R>(&self, rid: Rid, f: impl FnOnce(&mut T) -> R) -> Option<R> {
        if !rid.is_valid() {
            return None;
        }
        let idx = self.local_index(rid)?;
        let mut slots = self.slots.write().unwrap_or_else(|e| e.into_inner());
        let slot = slots.get_mut(idx)?;
        if slot.validator != rid.get_validator() {
            return None;
        }
        slot.value.as_mut().map(f)
    }

    pub fn contains(&self, rid: Rid) -> bool {
        self.with(rid, |_| ()).is_some()
    }

    /// Frees every live value and makes all slots reusable. Validators advance
    /// so handles held across the clear stay invalid.
    pub fn clear(&self) {
        let mut slots = self.slots.write().unwrap_or_else(|e| e.into_inner());
        let mut free = self.free.write().unwrap_or_else(|e| e.into_inner());
        free.clear();
        for (index, slot) in slots.iter_mut().enumerate() {
            if slot.value.take().is_some() {
                slot.validator = slot.validator.wrapping_add(1).max(1);
            }
            free.push(index as u32);
        }
    }

    pub fn len(&self) -> usize {
        let slots = self.slots.read().unwrap_or_else(|e| e.into_inner());
        slots.iter().filter(|s| s.value.is_some()).count()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn iter_live(&self) -> Vec<Rid> {
        let slots = self.slots.read().unwrap_or_else(|e| e.into_inner());
        slots
            .iter()
            .enumerate()
            .filter(|(_, s)| s.value.is_some())
            .map(|(i, s)| self.rid_for(i as u32, s.validator))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allocate_get_free_roundtrip() {
        let owner: RidAllocator<String> = RidAllocator::new();
        let a = owner.allocate("mesh".to_string());
        let b = owner.allocate("material".to_string());
        assert!(a.is_valid() && b.is_valid());
        assert_ne!(a, b);
        assert_eq!(owner.get(a).as_deref(), Some("mesh"));
        assert_eq!(owner.len(), 2);
        assert_eq!(owner.free(a).as_deref(), Some("mesh"));
        assert!(!owner.contains(a));
        assert_eq!(owner.get(a), None);
        assert_eq!(owner.len(), 1);
    }

    #[test]
    fn reused_slots_bump_the_validator() {
        let owner: RidAllocator<i32> = RidAllocator::new();
        let a = owner.allocate(1);
        owner.free(a);
        let b = owner.allocate(2);
        assert_eq!(a.get_local_index(), b.get_local_index());
        assert_ne!(a.get_validator(), b.get_validator());
        // The stale handle must not resolve to the new value.
        assert_eq!(owner.get(a), None);
        assert_eq!(owner.get(b), Some(2));
    }

    #[test]
    fn with_mut_updates_in_place() {
        let owner: RidAllocator<Vec<u8>> = RidAllocator::new();
        let rid = owner.allocate(vec![1, 2, 3]);
        owner.with_mut(rid, |v| v.push(4));
        assert_eq!(owner.get(rid), Some(vec![1, 2, 3, 4]));
    }

    #[test]
    fn double_free_is_rejected() {
        let owner: RidAllocator<u8> = RidAllocator::new();
        let rid = owner.allocate(7);
        assert_eq!(owner.free(rid), Some(7));
        assert_eq!(owner.free(rid), None);
        assert_eq!(owner.free(Rid::none()), None);
    }

    #[test]
    fn concurrent_allocation_is_unique() {
        let owner = std::sync::Arc::new(RidAllocator::new());
        let mut handles = Vec::new();
        for t in 0..8 {
            let owner = owner.clone();
            handles.push(std::thread::spawn(move || {
                let mut rids = Vec::new();
                for i in 0..64 {
                    rids.push(owner.allocate(t * 1000 + i));
                }
                rids
            }));
        }
        let mut all = Vec::new();
        for h in handles {
            all.extend(h.join().unwrap());
        }
        all.sort();
        all.dedup();
        assert_eq!(all.len(), 8 * 64);
        assert_eq!(owner.len(), 8 * 64);
    }
}
