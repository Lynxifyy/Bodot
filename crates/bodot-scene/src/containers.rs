//! `Container` and its layout subclasses, mirroring `scene/gui/container.cpp`,
//! `box_container.cpp`, `center_container.cpp` and `margin_container.cpp`.

use std::sync::OnceLock;

use bodot_core::math::{Rect2, Vector2};
use bodot_core::object::{
    class_db, method, register_class, ClassInfo, CtorFn, Object, PropertyDef, PropertyInfo,
};
use bodot_core::variant::{Variant, VariantType};

use crate::control::{self, ControlState, NOTIFICATION_RESIZED};

pub const NOTIFICATION_SORT_CHILDREN: i32 = 50;

pub const SIZE_SHRINK_BEGIN: i64 = 0;
pub const SIZE_FILL: i64 = 1;
pub const SIZE_EXPAND: i64 = 2;
pub const SIZE_EXPAND_FILL: i64 = 3;
pub const SIZE_SHRINK_CENTER: i64 = 4;
pub const SIZE_SHRINK_END: i64 = 8;

pub const ALIGNMENT_BEGIN: i64 = 0;
pub const ALIGNMENT_CENTER: i64 = 1;
pub const ALIGNMENT_END: i64 = 2;

#[derive(Clone, Copy, Default)]
pub struct ContainerState {
    pub sort_pending: bool,
}

#[derive(Clone, Copy)]
pub struct BoxContainerState {
    pub vertical: bool,
    pub separation: f32,
    pub alignment: i64,
}

#[derive(Clone, Copy, Default)]
pub struct CenterContainerState {
    pub use_top_left: bool,
}

#[derive(Clone, Copy, Default)]
pub struct MarginContainerState {
    pub margins: [f32; 4],
}

pub fn init_container_classes() {
    crate::node::init_node_classes();
    register_container_class();
}

pub(crate) fn register_container_class() {
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        if !class_db().class_exists("Container") {
            let builder = ClassInfo::new("Container", Some("Control"))
                .constructor(|| Box::new(ContainerState::default()))
                .notification_handler(container_notification)
                .method(method("queue_sort", &[], VariantType::Nil, m_queue_sort))
                .method(method(
                    "fit_child_in_rect",
                    &[("child", VariantType::Object), ("rect", VariantType::Rect2)],
                    VariantType::Nil,
                    m_fit_child_in_rect,
                ));
            register_class(builder).unwrap();
        }
        register_box_container_class();
        register_center_container_class();
        register_margin_container_class();
    });
}

fn register_box_container_class() {
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        if !class_db().class_exists("BoxContainer") {
            let builder = ClassInfo::new("BoxContainer", Some("Container"))
                .constructor(|| {
                    Box::new(BoxContainerState {
                        vertical: false,
                        separation: 4.0,
                        alignment: ALIGNMENT_BEGIN,
                    })
                })
                .notification_handler(box_notification)
                .property(PropertyDef {
                    info: PropertyInfo::new("vertical", VariantType::Bool),
                    getter: Some(get_vertical),
                    setter: Some(set_vertical),
                    default: Some(Variant::Bool(false)),
                })
                .property(PropertyDef {
                    info: PropertyInfo::new("separation", VariantType::Int),
                    getter: Some(get_separation),
                    setter: Some(set_separation),
                    default: Some(Variant::Int(4)),
                })
                .property(PropertyDef {
                    info: PropertyInfo::new("alignment", VariantType::Int),
                    getter: Some(get_alignment),
                    setter: Some(set_alignment),
                    default: Some(Variant::Int(ALIGNMENT_BEGIN)),
                });
            register_class(builder).unwrap();
        }
        for (name, ctor) in [
            ("VBoxContainer", vbox_ctor as CtorFn),
            ("HBoxContainer", hbox_ctor as CtorFn),
        ] {
            if class_db().class_exists(name) {
                continue;
            }
            let builder = ClassInfo::new(name, Some("BoxContainer")).constructor(ctor);
            register_class(builder).unwrap();
        }
    });
}

fn vbox_ctor() -> Box<dyn std::any::Any + Send + Sync> {
    Box::new(BoxContainerState {
        vertical: true,
        separation: 4.0,
        alignment: ALIGNMENT_BEGIN,
    })
}

fn hbox_ctor() -> Box<dyn std::any::Any + Send + Sync> {
    Box::new(BoxContainerState {
        vertical: false,
        separation: 4.0,
        alignment: ALIGNMENT_BEGIN,
    })
}

fn register_center_container_class() {
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        if class_db().class_exists("CenterContainer") {
            return;
        }
        let builder = ClassInfo::new("CenterContainer", Some("Container"))
            .constructor(|| Box::new(CenterContainerState::default()))
            .notification_handler(center_notification)
            .property(PropertyDef {
                info: PropertyInfo::new("use_top_left", VariantType::Bool),
                getter: Some(get_use_top_left),
                setter: Some(set_use_top_left),
                default: Some(Variant::Bool(false)),
            });
        register_class(builder).unwrap();
    });
}

fn register_margin_container_class() {
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        if class_db().class_exists("MarginContainer") {
            return;
        }
        let builder = ClassInfo::new("MarginContainer", Some("Container"))
            .constructor(|| Box::new(MarginContainerState::default()))
            .notification_handler(margin_notification)
            .property(PropertyDef {
                info: PropertyInfo::new("margin_left", VariantType::Int),
                getter: Some(get_margin_left),
                setter: Some(set_margin_left),
                default: Some(Variant::Int(0)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("margin_top", VariantType::Int),
                getter: Some(get_margin_top),
                setter: Some(set_margin_top),
                default: Some(Variant::Int(0)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("margin_right", VariantType::Int),
                getter: Some(get_margin_right),
                setter: Some(set_margin_right),
                default: Some(Variant::Int(0)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("margin_bottom", VariantType::Int),
                getter: Some(get_margin_bottom),
                setter: Some(set_margin_bottom),
                default: Some(Variant::Int(0)),
            });
        register_class(builder).unwrap();
    });
}

fn control_children(object: &Object) -> Vec<u64> {
    object
        .node()
        .map(|node| node.children.clone())
        .unwrap_or_default()
}

fn is_control(handle: &bodot_core::object::ObjectHandle) -> bool {
    handle
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .state::<ControlState>()
        .is_some()
}

fn with_child_control(id: u64, f: impl FnOnce(&mut Object)) {
    let Some(handle) = crate::node::handle_of(id) else {
        return;
    };
    let mut child = handle.lock().unwrap_or_else(|e| e.into_inner());
    if child.state::<ControlState>().is_some() {
        f(&mut child);
    }
}

fn child_rect(child: &Object) -> Rect2 {
    child
        .state::<ControlState>()
        .map(|s| Rect2::new(s.pos_cache, s.size_cache))
        .unwrap_or_else(|| Rect2::new(Vector2::ZERO, Vector2::ZERO))
}

fn child_flags(child: &Object, horizontal: bool) -> i64 {
    child
        .state::<ControlState>()
        .map(|s| {
            if horizontal {
                s.size_flags_horizontal
            } else {
                s.size_flags_vertical
            }
        })
        .unwrap_or(SIZE_FILL)
}

fn child_stretch_ratio(child: &Object) -> f32 {
    child
        .state::<ControlState>()
        .map(|s| s.stretch_ratio)
        .unwrap_or(1.0)
}

fn container_rect(object: &Object) -> Rect2 {
    object
        .state::<ControlState>()
        .map(|s| Rect2::new(s.pos_cache, s.size_cache))
        .unwrap_or_else(|| Rect2::new(Vector2::ZERO, Vector2::ZERO))
}

/// `Container::fit_child_in_rect`, without the desired-size bound: we have no
/// `get_bound_desired_size` yet, so the child's current rect plays that role.
pub(crate) fn fit_child_in_rect(child: &mut Object, rect: Rect2) {
    let Some(mut state) = child.state::<ControlState>().copied() else {
        return;
    };
    let min = state.custom_minimum_size;
    let desired = state.size_cache;
    let mut r = rect;
    let h_flags = state.size_flags_horizontal;
    let v_flags = state.size_flags_vertical;

    if h_flags & SIZE_FILL == 0 {
        let width = min.x.max(desired.x.min(r.size.x));
        if h_flags & SIZE_SHRINK_END != 0 {
            r.position.x += r.size.x - width;
        } else if h_flags & SIZE_SHRINK_CENTER != 0 {
            r.position.x += ((r.size.x - width) / 2.0).floor();
        }
        r.size.x = width;
    }
    if v_flags & SIZE_FILL == 0 {
        let height = min.y.max(desired.y.min(r.size.y));
        if v_flags & SIZE_SHRINK_END != 0 {
            r.position.y += r.size.y - height;
        } else if v_flags & SIZE_SHRINK_CENTER != 0 {
            r.position.y += ((r.size.y - height) / 2.0).floor();
        }
        r.size.y = height;
    }

    state.pos_cache = r.position;
    state.size_cache = r.size;
    state.anchor = [0.0; 4];
    state.offset = [
        r.position.x,
        r.position.y,
        r.position.x + r.size.x,
        r.position.y + r.size.y,
    ];
    state.rotation = 0.0;
    state.scale = Vector2::ONE;
    if let Some(state_mut) = child.state_mut::<ControlState>() {
        *state_mut = state;
    }
}

fn container_notification(object: &mut Object, what: i32) {
    if what == NOTIFICATION_RESIZED {
        object.notification(NOTIFICATION_SORT_CHILDREN);
    }
}

fn box_notification(object: &mut Object, what: i32) {
    if what == NOTIFICATION_RESIZED || what == NOTIFICATION_SORT_CHILDREN {
        resort_box(object);
    }
}

fn center_notification(object: &mut Object, what: i32) {
    if what == NOTIFICATION_RESIZED || what == NOTIFICATION_SORT_CHILDREN {
        resort_center(object);
    }
}

fn margin_notification(object: &mut Object, what: i32) {
    if what == NOTIFICATION_RESIZED || what == NOTIFICATION_SORT_CHILDREN {
        resort_margin(object);
    }
}

/// `BoxContainer::_resort`: minimum sizes, growth toward desired sizes, then
/// `SIZE_EXPAND` sharing by stretch ratio, separation and alignment.
pub(crate) fn resort_box(object: &mut Object) {
    let Some(state) = object.state::<BoxContainerState>().copied() else {
        return;
    };
    let container = container_rect(object);
    let children: Vec<u64> = control_children(object)
        .into_iter()
        .filter(|id| crate::node::handle_of(*id).map(|h| is_control(&h)).unwrap_or(false))
        .collect();
    if children.is_empty() {
        return;
    }
    let vertical = state.vertical;
    let main = |v: Vector2| if vertical { v.y } else { v.x };
    let cross = |v: Vector2| if vertical { v.x } else { v.y };

    let mut mins = Vec::with_capacity(children.len());
    let mut wants = Vec::with_capacity(children.len());
    let mut ratios = Vec::with_capacity(children.len());
    let mut expands = Vec::with_capacity(children.len());
    let mut total_min = 0.0f32;
    let mut total_extra = 0.0f32;
    let mut total_ratio = 0.0f32;
    for id in &children {
        let Some(handle) = crate::node::handle_of(*id) else {
            continue;
        };
        let child = handle.lock().unwrap_or_else(|e| e.into_inner());
        let min = control::minimum_size(&child);
        let want = child_rect(&child).size.max(min);
        let expand = child_flags(&child, !vertical) & SIZE_EXPAND != 0;
        let ratio = if expand { child_stretch_ratio(&child) } else { 0.0 };
        total_min += main(min);
        total_extra += (main(want) - main(min)).max(0.0);
        total_ratio += ratio;
        mins.push(main(min));
        wants.push(main(want));
        expands.push(expand);
        ratios.push(ratio);
    }

    let max_space = main(container.size) - state.separation * (children.len() as f32 - 1.0);
    let mut stretch_diff = (max_space - total_min).max(0.0);
    let mut sizes = mins.clone();

    if stretch_diff > 0.0 && total_extra > 0.0 {
        let share = (stretch_diff / total_extra).min(1.0);
        for i in 0..children.len() {
            let extra = ((wants[i] - mins[i]) * share).floor();
            sizes[i] += extra;
            if expands[i] {
                mins[i] += extra;
            } else {
                stretch_diff -= extra;
            }
        }
    }
    // Remaining space is measured after stage 1, otherwise the desired-size growth is
    // handed out twice.
    let remaining = (max_space - sizes.iter().sum::<f32>()).max(0.0);
    if total_ratio > 0.0 && remaining > 0.0 {
        for i in 0..children.len() {
            if expands[i] {
                sizes[i] += (remaining * ratios[i] / total_ratio).floor();
            }
        }
    }

    let used = sizes.iter().sum::<f32>() + state.separation * (children.len() as f32 - 1.0);
    let leftover = (main(container.size) - used).max(0.0);
    let mut offset = match state.alignment {
        ALIGNMENT_CENTER => leftover / 2.0,
        ALIGNMENT_END => leftover,
        _ => 0.0,
    };

    for (i, id) in children.iter().enumerate() {
        let rect = if vertical {
            Rect2::new(
                Vector2::new(0.0, offset),
                Vector2::new(cross(container.size), sizes[i]),
            )
        } else {
            Rect2::new(
                Vector2::new(offset, 0.0),
                Vector2::new(sizes[i], cross(container.size)),
            )
        };
        with_child_control(*id, |child| fit_child_in_rect(child, rect));
        offset += sizes[i] + state.separation;
    }
}

fn resort_center(object: &mut Object) {
    let Some(state) = object.state::<CenterContainerState>().copied() else {
        return;
    };
    let container = container_rect(object);
    for id in control_children(object) {
        let rect = {
            let Some(handle) = crate::node::handle_of(id) else {
                continue;
            };
            let child = handle.lock().unwrap_or_else(|e| e.into_inner());
            if child.state::<ControlState>().is_none() {
                continue;
            }
            let min = control::minimum_size(&child);
            let position = if state.use_top_left {
                Vector2::ZERO
            } else {
                Vector2::new(
                    ((container.size.x - min.x) / 2.0).floor(),
                    ((container.size.y - min.y) / 2.0).floor(),
                )
            };
            Rect2::new(position, min)
        };
        with_child_control(id, |child| fit_child_in_rect(child, rect));
    }
}

fn resort_margin(object: &mut Object) {
    let Some(state) = object.state::<MarginContainerState>().copied() else {
        return;
    };
    let container = container_rect(object);
    let rect = Rect2::new(
        Vector2::new(state.margins[0], state.margins[1]),
        Vector2::new(
            (container.size.x - state.margins[0] - state.margins[2]).max(0.0),
            (container.size.y - state.margins[1] - state.margins[3]).max(0.0),
        ),
    );
    for id in control_children(object) {
        with_child_control(id, |child| fit_child_in_rect(child, rect));
    }
}

fn m_queue_sort(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    // The sort queue is not implemented yet; sorting is synchronous.
    object.notification(NOTIFICATION_SORT_CHILDREN);
    Ok(Variant::Nil)
}

fn m_fit_child_in_rect(
    object: &mut Object,
    args: &[Variant],
) -> std::result::Result<Variant, String> {
    let Some(Variant::Object(id)) = args.first() else {
        return Err("fit_child_in_rect: expected a child".to_string());
    };
    let Some(Variant::Rect2(rect)) = args.get(1) else {
        return Err("fit_child_in_rect: expected a Rect2".to_string());
    };
    let child = crate::node::handle_of(*id)
        .ok_or_else(|| "fit_child_in_rect: child not found".to_string())?;
    let parent_id = child
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .node()
        .and_then(|n| n.parent);
    if parent_id != Some(object.get_instance_id().get_id()) {
        return Err("fit_child_in_rect: child is not a child of this container".to_string());
    }
    let mut child_obj = child.lock().unwrap_or_else(|e| e.into_inner());
    fit_child_in_rect(&mut child_obj, *rect);
    Ok(Variant::Nil)
}

fn get_vertical(object: &Object) -> Variant {
    Variant::Bool(
        object
            .state::<BoxContainerState>()
            .map(|s| s.vertical)
            .unwrap_or(false),
    )
}

fn set_vertical(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<BoxContainerState>() {
        state.vertical = value.as_bool();
    }
}

fn get_separation(object: &Object) -> Variant {
    Variant::Int(
        object
            .state::<BoxContainerState>()
            .map(|s| s.separation as i64)
            .unwrap_or(4),
    )
}

fn set_separation(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<BoxContainerState>() {
        state.separation = value.as_int() as f32;
    }
}

fn get_alignment(object: &Object) -> Variant {
    Variant::Int(
        object
            .state::<BoxContainerState>()
            .map(|s| s.alignment)
            .unwrap_or(0),
    )
}

fn set_alignment(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<BoxContainerState>() {
        state.alignment = value.as_int();
    }
}

fn get_use_top_left(object: &Object) -> Variant {
    Variant::Bool(
        object
            .state::<CenterContainerState>()
            .map(|s| s.use_top_left)
            .unwrap_or(false),
    )
}

fn set_use_top_left(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<CenterContainerState>() {
        state.use_top_left = value.as_bool();
    }
}

macro_rules! margin_accessor {
    ($get:ident, $set:ident, $index:expr) => {
        fn $get(object: &Object) -> Variant {
            Variant::Int(
                object
                    .state::<MarginContainerState>()
                    .map(|s| s.margins[$index] as i64)
                    .unwrap_or(0),
            )
        }

        fn $set(object: &mut Object, value: Variant) {
            if let Some(state) = object.state_mut::<MarginContainerState>() {
                state.margins[$index] = value.as_int() as f32;
            }
        }
    };
}

margin_accessor!(get_margin_left, set_margin_left, 0);
margin_accessor!(get_margin_top, set_margin_top, 1);
margin_accessor!(get_margin_right, set_margin_right, 2);
margin_accessor!(get_margin_bottom, set_margin_bottom, 3);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node::{attach_child, make_node, set_in_tree};
    use bodot_core::object::ObjectHandle;

    fn v2(x: f32, y: f32) -> Variant {
        Variant::Vector2(Vector2::new(x, y))
    }

    fn rect_of(handle: &ObjectHandle) -> Rect2 {
        let mut obj = handle.lock().unwrap();
        match obj.call("get_rect", &[]).unwrap() {
            Variant::Rect2(r) => r,
            other => panic!("expected Rect2, got {other:?}"),
        }
    }

    fn approx(a: Vector2, b: Vector2) -> bool {
        (a - b).length() < 0.001
    }

    fn container_with_children(
        class: &str,
        size: Vector2,
        children: &[(Vector2, i64)],
    ) -> (ObjectHandle, Vec<ObjectHandle>) {
        crate::containers::init_container_classes();
        let container = make_node(class, "Container").unwrap();
        set_in_tree(&container, true);
        let mut handles = Vec::new();
        for (i, (min, flags)) in children.iter().enumerate() {
            let child = make_node("Control", &format!("Child{i}")).unwrap();
            {
                let mut child_obj = child.lock().unwrap();
                child_obj.set("custom_minimum_size", Variant::Vector2(*min));
                child_obj.set("size_flags_vertical", Variant::Int(*flags));
            }
            container
                .lock()
                .unwrap()
                .call("add_child", &[Variant::Object(crate::node::id_of(&child))])
                .unwrap();
            handles.push(child);
        }
        {
            let mut container_obj = container.lock().unwrap();
            container_obj.set("size", Variant::Vector2(size));
        }
        (container, handles)
    }

    #[test]
    fn vbox_stacks_children_with_separation() {
        let (_container, children) = container_with_children(
            "VBoxContainer",
            Vector2::new(100.0, 100.0),
            &[(Vector2::new(10.0, 20.0), SIZE_FILL), (Vector2::new(10.0, 30.0), SIZE_FILL)],
        );
        let first = rect_of(&children[0]);
        assert!(approx(first.position, Vector2::ZERO), "got {first:?}");
        assert!(approx(first.size, Vector2::new(100.0, 20.0)), "got {first:?}");
        let second = rect_of(&children[1]);
        assert!(approx(second.position, Vector2::new(0.0, 24.0)), "got {second:?}");
        assert!(approx(second.size, Vector2::new(100.0, 30.0)), "got {second:?}");
    }

    #[test]
    fn vbox_expander_takes_remaining_space() {
        let (_container, children) = container_with_children(
            "VBoxContainer",
            Vector2::new(100.0, 100.0),
            &[
                (Vector2::new(10.0, 20.0), SIZE_FILL),
                (Vector2::new(10.0, 30.0), SIZE_EXPAND_FILL),
            ],
        );
        let second = rect_of(&children[1]);
        // 100 - 20 - 30 - 4 = 46 extra for the expander.
        assert!(approx(second.size, Vector2::new(100.0, 76.0)), "got {second:?}");
    }

    #[test]
    fn hbox_alignment_end_offsets_children() {
        let (_container, children) = container_with_children(
            "HBoxContainer",
            Vector2::new(100.0, 50.0),
            &[
                (Vector2::new(10.0, 10.0), SIZE_FILL),
                (Vector2::new(20.0, 10.0), SIZE_FILL),
            ],
        );
        {
            let mut container = _container.lock().unwrap();
            container.set("alignment", Variant::Int(ALIGNMENT_END));
            container.notification(NOTIFICATION_SORT_CHILDREN);
        }
        let first = rect_of(&children[0]);
        assert!(approx(first.position, Vector2::new(66.0, 0.0)), "got {first:?}");
    }

    #[test]
    fn center_and_margin_containers_place_children() {
        crate::containers::init_container_classes();
        let center = make_node("CenterContainer", "Center").unwrap();
        set_in_tree(&center, true);
        let child = make_node("Control", "Child").unwrap();
        child
            .lock()
            .unwrap()
            .set("custom_minimum_size", Variant::Vector2(Vector2::new(20.0, 10.0)));
        center
            .lock()
            .unwrap()
            .call("add_child", &[Variant::Object(crate::node::id_of(&child))])
            .unwrap();
        center.lock().unwrap().set("size", v2(100.0, 50.0));
        let r = rect_of(&child);
        assert!(approx(r.position, Vector2::new(40.0, 20.0)), "got {r:?}");

        let margin = make_node("MarginContainer", "Margin").unwrap();
        set_in_tree(&margin, true);
        let inner = make_node("Control", "Inner").unwrap();
        margin
            .lock()
            .unwrap()
            .call("add_child", &[Variant::Object(crate::node::id_of(&inner))])
            .unwrap();
        {
            let mut margin_obj = margin.lock().unwrap();
            margin_obj.set("margin_left", Variant::Int(5));
            margin_obj.set("margin_top", Variant::Int(10));
            margin_obj.set("margin_right", Variant::Int(5));
            margin_obj.set("margin_bottom", Variant::Int(10));
            margin_obj.set("size", v2(100.0, 50.0));
        }
        let r = rect_of(&inner);
        assert!(approx(r.position, Vector2::new(5.0, 10.0)), "got {r:?}");
        assert!(approx(r.size, Vector2::new(90.0, 30.0)), "got {r:?}");
        set_in_tree(&center, false);
        set_in_tree(&margin, false);
    }

    #[test]
    fn fit_child_in_rect_honours_shrink_center() {
        crate::containers::init_container_classes();
        let container = make_node("Container", "Container").unwrap();
        let child = make_node("Control", "Child").unwrap();
        {
            let mut child_obj = child.lock().unwrap();
            child_obj.set("custom_minimum_size", Variant::Vector2(Vector2::new(20.0, 10.0)));
            child_obj.set("size_flags_horizontal", Variant::Int(SIZE_SHRINK_CENTER));
            child_obj.set("size_flags_vertical", Variant::Int(SIZE_SHRINK_CENTER));
        }
        attach_child(&mut container.lock().unwrap(), &child).unwrap();
        container
            .lock()
            .unwrap()
            .call(
                "fit_child_in_rect",
                &[
                    Variant::Object(crate::node::id_of(&child)),
                    Variant::Rect2(Rect2::new(
                        Vector2::ZERO,
                        Vector2::new(100.0, 50.0),
                    )),
                ],
            )
            .unwrap();
        let r = rect_of(&child);
        assert!(approx(r.position, Vector2::new(40.0, 20.0)), "got {r:?}");
        assert!(approx(r.size, Vector2::new(20.0, 10.0)), "got {r:?}");
    }
}
