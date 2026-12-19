//! `prop_class!`: one table per class drives its state, defaults and property
//! registrations.
//!
//! ```ignore
//! prop_class! {
//!     MyNodeState,
//!     "speed", Float, Variant::Float(1.0);
//! }
//! ```
//!
//! The state type must be named `<Class>State`; the manifest scanner attributes
//! the table to the class of the same name without the suffix.

#[macro_export]
macro_rules! prop_class {
    ($state:ident, $($name:literal, $ty:ident, $default:expr;)*) => {
        #[derive(Clone, Debug)]
        pub struct $state {
            pub values: std::collections::BTreeMap<String, bodot_core::variant::Variant>,
        }

        impl Default for $state {
            fn default() -> Self {
                let mut values = std::collections::BTreeMap::new();
                $(values.insert($name.to_string(), $default);)*
                Self { values }
            }
        }

        impl $state {
            /// Every property the class registers, in manifest order.
            pub const PROPERTIES: &'static [(&'static str, bodot_core::variant::VariantType)] =
                &[$(($name, bodot_core::variant::VariantType::$ty)),*];

            fn register(builder: bodot_core::object::ClassInfo) -> bodot_core::object::ClassInfo {
                $(
                    let builder = builder.property(bodot_core::object::property(
                        $name,
                        bodot_core::variant::VariantType::$ty,
                        |object: &bodot_core::object::Object| {
                            object
                                .state::<$state>()
                                .and_then(|state| state.values.get($name).cloned())
                                .unwrap_or(bodot_core::variant::Variant::Nil)
                        },
                        |object: &mut bodot_core::object::Object, value| {
                            if let Some(state) = object.state_mut::<$state>() {
                                state.values.insert($name.to_string(), value);
                            }
                        },
                    ));
                )*
                builder
            }
        }
    };
}

