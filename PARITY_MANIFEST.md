# Bodot Parity Manifest

Generated from `godotengine/godot` tag `4.8-stable` (version 4.8.0-stable) by `tools/gen_parity_manifest.py`.

Status legend: `[ ]` not started, `[~]` in progress, `[x]` parity verified.
Regenerate with `python3 tools/gen_parity_manifest.py`; statuses persist in `parity_manifest.json`.

## Summary

| Subsystem | Classes | Methods | Properties | Signals | Verified |
| --- | ---: | ---: | ---: | ---: | ---: |
| `bodot-core` | 160 | 2444 | 1238 | 16 | 34 |
| `bodot-drivers` | 0 | 0 | 0 | 0 | 0 |
| `bodot-servers` | 135 | 3088 | 458 | 33 | 9 |
| `bodot-scene` | 472 | 3701 | 3312 | 334 | 71 |
| `bodot-modules` | 275 | 1103 | 557 | 59 | 1 |
| `bodot-platform` | 7 | 0 | 962 | 0 | 0 |
| `bodot-editor` | 63 | 605 | 676 | 76 | 0 |
| `bodot-main` | 0 | 0 | 0 | 0 | 0 |
| **Total** | **1112** | **10941** | **7203** | **518** | **115** |

## Upstream unit tests

| Area | TEST_CASE count |
| --- | ---: |
| `tests/core` | 865 |
| `tests/scene` | 358 |
| `tests/servers` | 47 |
| **Total** | **1270** |

## Server interfaces (pure virtuals)

| Header | Virtual methods |
| --- | ---: |
| `servers/audio/audio_driver.h` | 8 |
| `servers/display/accessibility_server.h` | 85 |
| `servers/display/display_server.h` | 43 |
| `servers/navigation_2d/navigation_server_2d.h` | 140 |
| `servers/navigation_3d/navigation_server_3d.h` | 158 |
| `servers/physics_2d/direct_states/physics_direct_body_state_2d.h` | 46 |
| `servers/physics_2d/direct_states/physics_direct_space_state_2d.h` | 6 |
| `servers/physics_2d/physics_server_2d.h` | 138 |
| `servers/physics_3d/direct_states/physics_direct_body_state_3d.h` | 48 |
| `servers/physics_3d/direct_states/physics_direct_space_state_3d.h` | 7 |
| `servers/physics_3d/physics_server_3d.h` | 196 |
| `servers/rendering/environment/renderer_fog.h` | 8 |
| `servers/rendering/environment/renderer_gi.h` | 29 |
| `servers/rendering/renderer_canvas_render.h` | 17 |
| `servers/rendering/renderer_compositor.h` | 22 |
| `servers/rendering/renderer_geometry_instance.h` | 28 |
| `servers/rendering/renderer_rd/effects/spatial_upscaler.h` | 3 |
| `servers/rendering/renderer_rd/renderer_scene_render_rd.h` | 9 |
| `servers/rendering/renderer_rd/storage_rd/material_storage.h` | 8 |
| `servers/rendering/renderer_rd/storage_rd/render_buffer_custom_data_rd.h` | 2 |
| `servers/rendering/renderer_scene_render.h` | 61 |
| `servers/rendering/rendering_context_driver.h` | 25 |
| `servers/rendering/rendering_device_driver.h` | 139 |
| `servers/rendering/rendering_method.h` | 227 |
| `servers/rendering/rendering_server.h` | 574 |
| `servers/rendering/rendering_shader_container.h` | 6 |
| `servers/rendering/rendering_shader_library.h` | 2 |
| `servers/rendering/storage/light_storage.h` | 132 |
| `servers/rendering/storage/material_storage.h` | 39 |
| `servers/rendering/storage/mesh_storage.h` | 73 |
| `servers/rendering/storage/particles_storage.h` | 70 |
| `servers/rendering/storage/render_data.h` | 4 |
| `servers/rendering/storage/render_scene_buffers.h` | 5 |
| `servers/rendering/storage/render_scene_data.h` | 6 |
| `servers/rendering/storage/texture_storage.h` | 116 |
| `servers/rendering/storage/utilities.h` | 29 |
| `servers/text/text_server.h` | 213 |
| `servers/xr/xr_interface.h` | 13 |

## Modules

- `astcenc`
- `basis_universal`
- `bcdec`
- `betsy`
- `bmp`
- `camera`
- `csg` — classes: CSGBox3D, CSGCombiner3D, CSGCylinder3D, CSGMesh3D, CSGPolygon3D, CSGPrimitive3D, CSGShape3D, CSGSphere3D, CSGTorus3D
- `cvtt`
- `dds`
- `enet` — classes: ENetConnection, ENetMultiplayerPeer, ENetPacketPeer
- `etcpak`
- `fbx` — classes: EditorSceneFormatImporterFBX2GLTF, EditorSceneFormatImporterUFBX, FBXDocument, FBXState
- `freetype`
- `gdscript` — classes: GDScript, GDScriptFunctionState, GDScriptSyntaxHighlighter
- `glslang`
- `gltf` — classes: EditorSceneFormatImporterBlend, EditorSceneFormatImporterGLTF, GLTFAccessor, GLTFAnimation, GLTFBufferView, GLTFCamera, GLTFDocument, GLTFDocumentExtension, GLTFDocumentExtensionConvertImporterMesh, GLTFLight, GLTFMesh, GLTFNode, GLTFObjectModelProperty, GLTFPhysicsBody, GLTFPhysicsShape, GLTFSkeleton, GLTFSkin, GLTFSpecGloss, GLTFState, GLTFTexture, GLTFTextureSampler
- `godot_physics_2d`
- `godot_physics_3d`
- `gridmap` — classes: GridMap, GridMapEditorPlugin
- `hdr`
- `interactive_music` — classes: AudioStreamInteractive, AudioStreamPlaybackInteractive, AudioStreamPlaybackPlaylist, AudioStreamPlaybackSynchronized, AudioStreamPlaylist, AudioStreamSynchronized
- `jolt_physics`
- `jpg`
- `jsonrpc` — classes: JSONRPC
- `ktx`
- `lightmapper_rd` — classes: LightmapperRD
- `mbedtls`
- `meshoptimizer`
- `mobile_vr` — classes: MobileVRInterface
- `mono` — classes: CSharpScript
- `mp3` — classes: AudioStreamMP3, ResourceImporterMP3
- `msdfgen`
- `multiplayer` — classes: MultiplayerSpawner, MultiplayerSynchronizer, OfflineMultiplayerPeer, SceneMultiplayer, SceneReplicationConfig
- `navigation_2d`
- `navigation_3d` — classes: NavigationMeshGenerator
- `noise` — classes: FastNoiseLite, Noise, NoiseTexture2D, NoiseTexture3D
- `objectdb_profiler`
- `ogg` — classes: OggPacketSequence, OggPacketSequencePlayback
- `openxr` — classes: OpenXRAPIExtension, OpenXRAction, OpenXRActionBindingModifier, OpenXRActionMap, OpenXRActionSet, OpenXRAnalogThresholdModifier, OpenXRAnchorTracker, OpenXRAndroidThreadSettingsExtension, OpenXRBindingModifier, OpenXRBindingModifierEditor, OpenXRCompositionLayer, OpenXRCompositionLayerCylinder, OpenXRCompositionLayerEquirect, OpenXRCompositionLayerQuad, OpenXRDpadBindingModifier, OpenXRExtensionWrapper, OpenXRExtensionWrapperExtension, OpenXRFoveatedInsetViewport, OpenXRFrameSynthesisExtension, OpenXRFutureExtension, OpenXRFutureResult, OpenXRHand, OpenXRHapticBase, OpenXRHapticVibration, OpenXRIPBinding, OpenXRIPBindingModifier, OpenXRInteractionProfile, OpenXRInteractionProfileEditor, OpenXRInteractionProfileEditorBase, OpenXRInteractionProfileMetadata, OpenXRInterface, OpenXRMarkerTracker, OpenXRPlaneTracker, OpenXRRenderModel, OpenXRRenderModelExtension, OpenXRRenderModelManager, OpenXRSpatialAnchorCapability, OpenXRSpatialCapabilityConfigurationAnchor, OpenXRSpatialCapabilityConfigurationAprilTag, OpenXRSpatialCapabilityConfigurationAruco, OpenXRSpatialCapabilityConfigurationBaseHeader, OpenXRSpatialCapabilityConfigurationMicroQrCode, OpenXRSpatialCapabilityConfigurationPlaneTracking, OpenXRSpatialCapabilityConfigurationQrCode, OpenXRSpatialComponentAnchorList, OpenXRSpatialComponentBounded2DList, OpenXRSpatialComponentBounded3DList, OpenXRSpatialComponentData, OpenXRSpatialComponentMarkerList, OpenXRSpatialComponentMesh2DList, OpenXRSpatialComponentMesh3DList, OpenXRSpatialComponentParentList, OpenXRSpatialComponentPersistenceList, OpenXRSpatialComponentPlaneAlignmentList, OpenXRSpatialComponentPlaneSemanticLabelList, OpenXRSpatialComponentPolygon2DList, OpenXRSpatialContainerExtension, OpenXRSpatialContainerSelfRenderingExtension, OpenXRSpatialContainerState, OpenXRSpatialContextPersistenceConfig, OpenXRSpatialEntityExtension, OpenXRSpatialEntityTracker, OpenXRSpatialMarkerTrackingCapability, OpenXRSpatialPlaneTrackingCapability, OpenXRSpatialQueryResultData, OpenXRStructureBase, OpenXRVisibilityMask
- `raycast`
- `svg`
- `text_server_adv` — classes: TextServerAdvanced
- `text_server_fb` — classes: TextServerFallback
- `texture_streaming` — classes: TextureStreaming
- `tga`
- `theora` — classes: VideoStreamTheora
- `tilemap` — classes: TileData, TileMap, TileMapLayer, TileMapPattern, TileSet, TileSetAtlasSource, TileSetScenesCollectionSource, TileSetSource
- `tinyexr`
- `upnp`
- `vhacd`
- `visionos_xr`
- `visual_shader` — classes: ShaderGraph, VisualShader, VisualShaderGroup, VisualShaderNode, VisualShaderNodeBillboard, VisualShaderNodeBooleanConstant, VisualShaderNodeBooleanParameter, VisualShaderNodeClamp, VisualShaderNodeColorConstant, VisualShaderNodeColorFunc, VisualShaderNodeColorOp, VisualShaderNodeColorParameter, VisualShaderNodeComment, VisualShaderNodeCompare, VisualShaderNodeConstant, VisualShaderNodeCubemap, VisualShaderNodeCubemapParameter, VisualShaderNodeCurveTexture, VisualShaderNodeCurveXYZTexture, VisualShaderNodeCustom, VisualShaderNodeDerivativeFunc, VisualShaderNodeDeterminant, VisualShaderNodeDistanceFade, VisualShaderNodeDotProduct, VisualShaderNodeExpression, VisualShaderNodeFaceForward, VisualShaderNodeFloatConstant, VisualShaderNodeFloatFunc, VisualShaderNodeFloatOp, VisualShaderNodeFloatParameter, VisualShaderNodeFrame, VisualShaderNodeFresnel, VisualShaderNodeGlobalExpression, VisualShaderNodeGroup, VisualShaderNodeGroupBase, VisualShaderNodeGroupInput, VisualShaderNodeGroupOutput, VisualShaderNodeIf, VisualShaderNodeInput, VisualShaderNodeIntConstant, VisualShaderNodeIntFunc, VisualShaderNodeIntOp, VisualShaderNodeIntParameter, VisualShaderNodeIs, VisualShaderNodeLinearSceneDepth, VisualShaderNodeMix, VisualShaderNodeMultiplyAdd, VisualShaderNodeOuterProduct, VisualShaderNodeOutput, VisualShaderNodeParameter, VisualShaderNodeParameterRef, VisualShaderNodeParticleAccelerator, VisualShaderNodeParticleBoxEmitter, VisualShaderNodeParticleConeVelocity, VisualShaderNodeParticleEmit, VisualShaderNodeParticleEmitter, VisualShaderNodeParticleMeshEmitter, VisualShaderNodeParticleMultiplyByAxisAngle, VisualShaderNodeParticleOutput, VisualShaderNodeParticleRandomness, VisualShaderNodeParticleRingEmitter, VisualShaderNodeParticleSphereEmitter, VisualShaderNodeProximityFade, VisualShaderNodeRandomRange, VisualShaderNodeRemap, VisualShaderNodeReroute, VisualShaderNodeResizableBase, VisualShaderNodeRotationByAxis, VisualShaderNodeSDFRaymarch, VisualShaderNodeSDFToScreenUV, VisualShaderNodeSample3D, VisualShaderNodeScreenNormalWorldSpace, VisualShaderNodeScreenUVToSDF, VisualShaderNodeSmoothStep, VisualShaderNodeStep, VisualShaderNodeSwitch, VisualShaderNodeTexture, VisualShaderNodeTexture2DArray, VisualShaderNodeTexture2DArrayParameter, VisualShaderNodeTexture2DParameter, VisualShaderNodeTexture3D, VisualShaderNodeTexture3DParameter, VisualShaderNodeTextureParameter, VisualShaderNodeTextureParameterTriplanar, VisualShaderNodeTextureSDF, VisualShaderNodeTextureSDFNormal, VisualShaderNodeTransformCompose, VisualShaderNodeTransformConstant, VisualShaderNodeTransformDecompose, VisualShaderNodeTransformFunc, VisualShaderNodeTransformOp, VisualShaderNodeTransformParameter, VisualShaderNodeTransformVecMult, VisualShaderNodeUIntConstant, VisualShaderNodeUIntFunc, VisualShaderNodeUIntOp, VisualShaderNodeUIntParameter, VisualShaderNodeUVFunc, VisualShaderNodeUVPolarCoord, VisualShaderNodeVarying, VisualShaderNodeVaryingGetter, VisualShaderNodeVaryingSetter, VisualShaderNodeVec2Constant, VisualShaderNodeVec2Parameter, VisualShaderNodeVec3Constant, VisualShaderNodeVec3Parameter, VisualShaderNodeVec4Constant, VisualShaderNodeVec4Parameter, VisualShaderNodeVectorBase, VisualShaderNodeVectorCompose, VisualShaderNodeVectorDecompose, VisualShaderNodeVectorDistance, VisualShaderNodeVectorFunc, VisualShaderNodeVectorLen, VisualShaderNodeVectorOp, VisualShaderNodeVectorRefract, VisualShaderNodeWorldPositionFromDepth
- `vorbis` — classes: AudioStreamOggVorbis, AudioStreamPlaybackOggVorbis, ResourceImporterOggVorbis
- `webp`
- `webrtc` — classes: WebRTCDataChannel, WebRTCDataChannelExtension, WebRTCMultiplayerPeer, WebRTCPeerConnectionExtension
- `websocket` — classes: WebSocketMultiplayerPeer
- `webxr` — classes: WebXRInterface
- `xatlas_unwrap`
- `zip` — classes: ZIPPacker, ZIPReader

## Resource formats

`bmp`, `ccube`, `ccubearray`, `cs`, `csv`, `ctex`, `ctex3d`, `ctexarray`, `dds`, `exr`, `fnt`, `font`, `gd`, `gdc`, `gdshader`, `gdshaderinc`, `glsl`, `hdr`, `image`, `jpeg`, `jpg`, `json`, `ktx`, `ktx2`, `mo`, `mp1`, `mp2`, `mp3`, `obj`, `ogg`, `ogv`, `otc`, `otf`, `pfb`, `pfm`, `po`, `res`, `stex`, `svg`, `tga`, `tres`, `tscn`, `ttc`, `ttf`, `wav`, `webp`, `woff`, `woff2`

## GDScript surface

- Tokens (40): `INF`, `NAN`, `PI`, `TAU`, `and`, `as`, `assert`, `await`, `break`, `breakpoint`, `class`, `class_name`, `const`, `continue`, `elif`, `else`, `enum`, `extends`, `for`, `func`, `if`, `in`, `is`, `match`, `namespace`, `not`, `or`, `pass`, `preload`, `return`, `self`, `signal`, `static`, `super`, `trait`, `var`, `void`, `when`, `while`, `yield`
- Keywords (40): `INF`, `NAN`, `PI`, `TAU`, `and`, `as`, `assert`, `await`, `break`, `breakpoint`, `class`, `class_name`, `const`, `continue`, `elif`, `else`, `enum`, `extends`, `for`, `func`, `if`, `in`, `is`, `match`, `namespace`, `not`, `or`, `pass`, `preload`, `return`, `self`, `signal`, `static`, `super`, `trait`, `var`, `void`, `when`, `while`, `yield`
- Annotations (39): `@abstract`, `@deprecated`, `@experimental`, `@export`, `@export_category`, `@export_color_no_alpha`, `@export_custom`, `@export_dir`, `@export_enum`, `@export_exp_easing`, `@export_file`, `@export_file_path`, `@export_flags`, `@export_flags_2d_navigation`, `@export_flags_2d_physics`, `@export_flags_2d_render`, `@export_flags_3d_navigation`, `@export_flags_3d_physics`, `@export_flags_3d_render`, `@export_flags_avoidance`, `@export_global_dir`, `@export_global_file`, `@export_group`, `@export_multiline`, `@export_node_path`, `@export_placeholder`, `@export_range`, `@export_storage`, `@export_subgroup`, `@export_tool_button`, `@icon`, `@onready`, `@rpc`, `@static_unload`, `@tool`, `@tutorial`, `@warning_ignore`, `@warning_ignore_restore`, `@warning_ignore_start`

## `bodot-core`

| Status | Class | Inherits | Methods | Props | Signals |
| --- | --- | --- | ---: | ---: | ---: |
| [x] | `@GDScript` | `` | 16 | 0 | 0 |
| [~] | `@GlobalScope` | `` | 114 | 42 | 0 |
| [x] | `AABB` | `` | 25 | 3 | 0 |
| [~] | `AESContext` | `RefCounted` | 4 | 0 | 0 |
| [ ] | `AStar2D` | `RefCounted` | 26 | 1 | 0 |
| [ ] | `AStar3D` | `RefCounted` | 26 | 1 | 0 |
| [ ] | `AStarGrid2D` | `RefCounted` | 17 | 9 | 0 |
| [ ] | `Array` | `` | 51 | 0 | 0 |
| [x] | `Basis` | `` | 21 | 3 | 0 |
| [~] | `Callable` | `` | 21 | 0 | 0 |
| [x] | `ClassDB` | `Object` | 31 | 0 | 0 |
| [ ] | `Color` | `` | 26 | 14 | 0 |
| [x] | `ConfigFile` | `RefCounted` | 17 | 0 | 0 |
| [~] | `Crypto` | `RefCounted` | 9 | 0 | 0 |
| [~] | `CryptoKey` | `Resource` | 5 | 0 | 0 |
| [~] | `DTLSServer` | `RefCounted` | 2 | 0 | 0 |
| [ ] | `Dictionary` | `` | 34 | 0 | 0 |
| [~] | `DirAccess` | `RefCounted` | 38 | 2 | 0 |
| [x] | `EncodedObjectAsID` | `RefCounted` | 0 | 1 | 0 |
| [x] | `Engine` | `Object` | 27 | 7 | 0 |
| [~] | `EngineDebugger` | `Object` | 23 | 0 | 0 |
| [~] | `EngineProfiler` | `RefCounted` | 3 | 0 | 0 |
| [x] | `Expression` | `RefCounted` | 4 | 0 | 0 |
| [~] | `FileAccess` | `RefCounted` | 66 | 1 | 0 |
| [ ] | `FuzzySearch` | `RefCounted` | 2 | 8 | 0 |
| [ ] | `FuzzySearchMatch` | `RefCounted` | 1 | 3 | 0 |
| [~] | `GDExtension` | `Resource` | 2 | 0 | 0 |
| [~] | `GDExtensionManager` | `Object` | 7 | 0 | 3 |
| [~] | `Geometry2D` | `Object` | 24 | 0 | 0 |
| [~] | `Geometry3D` | `Object` | 15 | 0 | 0 |
| [~] | `GodotInstance` | `Object` | 7 | 0 | 0 |
| [~] | `HMACContext` | `RefCounted` | 3 | 0 | 0 |
| [ ] | `HTTPClient` | `RefCounted` | 16 | 3 | 0 |
| [x] | `HashingContext` | `RefCounted` | 3 | 0 | 0 |
| [~] | `IP` | `Object` | 10 | 0 | 0 |
| [~] | `Image` | `Resource` | 76 | 1 | 0 |
| [~] | `ImageFormatLoader` | `RefCounted` | 0 | 0 | 0 |
| [~] | `ImageFormatLoaderExtension` | `ImageFormatLoader` | 4 | 0 | 0 |
| [ ] | `Input` | `Object` | 75 | 5 | 1 |
| [ ] | `InputEvent` | `Resource` | 13 | 1 | 0 |
| [ ] | `InputEventAction` | `InputEvent` | 0 | 4 | 0 |
| [ ] | `InputEventFromWindow` | `InputEvent` | 0 | 1 | 0 |
| [ ] | `InputEventGesture` | `InputEventWithModifiers` | 0 | 2 | 0 |
| [ ] | `InputEventJoypadButton` | `InputEvent` | 0 | 3 | 0 |
| [ ] | `InputEventJoypadMotion` | `InputEvent` | 0 | 2 | 0 |
| [ ] | `InputEventKey` | `InputEventWithModifiers` | 7 | 7 | 0 |
| [ ] | `InputEventMIDI` | `InputEvent` | 0 | 8 | 0 |
| [ ] | `InputEventMagnifyGesture` | `InputEventGesture` | 0 | 1 | 0 |
| [ ] | `InputEventMouse` | `InputEventWithModifiers` | 0 | 4 | 0 |
| [ ] | `InputEventMouseButton` | `InputEventMouse` | 0 | 5 | 0 |
| [ ] | `InputEventMouseMotion` | `InputEventMouse` | 0 | 7 | 0 |
| [ ] | `InputEventPanGesture` | `InputEventGesture` | 0 | 1 | 0 |
| [ ] | `InputEventScreenDrag` | `InputEventFromWindow` | 0 | 9 | 0 |
| [ ] | `InputEventScreenTouch` | `InputEventFromWindow` | 0 | 6 | 0 |
| [~] | `InputEventShortcut` | `InputEvent` | 0 | 1 | 0 |
| [ ] | `InputEventWithModifiers` | `InputEventFromWindow` | 2 | 6 | 0 |
| [x] | `InputMap` | `Object` | 14 | 0 | 1 |
| [~] | `JNISingleton` | `Object` | 1 | 0 | 0 |
| [x] | `JSON` | `Resource` | 8 | 1 | 0 |
| [~] | `JavaClass` | `RefCounted` | 4 | 0 | 0 |
| [~] | `JavaClassWrapper` | `Object` | 4 | 0 | 0 |
| [~] | `JavaObject` | `RefCounted` | 2 | 0 | 0 |
| [~] | `JavaScriptBridge` | `Object` | 10 | 0 | 1 |
| [~] | `JavaScriptObject` | `RefCounted` | 0 | 0 | 0 |
| [~] | `Logger` | `RefCounted` | 2 | 0 | 0 |
| [~] | `MainLoop` | `Object` | 4 | 0 | 1 |
| [x] | `Marshalls` | `Object` | 6 | 0 | 0 |
| [ ] | `MissingResource` | `Resource` | 0 | 2 | 0 |
| [x] | `Mutex` | `RefCounted` | 3 | 0 | 0 |
| [x] | `NodePath` | `` | 11 | 0 | 0 |
| [~] | `OS` | `Object` | 78 | 3 | 0 |
| [~] | `Object` | `` | 62 | 0 | 2 |
| [~] | `OptimizedTranslation` | `Translation` | 1 | 0 | 0 |
| [~] | `PCKPacker` | `RefCounted` | 5 | 0 | 0 |
| [~] | `PackedByteArray` | `` | 69 | 0 | 0 |
| [~] | `PackedColorArray` | `` | 23 | 0 | 0 |
| [~] | `PackedDataContainer` | `Resource` | 2 | 0 | 0 |
| [x] | `PackedDataContainerRef` | `RefCounted` | 1 | 0 | 0 |
| [~] | `PackedFloat32Array` | `` | 23 | 0 | 0 |
| [~] | `PackedFloat64Array` | `` | 23 | 0 | 0 |
| [~] | `PackedInt32Array` | `` | 23 | 0 | 0 |
| [~] | `PackedInt64Array` | `` | 23 | 0 | 0 |
| [~] | `PackedStringArray` | `` | 23 | 0 | 0 |
| [~] | `PackedVector2Array` | `` | 23 | 0 | 0 |
| [~] | `PackedVector3Array` | `` | 23 | 0 | 0 |
| [~] | `PackedVector4Array` | `` | 23 | 0 | 0 |
| [ ] | `PacketPeer` | `RefCounted` | 6 | 1 | 0 |
| [~] | `PacketPeerDTLS` | `PacketPeer` | 4 | 0 | 0 |
| [~] | `PacketPeerExtension` | `PacketPeer` | 4 | 0 | 0 |
| [ ] | `PacketPeerStream` | `PacketPeer` | 0 | 3 | 0 |
| [~] | `PacketPeerUDP` | `PacketPeer` | 13 | 0 | 0 |
| [~] | `Performance` | `Object` | 8 | 0 | 0 |
| [ ] | `Plane` | `` | 11 | 5 | 0 |
| [~] | `ProjectSettings` | `Object` | 21 | 973 | 1 |
| [ ] | `Projection` | `` | 26 | 4 | 0 |
| [ ] | `Quaternion` | `` | 19 | 4 | 0 |
| [~] | `RID` | `` | 2 | 0 | 0 |
| [x] | `RandomNumberGenerator` | `RefCounted` | 7 | 2 | 0 |
| [x] | `Rect2` | `` | 16 | 3 | 0 |
| [ ] | `Rect2i` | `` | 13 | 3 | 0 |
| [~] | `RefCounted` | `Object` | 4 | 0 | 0 |
| [~] | `RegEx` | `RefCounted` | 10 | 0 | 0 |
| [~] | `RegExMatch` | `RefCounted` | 4 | 3 | 0 |
| [~] | `Resource` | `RefCounted` | 18 | 4 | 2 |
| [~] | `ResourceFormatLoader` | `RefCounted` | 11 | 0 | 0 |
| [~] | `ResourceFormatSaver` | `RefCounted` | 5 | 0 | 0 |
| [~] | `ResourceImporter` | `RefCounted` | 1 | 0 | 0 |
| [x] | `ResourceLoader` | `Object` | 15 | 0 | 0 |
| [~] | `ResourceSaver` | `Object` | 6 | 0 | 0 |
| [x] | `ResourceUID` | `Object` | 12 | 0 | 0 |
| [~] | `Script` | `Resource` | 17 | 1 | 0 |
| [~] | `ScriptBacktrace` | `RefCounted` | 16 | 0 | 0 |
| [~] | `ScriptExtension` | `Script` | 37 | 0 | 0 |
| [~] | `ScriptLanguage` | `Object` | 0 | 0 | 0 |
| [~] | `ScriptLanguageExtension` | `ScriptLanguage` | 60 | 0 | 0 |
| [x] | `Semaphore` | `RefCounted` | 3 | 0 | 0 |
| [ ] | `Shortcut` | `Resource` | 3 | 1 | 0 |
| [ ] | `Signal` | `` | 10 | 0 | 0 |
| [~] | `SocketServer` | `RefCounted` | 4 | 0 | 0 |
| [ ] | `StreamPeer` | `RefCounted` | 33 | 1 | 0 |
| [ ] | `StreamPeerBuffer` | `StreamPeer` | 6 | 1 | 0 |
| [~] | `StreamPeerExtension` | `StreamPeer` | 5 | 0 | 0 |
| [~] | `StreamPeerGZIP` | `StreamPeer` | 4 | 0 | 0 |
| [~] | `StreamPeerSocket` | `StreamPeer` | 3 | 0 | 0 |
| [~] | `StreamPeerTCP` | `StreamPeerSocket` | 6 | 0 | 0 |
| [~] | `StreamPeerTLS` | `StreamPeer` | 6 | 0 | 0 |
| [~] | `StreamPeerUDS` | `StreamPeerSocket` | 3 | 0 | 0 |
| [x] | `String` | `` | 116 | 0 | 0 |
| [x] | `StringName` | `` | 110 | 0 | 0 |
| [~] | `TCPServer` | `SocketServer` | 3 | 0 | 0 |
| [~] | `TLSOptions` | `RefCounted` | 9 | 0 | 0 |
| [x] | `Thread` | `RefCounted` | 7 | 0 | 0 |
| [x] | `Time` | `Object` | 21 | 0 | 0 |
| [x] | `Transform2D` | `` | 21 | 3 | 0 |
| [x] | `Transform3D` | `` | 13 | 2 | 0 |
| [ ] | `Translation` | `Resource` | 10 | 2 | 0 |
| [~] | `TranslationDomain` | `RefCounted` | 13 | 10 | 0 |
| [~] | `TranslationServer` | `Object` | 32 | 1 | 0 |
| [~] | `TriangleMesh` | `RefCounted` | 4 | 0 | 0 |
| [ ] | `UDPServer` | `RefCounted` | 7 | 1 | 0 |
| [~] | `UDSServer` | `SocketServer` | 2 | 0 | 0 |
| [~] | `UPNP` | `RefCounted` | 11 | 3 | 0 |
| [~] | `UPNPDevice` | `RefCounted` | 4 | 6 | 0 |
| [~] | `UndoRedo` | `Object` | 21 | 1 | 1 |
| [x] | `Variant` | `` | 0 | 0 | 0 |
| [x] | `Vector2` | `` | 49 | 2 | 0 |
| [ ] | `Vector2i` | `` | 17 | 2 | 0 |
| [x] | `Vector3` | `` | 48 | 3 | 0 |
| [ ] | `Vector3i` | `` | 16 | 3 | 0 |
| [x] | `Vector4` | `` | 32 | 4 | 0 |
| [ ] | `Vector4i` | `` | 16 | 4 | 0 |
| [~] | `VisionOSXRInterface` | `XRInterface` | 0 | 4 | 0 |
| [~] | `WeakRef` | `RefCounted` | 1 | 0 | 0 |
| [~] | `WebRTCPeerConnection` | `RefCounted` | 12 | 0 | 3 |
| [x] | `WorkerThreadPool` | `Object` | 9 | 0 | 0 |
| [~] | `X509Certificate` | `Resource` | 4 | 0 | 0 |
| [~] | `XMLParser` | `RefCounted` | 17 | 0 | 0 |
| [x] | `bool` | `` | 0 | 0 | 0 |
| [x] | `float` | `` | 0 | 0 | 0 |
| [x] | `int` | `` | 0 | 0 | 0 |

## `bodot-servers`

| Status | Class | Inherits | Methods | Props | Signals |
| --- | --- | --- | ---: | ---: | ---: |
| [~] | `AccessibilityServer` | `Object` | 75 | 0 | 0 |
| [~] | `AudioBusLayout` | `Resource` | 0 | 0 | 0 |
| [~] | `AudioEffect` | `Resource` | 1 | 0 | 0 |
| [ ] | `AudioEffectAmplify` | `AudioEffect` | 0 | 2 | 0 |
| [~] | `AudioEffectBandLimitFilter` | `AudioEffectFilter` | 0 | 0 | 0 |
| [~] | `AudioEffectBandPassFilter` | `AudioEffectFilter` | 0 | 0 | 0 |
| [ ] | `AudioEffectCapture` | `AudioEffect` | 7 | 1 | 0 |
| [ ] | `AudioEffectChorus` | `AudioEffect` | 12 | 27 | 0 |
| [ ] | `AudioEffectCompressor` | `AudioEffect` | 0 | 7 | 0 |
| [ ] | `AudioEffectDelay` | `AudioEffect` | 0 | 13 | 0 |
| [ ] | `AudioEffectDistortion` | `AudioEffect` | 0 | 5 | 0 |
| [~] | `AudioEffectEQ` | `AudioEffect` | 3 | 0 | 0 |
| [~] | `AudioEffectEQ10` | `AudioEffectEQ` | 0 | 0 | 0 |
| [~] | `AudioEffectEQ21` | `AudioEffectEQ` | 0 | 0 | 0 |
| [~] | `AudioEffectEQ6` | `AudioEffectEQ` | 0 | 0 | 0 |
| [ ] | `AudioEffectFilter` | `AudioEffect` | 0 | 4 | 0 |
| [ ] | `AudioEffectHardLimiter` | `AudioEffect` | 0 | 3 | 0 |
| [~] | `AudioEffectHighPassFilter` | `AudioEffectFilter` | 0 | 0 | 0 |
| [~] | `AudioEffectHighShelfFilter` | `AudioEffectFilter` | 0 | 0 | 0 |
| [~] | `AudioEffectInstance` | `RefCounted` | 2 | 0 | 0 |
| [ ] | `AudioEffectLimiter` | `AudioEffect` | 0 | 4 | 0 |
| [~] | `AudioEffectLowPassFilter` | `AudioEffectFilter` | 0 | 0 | 0 |
| [~] | `AudioEffectLowShelfFilter` | `AudioEffectFilter` | 0 | 0 | 0 |
| [~] | `AudioEffectNotchFilter` | `AudioEffectFilter` | 0 | 0 | 0 |
| [ ] | `AudioEffectPanner` | `AudioEffect` | 0 | 1 | 0 |
| [ ] | `AudioEffectPhaser` | `AudioEffect` | 0 | 5 | 0 |
| [ ] | `AudioEffectPitchShift` | `AudioEffect` | 0 | 3 | 0 |
| [ ] | `AudioEffectRecord` | `AudioEffect` | 3 | 1 | 0 |
| [ ] | `AudioEffectReverb` | `AudioEffect` | 0 | 8 | 0 |
| [ ] | `AudioEffectSpectrumAnalyzer` | `AudioEffect` | 0 | 2 | 0 |
| [~] | `AudioEffectSpectrumAnalyzerInstance` | `AudioEffectInstance` | 1 | 0 | 0 |
| [ ] | `AudioEffectStereoEnhance` | `AudioEffect` | 0 | 3 | 0 |
| [~] | `AudioSample` | `RefCounted` | 0 | 0 | 0 |
| [~] | `AudioSamplePlayback` | `RefCounted` | 0 | 0 | 0 |
| [~] | `AudioServer` | `Object` | 49 | 4 | 2 |
| [ ] | `CameraFeed` | `RefCounted` | 16 | 3 | 2 |
| [ ] | `CameraServer` | `Object` | 5 | 1 | 3 |
| [~] | `DisplayServer` | `Object` | 290 | 0 | 1 |
| [~] | `FramebufferCacheRD` | `Object` | 1 | 0 | 0 |
| [~] | `MovieWriter` | `Object` | 8 | 0 | 0 |
| [~] | `NativeMenu` | `Object` | 71 | 0 | 0 |
| [ ] | `NavigationPathQueryParameters2D` | `RefCounted` | 0 | 15 | 0 |
| [x] | `NavigationPathQueryParameters3D` | `RefCounted` | 0 | 15 | 0 |
| [ ] | `NavigationPathQueryResult2D` | `RefCounted` | 1 | 5 | 0 |
| [x] | `NavigationPathQueryResult3D` | `RefCounted` | 1 | 5 | 0 |
| [~] | `NavigationServer2D` | `Object` | 137 | 0 | 3 |
| [~] | `NavigationServer2DManager` | `Object` | 2 | 0 | 0 |
| [x] | `NavigationServer3D` | `Object` | 154 | 0 | 3 |
| [~] | `NavigationServer3DManager` | `Object` | 2 | 0 | 0 |
| [ ] | `PhysicsCastMotionResult2D` | `RefCounted` | 0 | 2 | 0 |
| [ ] | `PhysicsCastMotionResult3D` | `RefCounted` | 0 | 2 | 0 |
| [ ] | `PhysicsCollideShapeResult2D` | `RefCounted` | 3 | 1 | 0 |
| [ ] | `PhysicsCollideShapeResult3D` | `RefCounted` | 3 | 1 | 0 |
| [~] | `PhysicsDirectBodyState2D` | `Object` | 28 | 14 | 0 |
| [~] | `PhysicsDirectBodyState2DExtension` | `PhysicsDirectBodyState2D` | 48 | 0 | 0 |
| [~] | `PhysicsDirectBodyState3D` | `Object` | 28 | 16 | 0 |
| [~] | `PhysicsDirectBodyState3DExtension` | `PhysicsDirectBodyState3D` | 50 | 0 | 0 |
| [~] | `PhysicsDirectSpaceState2D` | `Object` | 12 | 0 | 0 |
| [~] | `PhysicsDirectSpaceState2DExtension` | `PhysicsDirectSpaceState2D` | 7 | 0 | 0 |
| [~] | `PhysicsDirectSpaceState3D` | `Object` | 12 | 0 | 0 |
| [~] | `PhysicsDirectSpaceState3DExtension` | `PhysicsDirectSpaceState3D` | 8 | 0 | 0 |
| [ ] | `PhysicsGetRestInfoResult2D` | `RefCounted` | 0 | 6 | 0 |
| [ ] | `PhysicsGetRestInfoResult3D` | `RefCounted` | 0 | 6 | 0 |
| [ ] | `PhysicsIntersectPointResult2D` | `RefCounted` | 5 | 1 | 0 |
| [ ] | `PhysicsIntersectPointResult3D` | `RefCounted` | 5 | 1 | 0 |
| [ ] | `PhysicsIntersectRayResult2D` | `RefCounted` | 0 | 6 | 0 |
| [ ] | `PhysicsIntersectRayResult3D` | `RefCounted` | 0 | 7 | 0 |
| [ ] | `PhysicsIntersectShapeResult2D` | `RefCounted` | 5 | 1 | 0 |
| [ ] | `PhysicsIntersectShapeResult3D` | `RefCounted` | 5 | 1 | 0 |
| [~] | `PhysicsPointQueryParameters2D` | `RefCounted` | 0 | 6 | 0 |
| [ ] | `PhysicsPointQueryParameters3D` | `RefCounted` | 0 | 5 | 0 |
| [~] | `PhysicsRayQueryParameters2D` | `RefCounted` | 1 | 7 | 0 |
| [ ] | `PhysicsRayQueryParameters3D` | `RefCounted` | 1 | 8 | 0 |
| [x] | `PhysicsServer2D` | `Object` | 119 | 0 | 0 |
| [~] | `PhysicsServer2DExtension` | `PhysicsServer2D` | 140 | 0 | 0 |
| [~] | `PhysicsServer2DManager` | `Object` | 2 | 0 | 0 |
| [~] | `PhysicsServer3D` | `Object` | 177 | 0 | 0 |
| [~] | `PhysicsServer3DExtension` | `PhysicsServer3D` | 198 | 0 | 0 |
| [~] | `PhysicsServer3DManager` | `Object` | 2 | 0 | 0 |
| [~] | `PhysicsServer3DRenderingServerHandler` | `Object` | 6 | 0 | 0 |
| [~] | `PhysicsShapeQueryParameters2D` | `RefCounted` | 0 | 9 | 0 |
| [ ] | `PhysicsShapeQueryParameters3D` | `RefCounted` | 0 | 9 | 0 |
| [~] | `PhysicsTestMotionParameters2D` | `RefCounted` | 0 | 7 | 0 |
| [~] | `PhysicsTestMotionParameters3D` | `RefCounted` | 0 | 8 | 0 |
| [~] | `PhysicsTestMotionResult2D` | `RefCounted` | 13 | 0 | 0 |
| [~] | `PhysicsTestMotionResult3D` | `RefCounted` | 14 | 0 | 0 |
| [ ] | `RDAccelerationStructureGeometry` | `RefCounted` | 0 | 9 | 0 |
| [ ] | `RDAccelerationStructureInstance` | `RefCounted` | 0 | 6 | 0 |
| [ ] | `RDAttachmentFormat` | `RefCounted` | 0 | 3 | 0 |
| [ ] | `RDFramebufferPass` | `RefCounted` | 0 | 5 | 0 |
| [~] | `RDHitGroup` | `RefCounted` | 0 | 3 | 0 |
| [ ] | `RDPipelineColorBlendState` | `RefCounted` | 0 | 4 | 0 |
| [ ] | `RDPipelineColorBlendStateAttachment` | `RefCounted` | 1 | 11 | 0 |
| [ ] | `RDPipelineDepthStencilState` | `RefCounted` | 0 | 21 | 0 |
| [ ] | `RDPipelineMultisampleState` | `RefCounted` | 0 | 6 | 0 |
| [ ] | `RDPipelineRasterizationState` | `RefCounted` | 0 | 11 | 0 |
| [ ] | `RDPipelineShader` | `RefCounted` | 0 | 2 | 0 |
| [ ] | `RDPipelineSpecializationConstant` | `RefCounted` | 0 | 2 | 0 |
| [x] | `RDSamplerState` | `RefCounted` | 0 | 15 | 0 |
| [ ] | `RDShaderFile` | `Resource` | 3 | 1 | 0 |
| [x] | `RDShaderSPIRV` | `Resource` | 4 | 20 | 0 |
| [ ] | `RDShaderSource` | `RefCounted` | 2 | 11 | 0 |
| [x] | `RDTextureFormat` | `RefCounted` | 2 | 11 | 0 |
| [ ] | `RDTextureView` | `RefCounted` | 0 | 5 | 0 |
| [x] | `RDUniform` | `RefCounted` | 3 | 2 | 0 |
| [x] | `RDVertexAttribute` | `RefCounted` | 0 | 6 | 0 |
| [~] | `RenderData` | `Object` | 4 | 0 | 0 |
| [~] | `RenderDataExtension` | `RenderData` | 4 | 0 | 0 |
| [~] | `RenderDataRD` | `RenderData` | 0 | 0 | 0 |
| [~] | `RenderSceneBuffers` | `RefCounted` | 1 | 0 | 0 |
| [ ] | `RenderSceneBuffersConfiguration` | `RefCounted` | 0 | 10 | 0 |
| [~] | `RenderSceneBuffersExtension` | `RenderSceneBuffers` | 5 | 0 | 0 |
| [~] | `RenderSceneBuffersRD` | `RenderSceneBuffers` | 27 | 0 | 0 |
| [~] | `RenderSceneData` | `Object` | 6 | 0 | 0 |
| [~] | `RenderSceneDataExtension` | `RenderSceneData` | 6 | 0 | 0 |
| [~] | `RenderSceneDataRD` | `RenderSceneData` | 0 | 0 | 0 |
| [~] | `RenderingDevice` | `Object` | 136 | 0 | 0 |
| [~] | `RenderingServer` | `Object` | 540 | 1 | 2 |
| [~] | `ShaderIncludeDB` | `Object` | 3 | 0 | 0 |
| [~] | `TextServer` | `RefCounted` | 245 | 0 | 0 |
| [~] | `TextServerDummy` | `TextServerExtension` | 0 | 0 | 0 |
| [~] | `TextServerExtension` | `TextServer` | 251 | 0 | 0 |
| [~] | `TextServerManager` | `Object` | 8 | 0 | 2 |
| [~] | `UniformSetCacheRD` | `Object` | 1 | 0 | 0 |
| [ ] | `XRBodyTracker` | `XRPositionalTracker` | 4 | 3 | 0 |
| [ ] | `XRControllerTracker` | `XRPositionalTracker` | 0 | 1 | 0 |
| [ ] | `XRFaceTracker` | `XRTracker` | 2 | 2 | 0 |
| [ ] | `XRHandTracker` | `XRPositionalTracker` | 10 | 4 | 0 |
| [ ] | `XRInterface` | `RefCounted` | 24 | 4 | 1 |
| [~] | `XRInterfaceExtension` | `XRInterface` | 39 | 0 | 0 |
| [ ] | `XRPose` | `RefCounted` | 1 | 6 | 0 |
| [ ] | `XRPositionalTracker` | `XRTracker` | 6 | 2 | 7 |
| [ ] | `XRServer` | `Object` | 16 | 4 | 7 |
| [ ] | `XRTracker` | `RefCounted` | 0 | 3 | 0 |
| [ ] | `XRVRS` | `Object` | 1 | 3 | 0 |

## `bodot-scene`

| Status | Class | Inherits | Methods | Props | Signals |
| --- | --- | --- | ---: | ---: | ---: |
| [ ] | `AcceptDialog` | `Window` | 6 | 12 | 3 |
| [ ] | `AimModifier3D` | `BoneConstraint3D` | 10 | 1 | 0 |
| [ ] | `AnimatableBody2D` | `StaticBody2D` | 0 | 1 | 0 |
| [ ] | `AnimatableBody3D` | `StaticBody3D` | 0 | 1 | 0 |
| [ ] | `AnimatedSprite2D` | `Node2D` | 7 | 10 | 5 |
| [x] | `AnimatedSprite3D` | `SpriteBase3D` | 7 | 6 | 5 |
| [ ] | `AnimatedTexture` | `Texture2D` | 4 | 6 | 0 |
| [~] | `Animation` | `Resource` | 78 | 4 | 0 |
| [x] | `AnimationLibrary` | `Resource` | 7 | 0 | 4 |
| [~] | `AnimationMixer` | `Node` | 21 | 10 | 7 |
| [ ] | `AnimationNode` | `Resource` | 23 | 1 | 4 |
| [~] | `AnimationNodeAdd2` | `AnimationNodeSync` | 0 | 0 | 0 |
| [~] | `AnimationNodeAdd3` | `AnimationNodeSync` | 0 | 0 | 0 |
| [ ] | `AnimationNodeAnimation` | `AnimationRootNode` | 0 | 8 | 0 |
| [~] | `AnimationNodeBlend2` | `AnimationNodeSync` | 0 | 0 | 0 |
| [~] | `AnimationNodeBlend3` | `AnimationNodeSync` | 0 | 0 | 0 |
| [ ] | `AnimationNodeBlendSpace1D` | `AnimationRootNode` | 11 | 8 | 0 |
| [ ] | `AnimationNodeBlendSpace2D` | `AnimationRootNode` | 15 | 10 | 1 |
| [ ] | `AnimationNodeBlendTree` | `AnimationRootNode` | 10 | 1 | 1 |
| [~] | `AnimationNodeExtension` | `AnimationNode` | 3 | 0 | 0 |
| [~] | `AnimationNodeObserver` | `Resource` | 0 | 1 | 0 |
| [~] | `AnimationNodeObserverBlendSpace` | `AnimationNodeObserver` | 0 | 0 | 1 |
| [~] | `AnimationNodeObserverOneShot` | `AnimationNodeObserver` | 0 | 0 | 4 |
| [~] | `AnimationNodeObserverTransition` | `AnimationNodeObserver` | 0 | 0 | 2 |
| [ ] | `AnimationNodeOneShot` | `AnimationNodeSync` | 0 | 10 | 0 |
| [~] | `AnimationNodeOutput` | `AnimationNode` | 0 | 0 | 0 |
| [ ] | `AnimationNodeStateMachine` | `AnimationRootNode` | 20 | 3 | 0 |
| [ ] | `AnimationNodeStateMachinePlayback` | `Resource` | 14 | 1 | 2 |
| [ ] | `AnimationNodeStateMachineTransition` | `Resource` | 0 | 9 | 1 |
| [~] | `AnimationNodeSub2` | `AnimationNodeSync` | 0 | 0 | 0 |
| [ ] | `AnimationNodeSync` | `AnimationNode` | 0 | 1 | 0 |
| [~] | `AnimationNodeTimeScale` | `AnimationNode` | 0 | 0 | 0 |
| [ ] | `AnimationNodeTimeSeek` | `AnimationNode` | 0 | 1 | 0 |
| [ ] | `AnimationNodeTransition` | `AnimationNodeSync` | 6 | 4 | 0 |
| [~] | `AnimationPlayer` | `AnimationMixer` | 32 | 13 | 2 |
| [~] | `AnimationRootNode` | `AnimationNode` | 0 | 0 | 0 |
| [ ] | `AnimationTree` | `AnimationMixer` | 2 | 5 | 1 |
| [~] | `Area2D` | `CollisionObject2D` | 6 | 15 | 8 |
| [~] | `Area3D` | `CollisionObject3D` | 6 | 22 | 8 |
| [ ] | `AreaLight3D` | `Light3D` | 0 | 7 | 0 |
| [x] | `ArrayMesh` | `Mesh` | 20 | 3 | 0 |
| [ ] | `ArrayOccluder3D` | `Occluder3D` | 1 | 2 | 0 |
| [ ] | `AspectRatioContainer` | `Container` | 0 | 4 | 0 |
| [ ] | `AtlasTexture` | `Texture2D` | 0 | 5 | 0 |
| [~] | `AudioListener2D` | `Node2D` | 3 | 0 | 0 |
| [x] | `AudioListener3D` | `Node3D` | 4 | 1 | 0 |
| [x] | `AudioStream` | `Resource` | 16 | 0 | 1 |
| [ ] | `AudioStreamGenerator` | `AudioStream` | 0 | 3 | 0 |
| [~] | `AudioStreamGeneratorPlayback` | `AudioStreamPlaybackResampled` | 6 | 0 | 0 |
| [~] | `AudioStreamMicrophone` | `AudioStream` | 0 | 0 | 0 |
| [x] | `AudioStreamPlayback` | `RefCounted` | 19 | 0 | 0 |
| [~] | `AudioStreamPlaybackPolyphonic` | `AudioStreamPlayback` | 5 | 0 | 0 |
| [~] | `AudioStreamPlaybackResampled` | `AudioStreamPlayback` | 3 | 0 | 0 |
| [~] | `AudioStreamPlayer` | `Node` | 6 | 11 | 1 |
| [~] | `AudioStreamPlayer2D` | `Node2D` | 6 | 14 | 1 |
| [~] | `AudioStreamPlayer3D` | `Node3D` | 6 | 22 | 1 |
| [ ] | `AudioStreamPolyphonic` | `AudioStream` | 0 | 1 | 0 |
| [~] | `AudioStreamRandomizer` | `AudioStream` | 7 | 7 | 0 |
| [x] | `AudioStreamWAV` | `AudioStream` | 3 | 8 | 0 |
| [~] | `AwaitTweener` | `Tweener` | 1 | 0 | 0 |
| [ ] | `BackBufferCopy` | `Node2D` | 0 | 2 | 0 |
| [ ] | `BaseButton` | `Control` | 6 | 11 | 4 |
| [ ] | `BaseMaterial3D` | `Material` | 6 | 132 | 0 |
| [~] | `BitMap` | `Resource` | 13 | 0 | 0 |
| [ ] | `BlitMaterial` | `Material` | 0 | 1 | 0 |
| [ ] | `Bone2D` | `Node2D` | 9 | 1 | 0 |
| [ ] | `BoneAttachment3D` | `Node3D` | 2 | 6 | 0 |
| [~] | `BoneConstraint3D` | `SkeletonModifier3D` | 17 | 0 | 0 |
| [~] | `BoneMap` | `Resource` | 3 | 1 | 2 |
| [ ] | `BoneSpaceAdjuster3D` | `SkeletonModifier3D` | 9 | 2 | 0 |
| [ ] | `BoneTwistDisperser3D` | `SkeletonModifier3D` | 30 | 2 | 0 |
| [~] | `BoxContainer` | `Container` | 1 | 3 | 0 |
| [x] | `BoxMesh` | `PrimitiveMesh` | 0 | 4 | 0 |
| [ ] | `BoxOccluder3D` | `Occluder3D` | 0 | 1 | 0 |
| [ ] | `BoxShape3D` | `Shape3D` | 0 | 1 | 0 |
| [ ] | `Button` | `BaseButton` | 0 | 13 | 0 |
| [ ] | `ButtonGroup` | `Resource` | 2 | 2 | 1 |
| [~] | `CCDIK3D` | `IterateIK3D` | 0 | 0 | 0 |
| [ ] | `CPUParticles2D` | `Node2D` | 11 | 70 | 1 |
| [x] | `CPUParticles3D` | `GeometryInstance3D` | 12 | 77 | 1 |
| [~] | `CallbackTweener` | `Tweener` | 1 | 0 | 0 |
| [~] | `Camera2D` | `Node2D` | 12 | 28 | 0 |
| [x] | `Camera3D` | `Node3D` | 19 | 15 | 0 |
| [ ] | `CameraAttributes` | `Resource` | 0 | 5 | 0 |
| [ ] | `CameraAttributesPhysical` | `CameraAttributes` | 1 | 8 | 0 |
| [ ] | `CameraAttributesPractical` | `CameraAttributes` | 0 | 9 | 0 |
| [ ] | `CameraTexture` | `Texture2D` | 0 | 4 | 0 |
| [ ] | `CanvasGroup` | `Node2D` | 0 | 3 | 0 |
| [~] | `CanvasItem` | `Node` | 62 | 16 | 4 |
| [ ] | `CanvasItemMaterial` | `Material` | 0 | 6 | 0 |
| [~] | `CanvasLayer` | `Node` | 4 | 9 | 1 |
| [x] | `CanvasModulate` | `Node2D` | 0 | 1 | 0 |
| [ ] | `CanvasTexture` | `Texture2D` | 0 | 8 | 0 |
| [x] | `CapsuleMesh` | `PrimitiveMesh` | 0 | 4 | 0 |
| [~] | `CapsuleShape2D` | `Shape2D` | 0 | 3 | 0 |
| [ ] | `CapsuleShape3D` | `Shape3D` | 0 | 3 | 0 |
| [x] | `CenterContainer` | `Container` | 0 | 1 | 0 |
| [~] | `ChainIK3D` | `IKModifier3D` | 17 | 0 | 0 |
| [ ] | `CharFXTransform` | `RefCounted` | 0 | 13 | 0 |
| [~] | `CharacterBody2D` | `PhysicsBody2D` | 18 | 15 | 0 |
| [~] | `CharacterBody3D` | `PhysicsBody3D` | 19 | 15 | 0 |
| [ ] | `CheckBox` | `Button` | 0 | 2 | 0 |
| [ ] | `CheckButton` | `Button` | 0 | 2 | 0 |
| [~] | `CircleShape2D` | `Shape2D` | 0 | 1 | 0 |
| [ ] | `CodeEdit` | `TextEdit` | 73 | 24 | 5 |
| [ ] | `CodeHighlighter` | `SyntaxHighlighter` | 14 | 7 | 0 |
| [~] | `CollisionObject2D` | `Node2D` | 31 | 5 | 5 |
| [~] | `CollisionObject3D` | `Node3D` | 23 | 6 | 3 |
| [~] | `CollisionPolygon2D` | `Node2D` | 0 | 6 | 0 |
| [ ] | `CollisionPolygon3D` | `Node3D` | 0 | 6 | 0 |
| [~] | `CollisionShape2D` | `Node2D` | 0 | 6 | 0 |
| [~] | `CollisionShape3D` | `Node3D` | 2 | 4 | 0 |
| [x] | `ColorPalette` | `Resource` | 0 | 1 | 0 |
| [ ] | `ColorPicker` | `VBoxContainer` | 6 | 12 | 3 |
| [ ] | `ColorPickerButton` | `Button` | 2 | 4 | 3 |
| [x] | `ColorRect` | `Control` | 0 | 1 | 0 |
| [x] | `Compositor` | `Resource` | 0 | 1 | 0 |
| [ ] | `CompositorEffect` | `Resource` | 1 | 7 | 0 |
| [~] | `CompressedCubemap` | `CompressedTextureLayered` | 0 | 0 | 0 |
| [~] | `CompressedCubemapArray` | `CompressedTextureLayered` | 0 | 0 | 0 |
| [ ] | `CompressedTexture2D` | `Texture2D` | 1 | 2 | 0 |
| [~] | `CompressedTexture2DArray` | `CompressedTextureLayered` | 0 | 0 | 0 |
| [ ] | `CompressedTexture3D` | `Texture3D` | 1 | 1 | 0 |
| [ ] | `CompressedTextureLayered` | `TextureLayered` | 1 | 1 | 0 |
| [~] | `ConcavePolygonShape2D` | `Shape2D` | 0 | 1 | 0 |
| [ ] | `ConcavePolygonShape3D` | `Shape3D` | 2 | 1 | 0 |
| [~] | `ConeTwistJoint3D` | `Joint3D` | 2 | 5 | 0 |
| [ ] | `ConfirmationDialog` | `AcceptDialog` | 1 | 3 | 0 |
| [~] | `Container` | `Control` | 4 | 3 | 2 |
| [~] | `Control` | `CanvasItem` | 106 | 62 | 10 |
| [ ] | `ConvertTransformModifier3D` | `BoneConstraint3D` | 22 | 1 | 0 |
| [~] | `ConvexPolygonShape2D` | `Shape2D` | 1 | 1 | 0 |
| [ ] | `ConvexPolygonShape3D` | `Shape3D` | 0 | 1 | 0 |
| [ ] | `CopyTransformModifier3D` | `BoneConstraint3D` | 30 | 1 | 0 |
| [~] | `Cubemap` | `ImageTextureLayered` | 1 | 0 | 0 |
| [~] | `CubemapArray` | `ImageTextureLayered` | 1 | 0 | 0 |
| [x] | `Curve` | `Resource` | 20 | 11 | 2 |
| [x] | `Curve2D` | `Resource` | 19 | 5 | 0 |
| [x] | `Curve3D` | `Resource` | 24 | 8 | 0 |
| [ ] | `CurveTexture` | `Texture2D` | 0 | 4 | 0 |
| [ ] | `CurveXYZTexture` | `Texture2D` | 0 | 5 | 0 |
| [x] | `CylinderMesh` | `PrimitiveMesh` | 0 | 7 | 0 |
| [ ] | `CylinderShape3D` | `Shape3D` | 0 | 2 | 0 |
| [ ] | `DPITexture` | `Texture2D` | 5 | 6 | 0 |
| [ ] | `DampedSpringJoint2D` | `Joint2D` | 0 | 4 | 0 |
| [x] | `Decal` | `VisualInstance3D` | 2 | 15 | 0 |
| [ ] | `DirectionalLight2D` | `Light2D` | 0 | 2 | 0 |
| [x] | `DirectionalLight3D` | `Light3D` | 0 | 9 | 0 |
| [ ] | `DrawableTexture2D` | `Texture2D` | 7 | 1 | 0 |
| [x] | `Environment` | `Resource` | 2 | 100 | 0 |
| [ ] | `ExternalTexture` | `Texture2D` | 2 | 2 | 0 |
| [~] | `FABRIK3D` | `IterateIK3D` | 0 | 0 | 0 |
| [ ] | `FileDialog` | `ConfirmationDialog` | 24 | 30 | 4 |
| [ ] | `FlowContainer` | `Container` | 1 | 4 | 0 |
| [ ] | `FogMaterial` | `Material` | 0 | 6 | 0 |
| [x] | `FogVolume` | `VisualInstance3D` | 0 | 3 | 0 |
| [ ] | `FoldableContainer` | `Container` | 6 | 10 | 1 |
| [ ] | `FoldableGroup` | `Resource` | 2 | 2 | 1 |
| [~] | `Font` | `Resource` | 35 | 1 | 0 |
| [ ] | `FontFile` | `Font` | 67 | 22 | 0 |
| [ ] | `FontVariation` | `Font` | 1 | 13 | 0 |
| [ ] | `GPUParticles2D` | `Node2D` | 5 | 26 | 1 |
| [x] | `GPUParticles3D` | `GeometryInstance3D` | 7 | 32 | 1 |
| [ ] | `GPUParticlesAttractor3D` | `VisualInstance3D` | 0 | 4 | 0 |
| [ ] | `GPUParticlesAttractorBox3D` | `GPUParticlesAttractor3D` | 0 | 1 | 0 |
| [ ] | `GPUParticlesAttractorSphere3D` | `GPUParticlesAttractor3D` | 0 | 1 | 0 |
| [ ] | `GPUParticlesAttractorVectorField3D` | `GPUParticlesAttractor3D` | 0 | 2 | 0 |
| [ ] | `GPUParticlesCollision3D` | `VisualInstance3D` | 0 | 1 | 0 |
| [ ] | `GPUParticlesCollisionBox3D` | `GPUParticlesCollision3D` | 0 | 1 | 0 |
| [ ] | `GPUParticlesCollisionHeightField3D` | `GPUParticlesCollision3D` | 2 | 5 | 0 |
| [ ] | `GPUParticlesCollisionSDF3D` | `GPUParticlesCollision3D` | 2 | 5 | 0 |
| [ ] | `GPUParticlesCollisionSphere3D` | `GPUParticlesCollision3D` | 0 | 1 | 0 |
| [~] | `Generic6DOFJoint3D` | `Joint3D` | 16 | 90 | 0 |
| [x] | `GeometryInstance3D` | `VisualInstance3D` | 2 | 16 | 0 |
| [x] | `Gradient` | `Resource` | 9 | 4 | 0 |
| [x] | `GradientTexture1D` | `Texture2D` | 0 | 4 | 0 |
| [x] | `GradientTexture2D` | `Texture2D` | 0 | 9 | 0 |
| [ ] | `GraphEdit` | `Control` | 29 | 27 | 19 |
| [ ] | `GraphElement` | `Container` | 0 | 6 | 8 |
| [ ] | `GraphFrame` | `GraphElement` | 1 | 7 | 1 |
| [ ] | `GraphNode` | `GraphElement` | 37 | 5 | 2 |
| [ ] | `GridContainer` | `Container` | 0 | 1 | 0 |
| [ ] | `GrooveJoint2D` | `Joint2D` | 0 | 2 | 0 |
| [~] | `HBoxContainer` | `BoxContainer` | 0 | 0 | 0 |
| [~] | `HFlowContainer` | `FlowContainer` | 0 | 0 | 0 |
| [~] | `HScrollBar` | `ScrollBar` | 0 | 0 | 0 |
| [~] | `HSeparator` | `Separator` | 0 | 0 | 0 |
| [~] | `HSlider` | `Slider` | 0 | 0 | 0 |
| [~] | `HSplitContainer` | `SplitContainer` | 0 | 0 | 0 |
| [ ] | `HTTPRequest` | `Node` | 9 | 9 | 1 |
| [ ] | `HeightMapShape3D` | `Shape3D` | 3 | 3 | 0 |
| [~] | `HingeJoint3D` | `Joint3D` | 4 | 10 | 0 |
| [ ] | `IKModifier3D` | `SkeletonModifier3D` | 4 | 1 | 0 |
| [~] | `ImageTexture` | `Texture2D` | 4 | 1 | 0 |
| [~] | `ImageTexture3D` | `Texture3D` | 2 | 0 | 0 |
| [~] | `ImageTextureLayered` | `TextureLayered` | 2 | 0 | 0 |
| [x] | `ImmediateMesh` | `Mesh` | 10 | 0 | 0 |
| [~] | `ImporterMesh` | `Resource` | 25 | 0 | 0 |
| [ ] | `ImporterMeshInstance3D` | `Node3D` | 0 | 10 | 0 |
| [~] | `InstancePlaceholder` | `Node` | 3 | 0 | 0 |
| [~] | `IntervalTweener` | `Tweener` | 0 | 0 | 0 |
| [ ] | `ItemList` | `Control` | 49 | 24 | 5 |
| [ ] | `IterateIK3D` | `ChainIK3D` | 16 | 5 | 0 |
| [~] | `JacobianIK3D` | `IterateIK3D` | 0 | 0 | 0 |
| [ ] | `Joint2D` | `Node2D` | 1 | 4 | 0 |
| [~] | `Joint3D` | `Node3D` | 1 | 4 | 0 |
| [~] | `JointLimitation3D` | `Resource` | 0 | 0 | 0 |
| [ ] | `JointLimitationCone3D` | `JointLimitation3D` | 0 | 1 | 0 |
| [~] | `KinematicCollision2D` | `RefCounted` | 13 | 0 | 0 |
| [~] | `KinematicCollision3D` | `RefCounted` | 14 | 0 | 0 |
| [x] | `Label` | `Control` | 6 | 27 | 0 |
| [x] | `Label3D` | `GeometryInstance3D` | 3 | 35 | 0 |
| [ ] | `LabelSettings` | `Resource` | 16 | 17 | 0 |
| [ ] | `Light2D` | `Node2D` | 2 | 15 | 0 |
| [x] | `Light3D` | `VisualInstance3D` | 3 | 29 | 0 |
| [ ] | `LightOccluder2D` | `Node2D` | 0 | 3 | 0 |
| [x] | `LightmapGI` | `VisualInstance3D` | 0 | 23 | 0 |
| [x] | `LightmapGIData` | `Resource` | 6 | 3 | 0 |
| [~] | `LightmapProbe` | `Node3D` | 0 | 0 | 0 |
| [~] | `Lightmapper` | `RefCounted` | 0 | 0 | 0 |
| [ ] | `LimitAngularVelocityModifier3D` | `SkeletonModifier3D` | 10 | 4 | 0 |
| [ ] | `Line2D` | `Node2D` | 6 | 14 | 0 |
| [~] | `LineBase3D` | `GeometryInstance3D` | 0 | 0 | 0 |
| [x] | `LineEdit` | `Control` | 25 | 38 | 4 |
| [x] | `LinkButton` | `BaseButton` | 0 | 11 | 0 |
| [ ] | `LookAtModifier3D` | `SkeletonModifier3D` | 3 | 31 | 0 |
| [x] | `MarginContainer` | `Container` | 0 | 0 | 0 |
| [x] | `Marker2D` | `Node2D` | 0 | 1 | 0 |
| [x] | `Marker3D` | `Node3D` | 0 | 1 | 0 |
| [ ] | `Material` | `Resource` | 6 | 2 | 0 |
| [ ] | `MenuBar` | `Control` | 12 | 7 | 0 |
| [ ] | `MenuButton` | `Button` | 3 | 14 | 1 |
| [~] | `Mesh` | `Resource` | 26 | 1 | 0 |
| [ ] | `MeshConvexDecompositionSettings` | `RefCounted` | 0 | 13 | 0 |
| [~] | `MeshDataTool` | `RefCounted` | 38 | 0 | 0 |
| [~] | `MeshInstance2D` | `Node2D` | 0 | 2 | 1 |
| [x] | `MeshInstance3D` | `GeometryInstance3D` | 15 | 3 | 0 |
| [x] | `MeshLibrary` | `Resource` | 27 | 10 | 0 |
| [ ] | `MeshTexture` | `Texture2D` | 0 | 4 | 0 |
| [~] | `MethodTweener` | `Tweener` | 3 | 0 | 0 |
| [ ] | `MissingNode` | `Node` | 0 | 4 | 0 |
| [ ] | `ModifierBoneTarget3D` | `SkeletonModifier3D` | 0 | 3 | 0 |
| [x] | `MultiMesh` | `Resource` | 12 | 13 | 0 |
| [~] | `MultiMeshInstance2D` | `Node2D` | 0 | 2 | 1 |
| [x] | `MultiMeshInstance3D` | `GeometryInstance3D` | 0 | 1 | 0 |
| [~] | `MultiplayerAPI` | `RefCounted` | 12 | 1 | 5 |
| [~] | `MultiplayerAPIExtension` | `MultiplayerAPI` | 9 | 0 | 0 |
| [ ] | `MultiplayerPeer` | `PacketPeer` | 11 | 3 | 2 |
| [~] | `MultiplayerPeerExtension` | `MultiplayerPeer` | 23 | 0 | 0 |
| [ ] | `NavigationAgent2D` | `Node` | 20 | 30 | 6 |
| [x] | `NavigationAgent3D` | `Node` | 20 | 33 | 6 |
| [ ] | `NavigationLink2D` | `Node2D` | 9 | 7 | 0 |
| [x] | `NavigationLink3D` | `Node3D` | 9 | 7 | 0 |
| [x] | `NavigationMesh` | `Resource` | 10 | 24 | 0 |
| [~] | `NavigationMeshSourceGeometryData2D` | `Resource` | 16 | 0 | 0 |
| [~] | `NavigationMeshSourceGeometryData3D` | `Resource` | 16 | 0 | 0 |
| [ ] | `NavigationObstacle2D` | `Node2D` | 5 | 7 | 0 |
| [~] | `NavigationObstacle3D` | `Node3D` | 5 | 9 | 0 |
| [ ] | `NavigationPolygon` | `Resource` | 18 | 10 | 0 |
| [ ] | `NavigationRegion2D` | `Node2D` | 9 | 6 | 2 |
| [x] | `NavigationRegion3D` | `Node3D` | 9 | 6 | 2 |
| [ ] | `NinePatchRect` | `Control` | 2 | 10 | 1 |
| [~] | `Node` | `Object` | 106 | 14 | 11 |
| [~] | `Node2D` | `CanvasItem` | 11 | 12 | 0 |
| [~] | `Node3D` | `Node` | 37 | 17 | 1 |
| [~] | `Node3DGizmo` | `RefCounted` | 0 | 0 | 0 |
| [~] | `ORMMaterial3D` | `BaseMaterial3D` | 0 | 0 | 0 |
| [~] | `Occluder3D` | `Resource` | 2 | 0 | 0 |
| [ ] | `OccluderInstance3D` | `VisualInstance3D` | 2 | 3 | 0 |
| [ ] | `OccluderPolygon2D` | `Resource` | 0 | 3 | 0 |
| [x] | `OmniLight3D` | `Light3D` | 0 | 5 | 0 |
| [ ] | `OptionButton` | `Button` | 29 | 16 | 2 |
| [~] | `PackedScene` | `Resource` | 4 | 0 | 0 |
| [~] | `Panel` | `Control` | 0 | 0 | 0 |
| [ ] | `PanelContainer` | `Container` | 0 | 1 | 0 |
| [ ] | `PanoramaSkyMaterial` | `Material` | 0 | 3 | 0 |
| [ ] | `Parallax2D` | `Node2D` | 0 | 11 | 0 |
| [ ] | `ParallaxBackground` | `CanvasLayer` | 0 | 7 | 0 |
| [ ] | `ParallaxLayer` | `Node2D` | 0 | 4 | 0 |
| [ ] | `ParticleProcessMaterial` | `Material` | 10 | 108 | 1 |
| [~] | `Path2D` | `Node2D` | 0 | 1 | 0 |
| [x] | `Path3D` | `Node3D` | 0 | 2 | 2 |
| [ ] | `PathFollow2D` | `Node2D` | 0 | 7 | 0 |
| [ ] | `PathFollow3D` | `Node3D` | 1 | 9 | 0 |
| [ ] | `PhysicalBone2D` | `RigidBody2D` | 2 | 5 | 0 |
| [ ] | `PhysicalBone3D` | `PhysicsBody3D` | 7 | 16 | 0 |
| [~] | `PhysicalBoneSimulator3D` | `SkeletonModifier3D` | 5 | 0 | 0 |
| [ ] | `PhysicalSkyMaterial` | `Material` | 0 | 11 | 0 |
| [~] | `PhysicsBody2D` | `CollisionObject2D` | 6 | 1 | 0 |
| [~] | `PhysicsBody3D` | `CollisionObject3D` | 8 | 6 | 0 |
| [ ] | `PhysicsMaterial` | `Resource` | 0 | 4 | 0 |
| [ ] | `PinJoint2D` | `Joint2D` | 0 | 6 | 0 |
| [~] | `PinJoint3D` | `Joint3D` | 2 | 3 | 0 |
| [~] | `PlaceholderCubemap` | `PlaceholderTextureLayered` | 0 | 0 | 0 |
| [~] | `PlaceholderCubemapArray` | `PlaceholderTextureLayered` | 0 | 0 | 0 |
| [~] | `PlaceholderMaterial` | `Material` | 0 | 0 | 0 |
| [ ] | `PlaceholderMesh` | `Mesh` | 0 | 1 | 0 |
| [ ] | `PlaceholderTexture2D` | `Texture2D` | 0 | 2 | 0 |
| [~] | `PlaceholderTexture2DArray` | `PlaceholderTextureLayered` | 0 | 0 | 0 |
| [ ] | `PlaceholderTexture3D` | `Texture3D` | 0 | 1 | 0 |
| [ ] | `PlaceholderTextureLayered` | `TextureLayered` | 0 | 2 | 0 |
| [x] | `PlaneMesh` | `PrimitiveMesh` | 0 | 5 | 0 |
| [ ] | `PointLight2D` | `Light2D` | 0 | 4 | 0 |
| [x] | `PointMesh` | `PrimitiveMesh` | 0 | 0 | 0 |
| [ ] | `Polygon2D` | `Node2D` | 8 | 15 | 0 |
| [ ] | `PolygonOccluder3D` | `Occluder3D` | 0 | 1 | 0 |
| [~] | `PolygonPathFinder` | `Resource` | 8 | 0 | 0 |
| [ ] | `Popup` | `Window` | 0 | 9 | 1 |
| [ ] | `PopupMenu` | `Popup` | 76 | 26 | 4 |
| [ ] | `PopupPanel` | `Popup` | 0 | 4 | 0 |
| [ ] | `PortableCompressedTexture2D` | `Texture2D` | 5 | 3 | 0 |
| [x] | `PrimitiveMesh` | `Mesh` | 3 | 5 | 0 |
| [x] | `PrismMesh` | `PrimitiveMesh` | 0 | 5 | 0 |
| [ ] | `ProceduralSkyMaterial` | `Material` | 0 | 14 | 0 |
| [ ] | `ProgressBar` | `Range` | 0 | 4 | 0 |
| [~] | `PropertyTweener` | `Tweener` | 7 | 0 | 0 |
| [x] | `QuadMesh` | `PlaneMesh` | 0 | 2 | 0 |
| [ ] | `QuadOccluder3D` | `Occluder3D` | 0 | 1 | 0 |
| [ ] | `Range` | `Control` | 4 | 11 | 2 |
| [ ] | `RayCast2D` | `Node2D` | 14 | 7 | 0 |
| [x] | `RayCast3D` | `Node3D` | 15 | 10 | 0 |
| [~] | `RectangleShape2D` | `Shape2D` | 0 | 1 | 0 |
| [ ] | `ReferenceRect` | `Control` | 0 | 3 | 0 |
| [~] | `ReflectionProbe` | `VisualInstance3D` | 0 | 15 | 0 |
| [ ] | `RemoteTransform2D` | `Node2D` | 1 | 5 | 0 |
| [ ] | `RemoteTransform3D` | `Node3D` | 1 | 5 | 0 |
| [~] | `ResourcePreloader` | `Node` | 6 | 0 | 0 |
| [ ] | `RetargetModifier3D` | `SkeletonModifier3D` | 6 | 4 | 0 |
| [ ] | `RibbonTrailMesh` | `PrimitiveMesh` | 0 | 6 | 0 |
| [~] | `RichTextEffect` | `Resource` | 1 | 0 | 0 |
| [~] | `RichTextLabel` | `Control` | 79 | 36 | 4 |
| [~] | `RigidBody2D` | `PhysicsBody2D` | 15 | 23 | 5 |
| [~] | `RigidBody3D` | `PhysicsBody3D` | 16 | 23 | 5 |
| [ ] | `RootMotionView` | `VisualInstance3D` | 0 | 5 | 0 |
| [x] | `SceneState` | `RefCounted` | 23 | 0 | 0 |
| [~] | `SceneTree` | `MainLoop` | 26 | 11 | 9 |
| [ ] | `SceneTreeTimer` | `RefCounted` | 0 | 1 | 1 |
| [ ] | `ScrollBar` | `Range` | 0 | 3 | 1 |
| [ ] | `ScrollContainer` | `Container` | 3 | 14 | 2 |
| [~] | `SegmentShape2D` | `Shape2D` | 0 | 2 | 0 |
| [ ] | `SeparationRayShape2D` | `Shape2D` | 0 | 2 | 0 |
| [ ] | `SeparationRayShape3D` | `Shape3D` | 0 | 2 | 0 |
| [~] | `Separator` | `Control` | 0 | 0 | 0 |
| [ ] | `Shader` | `Resource` | 6 | 1 | 0 |
| [~] | `ShaderGlobalsOverride` | `Node` | 0 | 0 | 0 |
| [ ] | `ShaderInclude` | `Resource` | 0 | 1 | 0 |
| [~] | `ShaderMaterial` | `Material` | 2 | 1 | 0 |
| [~] | `Shape2D` | `Resource` | 6 | 1 | 0 |
| [~] | `Shape3D` | `Resource` | 1 | 2 | 0 |
| [ ] | `ShapeCast2D` | `Node2D` | 17 | 10 | 0 |
| [x] | `ShapeCast3D` | `Node3D` | 18 | 11 | 0 |
| [~] | `Skeleton2D` | `Node2D` | 8 | 0 | 1 |
| [ ] | `Skeleton3D` | `Node3D` | 50 | 4 | 6 |
| [ ] | `SkeletonIK3D` | `SkeletonModifier3D` | 4 | 10 | 0 |
| [ ] | `SkeletonModification2D` | `Resource` | 9 | 2 | 0 |
| [ ] | `SkeletonModification2DCCDIK` | `SkeletonModification2D` | 14 | 3 | 0 |
| [ ] | `SkeletonModification2DFABRIK` | `SkeletonModification2D` | 8 | 2 | 0 |
| [ ] | `SkeletonModification2DJiggle` | `SkeletonModification2D` | 21 | 7 | 0 |
| [ ] | `SkeletonModification2DLookAt` | `SkeletonModification2D` | 10 | 3 | 0 |
| [ ] | `SkeletonModification2DPhysicalBones` | `SkeletonModification2D` | 5 | 1 | 0 |
| [~] | `SkeletonModification2DStackHolder` | `SkeletonModification2D` | 2 | 0 | 0 |
| [ ] | `SkeletonModification2DTwoBoneIK` | `SkeletonModification2D` | 8 | 4 | 0 |
| [ ] | `SkeletonModificationStack2D` | `Resource` | 9 | 3 | 0 |
| [ ] | `SkeletonModifier3D` | `Node3D` | 5 | 2 | 1 |
| [ ] | `SkeletonProfile` | `Resource` | 21 | 4 | 1 |
| [ ] | `SkeletonProfileHumanoid` | `SkeletonProfile` | 0 | 4 | 0 |
| [~] | `Skin` | `Resource` | 11 | 0 | 0 |
| [~] | `SkinReference` | `RefCounted` | 2 | 0 | 0 |
| [ ] | `Sky` | `Resource` | 0 | 3 | 0 |
| [ ] | `Slider` | `Range` | 0 | 7 | 2 |
| [~] | `SliderJoint3D` | `Joint3D` | 2 | 22 | 0 |
| [x] | `SoftBody3D` | `MeshInstance3D` | 15 | 13 | 0 |
| [x] | `SphereMesh` | `PrimitiveMesh` | 0 | 5 | 0 |
| [ ] | `SphereOccluder3D` | `Occluder3D` | 0 | 1 | 0 |
| [ ] | `SphereShape3D` | `Shape3D` | 0 | 1 | 0 |
| [ ] | `SpinBox` | `Range` | 2 | 13 | 0 |
| [ ] | `SplineIK3D` | `ChainIK3D` | 8 | 1 | 0 |
| [ ] | `SplitContainer` | `Container` | 3 | 12 | 3 |
| [x] | `SpotLight3D` | `Light3D` | 0 | 7 | 0 |
| [x] | `SpringArm3D` | `Node3D` | 4 | 4 | 0 |
| [ ] | `SpringBoneCollision3D` | `Node3D` | 1 | 5 | 0 |
| [ ] | `SpringBoneCollisionCapsule3D` | `SpringBoneCollision3D` | 0 | 4 | 0 |
| [~] | `SpringBoneCollisionPlane3D` | `SpringBoneCollision3D` | 0 | 0 | 0 |
| [ ] | `SpringBoneCollisionSphere3D` | `SpringBoneCollision3D` | 0 | 2 | 0 |
| [ ] | `SpringBoneSimulator3D` | `SkeletonModifier3D` | 77 | 3 | 0 |
| [~] | `Sprite2D` | `Node2D` | 2 | 12 | 2 |
| [x] | `Sprite3D` | `SpriteBase3D` | 0 | 7 | 2 |
| [x] | `SpriteBase3D` | `GeometryInstance3D` | 4 | 20 | 0 |
| [~] | `SpriteFrames` | `Resource` | 20 | 0 | 0 |
| [~] | `StandardMaterial3D` | `BaseMaterial3D` | 0 | 0 | 0 |
| [~] | `StaticBody2D` | `PhysicsBody2D` | 0 | 3 | 0 |
| [~] | `StaticBody3D` | `PhysicsBody3D` | 0 | 3 | 0 |
| [ ] | `StatusIndicator` | `Node` | 1 | 4 | 1 |
| [ ] | `StreamedTexture2D` | `Texture2D` | 1 | 4 | 0 |
| [ ] | `StyleBox` | `Resource` | 13 | 4 | 0 |
| [~] | `StyleBoxEmpty` | `StyleBox` | 0 | 0 | 0 |
| [ ] | `StyleBoxFlat` | `StyleBox` | 10 | 23 | 0 |
| [ ] | `StyleBoxLine` | `StyleBox` | 0 | 5 | 0 |
| [ ] | `StyleBoxTexture` | `StyleBox` | 6 | 14 | 0 |
| [ ] | `SubViewport` | `Viewport` | 0 | 6 | 0 |
| [ ] | `SubViewportContainer` | `Container` | 1 | 4 | 0 |
| [~] | `SubtweenTweener` | `Tweener` | 1 | 0 | 0 |
| [x] | `SurfaceTool` | `RefCounted` | 33 | 0 | 0 |
| [~] | `SyntaxHighlighter` | `Resource` | 7 | 0 | 0 |
| [ ] | `SystemFont` | `Font` | 0 | 17 | 0 |
| [ ] | `TabBar` | `Control` | 32 | 20 | 8 |
| [ ] | `TabContainer` | `Container` | 27 | 17 | 7 |
| [~] | `TextEdit` | `Control` | 161 | 50 | 7 |
| [ ] | `TextLine` | `RefCounted` | 21 | 9 | 0 |
| [x] | `TextMesh` | `PrimitiveMesh` | 0 | 18 | 0 |
| [ ] | `TextParagraph` | `RefCounted` | 36 | 13 | 0 |
| [x] | `Texture` | `Resource` | 0 | 0 | 0 |
| [~] | `Texture2D` | `Texture` | 23 | 0 | 0 |
| [~] | `Texture2DArray` | `ImageTextureLayered` | 1 | 0 | 0 |
| [~] | `Texture2DArrayRD` | `TextureLayeredRD` | 0 | 0 | 0 |
| [ ] | `Texture2DRD` | `Texture2D` | 0 | 2 | 0 |
| [~] | `Texture3D` | `Texture` | 13 | 0 | 0 |
| [ ] | `Texture3DRD` | `Texture3D` | 0 | 1 | 0 |
| [ ] | `TextureButton` | `BaseButton` | 0 | 10 | 0 |
| [~] | `TextureCubemapArrayRD` | `TextureLayeredRD` | 0 | 0 | 0 |
| [~] | `TextureCubemapRD` | `TextureLayeredRD` | 0 | 0 | 0 |
| [~] | `TextureLayered` | `Texture` | 14 | 0 | 0 |
| [ ] | `TextureLayeredRD` | `TextureLayered` | 0 | 1 | 0 |
| [ ] | `TextureProgressBar` | `Range` | 2 | 19 | 0 |
| [ ] | `TextureRect` | `Control` | 0 | 6 | 0 |
| [ ] | `Theme` | `Resource` | 70 | 3 | 0 |
| [ ] | `ThemeDB` | `Object` | 2 | 6 | 1 |
| [ ] | `Timer` | `Node` | 3 | 7 | 1 |
| [x] | `TorusMesh` | `PrimitiveMesh` | 0 | 4 | 0 |
| [ ] | `TouchScreenButton` | `Node2D` | 1 | 9 | 2 |
| [ ] | `Trail3D` | `LineBase3D` | 2 | 15 | 0 |
| [ ] | `Tree` | `Control` | 40 | 18 | 15 |
| [ ] | `TreeItem` | `Object` | 117 | 4 | 0 |
| [ ] | `TubeTrailMesh` | `PrimitiveMesh` | 0 | 8 | 0 |
| [~] | `Tween` | `RefCounted` | 28 | 0 | 3 |
| [~] | `Tweener` | `RefCounted` | 0 | 0 | 1 |
| [ ] | `TwoBoneIK3D` | `IKModifier3D` | 28 | 1 | 0 |
| [~] | `VBoxContainer` | `BoxContainer` | 0 | 0 | 0 |
| [~] | `VFlowContainer` | `FlowContainer` | 0 | 0 | 0 |
| [ ] | `VScrollBar` | `ScrollBar` | 0 | 2 | 0 |
| [~] | `VSeparator` | `Separator` | 0 | 0 | 0 |
| [ ] | `VSlider` | `Slider` | 0 | 2 | 0 |
| [~] | `VSplitContainer` | `SplitContainer` | 0 | 0 | 0 |
| [ ] | `VehicleBody3D` | `RigidBody3D` | 0 | 4 | 0 |
| [ ] | `VehicleWheel3D` | `Node3D` | 6 | 15 | 0 |
| [ ] | `VideoStream` | `Resource` | 1 | 1 | 0 |
| [~] | `VideoStreamPlayback` | `Resource` | 14 | 0 | 0 |
| [ ] | `VideoStreamPlayer` | `Control` | 6 | 12 | 1 |
| [~] | `Viewport` | `Node` | 38 | 51 | 2 |
| [ ] | `ViewportTexture` | `Texture2D` | 0 | 1 | 0 |
| [ ] | `VirtualJoystick` | `Control` | 0 | 11 | 5 |
| [ ] | `VisibleOnScreenEnabler2D` | `VisibleOnScreenNotifier2D` | 0 | 2 | 0 |
| [ ] | `VisibleOnScreenEnabler3D` | `VisibleOnScreenNotifier3D` | 0 | 2 | 0 |
| [ ] | `VisibleOnScreenNotifier2D` | `Node2D` | 1 | 2 | 2 |
| [ ] | `VisibleOnScreenNotifier3D` | `VisualInstance3D` | 1 | 1 | 2 |
| [x] | `VisualInstance3D` | `Node3D` | 7 | 3 | 0 |
| [x] | `VoxelGI` | `VisualInstance3D` | 2 | 4 | 0 |
| [ ] | `VoxelGIData` | `Resource` | 7 | 7 | 0 |
| [~] | `Window` | `Viewport` | 84 | 42 | 16 |
| [ ] | `World2D` | `Resource` | 0 | 4 | 0 |
| [ ] | `World3D` | `Resource` | 0 | 7 | 0 |
| [~] | `WorldBoundaryShape2D` | `Shape2D` | 0 | 2 | 0 |
| [ ] | `WorldBoundaryShape3D` | `Shape3D` | 0 | 1 | 0 |
| [x] | `WorldEnvironment` | `Node` | 0 | 3 | 0 |
| [~] | `XRAnchor3D` | `XRNode3D` | 2 | 0 | 0 |
| [ ] | `XRBodyModifier3D` | `SkeletonModifier3D` | 0 | 3 | 0 |
| [ ] | `XRCamera3D` | `Camera3D` | 0 | 3 | 0 |
| [~] | `XRController3D` | `XRNode3D` | 5 | 0 | 5 |
| [ ] | `XRFaceModifier3D` | `Node3D` | 0 | 2 | 0 |
| [ ] | `XRHandModifier3D` | `SkeletonModifier3D` | 0 | 2 | 0 |
| [ ] | `XRNode3D` | `Node3D` | 4 | 4 | 1 |
| [ ] | `XROrigin3D` | `Node3D` | 0 | 2 | 0 |

## `bodot-modules`

| Status | Class | Inherits | Methods | Props | Signals |
| --- | --- | --- | ---: | ---: | ---: |
| [~] | `AudioStreamInteractive` | `AudioStream` | 19 | 2 | 0 |
| [~] | `AudioStreamMP3` | `AudioStream` | 2 | 6 | 0 |
| [~] | `AudioStreamOggVorbis` | `AudioStream` | 2 | 7 | 0 |
| [~] | `AudioStreamPlaybackInteractive` | `AudioStreamPlayback` | 3 | 0 | 0 |
| [~] | `AudioStreamPlaybackOggVorbis` | `AudioStreamPlaybackResampled` | 0 | 0 | 0 |
| [~] | `AudioStreamPlaybackPlaylist` | `AudioStreamPlayback` | 0 | 0 | 0 |
| [~] | `AudioStreamPlaybackSynchronized` | `AudioStreamPlayback` | 0 | 0 | 0 |
| [~] | `AudioStreamPlaylist` | `AudioStream` | 3 | 4 | 0 |
| [~] | `AudioStreamSynchronized` | `AudioStream` | 4 | 1 | 0 |
| [~] | `CSGBox3D` | `CSGPrimitive3D` | 0 | 2 | 0 |
| [~] | `CSGCombiner3D` | `CSGShape3D` | 0 | 0 | 0 |
| [~] | `CSGCylinder3D` | `CSGPrimitive3D` | 0 | 6 | 0 |
| [~] | `CSGMesh3D` | `CSGPrimitive3D` | 0 | 2 | 0 |
| [~] | `CSGPolygon3D` | `CSGPrimitive3D` | 0 | 17 | 0 |
| [~] | `CSGPrimitive3D` | `CSGShape3D` | 0 | 1 | 0 |
| [~] | `CSGShape3D` | `GeometryInstance3D` | 8 | 9 | 0 |
| [~] | `CSGSphere3D` | `CSGPrimitive3D` | 0 | 5 | 0 |
| [~] | `CSGTorus3D` | `CSGPrimitive3D` | 0 | 6 | 0 |
| [~] | `CSharpScript` | `Script` | 1 | 0 | 0 |
| [~] | `ENetConnection` | `RefCounted` | 18 | 0 | 0 |
| [~] | `ENetMultiplayerPeer` | `MultiplayerPeer` | 6 | 1 | 0 |
| [~] | `ENetPacketPeer` | `PacketPeer` | 16 | 0 | 0 |
| [~] | `EditorSceneFormatImporterBlend` | `EditorSceneFormatImporter` | 0 | 0 | 0 |
| [~] | `EditorSceneFormatImporterFBX2GLTF` | `EditorSceneFormatImporter` | 0 | 0 | 0 |
| [~] | `EditorSceneFormatImporterGLTF` | `EditorSceneFormatImporter` | 0 | 0 | 0 |
| [~] | `EditorSceneFormatImporterUFBX` | `EditorSceneFormatImporter` | 0 | 0 | 0 |
| [~] | `FBXDocument` | `GLTFDocument` | 0 | 0 | 0 |
| [~] | `FBXState` | `GLTFState` | 0 | 1 | 0 |
| [~] | `FastNoiseLite` | `Noise` | 0 | 21 | 0 |
| [~] | `GDScript` | `Script` | 1 | 0 | 0 |
| [~] | `GDScriptLanguageProtocol` | `JSONRPC` | 9 | 0 | 0 |
| [~] | `GDScriptSyntaxHighlighter` | `EditorSyntaxHighlighter` | 0 | 0 | 0 |
| [~] | `GDScriptTextDocument` | `RefCounted` | 18 | 0 | 0 |
| [~] | `GDScriptWorkspace` | `RefCounted` | 8 | 0 | 0 |
| [~] | `GLTFAccessor` | `Resource` | 2 | 15 | 0 |
| [~] | `GLTFAnimation` | `Resource` | 2 | 2 | 0 |
| [~] | `GLTFBufferView` | `Resource` | 3 | 6 | 0 |
| [~] | `GLTFCamera` | `Resource` | 4 | 5 | 0 |
| [~] | `GLTFDocument` | `Resource` | 11 | 7 | 0 |
| [~] | `GLTFDocumentExtension` | `Resource` | 24 | 0 | 0 |
| [~] | `GLTFDocumentExtensionConvertImporterMesh` | `GLTFDocumentExtension` | 0 | 0 | 0 |
| [~] | `GLTFLight` | `Resource` | 6 | 6 | 0 |
| [~] | `GLTFMesh` | `Resource` | 2 | 4 | 0 |
| [~] | `GLTFNode` | `Resource` | 4 | 14 | 0 |
| [~] | `GLTFObjectModelProperty` | `RefCounted` | 6 | 6 | 0 |
| [~] | `GLTFPhysicsBody` | `Resource` | 4 | 8 | 0 |
| [~] | `GLTFPhysicsShape` | `Resource` | 6 | 7 | 0 |
| [~] | `GLTFSkeleton` | `Resource` | 7 | 2 | 0 |
| [~] | `GLTFSkin` | `Resource` | 6 | 7 | 0 |
| [~] | `GLTFSpecGloss` | `Resource` | 0 | 5 | 0 |
| [~] | `GLTFState` | `Resource` | 41 | 15 | 0 |
| [~] | `GLTFTexture` | `Resource` | 0 | 2 | 0 |
| [~] | `GLTFTextureSampler` | `Resource` | 0 | 4 | 0 |
| [x] | `GridMap` | `Node3D` | 30 | 15 | 2 |
| [~] | `GridMapEditorPlugin` | `EditorPlugin` | 8 | 0 | 0 |
| [~] | `JSONRPC` | `Object` | 7 | 0 | 0 |
| [~] | `LightmapperRD` | `Lightmapper` | 0 | 0 | 0 |
| [~] | `MobileVRInterface` | `XRInterface` | 0 | 11 | 0 |
| [~] | `MultiplayerSpawner` | `Node` | 5 | 3 | 2 |
| [~] | `MultiplayerSynchronizer` | `Node` | 5 | 6 | 3 |
| [~] | `NavigationMeshGenerator` | `Object` | 4 | 0 | 0 |
| [~] | `Noise` | `Resource` | 9 | 0 | 0 |
| [~] | `NoiseTexture2D` | `Texture2D` | 0 | 13 | 0 |
| [~] | `NoiseTexture3D` | `Texture3D` | 0 | 9 | 0 |
| [~] | `OfflineMultiplayerPeer` | `MultiplayerPeer` | 0 | 0 | 0 |
| [~] | `OggPacketSequence` | `Resource` | 1 | 3 | 0 |
| [~] | `OggPacketSequencePlayback` | `RefCounted` | 0 | 0 | 0 |
| [~] | `OpenXRAPIExtension` | `RefCounted` | 52 | 0 | 0 |
| [~] | `OpenXRAction` | `Resource` | 0 | 3 | 0 |
| [~] | `OpenXRActionBindingModifier` | `OpenXRBindingModifier` | 0 | 0 | 0 |
| [~] | `OpenXRActionMap` | `Resource` | 11 | 2 | 0 |
| [~] | `OpenXRActionSet` | `Resource` | 3 | 3 | 0 |
| [~] | `OpenXRAnalogThresholdModifier` | `OpenXRActionBindingModifier` | 0 | 4 | 0 |
| [~] | `OpenXRAnchorTracker` | `OpenXRSpatialEntityTracker` | 1 | 1 | 1 |
| [~] | `OpenXRAndroidThreadSettingsExtension` | `OpenXRExtensionWrapper` | 1 | 0 | 0 |
| [~] | `OpenXRBindingModifier` | `Resource` | 2 | 0 | 0 |
| [~] | `OpenXRBindingModifierEditor` | `PanelContainer` | 2 | 0 | 1 |
| [~] | `OpenXRCompositionLayer` | `Node3D` | 3 | 19 | 0 |
| [~] | `OpenXRCompositionLayerCylinder` | `OpenXRCompositionLayer` | 0 | 4 | 0 |
| [~] | `OpenXRCompositionLayerEquirect` | `OpenXRCompositionLayer` | 0 | 5 | 0 |
| [~] | `OpenXRCompositionLayerQuad` | `OpenXRCompositionLayer` | 0 | 1 | 0 |
| [~] | `OpenXRDpadBindingModifier` | `OpenXRIPBindingModifier` | 0 | 9 | 0 |
| [~] | `OpenXRExtensionWrapper` | `Object` | 51 | 0 | 0 |
| [~] | `OpenXRExtensionWrapperExtension` | `OpenXRExtensionWrapper` | 0 | 0 | 0 |
| [~] | `OpenXRFoveatedInsetViewport` | `SubViewport` | 2 | 2 | 0 |
| [~] | `OpenXRFrameSynthesisExtension` | `OpenXRExtensionWrapper` | 2 | 2 | 0 |
| [~] | `OpenXRFutureExtension` | `OpenXRExtensionWrapper` | 3 | 0 | 0 |
| [~] | `OpenXRFutureResult` | `RefCounted` | 5 | 0 | 1 |
| [~] | `OpenXRHand` | `Node3D` | 0 | 5 | 0 |
| [~] | `OpenXRHapticBase` | `Resource` | 0 | 0 | 0 |
| [~] | `OpenXRHapticVibration` | `OpenXRHapticBase` | 0 | 3 | 0 |
| [~] | `OpenXRIPBinding` | `Resource` | 6 | 4 | 0 |
| [~] | `OpenXRIPBindingModifier` | `OpenXRBindingModifier` | 0 | 0 | 0 |
| [~] | `OpenXRInteractionProfile` | `Resource` | 4 | 3 | 0 |
| [~] | `OpenXRInteractionProfileEditor` | `OpenXRInteractionProfileEditorBase` | 0 | 0 | 0 |
| [~] | `OpenXRInteractionProfileEditorBase` | `HBoxContainer` | 1 | 0 | 0 |
| [~] | `OpenXRInteractionProfileMetadata` | `Object` | 5 | 0 | 0 |
| [~] | `OpenXRInterface` | `XRInterface` | 24 | 7 | 12 |
| [~] | `OpenXRMarkerTracker` | `OpenXRSpatialEntityTracker` | 2 | 3 | 0 |
| [~] | `OpenXRPlaneTracker` | `OpenXRSpatialEntityTracker` | 7 | 3 | 1 |
| [~] | `OpenXRRenderModel` | `Node3D` | 1 | 1 | 1 |
| [~] | `OpenXRRenderModelExtension` | `OpenXRExtensionWrapper` | 13 | 0 | 3 |
| [~] | `OpenXRRenderModelManager` | `Node3D` | 0 | 2 | 2 |
| [~] | `OpenXRSpatialAnchorCapability` | `OpenXRExtensionWrapper` | 13 | 0 | 0 |
| [~] | `OpenXRSpatialCapabilityConfigurationAnchor` | `OpenXRSpatialCapabilityConfigurationBaseHeader` | 1 | 0 | 0 |
| [~] | `OpenXRSpatialCapabilityConfigurationAprilTag` | `OpenXRSpatialCapabilityConfigurationBaseHeader` | 1 | 1 | 0 |
| [~] | `OpenXRSpatialCapabilityConfigurationAruco` | `OpenXRSpatialCapabilityConfigurationBaseHeader` | 1 | 1 | 0 |
| [~] | `OpenXRSpatialCapabilityConfigurationBaseHeader` | `RefCounted` | 4 | 0 | 0 |
| [~] | `OpenXRSpatialCapabilityConfigurationMicroQrCode` | `OpenXRSpatialCapabilityConfigurationBaseHeader` | 1 | 0 | 0 |
| [~] | `OpenXRSpatialCapabilityConfigurationPlaneTracking` | `OpenXRSpatialCapabilityConfigurationBaseHeader` | 4 | 0 | 0 |
| [~] | `OpenXRSpatialCapabilityConfigurationQrCode` | `OpenXRSpatialCapabilityConfigurationBaseHeader` | 1 | 0 | 0 |
| [~] | `OpenXRSpatialComponentAnchorList` | `OpenXRSpatialComponentData` | 1 | 0 | 0 |
| [~] | `OpenXRSpatialComponentBounded2DList` | `OpenXRSpatialComponentData` | 2 | 0 | 0 |
| [~] | `OpenXRSpatialComponentBounded3DList` | `OpenXRSpatialComponentData` | 2 | 0 | 0 |
| [~] | `OpenXRSpatialComponentData` | `RefCounted` | 5 | 0 | 0 |
| [~] | `OpenXRSpatialComponentMarkerList` | `OpenXRSpatialComponentData` | 3 | 0 | 0 |
| [~] | `OpenXRSpatialComponentMesh2DList` | `OpenXRSpatialComponentData` | 3 | 0 | 0 |
| [~] | `OpenXRSpatialComponentMesh3DList` | `OpenXRSpatialComponentData` | 2 | 0 | 0 |
| [~] | `OpenXRSpatialComponentParentList` | `OpenXRSpatialComponentData` | 1 | 0 | 0 |
| [~] | `OpenXRSpatialComponentPersistenceList` | `OpenXRSpatialComponentData` | 2 | 0 | 0 |
| [~] | `OpenXRSpatialComponentPlaneAlignmentList` | `OpenXRSpatialComponentData` | 1 | 0 | 0 |
| [~] | `OpenXRSpatialComponentPlaneSemanticLabelList` | `OpenXRSpatialComponentData` | 1 | 0 | 0 |
| [~] | `OpenXRSpatialComponentPolygon2DList` | `OpenXRSpatialComponentData` | 2 | 0 | 0 |
| [~] | `OpenXRSpatialContainerExtension` | `OpenXRExtensionWrapper` | 7 | 0 | 6 |
| [~] | `OpenXRSpatialContainerSelfRenderingExtension` | `OpenXRExtensionWrapper` | 1 | 0 | 0 |
| [~] | `OpenXRSpatialContainerState` | `RefCounted` | 3 | 0 | 0 |
| [~] | `OpenXRSpatialContextPersistenceConfig` | `OpenXRStructureBase` | 3 | 0 | 0 |
| [~] | `OpenXRSpatialEntityExtension` | `OpenXRExtensionWrapper` | 26 | 0 | 1 |
| [~] | `OpenXRSpatialEntityTracker` | `XRPositionalTracker` | 5 | 3 | 2 |
| [~] | `OpenXRSpatialMarkerTrackingCapability` | `OpenXRExtensionWrapper` | 9 | 0 | 0 |
| [~] | `OpenXRSpatialPlaneTrackingCapability` | `OpenXRExtensionWrapper` | 5 | 0 | 0 |
| [~] | `OpenXRSpatialQueryResultData` | `OpenXRSpatialComponentData` | 3 | 0 | 0 |
| [~] | `OpenXRStructureBase` | `RefCounted` | 3 | 1 | 0 |
| [~] | `OpenXRVisibilityMask` | `VisualInstance3D` | 0 | 0 | 0 |
| [~] | `ResourceImporterMP3` | `ResourceImporter` | 0 | 5 | 0 |
| [~] | `ResourceImporterOggVorbis` | `ResourceImporter` | 2 | 5 | 0 |
| [~] | `SceneMultiplayer` | `MultiplayerAPI` | 6 | 8 | 3 |
| [~] | `SceneReplicationConfig` | `Resource` | 13 | 0 | 0 |
| [~] | `TextServerAdvanced` | `TextServerExtension` | 0 | 0 | 0 |
| [~] | `TextServerFallback` | `TextServerExtension` | 0 | 0 | 0 |
| [ ] | `TextureStreaming` | `Object` | 2 | 3 | 1 |
| [~] | `TileData` | `Object` | 32 | 11 | 1 |
| [~] | `TileMap` | `Node2D` | 53 | 5 | 1 |
| [~] | `TileMapLayer` | `Node2D` | 32 | 13 | 1 |
| [~] | `TileMapPattern` | `Resource` | 10 | 0 | 0 |
| [~] | `TileSet` | `Resource` | 80 | 5 | 0 |
| [~] | `TileSetAtlasSource` | `TileSetSource` | 31 | 5 | 0 |
| [~] | `TileSetScenesCollectionSource` | `TileSetSource` | 11 | 0 | 0 |
| [~] | `TileSetSource` | `Resource` | 6 | 0 | 0 |
| [~] | `VideoStreamTheora` | `VideoStream` | 0 | 0 | 0 |
| [~] | `VisualShader` | `Shader` | 20 | 1 | 0 |
| [ ] | `VisualShaderGroup` | `Resource` | 30 | 7 | 0 |
| [~] | `VisualShaderNode` | `Resource` | 7 | 2 | 0 |
| [~] | `VisualShaderNodeBillboard` | `VisualShaderNode` | 0 | 2 | 0 |
| [~] | `VisualShaderNodeBooleanConstant` | `VisualShaderNodeConstant` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeBooleanParameter` | `VisualShaderNodeParameter` | 0 | 2 | 0 |
| [~] | `VisualShaderNodeClamp` | `VisualShaderNode` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeColorConstant` | `VisualShaderNodeConstant` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeColorFunc` | `VisualShaderNode` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeColorOp` | `VisualShaderNode` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeColorParameter` | `VisualShaderNodeParameter` | 0 | 2 | 0 |
| [~] | `VisualShaderNodeComment` | `VisualShaderNodeFrame` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeCompare` | `VisualShaderNode` | 0 | 3 | 0 |
| [~] | `VisualShaderNodeConstant` | `VisualShaderNode` | 0 | 0 | 0 |
| [~] | `VisualShaderNodeCubemap` | `VisualShaderNode` | 0 | 3 | 0 |
| [~] | `VisualShaderNodeCubemapParameter` | `VisualShaderNodeTextureParameter` | 0 | 0 | 0 |
| [~] | `VisualShaderNodeCurveTexture` | `VisualShaderNodeResizableBase` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeCurveXYZTexture` | `VisualShaderNodeResizableBase` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeCustom` | `VisualShaderNode` | 22 | 0 | 0 |
| [~] | `VisualShaderNodeDerivativeFunc` | `VisualShaderNode` | 0 | 3 | 0 |
| [~] | `VisualShaderNodeDeterminant` | `VisualShaderNode` | 0 | 0 | 0 |
| [~] | `VisualShaderNodeDistanceFade` | `VisualShaderNode` | 0 | 0 | 0 |
| [~] | `VisualShaderNodeDotProduct` | `VisualShaderNode` | 0 | 0 | 0 |
| [~] | `VisualShaderNodeExpression` | `VisualShaderNodeGroupBase` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeFaceForward` | `VisualShaderNodeVectorBase` | 0 | 0 | 0 |
| [~] | `VisualShaderNodeFloatConstant` | `VisualShaderNodeConstant` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeFloatFunc` | `VisualShaderNode` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeFloatOp` | `VisualShaderNode` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeFloatParameter` | `VisualShaderNodeParameter` | 0 | 6 | 0 |
| [~] | `VisualShaderNodeFrame` | `VisualShaderNodeResizableBase` | 2 | 5 | 0 |
| [~] | `VisualShaderNodeFresnel` | `VisualShaderNode` | 0 | 0 | 0 |
| [~] | `VisualShaderNodeGlobalExpression` | `VisualShaderNodeExpression` | 0 | 0 | 0 |
| [~] | `VisualShaderNodeGroup` | `VisualShaderNode` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeGroupBase` | `VisualShaderNodeResizableBase` | 21 | 0 | 0 |
| [~] | `VisualShaderNodeGroupInput` | `VisualShaderNode` | 0 | 0 | 0 |
| [~] | `VisualShaderNodeGroupOutput` | `VisualShaderNode` | 0 | 0 | 0 |
| [~] | `VisualShaderNodeIf` | `VisualShaderNode` | 0 | 0 | 0 |
| [~] | `VisualShaderNodeInput` | `VisualShaderNode` | 1 | 1 | 1 |
| [~] | `VisualShaderNodeIntConstant` | `VisualShaderNodeConstant` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeIntFunc` | `VisualShaderNode` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeIntOp` | `VisualShaderNode` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeIntParameter` | `VisualShaderNodeParameter` | 0 | 7 | 0 |
| [~] | `VisualShaderNodeIs` | `VisualShaderNode` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeLinearSceneDepth` | `VisualShaderNode` | 0 | 0 | 0 |
| [~] | `VisualShaderNodeMix` | `VisualShaderNode` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeMultiplyAdd` | `VisualShaderNode` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeOuterProduct` | `VisualShaderNode` | 0 | 0 | 0 |
| [~] | `VisualShaderNodeOutput` | `VisualShaderNode` | 0 | 0 | 0 |
| [~] | `VisualShaderNodeParameter` | `VisualShaderNode` | 0 | 3 | 0 |
| [~] | `VisualShaderNodeParameterRef` | `VisualShaderNode` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeParticleAccelerator` | `VisualShaderNode` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeParticleBoxEmitter` | `VisualShaderNodeParticleEmitter` | 0 | 0 | 0 |
| [~] | `VisualShaderNodeParticleConeVelocity` | `VisualShaderNode` | 0 | 0 | 0 |
| [~] | `VisualShaderNodeParticleEmit` | `VisualShaderNode` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeParticleEmitter` | `VisualShaderNode` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeParticleMeshEmitter` | `VisualShaderNodeParticleEmitter` | 0 | 3 | 0 |
| [~] | `VisualShaderNodeParticleMultiplyByAxisAngle` | `VisualShaderNode` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeParticleOutput` | `VisualShaderNodeOutput` | 0 | 0 | 0 |
| [~] | `VisualShaderNodeParticleRandomness` | `VisualShaderNode` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeParticleRingEmitter` | `VisualShaderNodeParticleEmitter` | 0 | 0 | 0 |
| [~] | `VisualShaderNodeParticleSphereEmitter` | `VisualShaderNodeParticleEmitter` | 0 | 0 | 0 |
| [~] | `VisualShaderNodeProximityFade` | `VisualShaderNode` | 0 | 0 | 0 |
| [~] | `VisualShaderNodeRandomRange` | `VisualShaderNode` | 0 | 0 | 0 |
| [~] | `VisualShaderNodeRemap` | `VisualShaderNode` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeReroute` | `VisualShaderNode` | 1 | 0 | 0 |
| [~] | `VisualShaderNodeResizableBase` | `VisualShaderNode` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeRotationByAxis` | `VisualShaderNode` | 0 | 0 | 0 |
| [~] | `VisualShaderNodeSDFRaymarch` | `VisualShaderNode` | 0 | 0 | 0 |
| [~] | `VisualShaderNodeSDFToScreenUV` | `VisualShaderNode` | 0 | 0 | 0 |
| [~] | `VisualShaderNodeSample3D` | `VisualShaderNode` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeScreenNormalWorldSpace` | `VisualShaderNode` | 0 | 0 | 0 |
| [~] | `VisualShaderNodeScreenUVToSDF` | `VisualShaderNode` | 0 | 0 | 0 |
| [~] | `VisualShaderNodeSmoothStep` | `VisualShaderNode` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeStep` | `VisualShaderNode` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeSwitch` | `VisualShaderNode` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeTexture` | `VisualShaderNode` | 0 | 3 | 0 |
| [~] | `VisualShaderNodeTexture2DArray` | `VisualShaderNodeSample3D` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeTexture2DArrayParameter` | `VisualShaderNodeTextureParameter` | 0 | 0 | 0 |
| [~] | `VisualShaderNodeTexture2DParameter` | `VisualShaderNodeTextureParameter` | 0 | 0 | 0 |
| [~] | `VisualShaderNodeTexture3D` | `VisualShaderNodeSample3D` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeTexture3DParameter` | `VisualShaderNodeTextureParameter` | 0 | 0 | 0 |
| [~] | `VisualShaderNodeTextureParameter` | `VisualShaderNodeParameter` | 0 | 5 | 0 |
| [~] | `VisualShaderNodeTextureParameterTriplanar` | `VisualShaderNodeTextureParameter` | 0 | 0 | 0 |
| [~] | `VisualShaderNodeTextureSDF` | `VisualShaderNode` | 0 | 0 | 0 |
| [~] | `VisualShaderNodeTextureSDFNormal` | `VisualShaderNode` | 0 | 0 | 0 |
| [~] | `VisualShaderNodeTransformCompose` | `VisualShaderNode` | 0 | 0 | 0 |
| [~] | `VisualShaderNodeTransformConstant` | `VisualShaderNodeConstant` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeTransformDecompose` | `VisualShaderNode` | 0 | 0 | 0 |
| [~] | `VisualShaderNodeTransformFunc` | `VisualShaderNode` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeTransformOp` | `VisualShaderNode` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeTransformParameter` | `VisualShaderNodeParameter` | 0 | 2 | 0 |
| [~] | `VisualShaderNodeTransformVecMult` | `VisualShaderNode` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeUIntConstant` | `VisualShaderNodeConstant` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeUIntFunc` | `VisualShaderNode` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeUIntOp` | `VisualShaderNode` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeUIntParameter` | `VisualShaderNodeParameter` | 0 | 2 | 0 |
| [~] | `VisualShaderNodeUVFunc` | `VisualShaderNode` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeUVPolarCoord` | `VisualShaderNode` | 0 | 0 | 0 |
| [~] | `VisualShaderNodeVarying` | `VisualShaderNode` | 0 | 2 | 0 |
| [~] | `VisualShaderNodeVaryingGetter` | `VisualShaderNodeVarying` | 0 | 0 | 0 |
| [~] | `VisualShaderNodeVaryingSetter` | `VisualShaderNodeVarying` | 0 | 0 | 0 |
| [~] | `VisualShaderNodeVec2Constant` | `VisualShaderNodeConstant` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeVec2Parameter` | `VisualShaderNodeParameter` | 0 | 2 | 0 |
| [~] | `VisualShaderNodeVec3Constant` | `VisualShaderNodeConstant` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeVec3Parameter` | `VisualShaderNodeParameter` | 0 | 2 | 0 |
| [~] | `VisualShaderNodeVec4Constant` | `VisualShaderNodeConstant` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeVec4Parameter` | `VisualShaderNodeParameter` | 0 | 2 | 0 |
| [~] | `VisualShaderNodeVectorBase` | `VisualShaderNode` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeVectorCompose` | `VisualShaderNodeVectorBase` | 0 | 0 | 0 |
| [~] | `VisualShaderNodeVectorDecompose` | `VisualShaderNodeVectorBase` | 0 | 0 | 0 |
| [~] | `VisualShaderNodeVectorDistance` | `VisualShaderNodeVectorBase` | 0 | 0 | 0 |
| [~] | `VisualShaderNodeVectorFunc` | `VisualShaderNodeVectorBase` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeVectorLen` | `VisualShaderNodeVectorBase` | 0 | 0 | 0 |
| [~] | `VisualShaderNodeVectorOp` | `VisualShaderNodeVectorBase` | 0 | 1 | 0 |
| [~] | `VisualShaderNodeVectorRefract` | `VisualShaderNodeVectorBase` | 0 | 0 | 0 |
| [~] | `VisualShaderNodeWorldPositionFromDepth` | `VisualShaderNode` | 0 | 0 | 0 |
| [~] | `WebRTCDataChannel` | `PacketPeer` | 12 | 1 | 0 |
| [~] | `WebRTCDataChannelExtension` | `WebRTCDataChannel` | 18 | 0 | 0 |
| [~] | `WebRTCMultiplayerPeer` | `MultiplayerPeer` | 8 | 0 | 0 |
| [~] | `WebRTCPeerConnectionExtension` | `WebRTCPeerConnection` | 11 | 0 | 0 |
| [~] | `WebSocketMultiplayerPeer` | `MultiplayerPeer` | 5 | 6 | 0 |
| [~] | `WebSocketPeer` | `PacketPeer` | 16 | 6 | 0 |
| [~] | `WebXRInterface` | `XRInterface` | 7 | 8 | 13 |
| [~] | `ZIPPacker` | `RefCounted` | 6 | 1 | 0 |
| [~] | `ZIPReader` | `RefCounted` | 6 | 0 | 0 |

## `bodot-platform`

| Status | Class | Inherits | Methods | Props | Signals |
| --- | --- | --- | ---: | ---: | ---: |
| [~] | `EditorExportPlatformAndroid` | `EditorExportPlatform` | 0 | 207 | 0 |
| [~] | `EditorExportPlatformIOS` | `EditorExportPlatformAppleEmbedded` | 0 | 243 | 0 |
| [~] | `EditorExportPlatformLinuxBSD` | `EditorExportPlatformPC` | 0 | 16 | 0 |
| [~] | `EditorExportPlatformMacOS` | `EditorExportPlatform` | 0 | 238 | 0 |
| [~] | `EditorExportPlatformVisionOS` | `EditorExportPlatformAppleEmbedded` | 0 | 196 | 0 |
| [~] | `EditorExportPlatformWeb` | `EditorExportPlatform` | 0 | 23 | 0 |
| [~] | `EditorExportPlatformWindows` | `EditorExportPlatformPC` | 0 | 39 | 0 |

## `bodot-editor`

| Status | Class | Inherits | Methods | Props | Signals |
| --- | --- | --- | ---: | ---: | ---: |
| [~] | `EditorCommandPalette` | `ConfirmationDialog` | 2 | 0 | 0 |
| [~] | `EditorContextMenuPlugin` | `RefCounted` | 6 | 0 | 0 |
| [~] | `EditorDebuggerPlugin` | `RefCounted` | 8 | 0 | 0 |
| [~] | `EditorDebuggerSession` | `RefCounted` | 8 | 0 | 4 |
| [ ] | `EditorDock` | `MarginContainer` | 7 | 14 | 2 |
| [~] | `EditorExportPlatform` | `RefCounted` | 27 | 0 | 0 |
| [~] | `EditorExportPlatformAppleEmbedded` | `EditorExportPlatform` | 0 | 0 | 0 |
| [~] | `EditorExportPlatformExtension` | `EditorExportPlatform` | 35 | 0 | 0 |
| [~] | `EditorExportPlatformPC` | `EditorExportPlatform` | 0 | 0 | 0 |
| [~] | `EditorExportPlugin` | `RefCounted` | 48 | 0 | 0 |
| [~] | `EditorExportPreset` | `RefCounted` | 26 | 0 | 0 |
| [~] | `EditorFeatureProfile` | `RefCounted` | 11 | 0 | 0 |
| [ ] | `EditorFileDialog` | `FileDialog` | 1 | 1 | 0 |
| [~] | `EditorFileSystem` | `Node` | 10 | 0 | 6 |
| [~] | `EditorFileSystemDirectory` | `Object` | 14 | 0 | 0 |
| [~] | `EditorFileSystemImportFormatSupportQuery` | `RefCounted` | 3 | 0 | 0 |
| [~] | `EditorImportPlugin` | `ResourceImporter` | 15 | 0 | 0 |
| [ ] | `EditorInspector` | `ScrollContainer` | 10 | 4 | 9 |
| [~] | `EditorInspectorPlugin` | `RefCounted` | 9 | 0 | 0 |
| [ ] | `EditorInterface` | `Object` | 70 | 2 | 0 |
| [~] | `EditorNode3DGizmo` | `Node3DGizmo` | 26 | 0 | 0 |
| [~] | `EditorNode3DGizmoPlugin` | `Resource` | 24 | 0 | 0 |
| [~] | `EditorPaths` | `Object` | 6 | 0 | 0 |
| [~] | `EditorPlugin` | `Node` | 76 | 0 | 6 |
| [ ] | `EditorProperty` | `Container` | 13 | 13 | 13 |
| [~] | `EditorResourceConversionPlugin` | `RefCounted` | 3 | 0 | 0 |
| [ ] | `EditorResourcePicker` | `HBoxContainer` | 4 | 4 | 2 |
| [~] | `EditorResourcePreview` | `Node` | 5 | 0 | 1 |
| [~] | `EditorResourcePreviewGenerator` | `RefCounted` | 6 | 0 | 0 |
| [~] | `EditorResourceTooltipPlugin` | `RefCounted` | 3 | 0 | 0 |
| [~] | `EditorSceneFormatImporter` | `RefCounted` | 6 | 0 | 0 |
| [~] | `EditorScenePostImport` | `RefCounted` | 2 | 0 | 0 |
| [~] | `EditorScenePostImportPlugin` | `RefCounted` | 11 | 0 | 0 |
| [~] | `EditorScript` | `RefCounted` | 4 | 0 | 0 |
| [~] | `EditorScriptPicker` | `EditorResourcePicker` | 0 | 1 | 0 |
| [~] | `EditorSelection` | `Object` | 6 | 0 | 1 |
| [ ] | `EditorSettings` | `Resource` | 22 | 480 | 1 |
| [ ] | `EditorSpinSlider` | `Range` | 0 | 11 | 5 |
| [~] | `EditorSyntaxHighlighter` | `SyntaxHighlighter` | 3 | 0 | 0 |
| [~] | `EditorToaster` | `HBoxContainer` | 1 | 0 | 0 |
| [~] | `EditorTranslationParserPlugin` | `RefCounted` | 3 | 0 | 0 |
| [~] | `EditorUndoRedoManager` | `Object` | 13 | 0 | 2 |
| [~] | `EditorVCSInterface` | `Object` | 32 | 0 | 0 |
| [~] | `FileSystemDock` | `EditorDock` | 3 | 0 | 10 |
| [ ] | `ResourceImporterBMFont` | `ResourceImporter` | 0 | 3 | 0 |
| [ ] | `ResourceImporterBitMap` | `ResourceImporter` | 0 | 2 | 0 |
| [ ] | `ResourceImporterCSVTranslation` | `ResourceImporter` | 0 | 4 | 0 |
| [ ] | `ResourceImporterDynamicFont` | `ResourceImporter` | 0 | 19 | 0 |
| [~] | `ResourceImporterImage` | `ResourceImporter` | 0 | 0 | 0 |
| [ ] | `ResourceImporterImageFont` | `ResourceImporter` | 0 | 11 | 0 |
| [ ] | `ResourceImporterLayeredTexture` | `ResourceImporter` | 0 | 11 | 0 |
| [ ] | `ResourceImporterOBJ` | `ResourceImporter` | 0 | 8 | 0 |
| [ ] | `ResourceImporterSVG` | `ResourceImporter` | 0 | 6 | 0 |
| [ ] | `ResourceImporterScene` | `ResourceImporter` | 0 | 28 | 0 |
| [~] | `ResourceImporterShaderFile` | `ResourceImporter` | 0 | 0 | 0 |
| [ ] | `ResourceImporterStreamedTexture` | `ResourceImporter` | 0 | 8 | 0 |
| [ ] | `ResourceImporterTexture` | `ResourceImporter` | 0 | 29 | 0 |
| [ ] | `ResourceImporterTextureAtlas` | `ResourceImporter` | 0 | 4 | 0 |
| [ ] | `ResourceImporterWAV` | `ResourceImporter` | 0 | 10 | 0 |
| [~] | `ScenePaint2DEditor` | `Control` | 4 | 0 | 1 |
| [ ] | `ScriptCreateDialog` | `ConfirmationDialog` | 1 | 3 | 1 |
| [~] | `ScriptEditor` | `EditorDock` | 16 | 0 | 2 |
| [~] | `ScriptEditorBase` | `VBoxContainer` | 2 | 0 | 10 |


## Implementation status

Status is derived from the code, not edited by hand:

```bash
python3 tools/sync_manifest_status.py          # update parity_manifest.json + this file
python3 tools/sync_manifest_status.py --check  # CI: exit 1 on drift
```

The tool reads every `ClassInfo::new("Name")` registration in `crates/`, counts the
methods and properties on the same builder chain, and assigns:

- `[ ]` not started: no registration,
- `[~]` in progress: registered, public surface still incomplete (the missing
  names are recorded per class as `implemented.missing_methods` /
  `implemented.missing_properties` in `parity_manifest.json`),
- `[x]` parity verified: every upstream method and property is registered and
  the class is exercised from a `#[cfg(test)] mod tests` block.

Coverage is counted from registration, so a class whose Rust API exists but is not
bound into `ClassDB` counts as uncovered. `Object` and `Node` currently show 0 and
29 registered methods respectively for exactly that reason: most of their Rust
methods are not yet declared in the class metadata, which GDScript and the
Inspector both read. Binding them is tracked in `ROADMAP.md` (M4, M7).

| Class | Subsystem | Status | Methods | Properties |
| --- | --- | --- | ---: | ---: |
| `Expression` | `core` | [x] | 4/4 | 0/0 |
| `Image` | `core` | [~] | 21/76 | 1/1 |
| `MainLoop` | `core` | [~] | 0/4 | 0/0 |
| `Object` | `core` | [~] | 0/62 | 0/0 |
| `RandomNumberGenerator` | `core` | [x] | 7/7 | 2/2 |
| `RefCounted` | `core` | [~] | 0/4 | 0/0 |
| `RegEx` | `core` | [~] | 9/10 | 0/0 |
| `RegExMatch` | `core` | [~] | 4/4 | 0/3 |
| `Resource` | `core` | [~] | 0/18 | 4/4 |
| `Script` | `core` | [~] | 4/17 | 0/1 |
| `XMLParser` | `core` | [~] | 17/17 | 0/0 |
| `GDScript` | `modules` | [~] | 0/1 | 0/0 |
| `BoxContainer` | `scene` | [~] | 0/1 | 2/3 |
| `Camera2D` | `scene` | [~] | 9/12 | 23/28 |
| `CanvasItem` | `scene` | [~] | 16/62 | 14/16 |
| `CanvasLayer` | `scene` | [~] | 3/4 | 8/9 |
| `CenterContainer` | `scene` | [x] | 0/0 | 1/1 |
| `Container` | `scene` | [~] | 2/4 | 0/3 |
| `Control` | `scene` | [~] | 6/106 | 0/62 |
| `ImageTexture` | `scene` | [~] | 3/4 | 0/1 |
| `MarginContainer` | `scene` | [x] | 0/0 | 0/0 |
| `Node` | `scene` | [~] | 29/106 | 4/14 |
| `Node2D` | `scene` | [~] | 10/11 | 11/12 |
| `Node3D` | `scene` | [~] | 2/37 | 13/17 |
| `PackedScene` | `scene` | [~] | 2/4 | 0/0 |
| `SceneTree` | `scene` | [~] | 4/26 | 0/11 |
| `Sprite2D` | `scene` | [~] | 2/2 | 10/12 |
| `Texture2D` | `scene` | [~] | 5/23 | 0/0 |
| `Viewport` | `scene` | [~] | 0/38 | 0/51 |
| `Window` | `scene` | [~] | 0/84 | 1/42 |

The GDScript 2.0 front end (tokenizer, parser, analyzer passes 1-2d, bytecode
compiler and stack VM) lives in `bodot-modules/src/gdscript` and is not a single
`ClassDB` class, so it does not appear above. It covers all 100 token types,
`match`, lambdas/`Callable`, signals, script inheritance with `super`, `await`
coroutines resumed by signals, `Script`/`GDScript` resources attached to real
nodes with lifecycle dispatch, process-mode/pause gating and a scripted
`SceneTree` main loop; `bodot --parse-script`, `--check-script` and
`--run-script` drive it. The remaining analyzer polish (pass 2e) and the
language server are `[ ]`.

Everything else in `core/`, and all of `drivers/`, `servers/`, `scene/`
(except the terrain streamer and the node types above), `modules/` (except the
GDScript front end), `platform/`, `editor/` and `main/` is `[ ]`. The phase order
is in `ROADMAP.md`.
