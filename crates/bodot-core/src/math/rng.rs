//! PCG32 generator and `RandomNumberGenerator` (`core/math/random_pcg.h`,
//! `core/math/random_number_generator.cpp`).

use crate::error::{Error, Result};
use crate::object::{
    method, method_with_defaults, register_class, ClassInfo, Object, PropertyDef,
    PropertyInfo,
};
use crate::variant::{Variant, VariantType};

pub const PCG_DEFAULT_INC_64: u64 = 1442695040888963407;
pub const DEFAULT_SEED: u64 = 12047754176567800795;
const PCG_MULT: u64 = 6364136223846793005;

/// The exact PCG32 variant Godot uses, including its float sampling.
#[derive(Clone, Debug)]
pub struct RandomPcg {
    state: u64,
    /// Raw `initseq`; `pcg32_srandom_r` derives the stream from it.
    inc: u64,
    state_inc: u64,
    current_seed: u64,
}

impl Default for RandomPcg {
    fn default() -> Self {
        Self::new(DEFAULT_SEED, PCG_DEFAULT_INC_64)
    }
}

impl RandomPcg {
    pub fn new(seed: u64, inc: u64) -> Self {
        let mut rng = Self {
            state: 0,
            inc,
            state_inc: 0,
            current_seed: 0,
        };
        rng.seed(seed);
        rng
    }

    /// `pcg32_srandom_r`.
    pub fn seed(&mut self, seed: u64) {
        self.current_seed = seed;
        self.state = 0;
        self.state_inc = (self.inc << 1) | 1;
        self.next_u32();
        self.state = self.state.wrapping_add(seed);
        self.next_u32();
    }

    pub fn get_seed(&self) -> u64 {
        self.current_seed
    }

    pub fn set_state(&mut self, state: u64) {
        self.state = state;
    }

    pub fn get_state(&self) -> u64 {
        self.state
    }

    /// `pcg32_random_r`.
    pub fn next_u32(&mut self) -> u32 {
        let old = self.state;
        self.state = old.wrapping_mul(PCG_MULT).wrapping_add(self.state_inc);
        let xorshifted = (((old >> 18) ^ old) >> 27) as u32;
        let rot = (old >> 59) as u32;
        xorshifted.rotate_right(rot)
    }

    /// `pcg32_boundedrand_r` — unbiased, exact multiple rejection.
    pub fn bounded(&mut self, bound: u32) -> u32 {
        if bound < 2 {
            return 0;
        }
        let threshold = bound.wrapping_neg() % bound;
        loop {
            let r = self.next_u32();
            if r >= threshold {
                return r % bound;
            }
        }
    }

    /// `RandomPCG::randd` with `CLZ32` available (the default build).
    pub fn randd(&mut self) -> f64 {
        let proto = self.next_u32();
        if proto == 0 {
            return 0.0;
        }
        let significand = (((self.next_u32() as u64) << 32)
            | self.next_u32() as u64
            | 0x8000_0000_0000_0001) as f64;
        libm_ldexp(significand, -64 - proto.leading_zeros() as i32)
    }

    /// `RandomPCG::randf` for the single-precision build (`real_t = float`).
    pub fn randf(&mut self) -> f32 {
        let proto = self.next_u32();
        if proto == 0 {
            return 0.0;
        }
        let significand = (self.next_u32() | 0x8000_0001) as f32;
        libm_ldexp_f32(significand, -32 - proto.leading_zeros() as i32)
    }

    /// Box–Muller transform, matching `RandomPCG::randfn(float, float)`.
    pub fn randfn(&mut self, mean: f32, deviation: f32) -> f32 {
        let mut temp = self.randf();
        if temp < 0.00001 {
            temp += 0.00001;
        }
        mean + deviation
            * ((std::f32::consts::TAU * self.randf()).cos() * (-2.0 * temp.ln()).sqrt())
    }

    pub fn random_range(&mut self, from: f32, to: f32) -> f32 {
        self.randf() * (to - from) + from
    }

    /// `RandomPCG::random(int, int)`, inclusive.
    pub fn random_range_int(&mut self, from: i64, to: i64) -> i64 {
        if from == to {
            return from;
        }
        let min = from.min(to);
        let max = from.max(to);
        let diff = (max - min) as u32;
        if diff == u32::MAX {
            return self.next_u32() as i64 + min;
        }
        self.bounded(diff + 1) as i64 + min
    }

    /// `RandomPCG::rand_weighted`; `None` mirrors the `-1` error return.
    pub fn rand_weighted(&mut self, weights: &[f32]) -> Result<usize> {
        if weights.is_empty() {
            return Err(Error::InvalidParameter);
        }
        let mut sum = 0.0;
        for weight in weights {
            if *weight < 0.0 {
                return Err(Error::InvalidParameter);
            }
            sum += *weight;
        }
        let mut remaining = self.randf() * sum;
        for (i, weight) in weights.iter().enumerate() {
            remaining -= weight;
            if remaining < 0.0 {
                return Ok(i);
            }
        }
        weights
            .iter()
            .rposition(|w| *w > 0.0)
            .ok_or(Error::InvalidParameter)
    }
}

/// `std::ldexp` without pulling in `libm`.
fn libm_ldexp(mantissa: f64, exponent: i32) -> f64 {
    mantissa * 2f64.powi(exponent)
}

fn libm_ldexp_f32(mantissa: f32, exponent: i32) -> f32 {
    mantissa * 2f32.powi(exponent)
}

/// State for the `RandomNumberGenerator` class.
pub struct RngState(pub RandomPcg);

fn state_of(object: &Object) -> Result<&RngState> {
    object.state::<RngState>().ok_or(Error::InvalidParameter)
}

fn state_of_mut(object: &mut Object) -> Result<&mut RngState> {
    object.state_mut::<RngState>().ok_or(Error::InvalidParameter)
}

/// Registers `RandomNumberGenerator` (idempotent).
pub fn init_random_classes() {
    static ONCE: std::sync::OnceLock<()> = std::sync::OnceLock::new();
    ONCE.get_or_init(|| {
        crate::object::init_object_classes();
        register_random_class();
    });
}

fn register_random_class() {
    register_class(
        ClassInfo::new("RandomNumberGenerator", Some("RefCounted"))
            .constructor(|| Box::new(RngState(RandomPcg::default())))
            .property(PropertyDef {
                info: PropertyInfo::new("seed", VariantType::Int),
                getter: Some(rng_get_seed),
                setter: Some(rng_set_seed),
                default: Some(Variant::Int(0)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("state", VariantType::Int),
                getter: Some(rng_get_state),
                setter: Some(rng_set_state),
                default: Some(Variant::Int(0)),
            })
            .method(method("randi", &[], VariantType::Int, m_randi))
            .method(method("randf", &[], VariantType::Float, m_randf))
            .method(method_with_defaults(
                "randfn",
                &[("mean", VariantType::Float), ("deviation", VariantType::Float)],
                &[Variant::Float(0.0), Variant::Float(1.0)],
                VariantType::Float,
                m_randfn,
            ))
            .method(method(
                "randf_range",
                &[("from", VariantType::Float), ("to", VariantType::Float)],
                VariantType::Float,
                m_randf_range,
            ))
            .method(method(
                "randi_range",
                &[("from", VariantType::Int), ("to", VariantType::Int)],
                VariantType::Int,
                m_randi_range,
            ))
            .method(method("randomize", &[], VariantType::Nil, m_randomize))
            .method(method(
                "rand_weighted",
                &[("weights", VariantType::Array)],
                VariantType::Int,
                m_rand_weighted,
            )),
    )
    .unwrap();
}

fn rng_get_seed(object: &Object) -> Variant {
    Variant::Int(
        state_of(object)
            .map(|s| s.0.get_seed() as i64)
            .unwrap_or(0),
    )
}

fn rng_set_seed(object: &mut Object, value: Variant) {
    let seed = value.as_int() as u64;
    if let Ok(state) = state_of_mut(object) {
        state.0.seed(seed);
    }
}

fn rng_get_state(object: &Object) -> Variant {
    Variant::Int(
        state_of(object)
            .map(|s| s.0.get_state() as i64)
            .unwrap_or(0),
    )
}

fn rng_set_state(object: &mut Object, value: Variant) {
    let state = value.as_int() as u64;
    if let Ok(state_ref) = state_of_mut(object) {
        state_ref.0.set_state(state);
    }
}

fn m_randi(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    let state = state_of_mut(object).map_err(|e| format!("{e:?}"))?;
    Ok(Variant::Int(state.0.next_u32() as i64))
}

fn m_randf(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    let state = state_of_mut(object).map_err(|e| format!("{e:?}"))?;
    Ok(Variant::Float(state.0.randf() as f64))
}

fn m_randfn(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let mean = args.first().map(|v| v.as_float()).unwrap_or(0.0) as f32;
    let deviation = args.get(1).map(|v| v.as_float()).unwrap_or(1.0) as f32;
    let state = state_of_mut(object).map_err(|e| format!("{e:?}"))?;
    Ok(Variant::Float(state.0.randfn(mean, deviation) as f64))
}

fn m_randf_range(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let from = args.first().map(|v| v.as_float()).unwrap_or(0.0) as f32;
    let to = args.get(1).map(|v| v.as_float()).unwrap_or(0.0) as f32;
    let state = state_of_mut(object).map_err(|e| format!("{e:?}"))?;
    Ok(Variant::Float(state.0.random_range(from, to) as f64))
}

fn m_randi_range(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let from = args.first().map(|v| v.as_int()).unwrap_or(0);
    let to = args.get(1).map(|v| v.as_int()).unwrap_or(0);
    let state = state_of_mut(object).map_err(|e| format!("{e:?}"))?;
    Ok(Variant::Int(state.0.random_range_int(from, to)))
}

fn m_randomize(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    let state = state_of_mut(object).map_err(|e| format!("{e:?}"))?;
    let now = crate::time::get_ticks_usec()
        ^ (crate::time::get_unix_time_from_system() as u64);
    state.0.seed(now);
    Ok(Variant::Nil)
}

fn m_rand_weighted(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let Variant::Array(array) = args.first().cloned().unwrap_or(Variant::Nil) else {
        return Err("rand_weighted: weights must be an array".to_string());
    };
    let weights: Vec<f32> = (0..array.size())
        .map(|i| array.get(i).unwrap_or(Variant::Nil).as_float() as f32)
        .collect();
    let state = state_of_mut(object).map_err(|e| format!("{e:?}"))?;
    match state.0.rand_weighted(&weights) {
        Ok(index) => Ok(Variant::Int(index as i64)),
        Err(_) => Ok(Variant::Int(-1)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::object::class_db;

    #[test]
    fn pcg_sequence_matches_reference() {
        // Reference values produced by an independent PCG32 implementation
        // with seed 42 and the default increment.
        let mut rng = RandomPcg::new(42, PCG_DEFAULT_INC_64);
        let expected = [492690617u32, 1919685028, 3561993920, 683038915, 1183706632];
        for value in expected {
            assert_eq!(rng.next_u32(), value);
        }
    }

    #[test]
    fn randd_matches_reference() {
        let mut rng = RandomPcg::new(42, PCG_DEFAULT_INC_64);
        let expected = [
            0.1183701876093791,
            0.19390079426208823,
            0.037596708743801915,
        ];
        for value in expected {
            let got = rng.randd();
            assert!((got - value).abs() < 1e-15, "{got} != {value}");
        }
    }

    #[test]
    fn seed_resets_the_sequence() {
        let mut a = RandomPcg::new(7, PCG_DEFAULT_INC_64);
        let first: Vec<u32> = (0..4).map(|_| a.next_u32()).collect();
        a.seed(7);
        let second: Vec<u32> = (0..4).map(|_| a.next_u32()).collect();
        assert_eq!(first, second);
    }

    #[test]
    fn state_roundtrips_through_the_property() {
        init_random_classes();
        let rng = class_db().instantiate("RandomNumberGenerator").unwrap();
        let mut obj = rng.lock().unwrap();
        obj.set("seed", Variant::Int(1234));
        let state = obj.get("state");
        obj.call("randi", &[]).unwrap();
        obj.set("state", state.clone());
        let after = obj.call("randi", &[]).unwrap();
        obj.set("state", state);
        assert_eq!(obj.call("randi", &[]).unwrap(), after);
    }

    #[test]
    fn integer_ranges_are_inclusive() {
        let mut rng = RandomPcg::new(99, PCG_DEFAULT_INC_64);
        for _ in 0..200 {
            let value = rng.random_range_int(-3, 3);
            assert!((-3..=3).contains(&value));
            assert_eq!(rng.random_range_int(5, 5), 5);
        }
    }

    #[test]
    fn weighted_pick_skips_zero_weights() {
        let mut rng = RandomPcg::new(3, PCG_DEFAULT_INC_64);
        for _ in 0..50 {
            assert_eq!(rng.rand_weighted(&[0.0, 1.0, 0.0]).unwrap(), 1);
        }
        assert!(rng.rand_weighted(&[]).is_err());
        assert!(rng.rand_weighted(&[1.0, -1.0]).is_err());
    }
}
