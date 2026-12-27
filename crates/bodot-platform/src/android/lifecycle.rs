//! Android lifecycle and surface state.
//!
//! Upstream reference:
//! `platform/android/display_server_android.cpp` (`reset_window`,
//! `notify_surface_changed`, `notify_application_paused`) and
//! `platform/android/java/lib/src/main/java/org/godotengine/godot/Godot.kt`
//! (`onStart`/`onResume`/`onPause`/`onStop`).
//!
//! Android delivers surface destruction independently from activity pause, so
//! they are separate axes here. A surface is identified by a generation counter:
//! every GPU handle or swapchain user must hold a [`SurfaceToken`] and drop it
//! when [`AndroidLifecycle::is_current`] turns false. `Stop` and
//! `SurfaceDestroyed` therefore cannot leave a live surface behind.

use std::fmt;

use bodot_core::math::Vector2i;
use bodot_servers::display::LifecycleState;

use super::pacing::ThermalStatus;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Init,
    Started,
    Resumed,
    Paused,
    Stopped,
}

impl Phase {
    pub const fn can_own_surface(self) -> bool {
        matches!(self, Self::Started | Self::Resumed | Self::Paused)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct NativeWindowHandle(u64);

impl NativeWindowHandle {
    pub const NONE: Self = Self(0);

    pub const fn new(pointer: u64) -> Self {
        Self(pointer)
    }

    pub const fn get(self) -> u64 {
        self.0
    }

    pub const fn is_valid(self) -> bool {
        self.0 != 0
    }
}

/// Opaque surface identity. Generation changes on every destroy/create pair.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SurfaceToken {
    pub generation: u64,
    pub size: Vector2i,
    pub native_window: NativeWindowHandle,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum MemoryTrimLevel {
    #[default]
    RunningModerate,
    RunningLow,
    RunningCritical,
    Background,
    Moderate,
    Complete,
}

impl MemoryTrimLevel {
    /// Maps `ComponentCallbacks2.onTrimMemory` levels.
    pub const fn from_android_level(level: i32) -> Option<Self> {
        Some(match level {
            5 => Self::RunningModerate,
            10 => Self::RunningLow,
            15 => Self::RunningCritical,
            40 => Self::Background,
            60 => Self::Moderate,
            80 => Self::Complete,
            _ => return None,
        })
    }

    pub const fn as_android_level(self) -> i32 {
        match self {
            Self::RunningModerate => 5,
            Self::RunningLow => 10,
            Self::RunningCritical => 15,
            Self::Background => 40,
            Self::Moderate => 60,
            Self::Complete => 80,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LifecycleEvent {
    Start,
    Resume,
    Pause,
    Stop,
    SurfaceCreated {
        width: i32,
        height: i32,
        native_window: NativeWindowHandle,
    },
    SurfaceChanged {
        width: i32,
        height: i32,
    },
    SurfaceDestroyed,
    MemoryTrim(MemoryTrimLevel),
    Thermal(ThermalStatus),
    FocusChanged(bool),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LifecycleEffect {
    PhaseChanged(Phase),
    FocusChanged(bool),
    SurfaceCreated(SurfaceToken),
    SurfaceChanged {
        previous: SurfaceToken,
        current: SurfaceToken,
    },
    SurfaceLost(SurfaceToken),
    MemoryTrim(MemoryTrimLevel),
    ThermalChanged(ThermalStatus),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LifecycleError {
    InvalidTransition { event: &'static str, phase: Phase },
    SurfaceAlreadyExists,
    NoSurface,
    InvalidSurfaceSize { width: i32, height: i32 },
}

impl fmt::Display for LifecycleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTransition { event, phase } => {
                write!(f, "{event} is invalid while Android lifecycle is {phase:?}")
            }
            Self::SurfaceAlreadyExists => write!(f, "a surface is already alive"),
            Self::NoSurface => write!(f, "there is no surface to change or destroy"),
            Self::InvalidSurfaceSize { width, height } => {
                write!(f, "invalid surface size {width}x{height}")
            }
        }
    }
}

impl std::error::Error for LifecycleError {}

#[derive(Clone, Debug)]
pub struct AndroidLifecycle {
    phase: Phase,
    surface: Option<SurfaceToken>,
    next_generation: u64,
    focused: bool,
    memory_trim: Option<MemoryTrimLevel>,
    thermal: ThermalStatus,
}

impl Default for AndroidLifecycle {
    fn default() -> Self {
        Self {
            phase: Phase::Init,
            surface: None,
            next_generation: 1,
            focused: false,
            memory_trim: None,
            thermal: ThermalStatus::Nominal,
        }
    }
}

impl AndroidLifecycle {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn surface(&self) -> Option<SurfaceToken> {
        self.surface
    }

    pub fn is_current(&self, token: SurfaceToken) -> bool {
        self.surface.is_some_and(|current| {
            current.generation == token.generation && current.native_window == token.native_window
        })
    }

    pub fn focused(&self) -> bool {
        self.focused
    }

    pub fn memory_trim(&self) -> Option<MemoryTrimLevel> {
        self.memory_trim
    }

    pub fn thermal(&self) -> ThermalStatus {
        self.thermal
    }

    pub fn apply(&mut self, event: LifecycleEvent) -> Result<Vec<LifecycleEffect>, LifecycleError> {
        match event {
            LifecycleEvent::Start => self.start(),
            LifecycleEvent::Resume => self.resume(),
            LifecycleEvent::Pause => self.pause(),
            LifecycleEvent::Stop => self.stop(),
            LifecycleEvent::SurfaceCreated {
                width,
                height,
                native_window,
            } => self.surface_created(width, height, native_window),
            LifecycleEvent::SurfaceChanged { width, height } => self.surface_changed(width, height),
            LifecycleEvent::SurfaceDestroyed => self.surface_destroyed(),
            LifecycleEvent::MemoryTrim(level) => Ok(self.memory_trimmed(level)),
            LifecycleEvent::Thermal(status) => Ok(self.thermal_changed(status)),
            LifecycleEvent::FocusChanged(focused) => self.focus_changed(focused),
        }
    }

    /// Applies the coarse A4 hook. The JNI path sends precise events above;
    /// this exists for `DisplayBackend::lifecycle` and tests.
    pub fn sync(&mut self, state: LifecycleState) -> Result<Vec<LifecycleEffect>, LifecycleError> {
        match state {
            LifecycleState::Resumed => {
                let mut effects = Vec::new();
                if matches!(self.phase, Phase::Init | Phase::Stopped) {
                    effects.extend(self.start()?);
                }
                if self.phase != Phase::Resumed {
                    effects.extend(self.resume()?);
                }
                Ok(effects)
            }
            LifecycleState::Paused => {
                if self.phase == Phase::Resumed {
                    self.pause()
                } else {
                    Ok(Vec::new())
                }
            }
            LifecycleState::SurfaceLost => {
                if self.surface.is_some() {
                    self.surface_destroyed()
                } else {
                    Ok(Vec::new())
                }
            }
            LifecycleState::SurfaceRestored => Ok(Vec::new()),
            LifecycleState::LowMemory => Ok(self.memory_trimmed(MemoryTrimLevel::RunningLow)),
            LifecycleState::ThermalCritical => Ok(self.thermal_changed(ThermalStatus::Critical)),
        }
    }

    fn start(&mut self) -> Result<Vec<LifecycleEffect>, LifecycleError> {
        if !matches!(self.phase, Phase::Init | Phase::Stopped) {
            return Err(LifecycleError::InvalidTransition {
                event: "start",
                phase: self.phase,
            });
        }
        self.phase = Phase::Started;
        Ok(vec![LifecycleEffect::PhaseChanged(Phase::Started)])
    }

    fn resume(&mut self) -> Result<Vec<LifecycleEffect>, LifecycleError> {
        if !matches!(self.phase, Phase::Started | Phase::Paused) {
            return Err(LifecycleError::InvalidTransition {
                event: "resume",
                phase: self.phase,
            });
        }
        self.phase = Phase::Resumed;
        let mut effects = vec![LifecycleEffect::PhaseChanged(Phase::Resumed)];
        if !self.focused {
            self.focused = true;
            effects.push(LifecycleEffect::FocusChanged(true));
        }
        Ok(effects)
    }

    fn pause(&mut self) -> Result<Vec<LifecycleEffect>, LifecycleError> {
        if self.phase != Phase::Resumed {
            return Err(LifecycleError::InvalidTransition {
                event: "pause",
                phase: self.phase,
            });
        }
        self.phase = Phase::Paused;
        let mut effects = vec![LifecycleEffect::PhaseChanged(Phase::Paused)];
        if self.focused {
            self.focused = false;
            effects.push(LifecycleEffect::FocusChanged(false));
        }
        Ok(effects)
    }

    fn stop(&mut self) -> Result<Vec<LifecycleEffect>, LifecycleError> {
        if !matches!(self.phase, Phase::Started | Phase::Paused | Phase::Resumed) {
            return Err(LifecycleError::InvalidTransition {
                event: "stop",
                phase: self.phase,
            });
        }
        let mut effects = Vec::new();
        if let Some(surface) = self.surface.take() {
            self.next_generation = self.next_generation.saturating_add(1);
            effects.push(LifecycleEffect::SurfaceLost(surface));
        }
        self.phase = Phase::Stopped;
        effects.push(LifecycleEffect::PhaseChanged(Phase::Stopped));
        if self.focused {
            self.focused = false;
            effects.push(LifecycleEffect::FocusChanged(false));
        }
        Ok(effects)
    }

    fn surface_created(
        &mut self,
        width: i32,
        height: i32,
        native_window: NativeWindowHandle,
    ) -> Result<Vec<LifecycleEffect>, LifecycleError> {
        if !self.phase.can_own_surface() {
            return Err(LifecycleError::InvalidTransition {
                event: "surface_created",
                phase: self.phase,
            });
        }
        if self.surface.is_some() {
            return Err(LifecycleError::SurfaceAlreadyExists);
        }
        if width <= 0 || height <= 0 {
            return Err(LifecycleError::InvalidSurfaceSize { width, height });
        }
        let token = SurfaceToken {
            generation: self.next_generation,
            size: Vector2i::new(width, height),
            native_window,
        };
        self.next_generation = self.next_generation.saturating_add(1);
        self.surface = Some(token);
        Ok(vec![LifecycleEffect::SurfaceCreated(token)])
    }

    fn surface_changed(
        &mut self,
        width: i32,
        height: i32,
    ) -> Result<Vec<LifecycleEffect>, LifecycleError> {
        if width <= 0 || height <= 0 {
            return Err(LifecycleError::InvalidSurfaceSize { width, height });
        }
        let previous = self.surface.ok_or(LifecycleError::NoSurface)?;
        if previous.size == Vector2i::new(width, height) {
            return Ok(Vec::new());
        }
        let current = SurfaceToken {
            size: Vector2i::new(width, height),
            ..previous
        };
        self.surface = Some(current);
        Ok(vec![LifecycleEffect::SurfaceChanged { previous, current }])
    }

    fn surface_destroyed(&mut self) -> Result<Vec<LifecycleEffect>, LifecycleError> {
        let Some(surface) = self.surface.take() else {
            // `Stop` already dropped the surface. Android can still deliver
            // `surfaceDestroyed` afterwards, which is redundant, not invalid.
            return if self.phase == Phase::Stopped {
                Ok(Vec::new())
            } else {
                Err(LifecycleError::NoSurface)
            };
        };
        self.next_generation = self.next_generation.saturating_add(1);
        Ok(vec![LifecycleEffect::SurfaceLost(surface)])
    }

    fn memory_trimmed(&mut self, level: MemoryTrimLevel) -> Vec<LifecycleEffect> {
        self.memory_trim = Some(level);
        vec![LifecycleEffect::MemoryTrim(level)]
    }

    fn thermal_changed(&mut self, status: ThermalStatus) -> Vec<LifecycleEffect> {
        if self.thermal == status {
            return Vec::new();
        }
        self.thermal = status;
        vec![LifecycleEffect::ThermalChanged(status)]
    }

    fn focus_changed(&mut self, focused: bool) -> Result<Vec<LifecycleEffect>, LifecycleError> {
        if self.focused == focused {
            return Ok(Vec::new());
        }
        self.focused = focused;
        Ok(vec![LifecycleEffect::FocusChanged(focused)])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resumed_with_surface() -> AndroidLifecycle {
        let mut lifecycle = AndroidLifecycle::new();
        lifecycle.apply(LifecycleEvent::Start).unwrap();
        lifecycle.apply(LifecycleEvent::Resume).unwrap();
        lifecycle
            .apply(LifecycleEvent::SurfaceCreated {
                width: 1080,
                height: 2400,
                native_window: NativeWindowHandle::new(0x1000),
            })
            .unwrap();
        lifecycle
    }

    #[test]
    fn start_resume_pause_resume_is_rapid_and_reversible() {
        let mut lifecycle = resumed_with_surface();
        assert_eq!(lifecycle.phase(), Phase::Resumed);

        for _ in 0..50 {
            lifecycle.apply(LifecycleEvent::Pause).unwrap();
            assert_eq!(lifecycle.phase(), Phase::Paused);
            assert!(!lifecycle.focused());
            assert!(lifecycle.surface().is_some());

            lifecycle.apply(LifecycleEvent::Resume).unwrap();
            assert_eq!(lifecycle.phase(), Phase::Resumed);
            assert!(lifecycle.focused());
        }
        assert!(lifecycle.surface().is_some());
    }

    #[test]
    fn surface_destroy_and_recreate_invalidates_the_old_token() {
        let mut lifecycle = resumed_with_surface();
        let old = lifecycle.surface().unwrap();

        lifecycle.apply(LifecycleEvent::SurfaceDestroyed).unwrap();
        assert!(lifecycle.surface().is_none());
        assert!(!lifecycle.is_current(old));

        lifecycle
            .apply(LifecycleEvent::SurfaceCreated {
                width: 720,
                height: 1600,
                native_window: NativeWindowHandle::new(0x2000),
            })
            .unwrap();
        let new = lifecycle.surface().unwrap();
        assert_ne!(old.generation, new.generation);
        assert!(!lifecycle.is_current(old));
        assert!(lifecycle.is_current(new));

        lifecycle
            .apply(LifecycleEvent::SurfaceChanged {
                width: 740,
                height: 1600,
            })
            .unwrap();
        assert_eq!(lifecycle.surface().unwrap().size, Vector2i::new(740, 1600));
        assert!(lifecycle.is_current(new));
    }

    #[test]
    fn stop_drops_the_surface_so_gpu_handles_cannot_outlive_it() {
        let mut lifecycle = resumed_with_surface();
        let token = lifecycle.surface().unwrap();
        let effects = lifecycle.apply(LifecycleEvent::Stop).unwrap();

        assert_eq!(lifecycle.phase(), Phase::Stopped);
        assert!(lifecycle.surface().is_none());
        assert!(!lifecycle.is_current(token));
        assert!(effects.contains(&LifecycleEffect::SurfaceLost(token)));
        assert!(effects.contains(&LifecycleEffect::FocusChanged(false)));
    }

    #[test]
    fn surface_destroyed_after_stop_is_a_redundant_notification() {
        let mut lifecycle = resumed_with_surface();
        lifecycle.apply(LifecycleEvent::Stop).unwrap();
        assert_eq!(
            lifecycle.apply(LifecycleEvent::SurfaceDestroyed),
            Ok(vec![])
        );
    }

    #[test]
    fn out_of_order_events_are_rejected() {
        let mut lifecycle = AndroidLifecycle::new();
        assert!(matches!(
            lifecycle.apply(LifecycleEvent::Resume),
            Err(LifecycleError::InvalidTransition { .. })
        ));
        assert!(matches!(
            lifecycle.apply(LifecycleEvent::SurfaceCreated {
                width: 10,
                height: 10,
                native_window: NativeWindowHandle::NONE,
            }),
            Err(LifecycleError::InvalidTransition { .. })
        ));

        lifecycle.apply(LifecycleEvent::Start).unwrap();
        assert!(matches!(
            lifecycle.apply(LifecycleEvent::Start),
            Err(LifecycleError::InvalidTransition { .. })
        ));
        assert!(matches!(
            lifecycle.apply(LifecycleEvent::Pause),
            Err(LifecycleError::InvalidTransition { .. })
        ));
        assert!(matches!(
            lifecycle.apply(LifecycleEvent::SurfaceDestroyed),
            Err(LifecycleError::NoSurface)
        ));
    }

    #[test]
    fn duplicate_or_zero_sized_surfaces_are_rejected() {
        let mut lifecycle = AndroidLifecycle::new();
        lifecycle.apply(LifecycleEvent::Start).unwrap();
        lifecycle.apply(LifecycleEvent::Resume).unwrap();
        lifecycle
            .apply(LifecycleEvent::SurfaceCreated {
                width: 100,
                height: 100,
                native_window: NativeWindowHandle::new(1),
            })
            .unwrap();
        assert_eq!(
            lifecycle.apply(LifecycleEvent::SurfaceCreated {
                width: 100,
                height: 100,
                native_window: NativeWindowHandle::new(2),
            }),
            Err(LifecycleError::SurfaceAlreadyExists)
        );
        assert_eq!(
            lifecycle.apply(LifecycleEvent::SurfaceChanged {
                width: 0,
                height: 100,
            }),
            Err(LifecycleError::InvalidSurfaceSize {
                width: 0,
                height: 100,
            })
        );
    }

    #[test]
    fn memory_trim_levels_map_to_android_and_escalate() {
        let mut lifecycle = AndroidLifecycle::new();
        for level in [5, 10, 15, 40, 60, 80] {
            let trim = MemoryTrimLevel::from_android_level(level).unwrap();
            lifecycle.apply(LifecycleEvent::MemoryTrim(trim)).unwrap();
            assert_eq!(lifecycle.memory_trim(), Some(trim));
            assert_eq!(trim.as_android_level(), level);
        }
        assert_eq!(MemoryTrimLevel::from_android_level(20), None);
        assert!(MemoryTrimLevel::RunningModerate < MemoryTrimLevel::Complete);
    }

    #[test]
    fn coarse_lifecycle_hook_synthesizes_start_and_resume() {
        let mut lifecycle = AndroidLifecycle::new();
        lifecycle.sync(LifecycleState::Resumed).unwrap();
        assert_eq!(lifecycle.phase(), Phase::Resumed);
        lifecycle.sync(LifecycleState::Paused).unwrap();
        assert_eq!(lifecycle.phase(), Phase::Paused);
        lifecycle.sync(LifecycleState::SurfaceLost).unwrap();
        lifecycle.sync(LifecycleState::ThermalCritical).unwrap();
        assert_eq!(lifecycle.thermal(), ThermalStatus::Critical);
    }
}
