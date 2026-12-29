//! Typed property inspection over `ClassDB`.
//!
//! Upstream reference: `editor/inspector/editor_inspector.{h,cpp}` and
//! `editor/editor_properties.cpp`. The visual editor widgets are not built
//! yet; this model is the data the inspector renders: one row per registered
//! property, grouped by declaring class and by the property's slash prefix.

use crate::undo_redo::{EditorUndoRedoManager, HistoryId, PropertyEdit};
use crate::EditorResult;
use bodot_core::math::{Color, Vector2, Vector3};
use bodot_core::node_path::NodePath;
use bodot_core::object::{class_db, ObjectDb, ObjectHandle, ObjectId, PropertyInfo};
use bodot_core::variant::{Variant, VariantType};
use std::collections::BTreeSet;

/// Integer spin-box bounds. `allow_lesser` and `allow_greater` mirror
/// `EditorSpinSlider`: when false, the corresponding bound is a hard clamp.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IntRange {
    pub min: i64,
    pub max: i64,
    pub step: i64,
    pub allow_lesser: bool,
    pub allow_greater: bool,
}

impl Default for IntRange {
    fn default() -> Self {
        Self {
            min: i64::MIN,
            max: i64::MAX,
            step: 1,
            allow_lesser: true,
            allow_greater: true,
        }
    }
}

impl IntRange {
    pub fn clamp(self, value: i64) -> i64 {
        let mut value = value;
        if !self.allow_lesser {
            value = value.max(self.min);
        }
        if !self.allow_greater {
            value = value.min(self.max);
        }
        value
    }

    fn spin(self, value: i64, delta: i64) -> i64 {
        self.clamp(value.saturating_add(delta.saturating_mul(self.step.max(1))))
    }
}

/// Floating-point spin-box bounds, same clamp semantics as [`IntRange`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FloatRange {
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub allow_lesser: bool,
    pub allow_greater: bool,
}

impl Default for FloatRange {
    fn default() -> Self {
        Self {
            min: f64::NEG_INFINITY,
            max: f64::INFINITY,
            step: 0.01,
            allow_lesser: true,
            allow_greater: true,
        }
    }
}

impl FloatRange {
    pub fn clamp(self, value: f64) -> f64 {
        if value.is_nan() {
            return value;
        }
        let mut value = value;
        if !self.allow_lesser {
            value = value.max(self.min);
        }
        if !self.allow_greater {
            value = value.min(self.max);
        }
        value
    }

    fn spin(self, value: f64, delta: f64) -> f64 {
        self.clamp(value + delta * if self.step == 0.0 { 0.01 } else { self.step })
    }
}

/// One typed property-editor action. The variant is chosen by the editor
/// widget, not inferred from a string, so a checkbox cannot edit a float.
#[derive(Clone, Debug, PartialEq)]
pub enum InspectorEdit {
    Bool(bool),
    Int { value: i64, range: IntRange },
    Float { value: f64, range: FloatRange },
    String(String),
    NodePath(String),
    Color(Color),
    Vector2(Vector2),
    Vector3(Vector3),
}

/// Notification emitted after a successful inspector edit. `DirtyChanged` is
/// only queued when the history's unsaved state actually changes.
#[derive(Clone, Debug, PartialEq)]
pub enum InspectorEvent {
    PropertyChanged {
        object: u64,
        property: String,
        before: Variant,
        after: Variant,
    },
    DirtyChanged {
        history: HistoryId,
        dirty: bool,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct InspectorEditOutcome {
    pub property: String,
    pub before: Variant,
    pub after: Variant,
    pub changed: bool,
    pub dirty: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct InspectorRow {
    pub info: PropertyInfo,
    pub value: Variant,
    pub category: String,
    pub group: String,
    pub read_only: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InspectorGroup {
    pub name: String,
    pub rows: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InspectorSection {
    pub category: String,
    pub groups: Vec<InspectorGroup>,
}

/// The inspector's model for one object. Row indices are stable until
/// `refresh` or `inspect` is called.
pub struct InspectorModel {
    object: u64,
    class_name: String,
    rows: Vec<InspectorRow>,
    sections: Vec<InspectorSection>,
    collapsed: BTreeSet<String>,
    selected: Option<usize>,
    events: Vec<InspectorEvent>,
}

impl InspectorModel {
    pub fn inspect(handle: &ObjectHandle) -> EditorResult<Self> {
        let (object_id, class_name, rows) = {
            let object = handle.lock().unwrap_or_else(|e| e.into_inner());
            let object_id = object.get_instance_id().get_id();
            let class_name = object.get_class().to_string();
            let chain = class_db().class_chain(&class_name);
            let mut rows = Vec::new();
            for info in object.get_property_list() {
                if info.usage.has(bodot_core::object::PropertyUsage::INTERNAL) {
                    continue;
                }
                let property = info.name.to_string();
                let def = class_db().find_property(&class_name, &property);
                let category = chain
                    .iter()
                    .rev()
                    .find(|class| {
                        class
                            .properties
                            .iter()
                            .any(|property_def| property_def.info.name == info.name)
                    })
                    .map(|class| class.name.to_string())
                    .unwrap_or_else(|| class_name.clone());
                let group = property
                    .split_once('/')
                    .map(|(prefix, _)| prefix.to_string())
                    .unwrap_or_else(|| "General".to_string());
                let read_only = def
                    .as_ref()
                    .map(|def| {
                        def.setter.is_none()
                            || info.usage.has(bodot_core::object::PropertyUsage::READ_ONLY)
                    })
                    .unwrap_or(false);
                rows.push(InspectorRow {
                    value: object.get(&property),
                    info,
                    category,
                    group,
                    read_only,
                });
            }
            (object_id, class_name, rows)
        };
        let sections = build_sections(&rows);
        Ok(Self {
            object: object_id,
            class_name,
            rows,
            sections,
            collapsed: BTreeSet::new(),
            selected: None,
            events: Vec::new(),
        })
    }

    pub fn object_id(&self) -> u64 {
        self.object
    }

    pub fn class_name(&self) -> &str {
        &self.class_name
    }

    pub fn rows(&self) -> &[InspectorRow] {
        &self.rows
    }

    pub fn sections(&self) -> &[InspectorSection] {
        &self.sections
    }

    pub fn row(&self, index: usize) -> Option<&InspectorRow> {
        self.rows.get(index)
    }

    pub fn row_for_property(&self, property: &str) -> Option<usize> {
        self.rows
            .iter()
            .position(|row| row.info.name.as_str() == property)
    }

    pub fn value(&self, property: &str) -> Option<Variant> {
        self.row_for_property(property)
            .and_then(|index| self.rows.get(index))
            .map(|row| row.value.clone())
    }

    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    pub fn events(&self) -> &[InspectorEvent] {
        &self.events
    }

    pub fn take_events(&mut self) -> Vec<InspectorEvent> {
        std::mem::take(&mut self.events)
    }

    pub fn select(&mut self, index: usize) -> bool {
        if index < self.rows.len() {
            self.selected = Some(index);
            true
        } else {
            false
        }
    }

    pub fn is_collapsed(&self, section: &str) -> bool {
        self.collapsed.contains(section)
    }

    pub fn toggle_section(&mut self, section: &str) {
        if !self.collapsed.remove(section) {
            self.collapsed.insert(section.to_string());
        }
    }

    /// Reads all values back from the live object, keeping categories and
    /// grouping intact. Used after an external edit or an undo.
    pub fn refresh(&mut self) -> EditorResult<()> {
        let handle = ObjectDb::get(ObjectId::from_raw(self.object))
            .ok_or_else(|| format!("object {} is no longer alive", self.object))?;
        let object = handle.lock().unwrap_or_else(|e| e.into_inner());
        for row in &mut self.rows {
            row.value = object.get(row.info.name.as_str());
        }
        Ok(())
    }

    /// Applies an edit through the undo manager so the inspector and history
    /// never disagree about the current value.
    pub fn set_property(
        &mut self,
        undo: &mut EditorUndoRedoManager,
        history: HistoryId,
        property: &str,
        value: Variant,
    ) -> EditorResult<()> {
        self.commit_value(undo, history, property, value)?;
        Ok(())
    }

    /// Applies one typed editor action. The property's registered type must
    /// match the widget, which keeps a checkbox from writing a float.
    pub fn apply(
        &mut self,
        undo: &mut EditorUndoRedoManager,
        history: HistoryId,
        property: &str,
        edit: InspectorEdit,
    ) -> EditorResult<InspectorEditOutcome> {
        let type_ = self
            .rows
            .get(
                self.row_for_property(property)
                    .ok_or_else(|| format!("{property:?} is not an inspected property"))?,
            )
            .map(|row| row.info.type_)
            .ok_or_else(|| format!("{property:?} is not an inspected property"))?;
        let (value, expected) = match edit {
            InspectorEdit::Bool(value) => (Variant::Bool(value), VariantType::Bool),
            InspectorEdit::Int { value, range } => {
                (Variant::Int(range.clamp(value)), VariantType::Int)
            }
            InspectorEdit::Float { value, range } => {
                (Variant::Float(range.clamp(value)), VariantType::Float)
            }
            InspectorEdit::String(value) => (Variant::String(value.into()), VariantType::String),
            InspectorEdit::NodePath(value) => (
                Variant::NodePath(NodePath::new(&value)),
                VariantType::NodePath,
            ),
            InspectorEdit::Color(value) => (Variant::Color(value), VariantType::Color),
            InspectorEdit::Vector2(value) => (Variant::Vector2(value), VariantType::Vector2),
            InspectorEdit::Vector3(value) => (Variant::Vector3(value), VariantType::Vector3),
        };
        if type_ != expected {
            return Err(format!("{property:?} has type {type_:?}, not {expected:?}"));
        }
        self.commit_value(undo, history, property, value)
    }

    pub fn set_bool(
        &mut self,
        undo: &mut EditorUndoRedoManager,
        history: HistoryId,
        property: &str,
        value: bool,
    ) -> EditorResult<InspectorEditOutcome> {
        self.apply(undo, history, property, InspectorEdit::Bool(value))
    }

    pub fn toggle_bool(
        &mut self,
        undo: &mut EditorUndoRedoManager,
        history: HistoryId,
        property: &str,
    ) -> EditorResult<InspectorEditOutcome> {
        let value = self
            .value(property)
            .ok_or_else(|| format!("{property:?} is not an inspected property"))?
            .as_bool();
        self.set_bool(undo, history, property, !value)
    }

    pub fn set_int(
        &mut self,
        undo: &mut EditorUndoRedoManager,
        history: HistoryId,
        property: &str,
        value: i64,
        range: IntRange,
    ) -> EditorResult<InspectorEditOutcome> {
        self.apply(undo, history, property, InspectorEdit::Int { value, range })
    }

    pub fn spin_int(
        &mut self,
        undo: &mut EditorUndoRedoManager,
        history: HistoryId,
        property: &str,
        delta: i64,
        range: IntRange,
    ) -> EditorResult<InspectorEditOutcome> {
        let current = self
            .value(property)
            .ok_or_else(|| format!("{property:?} is not an inspected property"))?
            .as_int();
        self.set_int(undo, history, property, range.spin(current, delta), range)
    }

    pub fn set_float(
        &mut self,
        undo: &mut EditorUndoRedoManager,
        history: HistoryId,
        property: &str,
        value: f64,
        range: FloatRange,
    ) -> EditorResult<InspectorEditOutcome> {
        self.apply(
            undo,
            history,
            property,
            InspectorEdit::Float { value, range },
        )
    }

    pub fn spin_float(
        &mut self,
        undo: &mut EditorUndoRedoManager,
        history: HistoryId,
        property: &str,
        delta: f64,
        range: FloatRange,
    ) -> EditorResult<InspectorEditOutcome> {
        let current = self
            .value(property)
            .ok_or_else(|| format!("{property:?} is not an inspected property"))?
            .as_float();
        self.set_float(undo, history, property, range.spin(current, delta), range)
    }

    pub fn set_string(
        &mut self,
        undo: &mut EditorUndoRedoManager,
        history: HistoryId,
        property: &str,
        value: &str,
    ) -> EditorResult<InspectorEditOutcome> {
        self.apply(
            undo,
            history,
            property,
            InspectorEdit::String(value.to_string()),
        )
    }

    pub fn set_node_path(
        &mut self,
        undo: &mut EditorUndoRedoManager,
        history: HistoryId,
        property: &str,
        value: &str,
    ) -> EditorResult<InspectorEditOutcome> {
        self.apply(
            undo,
            history,
            property,
            InspectorEdit::NodePath(value.to_string()),
        )
    }

    pub fn set_color(
        &mut self,
        undo: &mut EditorUndoRedoManager,
        history: HistoryId,
        property: &str,
        value: Color,
    ) -> EditorResult<InspectorEditOutcome> {
        self.apply(undo, history, property, InspectorEdit::Color(value))
    }

    pub fn set_vector2(
        &mut self,
        undo: &mut EditorUndoRedoManager,
        history: HistoryId,
        property: &str,
        value: Vector2,
    ) -> EditorResult<InspectorEditOutcome> {
        self.apply(undo, history, property, InspectorEdit::Vector2(value))
    }

    pub fn set_vector3(
        &mut self,
        undo: &mut EditorUndoRedoManager,
        history: HistoryId,
        property: &str,
        value: Vector3,
    ) -> EditorResult<InspectorEditOutcome> {
        self.apply(undo, history, property, InspectorEdit::Vector3(value))
    }

    fn commit_value(
        &mut self,
        undo: &mut EditorUndoRedoManager,
        history: HistoryId,
        property: &str,
        value: Variant,
    ) -> EditorResult<InspectorEditOutcome> {
        let index = self
            .row_for_property(property)
            .ok_or_else(|| format!("{property:?} is not an inspected property"))?;
        if self.rows[index].read_only {
            return Err(format!("{property:?} is read-only"));
        }
        let handle = ObjectDb::get(ObjectId::from_raw(self.object))
            .ok_or_else(|| format!("object {} is no longer alive", self.object))?;
        let before = handle
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(property);
        if before == value {
            self.rows[index].value = value.clone();
            return Ok(InspectorEditOutcome {
                property: property.to_string(),
                before,
                after: value,
                changed: false,
                dirty: undo.is_unsaved(history),
            });
        }
        let dirty_before = undo.is_unsaved(history);
        let command = PropertyEdit::with_values(&handle, property, before.clone(), value.clone());
        undo.commit(history, &format!("Set {property}"), vec![Box::new(command)])?;
        let dirty_after = undo.is_unsaved(history);
        self.rows[index].value = value.clone();
        self.events.push(InspectorEvent::PropertyChanged {
            object: self.object,
            property: property.to_string(),
            before: before.clone(),
            after: value.clone(),
        });
        if dirty_before != dirty_after {
            self.events.push(InspectorEvent::DirtyChanged {
                history,
                dirty: dirty_after,
            });
        }
        Ok(InspectorEditOutcome {
            property: property.to_string(),
            before,
            after: value,
            changed: true,
            dirty: dirty_after,
        })
    }
}

fn build_sections(rows: &[InspectorRow]) -> Vec<InspectorSection> {
    let mut sections: Vec<InspectorSection> = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        let section_index = sections
            .iter()
            .position(|section| section.category == row.category)
            .unwrap_or_else(|| {
                sections.push(InspectorSection {
                    category: row.category.clone(),
                    groups: Vec::new(),
                });
                sections.len() - 1
            });
        let section = &mut sections[section_index];
        let group_index = section
            .groups
            .iter()
            .position(|group| group.name == row.group)
            .unwrap_or_else(|| {
                section.groups.push(InspectorGroup {
                    name: row.group.clone(),
                    rows: Vec::new(),
                });
                section.groups.len() - 1
            });
        section.groups[group_index].rows.push(index);
    }
    sections
}

#[cfg(test)]
mod tests {
    use super::*;
    use bodot_scene::init_scene_classes;
    use bodot_scene::node::make_node;

    fn scene_root(class: &str) -> (crate::scene_session::SceneSession, u64) {
        let mut session = crate::scene_session::SceneSession::new();
        session.create_scene(None, class, "Root").unwrap();
        let id = session
            .active_root()
            .unwrap()
            .lock()
            .unwrap()
            .get_instance_id()
            .get_id();
        (session, id)
    }

    #[test]
    fn scalar_editors_clamp_commit_dirty_and_undo() {
        let _guard = crate::test_serial();
        init_scene_classes();
        let (mut session, id) = scene_root("Node2D");
        let history = session.active_history().unwrap();
        session.undo_manager_mut().mark_saved(history);
        let root = session.active_root().unwrap();
        let mut inspector = InspectorModel::inspect(&root).unwrap();

        let bool_edit = inspector
            .toggle_bool(session.undo_manager_mut(), history, "visible")
            .unwrap();
        assert_eq!(bool_edit.before, Variant::Bool(true));
        assert_eq!(bool_edit.after, Variant::Bool(false));
        assert!(bool_edit.changed && bool_edit.dirty);
        assert_eq!(
            ObjectDb::get(ObjectId::from_raw(id))
                .unwrap()
                .lock()
                .unwrap()
                .get("visible"),
            Variant::Bool(false)
        );
        let events = inspector.take_events();
        assert!(events.iter().any(|event| matches!(event, InspectorEvent::PropertyChanged { property, .. } if property == "visible")));
        assert!(events
            .iter()
            .any(|event| matches!(event, InspectorEvent::DirtyChanged { dirty: true, .. })));
        assert!(session.is_dirty());

        assert!(session.undo().unwrap());
        inspector.refresh().unwrap();
        assert_eq!(inspector.value("visible"), Some(Variant::Bool(true)));
        assert!(session.redo().unwrap());
        inspector.refresh().unwrap();
        assert_eq!(inspector.value("visible"), Some(Variant::Bool(false)));

        let int_range = IntRange {
            min: -5,
            max: 5,
            step: 2,
            allow_lesser: false,
            allow_greater: false,
        };
        let int_edit = inspector
            .set_int(
                session.undo_manager_mut(),
                history,
                "z_index",
                99,
                int_range,
            )
            .unwrap();
        assert_eq!(int_edit.before, Variant::Int(0));
        assert_eq!(int_edit.after, Variant::Int(5));
        assert_eq!(
            ObjectDb::get(ObjectId::from_raw(id))
                .unwrap()
                .lock()
                .unwrap()
                .get("z_index"),
            Variant::Int(5)
        );
        assert!(session.undo().unwrap());
        inspector.refresh().unwrap();
        assert_eq!(inspector.value("z_index"), Some(Variant::Int(0)));
        assert!(session.redo().unwrap());
        inspector.refresh().unwrap();
        assert_eq!(inspector.value("z_index"), Some(Variant::Int(5)));

        let float_range = FloatRange {
            min: -0.5,
            max: 0.5,
            step: 0.25,
            allow_lesser: false,
            allow_greater: false,
        };
        let float_edit = inspector
            .set_float(
                session.undo_manager_mut(),
                history,
                "rotation",
                10.0,
                float_range,
            )
            .unwrap();
        assert_eq!(float_edit.before, Variant::Float(0.0));
        assert_eq!(float_edit.after, Variant::Float(0.5));
        assert!(session.undo().unwrap());
        inspector.refresh().unwrap();
        assert_eq!(inspector.value("rotation"), Some(Variant::Float(0.0)));
        assert!(session.redo().unwrap());
        inspector.refresh().unwrap();
        assert_eq!(inspector.value("rotation"), Some(Variant::Float(0.5)));

        let string_edit = inspector
            .set_string(session.undo_manager_mut(), history, "name", "Renamed")
            .unwrap();
        assert_eq!(string_edit.before, Variant::String("Root".into()));
        assert_eq!(string_edit.after, Variant::String("Renamed".into()));
        assert!(session.undo().unwrap());
        inspector.refresh().unwrap();
        assert_eq!(
            inspector.value("name"),
            Some(Variant::String("Root".into()))
        );
        assert!(session.redo().unwrap());
        inspector.refresh().unwrap();
        assert_eq!(
            inspector.value("name"),
            Some(Variant::String("Renamed".into()))
        );

        assert!(inspector
            .set_bool(session.undo_manager_mut(), history, "rotation", true)
            .is_err());
    }

    #[test]
    fn structured_editors_commit_and_restore_exact_values() {
        let _guard = crate::test_serial();
        init_scene_classes();

        let (mut session, _) = scene_root("Node2D");
        let history = session.active_history().unwrap();
        let root = session.active_root().unwrap();
        let mut inspector = InspectorModel::inspect(&root).unwrap();
        let color = Color::new(0.2, 0.4, 0.6, 1.0);
        let color_edit = inspector
            .set_color(session.undo_manager_mut(), history, "modulate", color)
            .unwrap();
        assert_eq!(color_edit.after, Variant::Color(color));
        assert!(session.undo().unwrap());
        inspector.refresh().unwrap();
        assert_eq!(inspector.value("modulate"), Some(color_edit.before.clone()));
        assert!(session.redo().unwrap());
        inspector.refresh().unwrap();
        assert_eq!(inspector.value("modulate"), Some(Variant::Color(color)));

        let position = Vector2::new(12.0, -8.0);
        let vector_edit = inspector
            .set_vector2(session.undo_manager_mut(), history, "position", position)
            .unwrap();
        assert_eq!(vector_edit.after, Variant::Vector2(position));
        assert!(session.undo().unwrap());
        inspector.refresh().unwrap();
        assert_eq!(inspector.value("position"), Some(vector_edit.before));
        assert!(session.redo().unwrap());
        inspector.refresh().unwrap();
        assert_eq!(
            inspector.value("position"),
            Some(Variant::Vector2(position))
        );

        let (mut session3, _) = scene_root("Node3D");
        let history3 = session3.active_history().unwrap();
        let root3 = session3.active_root().unwrap();
        let mut inspector3 = InspectorModel::inspect(&root3).unwrap();
        let position3 = Vector3::new(1.0, 2.0, 3.0);
        let vector3_edit = inspector3
            .set_vector3(session3.undo_manager_mut(), history3, "position", position3)
            .unwrap();
        assert_eq!(vector3_edit.after, Variant::Vector3(position3));
        assert!(session3.undo().unwrap());
        inspector3.refresh().unwrap();
        assert_eq!(inspector3.value("position"), Some(vector3_edit.before));
        assert!(session3.redo().unwrap());
        inspector3.refresh().unwrap();
        assert_eq!(
            inspector3.value("position"),
            Some(Variant::Vector3(position3))
        );

        let (mut joint_session, _) = scene_root("PinJoint3D");
        let joint_history = joint_session.active_history().unwrap();
        let joint = joint_session.active_root().unwrap();
        let mut joint_inspector = InspectorModel::inspect(&joint).unwrap();
        let path_edit = joint_inspector
            .set_node_path(
                joint_session.undo_manager_mut(),
                joint_history,
                "node_a",
                "../Target",
            )
            .unwrap();
        assert_eq!(
            path_edit.after,
            Variant::NodePath(NodePath::new("../Target"))
        );
        assert!(joint_session.undo().unwrap());
        joint_inspector.refresh().unwrap();
        assert_eq!(joint_inspector.value("node_a"), Some(path_edit.before));
        assert!(joint_session.redo().unwrap());
        joint_inspector.refresh().unwrap();
        assert_eq!(
            joint_inspector.value("node_a"),
            Some(Variant::NodePath(NodePath::new("../Target")))
        );
    }

    #[test]
    fn groups_properties_by_declaring_class_and_prefix() {
        let _guard = crate::test_serial();
        init_scene_classes();
        let node = make_node("Node2D", "Player").unwrap();
        let inspector = InspectorModel::inspect(&node).unwrap();
        assert_eq!(inspector.class_name(), "Node2D");
        let name = inspector.row_for_property("name").unwrap();
        assert_eq!(inspector.rows()[name].category, "Node");
        let position = inspector.row_for_property("position").unwrap();
        assert_eq!(inspector.rows()[position].category, "Node2D");
        assert_eq!(inspector.rows()[position].group, "General");
        assert!(inspector
            .sections()
            .iter()
            .any(|section| section.category == "Node2D"));
    }
}
