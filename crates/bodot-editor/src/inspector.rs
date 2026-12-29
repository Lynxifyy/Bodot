//! Typed property inspection over `ClassDB`.
//!
//! Upstream reference: `editor/inspector/editor_inspector.{h,cpp}` and
//! `editor/editor_properties.cpp`. The visual editor widgets are not built
//! yet; this model is the data the inspector renders: one row per registered
//! property, grouped by declaring class and by the property's slash prefix.

use crate::undo_redo::{EditorUndoRedoManager, HistoryId, PropertyEdit};
use crate::EditorResult;
use bodot_core::object::{class_db, ObjectDb, ObjectHandle, ObjectId, PropertyInfo};
use bodot_core::variant::Variant;
use std::collections::BTreeSet;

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
            return Ok(());
        }
        let command = PropertyEdit::with_values(&handle, property, before, value.clone());
        undo.commit(history, &format!("Set {property}"), vec![Box::new(command)])?;
        self.rows[index].value = value;
        Ok(())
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
