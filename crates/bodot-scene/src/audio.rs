//! Audio resources and players (`scene/audio/*`, `scene/resources/audio_stream_wav.cpp`).
//!
//! There is no audio device or mixer yet: players track playback state
//! (`playing`, position, stream) locally and `AudioStreamWAV` parses real RIFF
//! data, but nothing is rendered. `PARITY_LOG.md` records this.

use crate::node::init_node_classes;
use crate::node_3d::init_node3d_class;
use bodot_core::io::resource_loader::init_resource_classes;
use bodot_core::object::{class_db, method, method_with_defaults, register_class, ClassInfo, Object};
use bodot_core::variant::{Array, Dictionary, PackedByteArray, Variant, VariantType};

crate::prop_class! {
    AudioStreamPlayerState,
    "autoplay", Bool, Variant::Bool(false);
    "bus", String, Variant::String(bodot_core::string::GString::from_utf8("Master"));
    "max_polyphony", Int, Variant::Int(1);
    "mix_target", Int, Variant::Int(0);
    "pitch_scale", Float, Variant::Float(1.0);
    "playback_type", Int, Variant::Int(0);
    "playing", Bool, Variant::Bool(false);
    "stream", Object, Variant::Nil;
    "stream_paused", Bool, Variant::Bool(false);
    "volume_db", Float, Variant::Float(0.0);
    "volume_linear", Float, Variant::Float(1.0);
}

crate::prop_class! {
    AudioStreamPlayer2DState,
    "area_mask", Int, Variant::Int(1);
    "attenuation", Float, Variant::Float(1.0);
    "autoplay", Bool, Variant::Bool(false);
    "bus", String, Variant::String(bodot_core::string::GString::from_utf8("Master"));
    "max_distance", Float, Variant::Float(2000.0);
    "max_polyphony", Int, Variant::Int(1);
    "panning_strength", Float, Variant::Float(1.0);
    "pitch_scale", Float, Variant::Float(1.0);
    "playback_type", Int, Variant::Int(0);
    "playing", Bool, Variant::Bool(false);
    "stream", Object, Variant::Nil;
    "stream_paused", Bool, Variant::Bool(false);
    "volume_db", Float, Variant::Float(0.0);
    "volume_linear", Float, Variant::Float(1.0);
}

crate::prop_class! {
    AudioStreamPlayer3DState,
    "area_mask", Int, Variant::Int(1);
    "attenuation_filter_cutoff_hz", Float, Variant::Float(5000.0);
    "attenuation_filter_db", Float, Variant::Float(-24.0);
    "attenuation_model", Int, Variant::Int(0);
    "autoplay", Bool, Variant::Bool(false);
    "bus", String, Variant::String(bodot_core::string::GString::from_utf8("Master"));
    "doppler_tracking", Int, Variant::Int(0);
    "emission_angle_degrees", Float, Variant::Float(45.0);
    "emission_angle_enabled", Bool, Variant::Bool(false);
    "emission_angle_filter_attenuation_db", Float, Variant::Float(-12.0);
    "max_db", Float, Variant::Float(3.0);
    "max_distance", Float, Variant::Float(0.0);
    "max_polyphony", Int, Variant::Int(1);
    "panning_strength", Float, Variant::Float(1.0);
    "pitch_scale", Float, Variant::Float(1.0);
    "playback_type", Int, Variant::Int(0);
    "playing", Bool, Variant::Bool(false);
    "stream", Object, Variant::Nil;
    "stream_paused", Bool, Variant::Bool(false);
    "unit_size", Float, Variant::Float(10.0);
    "volume_db", Float, Variant::Float(0.0);
    "volume_linear", Float, Variant::Float(1.0);
}

crate::prop_class! {
    AudioStreamWAVState,
    "data", PackedByteArray, Variant::PackedByteArray(PackedByteArray::new());
    "format", Int, Variant::Int(0);
    "loop_begin", Int, Variant::Int(0);
    "loop_end", Int, Variant::Int(0);
    "loop_mode", Int, Variant::Int(0);
    "mix_rate", Int, Variant::Int(44100);
    "stereo", Bool, Variant::Bool(false);
    "tags", Dictionary, Variant::Dictionary(Dictionary::new());
}

crate::prop_class! {
    AudioStreamRandomizerState,
    "playback_mode", Int, Variant::Int(0);
    "random_pitch", Float, Variant::Float(1.0);
    "random_pitch_semitones", Float, Variant::Float(0.0);
    "random_volume_offset_db", Float, Variant::Float(0.0);
    "streams_count", Int, Variant::Int(0);
}

crate::prop_class! {
    AudioListener3DState,
    "doppler_tracking", Int, Variant::Int(0);
}

fn bag_get<S>(object: &Object, name: &str) -> Variant
where
    S: 'static + Send + Sync + HasValues,
{
    object
        .state::<S>()
        .and_then(|state| state.values().get(name).cloned())
        .unwrap_or(Variant::Nil)
}

fn bag_set<S>(object: &mut Object, name: &str, value: Variant)
where
    S: 'static + Send + Sync + HasValues,
{
    if let Some(state) = object.state_mut::<S>() {
        state.values_mut().insert(name.to_string(), value);
    }
}

/// Read-only access to a `prop_class!` bag, used by the shared helpers above.
pub trait HasValues {
    fn values(&self) -> &std::collections::BTreeMap<String, Variant>;
    fn values_mut(&mut self) -> &mut std::collections::BTreeMap<String, Variant>;
}

macro_rules! impl_has_values {
    ($($state:ident),*) => {
        $(
            impl HasValues for $state {
                fn values(&self) -> &std::collections::BTreeMap<String, Variant> {
                    &self.values
                }

                fn values_mut(&mut self) -> &mut std::collections::BTreeMap<String, Variant> {
                    &mut self.values
                }
            }
        )*
    };
}

impl_has_values!(
    AudioStreamPlayerState,
    AudioStreamPlayer2DState,
    AudioStreamPlayer3DState,
    AudioStreamWAVState,
    AudioStreamRandomizerState,
    AudioListener3DState
);

macro_rules! player_methods {
    ($state:ident, $init:ident) => {
        fn $init(builder: ClassInfo) -> ClassInfo {
            builder
                .method(method_with_defaults(
                    "play",
                    &[("from_position", VariantType::Float)],
                    &[Variant::Float(0.0)],
                    VariantType::Nil,
                    |object, args| {
                        let from = args.first().map(|value| value.as_float()).unwrap_or(0.0);
                        let bus = bag_get::<$state>(object, "bus").to_string();
                        if crate::audio_server::bus_count() > 0
                            && !crate::audio_server::bus_names().contains(&bus)
                        {
                            return Err(format!("Bus '{bus}' doesn't exist."));
                        }
                        let stream = match bag_get::<$state>(object, "stream") {
                            Variant::Object(id) => id,
                            _ => 0,
                        };
                        let volume = bag_get::<$state>(object, "volume_db").as_float() as f32;
                        let pitch = bag_get::<$state>(object, "pitch_scale").as_float() as f32;
                        if let Variant::Int(previous) =
                            bag_get::<$state>(object, "playback_server_id")
                        {
                            crate::audio_server::unregister_playback(previous as u64);
                        }
                        let playback_id = crate::audio_server::register_playback(&bus, volume, pitch, stream);
                        let playback = Object::new("AudioStreamPlayback").map(|playback| {
                            let mut handle = playback.lock().unwrap_or_else(|error| error.into_inner());
                            let _ = handle.call("start", &[]);
                            let _ = handle.call("seek", &[Variant::Float(from)]);
                            handle.get_instance_id().get_id()
                        });
                        bag_set::<$state>(
                            object,
                            "playback",
                            playback.map(Variant::Object).unwrap_or(Variant::Nil),
                        );
                        bag_set::<$state>(
                            object,
                            "playback_server_id",
                            Variant::Int(playback_id as i64),
                        );
                        bag_set::<$state>(object, "playing", Variant::Bool(true));
                        bag_set::<$state>(object, "stream_paused", Variant::Bool(false));
                        bag_set::<$state>(object, "playback_position", Variant::Float(from));
                        Ok(Variant::Nil)
                    },
                ))
                .method(method("stop", &[], VariantType::Nil, |object, _args| {
                    if let Variant::Int(server_id) = bag_get::<$state>(object, "playback_server_id") {
                        crate::audio_server::unregister_playback(server_id as u64);
                    }
                    if let Variant::Object(playback_id) = bag_get::<$state>(object, "playback") {
                        if let Some(handle) =
                            bodot_core::object::ObjectDb::get(bodot_core::object::ObjectId::from_raw(playback_id))
                        {
                            let mut playback = handle.lock().unwrap_or_else(|error| error.into_inner());
                            let _ = playback.call("stop", &[]);
                        }
                    }
                    bag_set::<$state>(object, "playing", Variant::Bool(false));
                    bag_set::<$state>(object, "playback_position", Variant::Float(0.0));
                    Ok(Variant::Nil)
                }))
                .method(method(
                    "seek",
                    &[("to_position", VariantType::Float)],
                    VariantType::Nil,
                    |object, args| {
                        let to = args.first().map(|value| value.as_float()).unwrap_or(0.0);
                        if let Variant::Object(playback_id) = bag_get::<$state>(object, "playback") {
                            if let Some(handle) = bodot_core::object::ObjectDb::get(
                                bodot_core::object::ObjectId::from_raw(playback_id),
                            ) {
                                let mut playback =
                                    handle.lock().unwrap_or_else(|error| error.into_inner());
                                let _ = playback.call("seek", &[Variant::Float(to)]);
                            }
                        }
                        bag_set::<$state>(object, "playback_position", Variant::Float(to));
                        Ok(Variant::Nil)
                    },
                ))
                .method(method(
                    "get_playback_position",
                    &[],
                    VariantType::Float,
                    |object, _args| {
                        Ok(bag_get::<$state>(object, "playback_position"))
                    },
                ))
                .method(method(
                    "has_stream_playback",
                    &[],
                    VariantType::Bool,
                    |object, _args| {
                        Ok(Variant::Bool(matches!(
                            bag_get::<$state>(object, "playing"),
                            Variant::Bool(true)
                        )))
                    },
                ))
                .method(method(
                    "get_stream_playback",
                    &[],
                    VariantType::Object,
                    |object, _args| Ok(bag_get::<$state>(object, "playback")),
                ))
        }
    };
}

player_methods!(AudioStreamPlayerState, register_player);
player_methods!(AudioStreamPlayer2DState, register_player_2d);
player_methods!(AudioStreamPlayer3DState, register_player_3d);

fn stream_value(object: &Object, name: &str) -> Variant {
    object
        .state::<AudioStreamWAVState>()
        .and_then(|state| state.values.get(name).cloned())
        .unwrap_or(Variant::Nil)
}

fn set_stream_value(object: &mut Object, name: &str, value: Variant) {
    if let Some(state) = object.state_mut::<AudioStreamWAVState>() {
        state.values.insert(name.to_string(), value);
    }
}

/// Parses a RIFF/WAVE header far enough to fill `format`, `mix_rate` and
/// `stereo`; the sample data is stored verbatim.
fn parse_wav(bytes: &[u8]) -> Option<(i64, i64, bool, Vec<u8>)> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return None;
    }
    let mut offset = 12;
    let mut format = 0;
    let mut mix_rate = 44100;
    let mut stereo = false;
    let mut data = Vec::new();
    while offset + 8 <= bytes.len() {
        let id = &bytes[offset..offset + 4];
        let size = u32::from_le_bytes([
            bytes[offset + 4],
            bytes[offset + 5],
            bytes[offset + 6],
            bytes[offset + 7],
        ]) as usize;
        let body_start = offset + 8;
        let body_end = (body_start + size).min(bytes.len());
        if id == b"fmt " && body_end - body_start >= 16 {
            let audio_format = u16::from_le_bytes([bytes[body_start], bytes[body_start + 1]]);
            let channels = u16::from_le_bytes([bytes[body_start + 2], bytes[body_start + 3]]);
            mix_rate = u32::from_le_bytes([
                bytes[body_start + 4],
                bytes[body_start + 5],
                bytes[body_start + 6],
                bytes[body_start + 7],
            ]) as i64;
            stereo = channels > 1;
            format = match (audio_format, bytes[body_start + 14]) {
                (1, 8) => 0,
                (1, _) => 1,
                (3, _) => 2,
                _ => 0,
            };
        } else if id == b"data" {
            data = bytes[body_start..body_end].to_vec();
        }
        offset = body_start + size + (size & 1);
    }
    Some((format, mix_rate, stereo, data))
}

fn m_wav_load_from_buffer(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let bytes = match args.first() {
        Some(Variant::PackedByteArray(data)) => data.as_slice().to_vec(),
        _ => Vec::new(),
    };
    let Some((format, mix_rate, stereo, data)) = parse_wav(&bytes) else {
        return Err("AudioStreamWAV: unrecognised WAV data".to_string());
    };
    set_stream_value(object, "format", Variant::Int(format));
    set_stream_value(object, "mix_rate", Variant::Int(mix_rate));
    set_stream_value(object, "stereo", Variant::Bool(stereo));
    let mut packed = PackedByteArray::new();
    for byte in data {
        packed.push_back(byte);
    }
    set_stream_value(object, "data", Variant::PackedByteArray(packed));
    Ok(Variant::Nil)
}

fn m_wav_load_from_file(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let path = match args.first() {
        Some(Variant::String(path)) => path.to_string(),
        _ => return Err("AudioStreamWAV: path expected".to_string()),
    };
    let resolved = bodot_core::io::fs::globalize_path(&path);
    let bytes = std::fs::read(&resolved).map_err(|error| format!("AudioStreamWAV: {error}"))?;
    m_wav_load_from_buffer(object, &[Variant::PackedByteArray(pack_bytes(&bytes))])
}

fn pack_bytes(bytes: &[u8]) -> PackedByteArray {
    let mut packed = PackedByteArray::new();
    for byte in bytes {
        packed.push_back(*byte);
    }
    packed
}

fn m_wav_save_to_wav(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let path = match args.first() {
        Some(Variant::String(path)) => path.to_string(),
        _ => return Err("AudioStreamWAV: path expected".to_string()),
    };
    let data = match stream_value(object, "data") {
        Variant::PackedByteArray(data) => data.as_slice().to_vec(),
        _ => Vec::new(),
    };
    let stereo = matches!(stream_value(object, "stereo"), Variant::Bool(true));
    let mix_rate = stream_value(object, "mix_rate").as_int() as u32;
    let format = stream_value(object, "format").as_int();
    let (audio_format, bits): (u16, u16) = match format {
        0 => (1, 8),
        2 => (3, 32),
        _ => (1, 16),
    };
    let channels: u16 = if stereo { 2 } else { 1 };
    let mut out = Vec::with_capacity(44 + data.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&((36 + data.len()) as u32).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&audio_format.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&mix_rate.to_le_bytes());
    out.extend_from_slice(&(mix_rate * channels as u32 * bits as u32 / 8).to_le_bytes());
    out.extend_from_slice(&(channels * bits / 8).to_le_bytes());
    out.extend_from_slice(&bits.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&data);
    let resolved = bodot_core::io::fs::globalize_path(&path);
    std::fs::write(&resolved, &out).map_err(|error| format!("AudioStreamWAV: {error}"))?;
    Ok(Variant::Nil)
}

fn m_wav_get_length(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let data_len = match stream_value(object, "data") {
        Variant::PackedByteArray(data) => data.size(),
        _ => 0,
    };
    let stereo = matches!(stream_value(object, "stereo"), Variant::Bool(true));
    let bytes_per_sample = match stream_value(object, "format").as_int() {
        0 => 1,
        2 => 4,
        _ => 2,
    };
    let mix_rate = stream_value(object, "mix_rate").as_int().max(1);
    let frame_bytes = bytes_per_sample * if stereo { 2 } else { 1 };
    let frames = data_len as i64 / frame_bytes.max(1);
    Ok(Variant::Float(frames as f64 / mix_rate as f64))
}

fn m_stream_length(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    // A bare AudioStream has no samples; subclasses override `get_length`.
    if object.is_class("AudioStreamWAV") {
        return m_wav_get_length(object, &[]);
    }
    Ok(Variant::Float(0.0))
}

fn m_stream_false(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(false))
}

fn m_stream_nil(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Nil)
}

fn m_stream_zero(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(0))
}

fn m_stream_zero_float(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Float(0.0))
}

fn m_stream_name(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::String(bodot_core::string::GString::from_utf8("")))
}

fn m_stream_tags(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Array(Array::new()))
}

fn m_stream_parameter_list(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Array(Array::new()))
}

fn m_stream_generate_sample(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Vector2(bodot_core::math::Vector2::ZERO))
}

fn randomizer_streams(object: &Object) -> Vec<(u64, f64)> {
    let Some(state) = object.state::<AudioStreamRandomizerState>() else {
        return Vec::new();
    };
    let mut streams = Vec::new();
    let count = state.values.get("streams_count").map(|v| v.as_int()).unwrap_or(0);
    for index in 0..count {
        let stream = state
            .values
            .get(&format!("stream_{index}/stream"))
            .and_then(|value| match value {
                Variant::Object(id) => Some(*id),
                _ => None,
            })
            .unwrap_or(0);
        let weight = state
            .values
            .get(&format!("stream_{index}/weight"))
            .map(|value| value.as_float())
            .unwrap_or(1.0);
        streams.push((stream, weight));
    }
    streams
}

fn set_randomizer_streams(object: &mut Object, streams: &[(u64, f64)]) {
    if let Some(state) = object.state_mut::<AudioStreamRandomizerState>() {
        for index in 0..state.values.len() {
            let key = format!("stream_{index}/stream");
            state.values.remove(&key);
        }
        let stale: Vec<String> = state
            .values
            .keys()
            .filter(|key| key.starts_with("stream_"))
            .cloned()
            .collect();
        for key in stale {
            state.values.remove(&key);
        }
        for (index, (stream, weight)) in streams.iter().enumerate() {
            state.values.insert(
                format!("stream_{index}/stream"),
                Variant::Object(*stream),
            );
            state.values.insert(
                format!("stream_{index}/weight"),
                Variant::Float(*weight),
            );
        }
        state
            .values
            .insert("streams_count".to_string(), Variant::Int(streams.len() as i64));
    }
}

fn m_randomizer_add_stream(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let stream = match args.get(1) {
        Some(Variant::Object(id)) => *id,
        _ => 0,
    };
    let weight = args.get(2).map(|value| value.as_float()).unwrap_or(1.0);
    let mut streams = randomizer_streams(object);
    let index = args.first().map(|value| value.as_int()).unwrap_or(-1);
    if index < 0 || index as usize >= streams.len() {
        streams.push((stream, weight));
    } else {
        streams.insert(index as usize, (stream, weight));
    }
    set_randomizer_streams(object, &streams);
    Ok(Variant::Nil)
}

fn m_randomizer_remove_stream(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(-1);
    let mut streams = randomizer_streams(object);
    if index >= 0 && (index as usize) < streams.len() {
        streams.remove(index as usize);
        set_randomizer_streams(object, &streams);
    }
    Ok(Variant::Nil)
}

fn m_randomizer_move_stream(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let from = args.first().map(|value| value.as_int()).unwrap_or(-1);
    let to = args.get(1).map(|value| value.as_int()).unwrap_or(-1);
    let mut streams = randomizer_streams(object);
    if from >= 0
        && to >= 0
        && (from as usize) < streams.len()
        && (to as usize) < streams.len()
    {
        let entry = streams.remove(from as usize);
        streams.insert(to as usize, entry);
        set_randomizer_streams(object, &streams);
    }
    Ok(Variant::Nil)
}

fn m_randomizer_get_stream(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(-1);
    Ok(randomizer_streams(object)
        .get(usize::try_from(index).unwrap_or(usize::MAX))
        .map(|(stream, _)| Variant::Object(*stream))
        .unwrap_or(Variant::Nil))
}

fn m_randomizer_set_stream(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(-1);
    let stream = match args.get(1) {
        Some(Variant::Object(id)) => *id,
        _ => 0,
    };
    let mut streams = randomizer_streams(object);
    if let Some(entry) = usize::try_from(index)
        .ok()
        .and_then(|index| streams.get_mut(index))
    {
        entry.0 = stream;
        set_randomizer_streams(object, &streams);
    }
    Ok(Variant::Nil)
}

fn m_randomizer_get_weight(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(-1);
    Ok(randomizer_streams(object)
        .get(usize::try_from(index).unwrap_or(usize::MAX))
        .map(|(_, weight)| Variant::Float(*weight))
        .unwrap_or(Variant::Float(0.0)))
}

fn m_randomizer_set_weight(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(-1);
    let weight = args.get(1).map(|value| value.as_float()).unwrap_or(0.0);
    let mut streams = randomizer_streams(object);
    if let Some(entry) = usize::try_from(index)
        .ok()
        .and_then(|index| streams.get_mut(index))
    {
        entry.1 = weight;
        set_randomizer_streams(object, &streams);
    }
    Ok(Variant::Nil)
}

fn listener_is_current(object: &Object) -> bool {
    object
        .state::<AudioListener3DState>()
        .and_then(|state| state.values.get("current"))
        .map(|value| value.as_bool())
        .unwrap_or(false)
}

fn m_listener_make_current(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    if let Some(state) = object.state_mut::<AudioListener3DState>() {
        state.values.insert("current".to_string(), Variant::Bool(true));
    }
    Ok(Variant::Nil)
}

fn m_listener_clear_current(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    if let Some(state) = object.state_mut::<AudioListener3DState>() {
        state.values.insert("current".to_string(), Variant::Bool(false));
    }
    Ok(Variant::Nil)
}

fn m_listener_is_current(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(listener_is_current(object)))
}

fn m_listener_transform(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Transform3D(crate::node_3d::global_transform_of(object)))
}

/// Registers the audio resources, players and listeners.
pub fn init_audio_classes() {
    init_node_classes();
    init_node3d_class();
    init_resource_classes();
    if class_db().class_exists("AudioStream") {
        return;
    }
    let stream = ClassInfo::new("AudioStream", Some("Resource"))
        .constructor(|| Box::new(()))
        .method(method("get_length", &[], VariantType::Float, m_stream_length))
        .method(method(
            "is_monophonic",
            &[],
            VariantType::Bool,
            m_stream_false,
        ))
        .method(method(
            "can_be_sampled",
            &[],
            VariantType::Bool,
            m_stream_false,
        ))
        .method(method(
            "instantiate_playback",
            &[],
            VariantType::Object,
            m_stream_nil,
        ))
        .method(method(
            "is_meta_stream",
            &[],
            VariantType::Bool,
            m_stream_false,
        ))
        .method(method("generate_sample", &[], VariantType::Vector2, m_stream_generate_sample))
        .method(method("_get_length", &[], VariantType::Float, m_stream_length))
        .method(method("_get_stream_name", &[], VariantType::String, m_stream_name))
        .method(method("_get_tags", &[], VariantType::Array, m_stream_tags))
        .method(method(
            "_get_parameter_list",
            &[],
            VariantType::Array,
            m_stream_parameter_list,
        ))
        .method(method("_get_bpm", &[], VariantType::Float, m_stream_zero_float))
        .method(method("_get_beat_count", &[], VariantType::Int, m_stream_zero))
        .method(method("_get_bar_beats", &[], VariantType::Int, m_stream_zero))
        .method(method("_has_loop", &[], VariantType::Bool, m_stream_false))
        .method(method(
            "_is_monophonic",
            &[],
            VariantType::Bool,
            m_stream_false,
        ))
        .method(method(
            "_instantiate_playback",
            &[],
            VariantType::Object,
            m_stream_nil,
        ));
    register_class(stream).expect("AudioStream");

    let wav = AudioStreamWAVState::register(ClassInfo::new("AudioStreamWAV", Some("AudioStream")))
        .constructor(|| Box::new(AudioStreamWAVState::default()))
        .method(method(
            "load_from_buffer",
            &[("stream_data", VariantType::PackedByteArray)],
            VariantType::Nil,
            m_wav_load_from_buffer,
        ))
        .method(method(
            "load_from_file",
            &[("path", VariantType::String)],
            VariantType::Nil,
            m_wav_load_from_file,
        ))
        .method(method(
            "save_to_wav",
            &[("path", VariantType::String)],
            VariantType::Nil,
            m_wav_save_to_wav,
        ));
    register_class(wav).expect("AudioStreamWAV");

    let randomizer =
        AudioStreamRandomizerState::register(ClassInfo::new("AudioStreamRandomizer", Some("AudioStream")))
            .constructor(|| Box::new(AudioStreamRandomizerState::default()))
            .method(method_with_defaults(
                "add_stream",
                &[
                    ("index", VariantType::Int),
                    ("stream", VariantType::Object),
                    ("weight", VariantType::Float),
                ],
                &[Variant::Int(-1), Variant::Nil, Variant::Float(1.0)],
                VariantType::Nil,
                m_randomizer_add_stream,
            ))
            .method(method(
                "remove_stream",
                &[("index", VariantType::Int)],
                VariantType::Nil,
                m_randomizer_remove_stream,
            ))
            .method(method(
                "move_stream",
                &[("index_from", VariantType::Int), ("index_to", VariantType::Int)],
                VariantType::Nil,
                m_randomizer_move_stream,
            ))
            .method(method(
                "get_stream",
                &[("index", VariantType::Int)],
                VariantType::Object,
                m_randomizer_get_stream,
            ))
            .method(method(
                "set_stream",
                &[("index", VariantType::Int), ("stream", VariantType::Object)],
                VariantType::Nil,
                m_randomizer_set_stream,
            ))
            .method(method(
                "get_stream_probability_weight",
                &[("index", VariantType::Int)],
                VariantType::Float,
                m_randomizer_get_weight,
            ))
            .method(method(
                "set_stream_probability_weight",
                &[("index", VariantType::Int), ("weight", VariantType::Float)],
                VariantType::Nil,
                m_randomizer_set_weight,
            ));
    register_class(randomizer).expect("AudioStreamRandomizer");

    let player = AudioStreamPlayerState::register(register_player(ClassInfo::new(
        "AudioStreamPlayer",
        Some("Node"),
    )))
    .constructor(|| Box::new(AudioStreamPlayerState::default()));
    register_class(player).expect("AudioStreamPlayer");

    let player_2d = AudioStreamPlayer2DState::register(register_player_2d(ClassInfo::new(
        "AudioStreamPlayer2D",
        Some("Node2D"),
    )))
    .constructor(|| Box::new(AudioStreamPlayer2DState::default()));
    register_class(player_2d).expect("AudioStreamPlayer2D");

    let player_3d = AudioStreamPlayer3DState::register(register_player_3d(ClassInfo::new(
        "AudioStreamPlayer3D",
        Some("Node3D"),
    )))
    .constructor(|| Box::new(AudioStreamPlayer3DState::default()));
    register_class(player_3d).expect("AudioStreamPlayer3D");

    let listener_2d = ClassInfo::new("AudioListener2D", Some("Node2D"))
        .constructor(|| Box::new(AudioListener3DState::default()))
        .method(method("make_current", &[], VariantType::Nil, m_listener_make_current))
        .method(method(
            "clear_current",
            &[],
            VariantType::Nil,
            m_listener_clear_current,
        ))
        .method(method(
            "is_current",
            &[],
            VariantType::Bool,
            m_listener_is_current,
        ));
    register_class(listener_2d).expect("AudioListener2D");

    let listener_3d = AudioListener3DState::register(ClassInfo::new("AudioListener3D", Some("Node3D")))
        .constructor(|| Box::new(AudioListener3DState::default()))
        .method(method("make_current", &[], VariantType::Nil, m_listener_make_current))
        .method(method(
            "clear_current",
            &[],
            VariantType::Nil,
            m_listener_clear_current,
        ))
        .method(method(
            "is_current",
            &[],
            VariantType::Bool,
            m_listener_is_current,
        ))
        .method(method(
            "get_listener_transform",
            &[],
            VariantType::Transform3D,
            m_listener_transform,
        ));
    register_class(listener_3d).expect("AudioListener3D");

    register_class(ClassInfo::new("AudioEffect", Some("Resource")).constructor(|| Box::new(())))
        .expect("AudioEffect");
    register_class(
        ClassInfo::new("AudioBusLayout", Some("Resource")).constructor(|| Box::new(())),
    )
    .expect("AudioBusLayout");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> std::sync::MutexGuard<'static, ()> {
        let guard = crate::test_serial();
        crate::node::init_node_classes();
        init_audio_classes();
        crate::audio_server::init_audio_server_classes();
        guard
    }

    #[test]
    fn player_playback_state() {
        let _guard = setup();
        let node = Object::new("AudioStreamPlayer").unwrap();
        let mut object = node.lock().unwrap();
        assert_eq!(
            object.get("bus"),
            Variant::String(bodot_core::string::GString::from_utf8("Master"))
        );
        assert_eq!(object.get("volume_db"), Variant::Float(0.0));
        assert_eq!(
            object.call("has_stream_playback", &[]).unwrap(),
            Variant::Bool(false)
        );
        object.call("play", &[Variant::Float(0.5)]).unwrap();
        assert_eq!(
            object.call("has_stream_playback", &[]).unwrap(),
            Variant::Bool(true)
        );
        assert_eq!(
            object.call("get_playback_position", &[]).unwrap(),
            Variant::Float(0.5)
        );
        object.call("seek", &[Variant::Float(2.0)]).unwrap();
        assert_eq!(
            object.call("get_playback_position", &[]).unwrap(),
            Variant::Float(2.0)
        );
        object.call("stop", &[]).unwrap();
        assert_eq!(
            object.call("get_playback_position", &[]).unwrap(),
            Variant::Float(0.0)
        );
    }

    #[test]
    fn player_registers_with_the_server() {
        let _guard = setup();
        let node = Object::new("AudioStreamPlayer").unwrap();
        let mut object = node.lock().unwrap();
        assert_eq!(crate::audio_server::playback_count(), 0);
        object.call("play", &[Variant::Float(0.0)]).unwrap();
        assert_eq!(crate::audio_server::playback_count(), 1);
        match object.call("get_stream_playback", &[]).unwrap() {
            Variant::Object(_) => {}
            other => panic!("expected a playback object, got {other:?}"),
        }
        object.call("stop", &[]).unwrap();
        assert_eq!(crate::audio_server::playback_count(), 0);
        assert_eq!(
            object.call("has_stream_playback", &[]).unwrap(),
            Variant::Bool(false)
        );
        object.set(
            "bus",
            Variant::String(bodot_core::string::GString::from_utf8("Missing")),
        );
        assert!(object.call("play", &[Variant::Float(0.0)]).is_err());
    }

    #[test]
    fn wav_round_trip() {
        let _guard = setup();
        let node = Object::new("AudioStreamWAV").unwrap();
        let mut object = node.lock().unwrap();
        object.set("format", Variant::Int(1));
        object.set("mix_rate", Variant::Int(8000));
        object.set("stereo", Variant::Bool(false));
        let mut data = PackedByteArray::new();
        for _ in 0..16000 {
            data.push_back(0);
        }
        object.set("data", Variant::PackedByteArray(data));
        assert_eq!(
            object.call("get_length", &[]).unwrap(),
            Variant::Float(1.0)
        );
        let mut header = Vec::new();
        header.extend_from_slice(b"RIFF");
        header.extend_from_slice(&36u32.to_le_bytes());
        header.extend_from_slice(b"WAVEfmt ");
        header.extend_from_slice(&16u32.to_le_bytes());
        header.extend_from_slice(&1u16.to_le_bytes());
        header.extend_from_slice(&2u16.to_le_bytes());
        header.extend_from_slice(&22050u32.to_le_bytes());
        header.extend_from_slice(&88200u32.to_le_bytes());
        header.extend_from_slice(&4u16.to_le_bytes());
        header.extend_from_slice(&16u16.to_le_bytes());
        header.extend_from_slice(b"data");
        header.extend_from_slice(&0u32.to_le_bytes());
        object
            .call(
                "load_from_buffer",
                &[Variant::PackedByteArray(pack_bytes(&header))],
            )
            .unwrap();
        assert_eq!(object.get("mix_rate"), Variant::Int(22050));
        assert_eq!(object.get("stereo"), Variant::Bool(true));
        assert_eq!(object.get("format"), Variant::Int(1));
    }

    #[test]
    fn randomizer_stream_list() {
        let _guard = setup();
        let stream = Object::new("AudioStream").unwrap();
        let id = {
            let handle = stream.lock().unwrap();
            handle.get_instance_id().get_id()
        };
        let node = Object::new("AudioStreamRandomizer").unwrap();
        let mut object = node.lock().unwrap();
        object
            .call(
                "add_stream",
                &[Variant::Int(-1), Variant::Object(id), Variant::Float(2.0)],
            )
            .unwrap();
        assert_eq!(object.get("streams_count"), Variant::Int(1));
        assert_eq!(
            object.call("get_stream", &[Variant::Int(0)]).unwrap(),
            Variant::Object(id)
        );
        assert_eq!(
            object
                .call("get_stream_probability_weight", &[Variant::Int(0)])
                .unwrap(),
            Variant::Float(2.0)
        );
        object
            .call(
                "set_stream_probability_weight",
                &[Variant::Int(0), Variant::Float(0.5)],
            )
            .unwrap();
        assert_eq!(
            object
                .call("get_stream_probability_weight", &[Variant::Int(0)])
                .unwrap(),
            Variant::Float(0.5)
        );
        object
            .call("remove_stream", &[Variant::Int(0)])
            .unwrap();
        assert_eq!(object.get("streams_count"), Variant::Int(0));
    }

    #[test]
    fn listener_current_flag() {
        let _guard = setup();
        let node = Object::new("AudioListener3D").unwrap();
        let mut object = node.lock().unwrap();
        assert_eq!(object.get("doppler_tracking"), Variant::Int(0));
        object.call("make_current", &[]).unwrap();
        assert_eq!(
            object.call("is_current", &[]).unwrap(),
            Variant::Bool(true)
        );
        object.call("clear_current", &[]).unwrap();
        assert_eq!(
            object.call("is_current", &[]).unwrap(),
            Variant::Bool(false)
        );
    }
}
