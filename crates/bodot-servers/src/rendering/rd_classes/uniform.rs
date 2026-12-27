//! `RDUniform` (`servers/rendering/rendering_device_binds.h`).

use bodot_core::object::{method, property, register_class, ClassInfo, Object};
use bodot_core::rid::Rid;
use bodot_core::variant::{Array, Variant, VariantType};

use super::int_property;

#[derive(Clone, Debug, PartialEq)]
pub struct RdUniform {
    pub uniform_type: i64,
    pub binding: i64,
    pub ids: Vec<Rid>,
}

impl Default for RdUniform {
    fn default() -> Self {
        Self {
            uniform_type: 3,
            binding: 0,
            ids: Vec::new(),
        }
    }
}

int_property!(RdUniform, uniform_type, get_uniform_type, set_uniform_type);
int_property!(RdUniform, binding, get_binding, set_binding);

fn m_add_id(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let Some(Variant::Rid(rid)) = args.first() else {
        return Err("RDUniform.add_id expects a RID".to_string());
    };
    let state = object
        .state_mut::<RdUniform>()
        .ok_or_else(|| "RDUniform state is missing".to_string())?;
    state.ids.push(*rid);
    Ok(Variant::Nil)
}

fn m_clear_ids(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let state = object
        .state_mut::<RdUniform>()
        .ok_or_else(|| "RDUniform state is missing".to_string())?;
    state.ids.clear();
    Ok(Variant::Nil)
}

fn m_get_ids(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let state = object
        .state::<RdUniform>()
        .ok_or_else(|| "RDUniform state is missing".to_string())?;
    Ok(Variant::Array(Array::from_vec(
        state.ids.iter().map(|rid| Variant::Rid(*rid)).collect(),
    )))
}

pub(super) fn register() {
    register_class(
        ClassInfo::new("RDUniform", Some("RefCounted"))
            .constructor(|| Box::new(RdUniform::default()))
            .method(method(
                "add_id",
                &[("id", VariantType::Rid)],
                VariantType::Nil,
                m_add_id,
            ))
            .method(method("clear_ids", &[], VariantType::Nil, m_clear_ids))
            .method(method("get_ids", &[], VariantType::Array, m_get_ids))
            .property(property(
                "uniform_type",
                VariantType::Int,
                get_uniform_type,
                set_uniform_type,
            ))
            .property(property(
                "binding",
                VariantType::Int,
                get_binding,
                set_binding,
            )),
    )
    .expect("RDUniform registers");
}
