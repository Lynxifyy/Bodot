//! `Gradient` (`scene/resources/gradient.cpp`).
//!
//! Stops are kept sorted by offset. Interpolation happens in the selected
//! color space: sRGB, linear sRGB, or Oklab (converted through linear sRGB).

use bodot_core::io::resource_loader::init_resource_classes;
use bodot_core::math::{cubic_interpolate, Color};
use bodot_core::object::{class_db, method, property, register_class, signal, ClassInfo, Object};
use bodot_core::variant::{PackedColorArray, PackedFloat32Array, Variant, VariantType};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InterpolationMode {
    Linear = 0,
    Constant = 1,
    Cubic = 2,
}

impl InterpolationMode {
    fn from_int(value: i64) -> Self {
        match value {
            1 => Self::Constant,
            2 => Self::Cubic,
            _ => Self::Linear,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorSpace {
    Srgb = 0,
    LinearSrgb = 1,
    Oklab = 2,
}

impl ColorSpace {
    fn from_int(value: i64) -> Self {
        match value {
            1 => Self::LinearSrgb,
            2 => Self::Oklab,
            _ => Self::Srgb,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GradientStop {
    pub offset: f32,
    pub color: Color,
}

impl Default for GradientStop {
    fn default() -> Self {
        Self {
            offset: 0.0,
            color: Color::default(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct GradientState {
    pub points: Vec<GradientStop>,
    pub interpolation_mode: InterpolationMode,
    pub interpolation_color_space: ColorSpace,
}

impl Default for GradientState {
    fn default() -> Self {
        Self {
            points: vec![
                GradientStop {
                    offset: 0.0,
                    color: Color::BLACK,
                },
                GradientStop {
                    offset: 1.0,
                    color: Color::WHITE,
                },
            ],
            interpolation_mode: InterpolationMode::Linear,
            interpolation_color_space: ColorSpace::Srgb,
        }
    }
}

impl GradientState {
    fn sort(&mut self) {
        self.points.sort_by(|a, b| a.offset.total_cmp(&b.offset));
    }

    fn transform(&self, color: Color) -> Color {
        match self.interpolation_color_space {
            ColorSpace::Srgb => color,
            ColorSpace::LinearSrgb => color.srgb_to_linear(),
            ColorSpace::Oklab => {
                let linear = color.srgb_to_linear();
                let lab = linear_srgb_to_oklab(linear);
                Color::new(lab.0, lab.1, lab.2, linear.a)
            }
        }
    }

    fn inverse_transform(&self, color: Color) -> Color {
        match self.interpolation_color_space {
            ColorSpace::Srgb => color,
            ColorSpace::LinearSrgb => color.linear_to_srgb(),
            ColorSpace::Oklab => {
                let linear = oklab_to_linear_srgb((color.r, color.g, color.b));
                Color::new(linear.0, linear.1, linear.2, color.a).linear_to_srgb()
            }
        }
    }

    pub fn sample(&self, offset: f32) -> Color {
        if self.points.is_empty() {
            return Color::BLACK;
        }
        let next = self.points.partition_point(|point| point.offset <= offset);
        if next == 0 {
            return self.points[0].color;
        }
        if next >= self.points.len() {
            return self.points[self.points.len() - 1].color;
        }
        if self.points[next - 1].offset == offset {
            return self.points[next - 1].color;
        }
        let first = next - 1;
        let second = next;
        self.sample_between(first, second, offset)
    }

    fn sample_between(&self, first: usize, second: usize, offset: f32) -> Color {
        let point1 = self.points[first];
        let point2 = self.points[second];
        let span = point2.offset - point1.offset;
        let weight = if span.abs() <= f32::EPSILON {
            0.0
        } else {
            (offset - point1.offset) / span
        };
        match self.interpolation_mode {
            InterpolationMode::Constant => point1.color,
            InterpolationMode::Linear => {
                let color1 = self.transform(point1.color);
                let color2 = self.transform(point2.color);
                self.inverse_transform(color1.lerp(color2, weight))
            }
            InterpolationMode::Cubic => {
                let p0 = if first > 0 { first - 1 } else { first };
                let p3 = if second + 1 < self.points.len() {
                    second + 1
                } else {
                    second
                };
                let color0 = self.transform(self.points[p0].color);
                let color1 = self.transform(point1.color);
                let color2 = self.transform(point2.color);
                let color3 = self.transform(self.points[p3].color);
                let sample = |get: fn(Color) -> f32| {
                    cubic_interpolate(get(color1), get(color2), get(color0), get(color3), weight)
                };
                let interpolated = Color::new(
                    sample(|color| color.r),
                    sample(|color| color.g),
                    sample(|color| color.b),
                    sample(|color| color.a),
                );
                self.inverse_transform(interpolated)
            }
        }
    }
}

fn linear_srgb_to_oklab(color: Color) -> (f32, f32, f32) {
    let l = 0.412_221_47 * color.r + 0.536_332_55 * color.g + 0.051_445_995 * color.b;
    let m = 0.211_903_5 * color.r + 0.680_699_5 * color.g + 0.107_396_96 * color.b;
    let s = 0.088_302_46 * color.r + 0.281_718_85 * color.g + 0.629_978_7 * color.b;
    let l = l.cbrt();
    let m = m.cbrt();
    let s = s.cbrt();
    (
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    )
}

fn oklab_to_linear_srgb(lab: (f32, f32, f32)) -> (f32, f32, f32) {
    let l = lab.0 + 0.396_337_78 * lab.1 + 0.215_803_76 * lab.2;
    let m = lab.0 - 0.105_561_346 * lab.1 - 0.063_854_17 * lab.2;
    let s = lab.0 - 0.089_484_18 * lab.1 - 1.291_485_5 * lab.2;
    let l = l * l * l;
    let m = m * m * m;
    let s = s * s * s;
    (
        4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
        -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s,
        -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
    )
}

fn state(object: &Object) -> Option<&GradientState> {
    object.state::<GradientState>()
}

fn state_mut(object: &mut Object) -> Option<&mut GradientState> {
    object.state_mut::<GradientState>()
}

fn emit_changed(object: &mut Object) {
    let _ = object.emit_signal("changed", &[]);
}

fn arg_index(args: &[Variant], index: usize) -> i64 {
    args.get(index).map(|value| value.as_int()).unwrap_or(-1)
}

fn arg_float(args: &[Variant], index: usize, fallback: f32) -> f32 {
    args.get(index)
        .map(|value| value.as_float() as f32)
        .unwrap_or(fallback)
}

fn arg_color(args: &[Variant], index: usize) -> Color {
    match args.get(index) {
        Some(Variant::Color(color)) => *color,
        _ => Color::BLACK,
    }
}

fn m_add_point(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let stop = GradientStop {
        offset: arg_float(args, 0, 0.0),
        color: arg_color(args, 1),
    };
    if let Some(state) = state_mut(object) {
        let index = state
            .points
            .partition_point(|point| point.offset <= stop.offset);
        state.points.insert(index, stop);
    }
    emit_changed(object);
    Ok(Variant::Nil)
}

fn m_remove_point(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_index(args, 0);
    if let Some(state) = state_mut(object) {
        if state.points.len() <= 1 {
            return Err("Gradient must contain at least one point".to_string());
        }
        if index < 0 || index as usize >= state.points.len() {
            return Err(format!("Gradient point index {index} is out of bounds"));
        }
        state.points.remove(index as usize);
    }
    emit_changed(object);
    Ok(Variant::Nil)
}

fn m_set_offset(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_index(args, 0);
    let offset = arg_float(args, 1, 0.0);
    if let Some(state) = state_mut(object) {
        if index < 0 || index as usize >= state.points.len() {
            return Err(format!("Gradient point index {index} is out of bounds"));
        }
        state.points[index as usize].offset = offset;
        state.sort();
    }
    emit_changed(object);
    Ok(Variant::Nil)
}

fn m_get_offset(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_index(args, 0);
    let offset = state(object)
        .and_then(|state| state.points.get(index.max(0) as usize))
        .map(|point| point.offset)
        .unwrap_or(0.0);
    Ok(Variant::Float(offset as f64))
}

fn m_reverse(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    if let Some(state) = state_mut(object) {
        for point in &mut state.points {
            point.offset = 1.0 - point.offset;
        }
        state.sort();
    }
    emit_changed(object);
    Ok(Variant::Nil)
}

fn m_set_color(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_index(args, 0);
    let color = arg_color(args, 1);
    if let Some(state) = state_mut(object) {
        if index < 0 || index as usize >= state.points.len() {
            return Err(format!("Gradient point index {index} is out of bounds"));
        }
        state.points[index as usize].color = color;
    }
    emit_changed(object);
    Ok(Variant::Nil)
}

fn m_get_color(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_index(args, 0);
    let color = state(object)
        .and_then(|state| state.points.get(index.max(0) as usize))
        .map(|point| point.color)
        .unwrap_or_default();
    Ok(Variant::Color(color))
}

fn m_sample(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let offset = arg_float(args, 0, 0.0);
    let color = state(object)
        .map(|state| state.sample(offset))
        .unwrap_or(Color::BLACK);
    Ok(Variant::Color(color))
}

fn g_point_count(object: &Object) -> Variant {
    Variant::Int(state(object).map(|state| state.points.len()).unwrap_or(0) as i64)
}

fn m_get_point_count(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(g_point_count(object))
}

fn m_set_offsets(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let offsets = match args.first() {
        Some(Variant::PackedFloat32Array(offsets)) => offsets.as_slice().to_vec(),
        Some(Variant::Array(array)) => (0..array.size())
            .filter_map(|index| array.get(index))
            .map(|value| value.as_float() as f32)
            .collect(),
        _ => Vec::new(),
    };
    if let Some(state) = state_mut(object) {
        state.points.resize(
            offsets.len(),
            GradientStop {
                offset: 0.0,
                color: Color::default(),
            },
        );
        for (point, offset) in state.points.iter_mut().zip(offsets) {
            point.offset = offset;
        }
        state.sort();
    }
    emit_changed(object);
    Ok(Variant::Nil)
}

fn g_offsets(object: &Object) -> Variant {
    let offsets: Vec<f32> = state(object)
        .map(|state| state.points.iter().map(|point| point.offset).collect())
        .unwrap_or_default();
    Variant::PackedFloat32Array(PackedFloat32Array::from_slice(&offsets))
}

fn m_get_offsets(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(g_offsets(object))
}

fn m_set_colors(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let colors = match args.first() {
        Some(Variant::PackedColorArray(colors)) => colors.as_slice().to_vec(),
        Some(Variant::Array(array)) => (0..array.size())
            .filter_map(|index| array.get(index))
            .filter_map(|value| match value {
                Variant::Color(color) => Some(color),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    };
    if let Some(state) = state_mut(object) {
        state.points.resize(colors.len(), GradientStop::default());
        for (point, color) in state.points.iter_mut().zip(colors) {
            point.color = color;
        }
        state.sort();
    }
    emit_changed(object);
    Ok(Variant::Nil)
}

fn g_colors(object: &Object) -> Variant {
    let colors: Vec<Color> = state(object)
        .map(|state| state.points.iter().map(|point| point.color).collect())
        .unwrap_or_default();
    Variant::PackedColorArray(PackedColorArray::from_slice(&colors))
}

fn m_get_colors(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(g_colors(object))
}

fn m_set_interpolation_mode(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let mode = InterpolationMode::from_int(arg_index(args, 0));
    if let Some(state) = state_mut(object) {
        state.interpolation_mode = mode;
    }
    emit_changed(object);
    Ok(Variant::Nil)
}

fn m_set_interpolation_color_space(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let space = ColorSpace::from_int(arg_index(args, 0));
    if let Some(state) = state_mut(object) {
        state.interpolation_color_space = space;
    }
    emit_changed(object);
    Ok(Variant::Nil)
}

fn g_interpolation_mode(object: &Object) -> Variant {
    Variant::Int(
        state(object)
            .map(|state| state.interpolation_mode as i64)
            .unwrap_or(0),
    )
}

fn g_interpolation_color_space(object: &Object) -> Variant {
    Variant::Int(
        state(object)
            .map(|state| state.interpolation_color_space as i64)
            .unwrap_or(0),
    )
}

fn m_get_interpolation_mode(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(g_interpolation_mode(object))
}

fn m_get_interpolation_color_space(
    object: &mut Object,
    _args: &[Variant],
) -> Result<Variant, String> {
    Ok(g_interpolation_color_space(object))
}

/// Registers `Gradient`.
pub fn init_gradient_class() {
    init_resource_classes();
    if class_db().class_exists("Gradient") {
        return;
    }
    register_class(
        ClassInfo::new("Gradient", Some("Resource"))
            .constructor(|| Box::new(GradientState::default()))
            .constant("GRADIENT_INTERPOLATE_LINEAR", 0)
            .constant("GRADIENT_INTERPOLATE_CONSTANT", 1)
            .constant("GRADIENT_INTERPOLATE_CUBIC", 2)
            .constant("GRADIENT_COLOR_SPACE_SRGB", 0)
            .constant("GRADIENT_COLOR_SPACE_LINEAR_SRGB", 1)
            .constant("GRADIENT_COLOR_SPACE_OKLAB", 2)
            .signal(signal("changed", &[]))
            .method(method(
                "add_point",
                &[
                    ("offset", VariantType::Float),
                    ("color", VariantType::Color),
                ],
                VariantType::Nil,
                m_add_point,
            ))
            .method(method(
                "remove_point",
                &[("point", VariantType::Int)],
                VariantType::Nil,
                m_remove_point,
            ))
            .method(method(
                "set_offset",
                &[("point", VariantType::Int), ("offset", VariantType::Float)],
                VariantType::Nil,
                m_set_offset,
            ))
            .method(method(
                "get_offset",
                &[("point", VariantType::Int)],
                VariantType::Float,
                m_get_offset,
            ))
            .method(method("reverse", &[], VariantType::Nil, m_reverse))
            .method(method(
                "set_color",
                &[("point", VariantType::Int), ("color", VariantType::Color)],
                VariantType::Nil,
                m_set_color,
            ))
            .method(method(
                "get_color",
                &[("point", VariantType::Int)],
                VariantType::Color,
                m_get_color,
            ))
            .method(method(
                "sample",
                &[("offset", VariantType::Float)],
                VariantType::Color,
                m_sample,
            ))
            .method(method(
                "get_point_count",
                &[],
                VariantType::Int,
                m_get_point_count,
            ))
            .method(method(
                "set_offsets",
                &[("offsets", VariantType::PackedFloat32Array)],
                VariantType::Nil,
                m_set_offsets,
            ))
            .method(method(
                "get_offsets",
                &[],
                VariantType::PackedFloat32Array,
                m_get_offsets,
            ))
            .method(method(
                "set_colors",
                &[("colors", VariantType::PackedColorArray)],
                VariantType::Nil,
                m_set_colors,
            ))
            .method(method(
                "get_colors",
                &[],
                VariantType::PackedColorArray,
                m_get_colors,
            ))
            .method(method(
                "set_interpolation_mode",
                &[("interpolation_mode", VariantType::Int)],
                VariantType::Nil,
                m_set_interpolation_mode,
            ))
            .method(method(
                "get_interpolation_mode",
                &[],
                VariantType::Int,
                m_get_interpolation_mode,
            ))
            .method(method(
                "set_interpolation_color_space",
                &[("interpolation_color_space", VariantType::Int)],
                VariantType::Nil,
                m_set_interpolation_color_space,
            ))
            .method(method(
                "get_interpolation_color_space",
                &[],
                VariantType::Int,
                m_get_interpolation_color_space,
            ))
            .property(property(
                "interpolation_mode",
                VariantType::Int,
                g_interpolation_mode,
                |object, value| {
                    let _ = m_set_interpolation_mode(object, &[Variant::Int(value.as_int())]);
                },
            ))
            .property(property(
                "interpolation_color_space",
                VariantType::Int,
                g_interpolation_color_space,
                |object, value| {
                    let _ =
                        m_set_interpolation_color_space(object, &[Variant::Int(value.as_int())]);
                },
            ))
            .property(property(
                "offsets",
                VariantType::PackedFloat32Array,
                g_offsets,
                |object, value| {
                    let _ = m_set_offsets(object, &[value]);
                },
            ))
            .property(property(
                "colors",
                VariantType::PackedColorArray,
                g_colors,
                |object, value| {
                    let _ = m_set_colors(object, &[value]);
                },
            )),
    )
    .expect("Gradient");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> std::sync::MutexGuard<'static, ()> {
        let guard = crate::test_serial();
        crate::curve::init_curve_classes();
        guard
    }

    fn gradient() -> bodot_core::object::ObjectHandle {
        Object::new("Gradient").unwrap()
    }

    #[test]
    fn default_gradient_is_black_to_white() {
        let _guard = setup();
        let node = gradient();
        let mut object = node.lock().unwrap();
        assert_eq!(
            object.call("get_point_count", &[]).unwrap(),
            Variant::Int(2)
        );
        assert_eq!(
            object.call("sample", &[Variant::Float(0.0)]).unwrap(),
            Variant::Color(Color::BLACK)
        );
        let Variant::Color(mid) = object.call("sample", &[Variant::Float(0.5)]).unwrap() else {
            panic!("expected a color");
        };
        assert!(mid.is_equal_approx(Color::new(0.5, 0.5, 0.5, 1.0)));
        assert_eq!(
            object.call("sample", &[Variant::Float(1.0)]).unwrap(),
            Variant::Color(Color::WHITE)
        );
    }

    #[test]
    fn interpolation_modes_and_offsets() {
        let _guard = setup();
        let node = gradient();
        let mut object = node.lock().unwrap();
        object.set("interpolation_mode", Variant::Int(1));
        assert_eq!(
            object.call("sample", &[Variant::Float(0.5)]).unwrap(),
            Variant::Color(Color::BLACK)
        );
        object
            .call(
                "add_point",
                &[Variant::Float(0.5), Variant::Color(Color::RED)],
            )
            .unwrap();
        assert_eq!(
            object.call("get_point_count", &[]).unwrap(),
            Variant::Int(3)
        );
        let Variant::PackedFloat32Array(offsets) = object.get("offsets") else {
            panic!("expected offsets");
        };
        assert_eq!(offsets.as_slice(), &[0.0, 0.5, 1.0]);
        object.call("reverse", &[]).unwrap();
        let Variant::PackedFloat32Array(offsets) = object.get("offsets") else {
            panic!("expected offsets");
        };
        assert_eq!(offsets.as_slice(), &[0.0, 0.5, 1.0]);
        object.call("remove_point", &[Variant::Int(1)]).unwrap();
        assert_eq!(
            object.call("get_point_count", &[]).unwrap(),
            Variant::Int(2)
        );
    }

    #[test]
    fn oklab_round_trips_endpoints() {
        let _guard = setup();
        let node = gradient();
        let mut object = node.lock().unwrap();
        object.set("interpolation_color_space", Variant::Int(2));
        let Variant::Color(start) = object.call("sample", &[Variant::Float(0.0)]).unwrap() else {
            panic!("expected a color");
        };
        let Variant::Color(end) = object.call("sample", &[Variant::Float(1.0)]).unwrap() else {
            panic!("expected a color");
        };
        assert!(start.is_equal_approx(Color::BLACK));
        assert!(end.is_equal_approx(Color::WHITE));
    }
}
