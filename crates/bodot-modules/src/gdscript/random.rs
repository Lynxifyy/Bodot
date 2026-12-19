//! PCG32 generator backing the `@GlobalScope` random functions, mirroring
//! `core/math/random_pcg.h` (`RandomPCG`).

use std::sync::Mutex;

/// Godot's default seed when `randomize()` has not been called.
const DEFAULT_SEED: u64 = 0x3f3f_3f3f_3f3f_3f3f;
const MULTIPLIER: u64 = 6364136223846793005;

#[derive(Clone, Debug)]
pub struct Pcg32 {
    state: u64,
    inc: u64,
}

impl Pcg32 {
    pub fn new(seed: u64) -> Self {
        let mut rng = Self {
            state: 0,
            inc: (DEFAULT_SEED << 1) | 1,
        };
        rng.seed(seed);
        rng
    }

    pub fn seed(&mut self, seed: u64) {
        self.state = 0;
        self.inc = (seed << 1) | 1;
        self.next_u32();
        self.state = self.state.wrapping_add(seed);
        self.next_u32();
    }

    pub fn next_u32(&mut self) -> u32 {
        let old = self.state;
        self.state = old.wrapping_mul(MULTIPLIER).wrapping_add(self.inc);
        let xorshifted = (((old >> 18) ^ old) >> 27) as u32;
        let rot = (old >> 59) as u32;
        xorshifted.rotate_right(rot)
    }

    /// `randf()`: a uniform double in `[0, 1]`.
    pub fn next_f64(&mut self) -> f64 {
        f64::from(self.next_u32()) / f64::from(u32::MAX)
    }
}

fn global() -> &'static Mutex<Pcg32> {
    static RNG: std::sync::OnceLock<Mutex<Pcg32>> = std::sync::OnceLock::new();
    RNG.get_or_init(|| Mutex::new(Pcg32::new(DEFAULT_SEED)))
}

fn with_global<T>(f: impl FnOnce(&mut Pcg32) -> T) -> T {
    let mut rng = global().lock().unwrap_or_else(|e| e.into_inner());
    f(&mut rng)
}

pub fn seed(value: i64) {
    with_global(|rng| rng.seed(value as u64));
}

pub fn randomize() {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(DEFAULT_SEED);
    with_global(|rng| rng.seed(nanos));
}

/// `randi()`: a 32-bit unsigned value widened to `int`.
pub fn randi() -> i64 {
    i64::from(with_global(|rng| rng.next_u32()))
}

pub fn randf() -> f64 {
    with_global(|rng| rng.next_f64())
}

pub fn randi_range(from: i64, to: i64) -> i64 {
    let (low, high) = if from <= to { (from, to) } else { (to, from) };
    let span = (high as i128 - low as i128 + 1) as u128;
    let value = with_global(|rng| {
        let mut value = u128::from(rng.next_u32());
        if span > u128::from(u32::MAX) {
            value = (value << 32) | u128::from(rng.next_u32());
        }
        value
    });
    (low as i128 + (value % span) as i128) as i64
}

pub fn randf_range(from: f64, to: f64) -> f64 {
    randf() * (to - from) + from
}

/// `randfn(mean, deviation)`: Box-Muller, resampling the degenerate `u == 0` case.
pub fn randfn(mean: f64, deviation: f64) -> f64 {
    let u1 = loop {
        let value = randf();
        if value > 0.0 {
            break value;
        }
    };
    let u2 = randf();
    mean + deviation * (-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos()
}

/// `rand_from_seed(seed)`: returns `(new_seed, value)`.
pub fn rand_from_seed(seed: i64) -> (i64, i64) {
    let mut rng = Pcg32::new(seed as u64);
    let value = i64::from(rng.next_u32());
    (rng.state as i64, value)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The `@GlobalScope` generators are process-wide, so tests that assert on the
    /// sequence must not interleave with tests that consume it.
    static GLOBAL_RNG_TEST_LOCK: Mutex<()> = Mutex::new(());

    fn global_lock() -> std::sync::MutexGuard<'static, ()> {
        GLOBAL_RNG_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }

    #[test]
    fn same_seed_repeats_the_sequence() {
        let mut a = Pcg32::new(42);
        let mut b = Pcg32::new(42);
        for _ in 0..8 {
            assert_eq!(a.next_u32(), b.next_u32());
        }
    }

    #[test]
    fn different_seeds_diverge() {
        let mut a = Pcg32::new(1);
        let mut b = Pcg32::new(2);
        let left: Vec<u32> = (0..8).map(|_| a.next_u32()).collect();
        let right: Vec<u32> = (0..8).map(|_| b.next_u32()).collect();
        assert_ne!(left, right);
    }

    #[test]
    fn global_seed_is_reproducible() {
        let _guard = global_lock();
        seed(7);
        let first: Vec<i64> = (0..4).map(|_| randi()).collect();
        seed(7);
        let second: Vec<i64> = (0..4).map(|_| randi()).collect();
        assert_eq!(first, second);
    }

    #[test]
    fn ranges_stay_in_bounds() {
        let _guard = global_lock();
        seed(11);
        for _ in 0..200 {
            let value = randi_range(-3, 4);
            assert!((-3..=4).contains(&value));
            let value = randf_range(2.0, 5.0);
            assert!((2.0..=5.0).contains(&value));
        }
    }

    #[test]
    fn randf_is_unit_interval() {
        let _guard = global_lock();
        seed(3);
        for _ in 0..200 {
            let value = randf();
            assert!((0.0..=1.0).contains(&value));
        }
    }

    #[test]
    fn randfn_is_centered() {
        let _guard = global_lock();
        seed(5);
        let samples: Vec<f64> = (0..2000).map(|_| randfn(10.0, 2.0)).collect();
        let mean = samples.iter().sum::<f64>() / samples.len() as f64;
        assert!((mean - 10.0).abs() < 0.3, "mean was {mean}");
    }

    #[test]
    fn rand_from_seed_returns_state_and_value() {
        let (next_seed, value) = rand_from_seed(9);
        assert_ne!(next_seed, 9);
        let (again_seed, again_value) = rand_from_seed(9);
        assert_eq!((next_seed, value), (again_seed, again_value));
    }
}
