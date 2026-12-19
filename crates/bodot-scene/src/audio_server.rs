//! `AudioServer` and the playback objects (`servers/audio_server.cpp`,
//! `scene/resources/audio_stream_playback*`).
//!
//! The server owns the bus graph (names, volumes, mute/solo, sends, effect
//! slots) and a registry of active playbacks. There is no audio driver: nothing
//! is mixed or written to a device, so peak volumes are silent, the driver name
//! is `Dummy`, and `mix_audio` returns silence.

use crate::node::init_node_classes;
use bodot_core::io::resource_loader::init_resource_classes;
use bodot_core::object::{class_db, method, method_with_defaults, register_class, ClassInfo, Object, ObjectDb, ObjectId};
use bodot_core::variant::{PackedStringArray, PackedVector2Array, Variant, VariantType};
use std::collections::{BTreeMap, HashSet};
use std::sync::{Mutex, OnceLock};

/// One effect slot on a bus.
#[derive(Clone, Debug)]
pub struct BusEffect {
    pub effect: u64,
    pub enabled: bool,
}

/// One bus of the bus graph.
#[derive(Clone, Debug)]
pub struct AudioBus {
    pub name: String,
    pub volume_db: f32,
    pub mute: bool,
    pub solo: bool,
    pub bypass: bool,
    pub send: String,
    pub effects: Vec<BusEffect>,
}

impl AudioBus {
    fn new(name: &str, send: &str) -> Self {
        Self {
            name: name.to_string(),
            volume_db: 0.0,
            mute: false,
            solo: false,
            bypass: false,
            send: send.to_string(),
            effects: Vec::new(),
        }
    }
}

/// A playback registered with the server.
#[derive(Clone, Debug)]
pub struct Playback {
    pub id: u64,
    pub bus: String,
    pub volume_db: f32,
    pub pitch: f32,
    pub stream: u64,
}

/// The server state behind the `AudioServer` singleton.
#[derive(Debug)]
pub struct AudioServerState {
    pub buses: Vec<AudioBus>,
    pub playbacks: BTreeMap<u64, Playback>,
    pub registered_samples: HashSet<u64>,
    pub playback_speed_scale: f32,
    pub mix_rate: i64,
    next_playback: u64,
    singleton: Option<u64>,
}

impl Default for AudioServerState {
    fn default() -> Self {
        Self {
            buses: vec![AudioBus::new("Master", "")],
            playbacks: BTreeMap::new(),
            registered_samples: HashSet::new(),
            playback_speed_scale: 1.0,
            mix_rate: 44100,
            next_playback: 1,
            singleton: None,
        }
    }
}

pub fn audio_server_state() -> &'static Mutex<AudioServerState> {
    static STATE: OnceLock<Mutex<AudioServerState>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(AudioServerState::default()))
}

fn with_state<T>(action: impl FnOnce(&mut AudioServerState) -> T) -> T {
    let mut state = audio_server_state()
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    action(&mut state)
}

/// Registers a playback and returns its id.
pub fn register_playback(bus: &str, volume_db: f32, pitch: f32, stream: u64) -> u64 {
    with_state(|state| {
        let id = state.next_playback;
        state.next_playback += 1;
        state.playbacks.insert(
            id,
            Playback {
                id,
                bus: bus.to_string(),
                volume_db,
                pitch,
                stream,
            },
        );
        id
    })
}

/// Removes a playback; returns false when it was not registered.
pub fn unregister_playback(id: u64) -> bool {
    with_state(|state| state.playbacks.remove(&id).is_some())
}

pub fn playback_count() -> usize {
    with_state(|state| state.playbacks.len())
}

fn bus_index(state: &AudioServerState, name: &str) -> i64 {
    state
        .buses
        .iter()
        .position(|bus| bus.name == name)
        .map(|index| index as i64)
        .unwrap_or(-1)
}

fn valid_index(state: &AudioServerState, index: i64) -> Option<usize> {
    let index = usize::try_from(index).ok()?;
    if index < state.buses.len() {
        Some(index)
    } else {
        None
    }
}

fn arg_bus(args: &[Variant]) -> i64 {
    args.first().map(|value| value.as_int()).unwrap_or(-1)
}

fn m_add_bus(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let at = args.first().map(|value| value.as_int()).unwrap_or(-1);
    with_state(|state| {
        let bus = AudioBus::new("New Bus", "Master");
        if at < 0 || at as usize >= state.buses.len() {
            state.buses.push(bus);
        } else {
            state.buses.insert(at as usize, bus);
        }
    });
    Ok(Variant::Nil)
}

fn m_remove_bus(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_bus(args);
    with_state(|state| {
        if let Some(index) = valid_index(state, index) {
            if index != 0 {
                state.buses.remove(index);
            }
        }
    });
    Ok(Variant::Nil)
}

fn m_move_bus(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let from = arg_bus(args);
    let to = args.get(1).map(|value| value.as_int()).unwrap_or(-1);
    with_state(|state| {
        let (Some(from), Some(to)) = (valid_index(state, from), valid_index(state, to)) else {
            return;
        };
        if from == 0 || to == 0 {
            return;
        }
        let bus = state.buses.remove(from);
        state.buses.insert(to, bus);
    });
    Ok(Variant::Nil)
}

fn m_get_bus_count(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(with_state(|state| state.buses.len() as i64)))
}

fn m_get_bus_name(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_bus(args);
    let name = with_state(|state| {
        valid_index(state, index)
            .map(|index| state.buses[index].name.clone())
            .unwrap_or_default()
    });
    Ok(Variant::String(bodot_core::string::GString::from_utf8(&name)))
}

fn m_set_bus_name(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_bus(args);
    let name = args
        .get(1)
        .map(|value| value.to_string())
        .unwrap_or_default();
    with_state(|state| {
        if let Some(index) = valid_index(state, index) {
            state.buses[index].name = name;
        }
    });
    Ok(Variant::Nil)
}

fn m_get_bus_index(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = args
        .first()
        .map(|value| value.to_string())
        .unwrap_or_default();
    Ok(Variant::Int(with_state(|state| bus_index(state, &name))))
}

fn m_get_bus_volume_db(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_bus(args);
    Ok(Variant::Float(with_state(|state| {
        valid_index(state, index)
            .map(|index| state.buses[index].volume_db as f64)
            .unwrap_or(0.0)
    })))
}

fn m_set_bus_volume_db(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_bus(args);
    let volume = args.get(1).map(|value| value.as_float() as f32).unwrap_or(0.0);
    with_state(|state| {
        if let Some(index) = valid_index(state, index) {
            state.buses[index].volume_db = volume;
        }
    });
    Ok(Variant::Nil)
}

fn linear_to_db(linear: f32) -> f32 {
    if linear <= 0.0 {
        -80.0
    } else {
        20.0 * linear.log10()
    }
}

fn db_to_linear(db: f32) -> f32 {
    if db <= -80.0 {
        0.0
    } else {
        10f32.powf(db / 20.0)
    }
}

fn m_get_bus_volume_linear(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_bus(args);
    Ok(Variant::Float(with_state(|state| {
        valid_index(state, index)
            .map(|index| db_to_linear(state.buses[index].volume_db) as f64)
            .unwrap_or(1.0)
    })))
}

fn m_set_bus_volume_linear(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_bus(args);
    let linear = args.get(1).map(|value| value.as_float() as f32).unwrap_or(1.0);
    with_state(|state| {
        if let Some(index) = valid_index(state, index) {
            state.buses[index].volume_db = linear_to_db(linear);
        }
    });
    Ok(Variant::Nil)
}

fn m_set_bus_mute(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_bus(args);
    let mute = args.get(1).map(|value| value.as_bool()).unwrap_or(false);
    with_state(|state| {
        if let Some(index) = valid_index(state, index) {
            state.buses[index].mute = mute;
        }
    });
    Ok(Variant::Nil)
}

fn m_is_bus_mute(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_bus(args);
    Ok(Variant::Bool(with_state(|state| {
        valid_index(state, index)
            .map(|index| state.buses[index].mute)
            .unwrap_or(false)
    })))
}

fn m_set_bus_solo(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_bus(args);
    let solo = args.get(1).map(|value| value.as_bool()).unwrap_or(false);
    with_state(|state| {
        if let Some(index) = valid_index(state, index) {
            state.buses[index].solo = solo;
        }
    });
    Ok(Variant::Nil)
}

fn m_is_bus_solo(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_bus(args);
    Ok(Variant::Bool(with_state(|state| {
        valid_index(state, index)
            .map(|index| state.buses[index].solo)
            .unwrap_or(false)
    })))
}

fn m_set_bus_bypass_effects(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_bus(args);
    let bypass = args.get(1).map(|value| value.as_bool()).unwrap_or(false);
    with_state(|state| {
        if let Some(index) = valid_index(state, index) {
            state.buses[index].bypass = bypass;
        }
    });
    Ok(Variant::Nil)
}

fn m_is_bus_bypassing_effects(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_bus(args);
    Ok(Variant::Bool(with_state(|state| {
        valid_index(state, index)
            .map(|index| state.buses[index].bypass)
            .unwrap_or(false)
    })))
}

fn m_set_bus_send(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_bus(args);
    let send = args
        .get(1)
        .map(|value| value.to_string())
        .unwrap_or_default();
    with_state(|state| {
        if let Some(index) = valid_index(state, index) {
            state.buses[index].send = send;
        }
    });
    Ok(Variant::Nil)
}

fn m_get_bus_send(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_bus(args);
    let send = with_state(|state| {
        valid_index(state, index)
            .map(|index| state.buses[index].send.clone())
            .unwrap_or_default()
    });
    Ok(Variant::String(bodot_core::string::GString::from_utf8(&send)))
}

fn m_add_bus_effect(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let bus = arg_bus(args);
    let effect = match args.get(1) {
        Some(Variant::Object(id)) => *id,
        _ => 0,
    };
    let at = args.get(2).map(|value| value.as_int()).unwrap_or(-1);
    with_state(|state| {
        if let Some(index) = valid_index(state, bus) {
            let slot = BusEffect {
                effect,
                enabled: true,
            };
            let effects = &mut state.buses[index].effects;
            if at < 0 || at as usize >= effects.len() {
                effects.push(slot);
            } else {
                effects.insert(at as usize, slot);
            }
        }
    });
    Ok(Variant::Nil)
}

fn m_remove_bus_effect(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let bus = arg_bus(args);
    let effect = args.get(1).map(|value| value.as_int()).unwrap_or(-1);
    with_state(|state| {
        if let Some(index) = valid_index(state, bus) {
            let effects = &mut state.buses[index].effects;
            if let Ok(effect) = usize::try_from(effect) {
                if effect < effects.len() {
                    effects.remove(effect);
                }
            }
        }
    });
    Ok(Variant::Nil)
}

fn m_get_bus_effect_count(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let bus = arg_bus(args);
    Ok(Variant::Int(with_state(|state| {
        valid_index(state, bus)
            .map(|index| state.buses[index].effects.len() as i64)
            .unwrap_or(0)
    })))
}

fn m_get_bus_effect(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let bus = arg_bus(args);
    let effect = args.get(1).map(|value| value.as_int()).unwrap_or(-1);
    let id = with_state(|state| {
        valid_index(state, bus)
            .and_then(|index| {
                usize::try_from(effect)
                    .ok()
                    .and_then(|effect| state.buses[index].effects.get(effect))
            })
            .map(|slot| slot.effect)
            .unwrap_or(0)
    });
    Ok(if id == 0 {
        Variant::Nil
    } else {
        Variant::Object(id)
    })
}

fn m_is_bus_effect_enabled(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let bus = arg_bus(args);
    let effect = args.get(1).map(|value| value.as_int()).unwrap_or(-1);
    Ok(Variant::Bool(with_state(|state| {
        valid_index(state, bus)
            .and_then(|index| {
                usize::try_from(effect)
                    .ok()
                    .and_then(|effect| state.buses[index].effects.get(effect))
            })
            .map(|slot| slot.enabled)
            .unwrap_or(false)
    })))
}

fn m_set_bus_effect_enabled(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let bus = arg_bus(args);
    let effect = args.get(1).map(|value| value.as_int()).unwrap_or(-1);
    let enabled = args.get(2).map(|value| value.as_bool()).unwrap_or(false);
    with_state(|state| {
        if let Some(index) = valid_index(state, bus) {
            if let Some(slot) = usize::try_from(effect)
                .ok()
                .and_then(|effect| state.buses[index].effects.get_mut(effect))
            {
                slot.enabled = enabled;
            }
        }
    });
    Ok(Variant::Nil)
}

fn m_swap_bus_effects(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let bus = arg_bus(args);
    let from = args.get(1).map(|value| value.as_int()).unwrap_or(-1);
    let to = args.get(2).map(|value| value.as_int()).unwrap_or(-1);
    with_state(|state| {
        if let Some(index) = valid_index(state, bus) {
            let effects = &mut state.buses[index].effects;
            if let (Ok(from), Ok(to)) = (usize::try_from(from), usize::try_from(to)) {
                if from < effects.len() && to < effects.len() {
                    effects.swap(from, to);
                }
            }
        }
    });
    Ok(Variant::Nil)
}

fn m_get_bus_effect_instance(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Nil)
}

fn m_get_bus_channels(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(2))
}

fn m_get_bus_peak_volume(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    // No mixing happens, so the peak meter stays at the silence floor.
    Ok(Variant::Float(-60.0))
}

fn m_generate_bus_layout(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let _ = object;
    let layout = Object::new("AudioBusLayout").ok_or("AudioBusLayout missing")?;
    let id = layout
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .get_instance_id()
        .get_id();
    Ok(Variant::Object(id))
}

fn m_set_bus_layout(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    // Layouts only carry the bus graph the server already owns.
    Ok(Variant::Nil)
}

fn m_get_driver_name(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::String(bodot_core::string::GString::from_utf8("Dummy")))
}

fn m_get_mix_rate(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Float(with_state(|state| state.mix_rate as f64)))
}

fn m_get_input_mix_rate(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Float(with_state(|state| state.mix_rate as f64)))
}

fn m_get_speaker_mode(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(2))
}

fn m_empty_string_array(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::PackedStringArray(PackedStringArray::new()))
}

fn m_zero_float(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Float(0.0))
}

fn m_zero_int(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(0))
}

fn m_empty_frames(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::PackedVector2Array(PackedVector2Array::new()))
}

fn m_register_stream_as_sample(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let stream = match args.first() {
        Some(Variant::Object(id)) => *id,
        _ => 0,
    };
    if stream != 0 {
        with_state(|state| {
            state.registered_samples.insert(stream);
        });
    }
    Ok(Variant::Nil)
}

fn m_is_stream_registered_as_sample(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let stream = match args.first() {
        Some(Variant::Object(id)) => *id,
        _ => 0,
    };
    Ok(Variant::Bool(with_state(|state| {
        state.registered_samples.contains(&stream)
    })))
}

fn m_nil(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Nil)
}

fn m_get_singleton(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let existing = with_state(|state| state.singleton);
    if let Some(id) = existing {
        if ObjectDb::get(ObjectId::from_raw(id)).is_some() {
            return Ok(Variant::Object(id));
        }
    }
    let singleton = Object::new("AudioServer").ok_or("AudioServer missing")?;
    let id = singleton
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .get_instance_id()
        .get_id();
    with_state(|state| state.singleton = Some(id));
    Ok(Variant::Object(id))
}

crate::prop_class! {
    AudioStreamPlaybackState,
    "playing", Bool, Variant::Bool(false);
}

fn playback_value(object: &Object, name: &str) -> Variant {
    object
        .state::<AudioStreamPlaybackState>()
        .and_then(|state| state.values.get(name).cloned())
        .unwrap_or(Variant::Nil)
}

fn set_playback_value(object: &mut Object, name: &str, value: Variant) {
    if let Some(state) = object.state_mut::<AudioStreamPlaybackState>() {
        state.values.insert(name.to_string(), value);
    }
}

fn m_playback_start(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    set_playback_value(object, "playing", Variant::Bool(true));
    set_playback_value(object, "position", Variant::Float(0.0));
    Ok(Variant::Nil)
}

fn m_playback_stop(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    set_playback_value(object, "playing", Variant::Bool(false));
    Ok(Variant::Nil)
}

fn m_playback_seek(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let position = args.first().map(|value| value.as_float()).unwrap_or(0.0);
    set_playback_value(object, "position", Variant::Float(position));
    Ok(Variant::Nil)
}

fn m_playback_is_playing(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(playback_value(object, "playing"))
}

fn m_playback_position(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(playback_value(object, "position"))
}

fn m_playback_loop_count(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(0))
}

fn m_playback_mix(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    // Silence: the requested buffer length, all zero.
    let frames = args
        .get(1)
        .map(|value| value.as_int())
        .unwrap_or(0)
        .max(0) as usize;
    let mut samples = bodot_core::variant::PackedVector2Array::new();
    for _ in 0..frames {
        samples.push_back(bodot_core::math::Vector2::ZERO);
    }
    Ok(Variant::PackedVector2Array(samples))
}

fn m_polyphonic_play_stream(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let stream = match args.first() {
        Some(Variant::Object(id)) => *id,
        _ => 0,
    };
    if stream == 0 {
        return Ok(Variant::Int(-1));
    }
    let next = object
        .state::<AudioStreamPlaybackState>()
        .and_then(|state| state.values.get("next_stream"))
        .map(|value| value.as_int())
        .unwrap_or(1);
    set_playback_value(object, "next_stream", Variant::Int(next + 1));
    set_playback_value(
        object,
        &format!("stream_{next}"),
        Variant::Object(stream),
    );
    Ok(Variant::Int(next))
}

fn m_polyphonic_stop_stream(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let id = args.first().map(|value| value.as_int()).unwrap_or(-1);
    if let Some(state) = object.state_mut::<AudioStreamPlaybackState>() {
        state.values.remove(&format!("stream_{id}"));
    }
    Ok(Variant::Bool(true))
}

fn m_polyphonic_is_playing(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let id = args.first().map(|value| value.as_int()).unwrap_or(-1);
    Ok(Variant::Bool(
        object
            .state::<AudioStreamPlaybackState>()
            .map(|state| state.values.contains_key(&format!("stream_{id}")))
            .unwrap_or(false),
    ))
}

fn m_polyphonic_set_volume(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let id = args.first().map(|value| value.as_int()).unwrap_or(-1);
    let volume = args.get(1).map(|value| value.as_float()).unwrap_or(0.0);
    set_playback_value(object, &format!("volume_{id}"), Variant::Float(volume));
    Ok(Variant::Nil)
}

fn m_polyphonic_set_pitch(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let id = args.first().map(|value| value.as_int()).unwrap_or(-1);
    let pitch = args.get(1).map(|value| value.as_float()).unwrap_or(1.0);
    set_playback_value(object, &format!("pitch_{id}"), Variant::Float(pitch));
    Ok(Variant::Nil)
}

fn m_begin_resample(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Nil)
}

fn m_resampled_sampling_rate(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Float(with_state(|state| state.mix_rate as f64)))
}

fn m_mix_resampled(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let frames = args
        .get(1)
        .map(|value| value.as_int())
        .unwrap_or(0)
        .max(0) as usize;
    let mut samples = bodot_core::variant::PackedVector2Array::new();
    for _ in 0..frames {
        samples.push_back(bodot_core::math::Vector2::ZERO);
    }
    Ok(Variant::PackedVector2Array(samples))
}

/// Registers `AudioServer` and the playback objects.
pub fn init_audio_server_classes() {
    init_node_classes();
    init_resource_classes();
    crate::audio::init_audio_classes();
    if class_db().class_exists("AudioServer") {
        return;
    }
    let server = ClassInfo::new("AudioServer", Some("Object"))
        .constructor(|| Box::new(()))
        .method(method_with_defaults(
            "add_bus",
            &[("at_position", VariantType::Int)],
            &[Variant::Int(-1)],
            VariantType::Nil,
            m_add_bus,
        ))
        .method(method("remove_bus", &[("index", VariantType::Int)], VariantType::Nil, m_remove_bus))
        .method(method(
            "move_bus",
            &[("index", VariantType::Int), ("to_index", VariantType::Int)],
            VariantType::Nil,
            m_move_bus,
        ))
        .method(method("get_bus_count", &[], VariantType::Int, m_get_bus_count))
        .method(method(
            "get_bus_name",
            &[("bus_idx", VariantType::Int)],
            VariantType::String,
            m_get_bus_name,
        ))
        .method(method(
            "set_bus_name",
            &[("bus_idx", VariantType::Int), ("name", VariantType::String)],
            VariantType::Nil,
            m_set_bus_name,
        ))
        .method(method(
            "get_bus_index",
            &[("bus_name", VariantType::String)],
            VariantType::Int,
            m_get_bus_index,
        ))
        .method(method(
            "get_bus_volume_db",
            &[("bus_idx", VariantType::Int)],
            VariantType::Float,
            m_get_bus_volume_db,
        ))
        .method(method(
            "set_bus_volume_db",
            &[("bus_idx", VariantType::Int), ("volume_db", VariantType::Float)],
            VariantType::Nil,
            m_set_bus_volume_db,
        ))
        .method(method(
            "get_bus_volume_linear",
            &[("bus_idx", VariantType::Int)],
            VariantType::Float,
            m_get_bus_volume_linear,
        ))
        .method(method(
            "set_bus_volume_linear",
            &[("bus_idx", VariantType::Int), ("volume_linear", VariantType::Float)],
            VariantType::Nil,
            m_set_bus_volume_linear,
        ))
        .method(method(
            "set_bus_mute",
            &[("bus_idx", VariantType::Int), ("enable", VariantType::Bool)],
            VariantType::Nil,
            m_set_bus_mute,
        ))
        .method(method(
            "is_bus_mute",
            &[("bus_idx", VariantType::Int)],
            VariantType::Bool,
            m_is_bus_mute,
        ))
        .method(method(
            "set_bus_solo",
            &[("bus_idx", VariantType::Int), ("enable", VariantType::Bool)],
            VariantType::Nil,
            m_set_bus_solo,
        ))
        .method(method(
            "is_bus_solo",
            &[("bus_idx", VariantType::Int)],
            VariantType::Bool,
            m_is_bus_solo,
        ))
        .method(method(
            "set_bus_bypass_effects",
            &[("bus_idx", VariantType::Int), ("enable", VariantType::Bool)],
            VariantType::Nil,
            m_set_bus_bypass_effects,
        ))
        .method(method(
            "is_bus_bypassing_effects",
            &[("bus_idx", VariantType::Int)],
            VariantType::Bool,
            m_is_bus_bypassing_effects,
        ))
        .method(method(
            "set_bus_send",
            &[("bus_idx", VariantType::Int), ("send", VariantType::String)],
            VariantType::Nil,
            m_set_bus_send,
        ))
        .method(method(
            "get_bus_send",
            &[("bus_idx", VariantType::Int)],
            VariantType::String,
            m_get_bus_send,
        ))
        .method(method_with_defaults(
            "add_bus_effect",
            &[
                ("bus_idx", VariantType::Int),
                ("effect", VariantType::Object),
                ("at_position", VariantType::Int),
            ],
            &[Variant::Int(-1)],
            VariantType::Nil,
            m_add_bus_effect,
        ))
        .method(method(
            "remove_bus_effect",
            &[("bus_idx", VariantType::Int), ("effect_idx", VariantType::Int)],
            VariantType::Nil,
            m_remove_bus_effect,
        ))
        .method(method(
            "get_bus_effect_count",
            &[("bus_idx", VariantType::Int)],
            VariantType::Int,
            m_get_bus_effect_count,
        ))
        .method(method(
            "get_bus_effect",
            &[("bus_idx", VariantType::Int), ("effect_idx", VariantType::Int)],
            VariantType::Object,
            m_get_bus_effect,
        ))
        .method(method(
            "is_bus_effect_enabled",
            &[("bus_idx", VariantType::Int), ("effect_idx", VariantType::Int)],
            VariantType::Bool,
            m_is_bus_effect_enabled,
        ))
        .method(method(
            "set_bus_effect_enabled",
            &[
                ("bus_idx", VariantType::Int),
                ("effect_idx", VariantType::Int),
                ("enabled", VariantType::Bool),
            ],
            VariantType::Nil,
            m_set_bus_effect_enabled,
        ))
        .method(method(
            "swap_bus_effects",
            &[
                ("bus_idx", VariantType::Int),
                ("effect_idx", VariantType::Int),
                ("by_effect_idx", VariantType::Int),
            ],
            VariantType::Nil,
            m_swap_bus_effects,
        ))
        .method(method_with_defaults(
            "get_bus_effect_instance",
            &[
                ("bus_idx", VariantType::Int),
                ("effect_idx", VariantType::Int),
                ("channel", VariantType::Int),
            ],
            &[Variant::Int(0)],
            VariantType::Object,
            m_get_bus_effect_instance,
        ))
        .method(method(
            "get_bus_channels",
            &[("bus_idx", VariantType::Int)],
            VariantType::Int,
            m_get_bus_channels,
        ))
        .method(method(
            "get_bus_peak_volume_left_db",
            &[("bus_idx", VariantType::Int), ("channel", VariantType::Int)],
            VariantType::Float,
            m_get_bus_peak_volume,
        ))
        .method(method(
            "get_bus_peak_volume_right_db",
            &[("bus_idx", VariantType::Int), ("channel", VariantType::Int)],
            VariantType::Float,
            m_get_bus_peak_volume,
        ))
        .method(method(
            "generate_bus_layout",
            &[],
            VariantType::Object,
            m_generate_bus_layout,
        ))
        .method(method(
            "set_bus_layout",
            &[("bus_layout", VariantType::Object)],
            VariantType::Nil,
            m_set_bus_layout,
        ))
        .method(method("get_driver_name", &[], VariantType::String, m_get_driver_name))
        .method(method("get_mix_rate", &[], VariantType::Float, m_get_mix_rate))
        .method(method(
            "get_input_mix_rate",
            &[],
            VariantType::Float,
            m_get_input_mix_rate,
        ))
        .method(method("get_speaker_mode", &[], VariantType::Int, m_get_speaker_mode))
        .method(method(
            "get_input_device_list",
            &[],
            VariantType::PackedStringArray,
            m_empty_string_array,
        ))
        .method(method(
            "get_output_device_list",
            &[],
            VariantType::PackedStringArray,
            m_empty_string_array,
        ))
        .method(method(
            "get_input_frames_available",
            &[],
            VariantType::Int,
            m_zero_int,
        ))
        .method(method(
            "get_input_buffer_length_frames",
            &[],
            VariantType::Int,
            m_zero_int,
        ))
        .method(method(
            "get_input_frames",
            &[("frames", VariantType::Int)],
            VariantType::PackedVector2Array,
            m_empty_frames,
        ))
        .method(method("get_output_latency", &[], VariantType::Float, m_zero_float))
        .method(method(
            "get_time_since_last_mix",
            &[],
            VariantType::Float,
            m_zero_float,
        ))
        .method(method(
            "get_time_to_next_mix",
            &[],
            VariantType::Float,
            m_zero_float,
        ))
        .method(method(
            "register_stream_as_sample",
            &[("stream", VariantType::Object)],
            VariantType::Nil,
            m_register_stream_as_sample,
        ))
        .method(method(
            "is_stream_registered_as_sample",
            &[("stream", VariantType::Object)],
            VariantType::Bool,
            m_is_stream_registered_as_sample,
        ))
        .method(method(
            "set_enable_tagging_used_audio_streams",
            &[("enable", VariantType::Bool)],
            VariantType::Nil,
            m_nil,
        ))
        .method(method(
            "set_input_device_active",
            &[("active", VariantType::Bool)],
            VariantType::Nil,
            m_nil,
        ))
        .method(method("lock", &[], VariantType::Nil, m_nil))
        .method(method("unlock", &[], VariantType::Nil, m_nil))
        .method(method("get_singleton", &[], VariantType::Object, m_get_singleton));
    register_class(server).expect("AudioServer");

    let playback = AudioStreamPlaybackState::register(ClassInfo::new(
        "AudioStreamPlayback",
        Some("RefCounted"),
    ))
    .constructor(|| Box::new(AudioStreamPlaybackState::default()))
    .method(method("_start", &[], VariantType::Nil, m_playback_start))
    .method(method("start", &[], VariantType::Nil, m_playback_start))
    .method(method("_stop", &[], VariantType::Nil, m_playback_stop))
    .method(method("stop", &[], VariantType::Nil, m_playback_stop))
    .method(method(
        "_seek",
        &[("time", VariantType::Float)],
        VariantType::Nil,
        m_playback_seek,
    ))
    .method(method(
        "seek",
        &[("time", VariantType::Float)],
        VariantType::Nil,
        m_playback_seek,
    ))
    .method(method("_is_playing", &[], VariantType::Bool, m_playback_is_playing))
    .method(method("is_playing", &[], VariantType::Bool, m_playback_is_playing))
    .method(method(
        "_get_playback_position",
        &[],
        VariantType::Float,
        m_playback_position,
    ))
    .method(method(
        "get_playback_position",
        &[],
        VariantType::Float,
        m_playback_position,
    ))
    .method(method("_get_loop_count", &[], VariantType::Int, m_playback_loop_count))
    .method(method("get_loop_count", &[], VariantType::Int, m_playback_loop_count))
    .method(method(
        "_mix",
        &[("rate_scale", VariantType::Float), ("frames", VariantType::Int)],
        VariantType::PackedVector2Array,
        m_playback_mix,
    ))
    .method(method(
        "mix_audio",
        &[("rate_scale", VariantType::Float), ("frames", VariantType::Int)],
        VariantType::PackedVector2Array,
        m_playback_mix,
    ))
    .method(method("_tag_used_streams", &[], VariantType::Nil, m_nil))
    .method(method(
        "_get_parameter",
        &[("name", VariantType::String)],
        VariantType::Nil,
        m_nil,
    ))
    .method(method(
        "_set_parameter",
        &[("name", VariantType::String), ("value", VariantType::Nil)],
        VariantType::Nil,
        m_nil,
    ))
    .method(method("get_sample_playback", &[], VariantType::Object, m_nil))
    .method(method(
        "set_sample_playback",
        &[("playback", VariantType::Object)],
        VariantType::Nil,
        m_nil,
    ));
    register_class(playback).expect("AudioStreamPlayback");

    let resampled = ClassInfo::new("AudioStreamPlaybackResampled", Some("AudioStreamPlayback"))
        .constructor(|| Box::new(AudioStreamPlaybackState::default()))
        .method(method(
            "_get_stream_sampling_rate",
            &[],
            VariantType::Float,
            m_resampled_sampling_rate,
        ))
        .method(method(
            "_mix_resampled",
            &[("rate_scale", VariantType::Float), ("frames", VariantType::Int)],
            VariantType::PackedVector2Array,
            m_mix_resampled,
        ))
        .method(method("begin_resample", &[], VariantType::Nil, m_begin_resample));
    register_class(resampled).expect("AudioStreamPlaybackResampled");

    let polyphonic = ClassInfo::new("AudioStreamPlaybackPolyphonic", Some("AudioStreamPlayback"))
        .constructor(|| Box::new(AudioStreamPlaybackState::default()))
        .method(method_with_defaults(
            "play_stream",
            &[
                ("stream", VariantType::Object),
                ("from_offset", VariantType::Float),
                ("volume_db", VariantType::Float),
                ("pitch_scale", VariantType::Float),
            ],
            &[
                Variant::Float(0.0),
                Variant::Float(0.0),
                Variant::Float(1.0),
            ],
            VariantType::Int,
            m_polyphonic_play_stream,
        ))
        .method(method(
            "stop_stream",
            &[("id", VariantType::Int)],
            VariantType::Bool,
            m_polyphonic_stop_stream,
        ))
        .method(method(
            "is_stream_playing",
            &[("id", VariantType::Int)],
            VariantType::Bool,
            m_polyphonic_is_playing,
        ))
        .method(method(
            "set_stream_volume",
            &[("id", VariantType::Int), ("volume_db", VariantType::Float)],
            VariantType::Nil,
            m_polyphonic_set_volume,
        ))
        .method(method(
            "set_stream_pitch_scale",
            &[("id", VariantType::Int), ("pitch_scale", VariantType::Float)],
            VariantType::Nil,
            m_polyphonic_set_pitch,
        ));
    register_class(polyphonic).expect("AudioStreamPlaybackPolyphonic");
}

/// `AudioServer.get_bus_count()` for the nodes that report bus state.
pub fn bus_count() -> i64 {
    with_state(|state| state.buses.len() as i64)
}

/// Bus names in graph order.
pub fn bus_names() -> Vec<String> {
    with_state(|state| state.buses.iter().map(|bus| bus.name.clone()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> std::sync::MutexGuard<'static, ()> {
        let guard = crate::test_serial();
        crate::node::init_node_classes();
        init_audio_server_classes();
        crate::audio::init_audio_classes();
        with_state(|state| {
            state.buses = vec![AudioBus::new("Master", "")];
            state.playbacks.clear();
            state.registered_samples.clear();
        });
        guard
    }

    fn server() -> ObjectHandle {
        Object::new("AudioServer").unwrap()
    }

    use bodot_core::object::ObjectHandle;

    #[test]
    fn bus_graph() {
        let _guard = setup();
        let handle = server();
        let mut object = handle.lock().unwrap();
        assert_eq!(object.call("get_bus_count", &[]).unwrap(), Variant::Int(1));
        assert_eq!(
            object.call("get_bus_name", &[Variant::Int(0)]).unwrap(),
            Variant::String(bodot_core::string::GString::from_utf8("Master"))
        );
        object.call("add_bus", &[Variant::Int(-1)]).unwrap();
        object
            .call("set_bus_name", &[Variant::Int(1), Variant::String(bodot_core::string::GString::from_utf8("Music"))])
            .unwrap();
        assert_eq!(
            object
                .call("get_bus_index", &[Variant::String(bodot_core::string::GString::from_utf8("Music"))])
                .unwrap(),
            Variant::Int(1)
        );
        object
            .call("set_bus_volume_db", &[Variant::Int(1), Variant::Float(6.0)])
            .unwrap();
        let linear = match object.call("get_bus_volume_linear", &[Variant::Int(1)]).unwrap() {
            Variant::Float(linear) => linear,
            other => panic!("unexpected {other:?}"),
        };
        assert!((linear - 1.995).abs() < 0.01, "linear {linear}");
        object
            .call("set_bus_mute", &[Variant::Int(1), Variant::Bool(true)])
            .unwrap();
        assert_eq!(
            object.call("is_bus_mute", &[Variant::Int(1)]).unwrap(),
            Variant::Bool(true)
        );
        object.call("remove_bus", &[Variant::Int(1)]).unwrap();
        assert_eq!(object.call("get_bus_count", &[]).unwrap(), Variant::Int(1));
        assert_eq!(
            object.call("get_driver_name", &[]).unwrap(),
            Variant::String(bodot_core::string::GString::from_utf8("Dummy"))
        );
        assert_eq!(
            object.call("get_mix_rate", &[]).unwrap(),
            Variant::Float(44100.0)
        );
    }

    #[test]
    fn bus_effects() {
        let _guard = setup();
        let effect = Object::new("AudioEffect").unwrap();
        let effect_id = {
            let handle = effect.lock().unwrap();
            handle.get_instance_id().get_id()
        };
        let handle = server();
        let mut object = handle.lock().unwrap();
        object
            .call(
                "add_bus_effect",
                &[Variant::Int(0), Variant::Object(effect_id)],
            )
            .unwrap();
        assert_eq!(
            object
                .call("get_bus_effect_count", &[Variant::Int(0)])
                .unwrap(),
            Variant::Int(1)
        );
        assert_eq!(
            object
                .call("get_bus_effect", &[Variant::Int(0), Variant::Int(0)])
                .unwrap(),
            Variant::Object(effect_id)
        );
        object
            .call(
                "set_bus_effect_enabled",
                &[Variant::Int(0), Variant::Int(0), Variant::Bool(false)],
            )
            .unwrap();
        assert_eq!(
            object
                .call("is_bus_effect_enabled", &[Variant::Int(0), Variant::Int(0)])
                .unwrap(),
            Variant::Bool(false)
        );
        object
            .call("remove_bus_effect", &[Variant::Int(0), Variant::Int(0)])
            .unwrap();
        assert_eq!(
            object
                .call("get_bus_effect_count", &[Variant::Int(0)])
                .unwrap(),
            Variant::Int(0)
        );
    }

    #[test]
    fn playback_registry_and_silence() {
        let _guard = setup();
        let id = register_playback("Master", 0.0, 1.0, 42);
        assert_eq!(playback_count(), 1);
        assert!(unregister_playback(id));
        assert_eq!(playback_count(), 0);

        let playback = Object::new("AudioStreamPlayback").unwrap();
        let mut object = playback.lock().unwrap();
        assert_eq!(
            object.call("is_playing", &[]).unwrap(),
            Variant::Bool(false)
        );
        object.call("start", &[]).unwrap();
        assert_eq!(
            object.call("is_playing", &[]).unwrap(),
            Variant::Bool(true)
        );
        object.call("seek", &[Variant::Float(1.5)]).unwrap();
        assert_eq!(
            object.call("get_playback_position", &[]).unwrap(),
            Variant::Float(1.5)
        );
        match object
            .call("mix_audio", &[Variant::Float(1.0), Variant::Int(8)])
            .unwrap()
        {
            Variant::PackedVector2Array(samples) => assert_eq!(samples.size(), 8),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn singleton_is_stable() {
        let _guard = setup();
        let handle = server();
        let mut object = handle.lock().unwrap();
        let first = object.call("get_singleton", &[]).unwrap();
        let second = object.call("get_singleton", &[]).unwrap();
        assert_eq!(first, second);
        assert!(matches!(first, Variant::Object(_)));
    }
}
