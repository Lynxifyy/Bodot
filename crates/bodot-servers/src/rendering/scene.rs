//! Viewports, scenarios, cameras and 3D instances
//! (`servers/rendering/renderer_viewport.cpp` and
//! `servers/rendering/renderer_scene_cull.cpp`).
//!
//! The headless renderer keeps the same split as upstream: a viewport names a
//! scenario and a camera, a scenario owns instances, and an instance is only
//! submitted when its base resource and layer mask survive culling. Mesh
//! surfaces keep their CPU vertex/index data here so headless scenes work
//! without a GPU; `gpu_storage` uploads them lazily for the first GPU frame.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use bodot_core::math::{Aabb, Color, Transform2D, Transform3D, Vector2, Vector2i, Vector3};
use bodot_core::rid::{Rid, RidAllocator};

use super::camera;

#[derive(Clone, Debug)]
pub struct CanvasAttachment {
    pub layer: i32,
    pub sublayer: i32,
    pub transform: Transform2D,
}

impl Default for CanvasAttachment {
    fn default() -> Self {
        Self {
            layer: 0,
            sublayer: 0,
            transform: Transform2D::IDENTITY,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ViewportInfo {
    pub size: Vector2i,
    pub active: bool,
    pub camera: Rid,
    pub scenario: Rid,
    pub canvas_cull_mask: u32,
    pub canvases: BTreeMap<Rid, CanvasAttachment>,
    pub global_canvas_transform: Transform2D,
    pub update_mode: i64,
    pub clear_mode: i64,
    pub parent_viewport: Rid,
    pub view_count: i32,
}

impl Default for ViewportInfo {
    fn default() -> Self {
        Self {
            size: Vector2i::ZERO,
            active: false,
            camera: Rid::none(),
            scenario: Rid::none(),
            canvas_cull_mask: u32::MAX,
            canvases: BTreeMap::new(),
            global_canvas_transform: Transform2D::IDENTITY,
            update_mode: 4,
            clear_mode: 0,
            parent_viewport: Rid::none(),
            view_count: 1,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct ScenarioInfo {
    pub instances: Vec<Rid>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeshPrimitive {
    Points,
    Lines,
    LineStrip,
    Triangles,
    TriangleStrip,
}

impl MeshPrimitive {
    /// `RenderingServer::PrimitiveType`.
    pub fn from_render_server(value: i64) -> Option<Self> {
        Some(match value {
            0 => Self::Points,
            1 => Self::Lines,
            2 => Self::LineStrip,
            3 => Self::Triangles,
            4 => Self::TriangleStrip,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeshVertex {
    pub position: Vector3,
    pub normal: Vector3,
    pub color: Color,
    pub uv: Vector2,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MeshSurface {
    pub primitive: MeshPrimitive,
    pub vertices: Vec<MeshVertex>,
    pub indices: Vec<u32>,
}

#[derive(Clone, Debug, Default)]
pub struct MeshInfo {
    pub surfaces: Vec<MeshSurface>,
    /// Incremented whenever the surface list changes, so the GPU cache can
    /// re-upload without comparing every vertex.
    pub generation: u64,
}

/// Render-side identity of a `VisualInstance3D`.
#[derive(Clone, Debug)]
pub struct InstanceInfo {
    /// Bounds supplied by the node (`VisualInstance3D::_get_aabb`).
    pub aabb: Option<Aabb>,
    /// `GeometryInstance3D.custom_aabb`, which overrides `aabb` for culling.
    pub custom_aabb: Option<Aabb>,
    pub layers: u32,
    pub scenario: Rid,
    pub base: Rid,
    pub transform: Transform3D,
    pub visible: bool,
}

impl Default for InstanceInfo {
    fn default() -> Self {
        Self {
            aabb: None,
            custom_aabb: None,
            layers: 1,
            scenario: Rid::none(),
            base: Rid::none(),
            transform: Transform3D::IDENTITY,
            visible: true,
        }
    }
}

impl InstanceInfo {
    pub fn cull_aabb(&self) -> Option<Aabb> {
        self.custom_aabb.or(self.aabb)
    }
}

fn viewports() -> &'static RidAllocator<ViewportInfo> {
    static VIEWPORTS: OnceLock<RidAllocator<ViewportInfo>> = OnceLock::new();
    VIEWPORTS.get_or_init(RidAllocator::new)
}

fn scenarios() -> &'static RidAllocator<ScenarioInfo> {
    static SCENARIOS: OnceLock<RidAllocator<ScenarioInfo>> = OnceLock::new();
    SCENARIOS.get_or_init(RidAllocator::new)
}

fn instances() -> &'static RidAllocator<InstanceInfo> {
    static INSTANCES: OnceLock<RidAllocator<InstanceInfo>> = OnceLock::new();
    INSTANCES.get_or_init(RidAllocator::new)
}

fn meshes() -> &'static RidAllocator<MeshInfo> {
    static MESHES: OnceLock<RidAllocator<MeshInfo>> = OnceLock::new();
    MESHES.get_or_init(RidAllocator::new)
}

#[cfg(test)]
pub(crate) fn reset_for_tests() {
    viewports().clear();
    scenarios().clear();
    instances().clear();
    meshes().clear();
}

pub fn viewport_create() -> Rid {
    viewports().allocate(ViewportInfo::default())
}

pub fn viewport_get(rid: Rid) -> Option<ViewportInfo> {
    viewports().get(rid)
}

pub fn viewport_contains(rid: Rid) -> bool {
    viewports().contains(rid)
}

/// Frees a viewport and clears child viewports that name it as parent.
pub fn viewport_free(rid: Rid) -> bool {
    if viewports().free(rid).is_none() {
        return false;
    }
    for child in viewports().iter_live() {
        viewports().with_mut(child, |state| {
            if state.parent_viewport == rid {
                state.parent_viewport = Rid::none();
            }
        });
    }
    true
}

pub fn viewport_set_size(rid: Rid, width: i32, height: i32, view_count: i32) {
    viewports().with_mut(rid, |viewport| {
        viewport.size = Vector2i::new(width.max(0), height.max(0));
        viewport.view_count = view_count.max(1);
    });
}

pub fn viewport_set_active(rid: Rid, active: bool) {
    viewports().with_mut(rid, |viewport| viewport.active = active);
}

pub fn viewport_attach_camera(rid: Rid, camera: Rid) {
    if camera.is_valid() && !camera::camera_contains(camera) {
        return;
    }
    viewports().with_mut(rid, |viewport| viewport.camera = camera);
}

pub fn viewport_set_scenario(rid: Rid, scenario: Rid) {
    if scenario.is_valid() && !scenarios().contains(scenario) {
        return;
    }
    viewports().with_mut(rid, |viewport| viewport.scenario = scenario);
}

/// Attaches a canvas. Re-attaching the same canvas is a no-op; the canvas keeps
/// its existing layer, sublayer and transform.
pub fn viewport_attach_canvas(rid: Rid, canvas: Rid) -> bool {
    if !super::canvas::canvas_contains(canvas) {
        return false;
    }
    viewports()
        .with_mut(rid, |viewport| {
            viewport.canvases.entry(canvas).or_default();
        })
        .is_some()
}

pub fn viewport_remove_canvas(rid: Rid, canvas: Rid) -> bool {
    viewports()
        .with_mut(rid, |viewport| viewport.canvases.remove(&canvas).is_some())
        .unwrap_or(false)
}

pub fn viewport_set_canvas_cull_mask(rid: Rid, mask: u32) {
    viewports().with_mut(rid, |viewport| viewport.canvas_cull_mask = mask);
}

pub fn viewport_set_canvas_stacking(rid: Rid, canvas: Rid, layer: i32, sublayer: i32) {
    viewports().with_mut(rid, |viewport| {
        if let Some(attachment) = viewport.canvases.get_mut(&canvas) {
            attachment.layer = layer;
            attachment.sublayer = sublayer;
        }
    });
}

pub fn viewport_set_canvas_transform(rid: Rid, canvas: Rid, transform: Transform2D) {
    viewports().with_mut(rid, |viewport| {
        if let Some(attachment) = viewport.canvases.get_mut(&canvas) {
            attachment.transform = transform;
        }
    });
}

pub fn viewport_set_global_canvas_transform(rid: Rid, transform: Transform2D) {
    viewports().with_mut(rid, |viewport| viewport.global_canvas_transform = transform);
}

pub fn viewport_set_update_mode(rid: Rid, mode: i64) {
    viewports().with_mut(rid, |viewport| viewport.update_mode = mode);
}

pub fn viewport_set_clear_mode(rid: Rid, mode: i64) {
    viewports().with_mut(rid, |viewport| viewport.clear_mode = mode);
}

pub fn viewport_set_parent_viewport(rid: Rid, parent: Rid) {
    if parent.is_valid() && !viewports().contains(parent) {
        return;
    }
    viewports().with_mut(rid, |viewport| viewport.parent_viewport = parent);
}

/// Removes a canvas from every viewport, used when the canvas is freed.
pub fn detach_canvas_from_viewports(canvas: Rid) {
    for viewport in viewports().iter_live() {
        viewports().with_mut(viewport, |state| {
            state.canvases.remove(&canvas);
        });
    }
}

pub fn viewport_ids() -> Vec<Rid> {
    viewports().iter_live()
}

pub fn viewport_count() -> usize {
    viewports().len()
}

pub fn scenario_create() -> Rid {
    scenarios().allocate(ScenarioInfo::default())
}

pub fn scenario_get(rid: Rid) -> Option<ScenarioInfo> {
    scenarios().get(rid)
}

pub fn scenario_contains(rid: Rid) -> bool {
    scenarios().contains(rid)
}

/// Frees a scenario and detaches its instances, as
/// `RendererSceneCull::free` does.
pub fn scenario_free(rid: Rid) -> bool {
    let Some(scenario) = scenarios().free(rid) else {
        return false;
    };
    for instance in scenario.instances {
        instances().with_mut(instance, |state| state.scenario = Rid::none());
    }
    true
}

pub fn scenario_count() -> usize {
    scenarios().len()
}

pub fn scenario_instance_count(rid: Rid) -> usize {
    scenarios()
        .with(rid, |scenario| scenario.instances.len())
        .unwrap_or(0)
}

/// Frees a camera and clears viewport references to it.
pub fn free_camera(rid: Rid) -> bool {
    if !camera::camera_contains(rid) {
        return false;
    }
    camera::camera_free(rid);
    for viewport in viewports().iter_live() {
        viewports().with_mut(viewport, |state| {
            if state.camera == rid {
                state.camera = Rid::none();
            }
        });
    }
    true
}

pub fn instance_create() -> Rid {
    instances().allocate(InstanceInfo::default())
}

pub fn instance_get(rid: Rid) -> Option<InstanceInfo> {
    instances().get(rid)
}

pub fn instance_contains(rid: Rid) -> bool {
    instances().contains(rid)
}

pub fn instance_free(rid: Rid) -> bool {
    let Some(instance) = instances().free(rid) else {
        return false;
    };
    detach_instance_from_scenario(instance.scenario, rid);
    true
}

fn detach_instance_from_scenario(scenario: Rid, instance: Rid) {
    scenarios().with_mut(scenario, |state| {
        state.instances.retain(|candidate| *candidate != instance);
    });
}

pub fn instance_set_scenario(rid: Rid, scenario: Rid) {
    if scenario.is_valid() && !scenarios().contains(scenario) {
        return;
    }
    let Some(old) = instances().with(rid, |state| state.scenario) else {
        return;
    };
    if old == scenario {
        return;
    }
    detach_instance_from_scenario(old, rid);
    instances().with_mut(rid, |state| state.scenario = scenario);
    scenarios().with_mut(scenario, |state| {
        if !state.instances.contains(&rid) {
            state.instances.push(rid);
        }
    });
}

pub fn instance_set_transform(rid: Rid, transform: Transform3D) {
    instances().with_mut(rid, |state| state.transform = transform);
}

pub fn instance_set_base(rid: Rid, base: Rid) {
    instances().with_mut(rid, |state| state.base = base);
}

pub fn instance_set_visible(rid: Rid, visible: bool) {
    instances().with_mut(rid, |state| state.visible = visible);
}

pub fn instance_set_layers(rid: Rid, layers: u32) {
    instances().with_mut(rid, |state| state.layers = layers);
}

pub fn instance_set_aabb(rid: Rid, aabb: Aabb) {
    instances().with_mut(rid, |state| state.aabb = Some(aabb));
}

pub fn instance_set_custom_aabb(rid: Rid, aabb: Option<Aabb>) {
    instances().with_mut(rid, |state| state.custom_aabb = aabb);
}

pub fn instance_count() -> usize {
    instances().len()
}

pub fn mesh_create() -> Rid {
    meshes().allocate(MeshInfo::default())
}

pub fn mesh_contains(rid: Rid) -> bool {
    meshes().contains(rid)
}

/// Frees a mesh handle and clears instance bases that reference it.
pub fn mesh_free(rid: Rid) -> bool {
    if meshes().free(rid).is_none() {
        return false;
    }
    super::gpu_storage::mesh_free(rid);
    for instance in instances().iter_live() {
        instances().with_mut(instance, |state| {
            if state.base == rid {
                state.base = Rid::none();
            }
        });
    }
    true
}

pub fn mesh_add_surface(rid: Rid, surface: MeshSurface) -> Result<(), String> {
    if surface.vertices.is_empty() {
        return Err("mesh surface needs at least one vertex".to_string());
    }
    if let Some(index) = surface
        .indices
        .iter()
        .find(|index| **index as usize >= surface.vertices.len())
    {
        return Err(format!(
            "mesh index {index} is outside {} vertices",
            surface.vertices.len()
        ));
    }
    let mut stored = false;
    meshes().with_mut(rid, |mesh| {
        mesh.surfaces.push(surface);
        mesh.generation = mesh.generation.wrapping_add(1);
        stored = true;
    });
    if stored {
        Ok(())
    } else {
        Err(format!("mesh RID {} does not exist", rid.get_id()))
    }
}

pub fn mesh_generation(rid: Rid) -> Option<u64> {
    meshes().with(rid, |mesh| mesh.generation)
}

pub fn mesh_surfaces(rid: Rid) -> Option<(u64, Vec<MeshSurface>)> {
    meshes().with(rid, |mesh| (mesh.generation, mesh.surfaces.clone()))
}

pub fn mesh_get_surface_count(rid: Rid) -> usize {
    meshes().with(rid, |mesh| mesh.surfaces.len()).unwrap_or(0)
}

pub fn mesh_count() -> usize {
    meshes().len()
}
