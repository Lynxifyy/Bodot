//! Mesh array decoding for `RenderingServer::mesh_add_surface_from_arrays`.
//!
//! Upstream `mesh_create_surface_data_from_arrays` packs the attribute arrays
//! into the renderer's surface layout. Bodot keeps the decoded vertices in a
//! fixed interleaved layout until the GPU cache uploads them; missing optional
//! attributes get the neutral values the scene shader expects.

use bodot_core::math::{Color, Vector2, Vector3};
use bodot_core::variant::{Array, Variant};

use super::scene::{MeshPrimitive, MeshSurface, MeshVertex};

pub fn surface_from_arrays(
    primitive: MeshPrimitive,
    arrays: &Array,
) -> Result<MeshSurface, String> {
    let positions = vector3_array(arrays, 0, "ARRAY_VERTEX")?;
    if positions.is_empty() {
        return Err("ARRAY_VERTEX must contain at least one vertex".to_string());
    }
    let normals = optional_vector3_array(arrays, 1, positions.len(), "ARRAY_NORMAL")?;
    let colors = optional_color_array(arrays, 3, positions.len(), "ARRAY_COLOR")?;
    let uvs = optional_vector2_array(arrays, 4, positions.len(), "ARRAY_TEX_UV")?;

    let vertices: Vec<MeshVertex> = (0..positions.len())
        .map(|index| MeshVertex {
            position: positions[index],
            normal: normals
                .as_ref()
                .map_or(Vector3::new(0.0, 0.0, 1.0), |values| values[index]),
            color: colors
                .as_ref()
                .map_or(Color::new(1.0, 1.0, 1.0, 1.0), |values| values[index]),
            uv: uvs.as_ref().map_or(Vector2::ZERO, |values| values[index]),
        })
        .collect();

    let indices = match arrays.get(12) {
        Some(Variant::PackedInt32Array(values)) => values
            .0
            .iter()
            .map(|index| {
                u32::try_from(*index)
                    .map_err(|_| format!("ARRAY_INDEX contains negative index {index}"))
            })
            .collect::<Result<Vec<_>, _>>()?,
        Some(Variant::Nil) | None => (0..vertices.len() as u32).collect(),
        Some(other) => {
            return Err(format!(
                "ARRAY_INDEX must be PackedInt32Array, got {:?}",
                other.type_()
            ))
        }
    };

    if let Some(index) = indices
        .iter()
        .find(|index| **index as usize >= vertices.len())
    {
        return Err(format!(
            "ARRAY_INDEX contains {index}, outside {} vertices",
            vertices.len()
        ));
    }

    Ok(MeshSurface {
        primitive,
        vertices,
        indices,
    })
}

fn vector3_array(arrays: &Array, index: usize, name: &str) -> Result<Vec<Vector3>, String> {
    match arrays.get(index) {
        Some(Variant::PackedVector3Array(values)) => Ok(values.0),
        Some(other) => Err(format!(
            "{name} must be PackedVector3Array, got {:?}",
            other.type_()
        )),
        None => Err(format!("{name} is missing")),
    }
}

fn optional_vector3_array(
    arrays: &Array,
    index: usize,
    count: usize,
    name: &str,
) -> Result<Option<Vec<Vector3>>, String> {
    match arrays.get(index) {
        Some(Variant::PackedVector3Array(values)) => {
            check_count(name, values.size(), count)?;
            Ok(Some(values.0))
        }
        Some(Variant::Nil) | None => Ok(None),
        Some(other) => Err(format!(
            "{name} must be PackedVector3Array, got {:?}",
            other.type_()
        )),
    }
}

fn optional_vector2_array(
    arrays: &Array,
    index: usize,
    count: usize,
    name: &str,
) -> Result<Option<Vec<Vector2>>, String> {
    match arrays.get(index) {
        Some(Variant::PackedVector2Array(values)) => {
            check_count(name, values.size(), count)?;
            Ok(Some(values.0))
        }
        Some(Variant::Nil) | None => Ok(None),
        Some(other) => Err(format!(
            "{name} must be PackedVector2Array, got {:?}",
            other.type_()
        )),
    }
}

fn optional_color_array(
    arrays: &Array,
    index: usize,
    count: usize,
    name: &str,
) -> Result<Option<Vec<Color>>, String> {
    match arrays.get(index) {
        Some(Variant::PackedColorArray(values)) => {
            check_count(name, values.size(), count)?;
            Ok(Some(values.0))
        }
        Some(Variant::Nil) | None => Ok(None),
        Some(other) => Err(format!(
            "{name} must be PackedColorArray, got {:?}",
            other.type_()
        )),
    }
}

fn check_count(name: &str, actual: usize, expected: usize) -> Result<(), String> {
    if actual == expected {
        Ok(())
    } else {
        Err(format!(
            "{name} has {actual} entries for {expected} vertices"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bodot_core::variant::{PackedColorArray, PackedInt32Array, PackedVector3Array};

    fn arrays(vertices: Vec<Vector3>, indices: Vec<i32>) -> Array {
        let mut arrays = vec![Variant::Nil; 13];
        arrays[0] = Variant::PackedVector3Array(PackedVector3Array(vertices));
        arrays[3] = Variant::PackedColorArray(PackedColorArray(vec![
            Color::new(1.0, 0.0, 0.0, 1.0),
            Color::new(0.0, 1.0, 0.0, 1.0),
            Color::new(0.0, 0.0, 1.0, 1.0),
        ]));
        arrays[12] = Variant::PackedInt32Array(PackedInt32Array(indices));
        Array::from_vec(arrays)
    }

    #[test]
    fn decodes_positions_colors_and_indices() {
        let surface = surface_from_arrays(
            MeshPrimitive::Triangles,
            &arrays(
                vec![
                    Vector3::new(-1.0, -1.0, 0.0),
                    Vector3::new(1.0, -1.0, 0.0),
                    Vector3::new(0.0, 1.0, 0.0),
                ],
                vec![0, 1, 2],
            ),
        )
        .unwrap();
        assert_eq!(surface.vertices.len(), 3);
        assert_eq!(surface.indices, vec![0, 1, 2]);
        assert_eq!(surface.vertices[1].color, Color::new(0.0, 1.0, 0.0, 1.0));
    }

    #[test]
    fn rejects_bad_index_and_mismatched_colors() {
        let bad_index = surface_from_arrays(
            MeshPrimitive::Triangles,
            &arrays(
                vec![Vector3::ZERO, Vector3::ONE, Vector3::new(1.0, 0.0, 0.0)],
                vec![0, 1, 9],
            ),
        );
        assert!(bad_index.is_err());

        let mismatched = arrays(
            vec![Vector3::ZERO, Vector3::ONE, Vector3::new(1.0, 0.0, 0.0)],
            vec![0, 1, 2],
        );
        mismatched.set(
            3,
            Variant::PackedColorArray(PackedColorArray(vec![Color::WHITE])),
        );
        assert!(surface_from_arrays(MeshPrimitive::Triangles, &mismatched).is_err());
    }
}
