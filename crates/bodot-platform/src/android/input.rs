//! Low-latency touch, gesture, gamepad and haptic input for Android.
//!
//! Upstream reference: `platform/android/android_input_handler.cpp`
//! (`process_touch_event`, `_parse_all_touch`, `process_joy_event`) and
//! `platform/android/java/lib/src/main/java/org/godotengine/godot/GodotInputHandler.java`.
//!
//! Android supplies a snapshot of every active pointer for each `MotionEvent`.
//! The tracker preserves Android's stable pointer IDs and turns that snapshot
//! into typed down/move/up/cancel samples; the recognizer then works from the
//! complete frame, so a two-finger move never produces a half-updated centroid.

use std::collections::{BTreeMap, VecDeque};
use std::f32::consts::{PI, TAU};
use std::fmt;

use bodot_core::math::Vector2;
use bodot_servers::display::{GestureEvent, MobileInputEvent, TouchEvent, TouchPhase, TouchPoint};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerTool {
    Finger,
    Stylus,
    Eraser,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointerSample {
    pub id: u64,
    pub position: Vector2,
    pub pressure: f32,
    pub tilt: Vector2,
    pub orientation: f32,
    pub tool: PointerTool,
}

impl PointerSample {
    pub fn finger(id: u64, position: Vector2) -> Self {
        Self {
            id,
            position,
            pressure: 0.0,
            tilt: Vector2::ZERO,
            orientation: 0.0,
            tool: PointerTool::Finger,
        }
    }

    pub fn stylus(
        id: u64,
        position: Vector2,
        pressure: f32,
        tilt: Vector2,
        orientation: f32,
    ) -> Self {
        Self {
            id,
            position,
            pressure,
            tilt,
            orientation,
            tool: PointerTool::Stylus,
        }
    }

    pub fn to_touch(self, phase: TouchPhase) -> TouchEvent {
        TouchEvent {
            phase,
            point: TouchPoint {
                id: self.id,
                position: self.position,
                pressure: self.pressure,
                tilt: self.tilt,
                orientation: self.orientation,
                stylus: self.tool == PointerTool::Stylus,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MotionAction {
    Down,
    PointerDown,
    Move,
    PointerUp,
    Up,
    Cancel,
}

/// One Android `MotionEvent` translated to platform-neutral samples.
#[derive(Clone, Debug, PartialEq)]
pub struct MotionFrame {
    pub action: MotionAction,
    pub changed_pointer: Option<u64>,
    pub pointers: Vec<PointerSample>,
    pub time_millis: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InputError {
    EmptyFrame,
    DuplicatePointer { id: u64 },
    MissingChangedPointer,
    UnknownPointer { id: u64 },
    PointerAlreadyActive { id: u64 },
}

impl fmt::Display for InputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyFrame => write!(f, "touch frame has no pointers"),
            Self::DuplicatePointer { id } => write!(f, "touch frame repeats pointer {id}"),
            Self::MissingChangedPointer => write!(f, "pointer action has no changed pointer"),
            Self::UnknownPointer { id } => write!(f, "pointer {id} is not active"),
            Self::PointerAlreadyActive { id } => write!(f, "pointer {id} is already active"),
        }
    }
}

impl std::error::Error for InputError {}

#[derive(Clone, Debug, Default)]
pub struct TouchTracker {
    active: BTreeMap<u64, PointerSample>,
}

impl TouchTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.active.len()
    }

    pub fn is_empty(&self) -> bool {
        self.active.is_empty()
    }

    pub fn active_points(&self) -> Vec<PointerSample> {
        self.active.values().copied().collect()
    }

    pub fn point(&self, id: u64) -> Option<PointerSample> {
        self.active.get(&id).copied()
    }

    pub fn apply(&mut self, frame: &MotionFrame) -> Result<Vec<TouchEvent>, InputError> {
        if frame.pointers.is_empty() {
            return Err(InputError::EmptyFrame);
        }
        validate_unique(&frame.pointers)?;
        match frame.action {
            MotionAction::Down => self.down(frame),
            MotionAction::PointerDown => self.pointer_down(frame),
            MotionAction::Move => self.move_pointers(frame),
            MotionAction::PointerUp => self.pointer_up(frame),
            MotionAction::Up => self.up(),
            MotionAction::Cancel => Ok(self.cancel_all()),
        }
    }

    /// Cancels every active pointer, e.g. when the activity pauses. No `Up`
    /// events are emitted: callers must not treat an interrupted gesture as a
    /// completed tap.
    pub fn cancel_all(&mut self) -> Vec<TouchEvent> {
        let events = self
            .active
            .values()
            .map(|pointer| pointer.to_touch(TouchPhase::Cancel))
            .collect();
        self.active.clear();
        events
    }

    fn down(&mut self, frame: &MotionFrame) -> Result<Vec<TouchEvent>, InputError> {
        let mut events = self.cancel_all();
        for pointer in &frame.pointers {
            self.active.insert(pointer.id, *pointer);
            events.push(pointer.to_touch(TouchPhase::Down));
        }
        Ok(events)
    }

    fn pointer_down(&mut self, frame: &MotionFrame) -> Result<Vec<TouchEvent>, InputError> {
        let id = frame
            .changed_pointer
            .ok_or(InputError::MissingChangedPointer)?;
        if self.active.contains_key(&id) {
            return Err(InputError::PointerAlreadyActive { id });
        }
        let pointer = frame
            .pointers
            .iter()
            .find(|pointer| pointer.id == id)
            .ok_or(InputError::UnknownPointer { id })?;
        self.active.insert(id, *pointer);
        Ok(vec![pointer.to_touch(TouchPhase::Down)])
    }

    fn move_pointers(&mut self, frame: &MotionFrame) -> Result<Vec<TouchEvent>, InputError> {
        let mut events = Vec::new();
        for pointer in &frame.pointers {
            let active = self
                .active
                .get_mut(&pointer.id)
                .ok_or(InputError::UnknownPointer { id: pointer.id })?;
            if active.position != pointer.position
                || active.pressure != pointer.pressure
                || active.tilt != pointer.tilt
                || active.orientation != pointer.orientation
                || active.tool != pointer.tool
            {
                *active = *pointer;
                events.push(pointer.to_touch(TouchPhase::Move));
            }
        }
        Ok(events)
    }

    fn pointer_up(&mut self, frame: &MotionFrame) -> Result<Vec<TouchEvent>, InputError> {
        let id = frame
            .changed_pointer
            .ok_or(InputError::MissingChangedPointer)?;
        let mut pointer = self
            .active
            .remove(&id)
            .ok_or(InputError::UnknownPointer { id })?;
        if let Some(latest) = frame.pointers.iter().find(|pointer| pointer.id == id) {
            pointer = *latest;
        }
        Ok(vec![pointer.to_touch(TouchPhase::Up)])
    }

    fn up(&mut self) -> Result<Vec<TouchEvent>, InputError> {
        let mut events: Vec<_> = self
            .active
            .values()
            .map(|pointer| pointer.to_touch(TouchPhase::Up))
            .collect();
        self.active.clear();
        events.reverse();
        Ok(events)
    }
}

fn validate_unique(pointers: &[PointerSample]) -> Result<(), InputError> {
    let mut ids = Vec::with_capacity(pointers.len());
    for pointer in pointers {
        if ids.contains(&pointer.id) {
            return Err(InputError::DuplicatePointer { id: pointer.id });
        }
        ids.push(pointer.id);
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GestureConfig {
    pub tap_max_duration_ms: u64,
    pub tap_slop: f32,
    pub double_tap_window_ms: u64,
    pub double_tap_slop: f32,
    pub long_press_delay_ms: u64,
    pub long_press_slop: f32,
}

impl Default for GestureConfig {
    fn default() -> Self {
        Self {
            tap_max_duration_ms: 180,
            tap_slop: 12.0,
            double_tap_window_ms: 280,
            double_tap_slop: 36.0,
            long_press_delay_ms: 500,
            long_press_slop: 8.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct GesturePointer {
    down_time: u64,
    start: Vector2,
    last: Vector2,
    moved: bool,
    long_press: bool,
}

#[derive(Clone, Copy, Debug)]
struct PendingTap {
    position: Vector2,
    up_time: u64,
}

#[derive(Clone, Debug)]
pub struct GestureRecognizer {
    config: GestureConfig,
    active: BTreeMap<u64, GesturePointer>,
    pending_tap: Option<PendingTap>,
    last_centroid: Option<Vector2>,
    last_distance: Option<f32>,
    last_angle: Option<f32>,
    multi_touch: bool,
}

impl Default for GestureRecognizer {
    fn default() -> Self {
        Self::new(GestureConfig::default())
    }
}

impl GestureRecognizer {
    pub fn new(config: GestureConfig) -> Self {
        Self {
            config,
            active: BTreeMap::new(),
            pending_tap: None,
            last_centroid: None,
            last_distance: None,
            last_angle: None,
            multi_touch: false,
        }
    }

    pub fn config(&self) -> &GestureConfig {
        &self.config
    }

    /// Processes the complete touch batch for one `MotionEvent`. Tap events are
    /// delayed until the double-tap window expires; call [`Self::advance`] with
    /// the current monotonic time.
    pub fn process(&mut self, touches: &[TouchEvent], now_millis: u64) -> Vec<GestureEvent> {
        if touches
            .iter()
            .any(|event| event.phase == TouchPhase::Cancel)
        {
            self.reset();
            return Vec::new();
        }

        let mut gestures = Vec::new();
        for event in touches {
            match event.phase {
                TouchPhase::Down => self.on_down(event.point, now_millis),
                TouchPhase::Move => self.on_move(event.point),
                TouchPhase::Up => self.on_up(event.point, now_millis, &mut gestures),
                TouchPhase::Cancel => {}
            }
        }

        self.emit_long_press(now_millis, &mut gestures);
        self.emit_transform_gestures(&mut gestures);
        gestures
    }

    pub fn advance(&mut self, now_millis: u64) -> Vec<GestureEvent> {
        let mut gestures = Vec::new();
        if let Some(pending) = self.pending_tap {
            if now_millis.saturating_sub(pending.up_time) >= self.config.double_tap_window_ms {
                self.pending_tap = None;
                gestures.push(GestureEvent::Tap {
                    position: pending.position,
                });
            }
        }
        self.emit_long_press(now_millis, &mut gestures);
        gestures
    }

    pub fn cancel(&mut self) {
        self.reset();
    }

    pub fn active_count(&self) -> usize {
        self.active.len()
    }

    fn on_down(&mut self, point: TouchPoint, now_millis: u64) {
        let first = self.active.is_empty();
        if first {
            self.multi_touch = false;
            self.last_centroid = None;
            self.last_distance = None;
            self.last_angle = None;
        } else {
            self.multi_touch = true;
        }
        self.active.insert(
            point.id,
            GesturePointer {
                down_time: now_millis,
                start: point.position,
                last: point.position,
                moved: false,
                long_press: false,
            },
        );
    }

    fn on_move(&mut self, point: TouchPoint) {
        let Some(pointer) = self.active.get_mut(&point.id) else {
            return;
        };
        pointer.last = point.position;
        if pointer.start.distance_to(point.position) > self.config.tap_slop {
            pointer.moved = true;
        }
        if pointer.start.distance_to(point.position) > self.config.long_press_slop {
            pointer.moved = true;
        }
        if self.active.len() > 1 {
            self.multi_touch = true;
        }
    }

    fn on_up(&mut self, point: TouchPoint, now_millis: u64, gestures: &mut Vec<GestureEvent>) {
        let Some(pointer) = self.active.remove(&point.id) else {
            return;
        };
        let single = self.active.is_empty() && !self.multi_touch;
        let within_tap =
            now_millis.saturating_sub(pointer.down_time) <= self.config.tap_max_duration_ms;
        let within_slop = pointer.start.distance_to(point.position) <= self.config.tap_slop;
        let is_tap = single && !pointer.moved && !pointer.long_press && within_tap && within_slop;

        if is_tap {
            if let Some(pending) = self.pending_tap {
                let close =
                    pending.position.distance_to(point.position) <= self.config.double_tap_slop;
                let within_window =
                    now_millis.saturating_sub(pending.up_time) <= self.config.double_tap_window_ms;
                if close && within_window {
                    self.pending_tap = None;
                    gestures.push(GestureEvent::DoubleTap {
                        position: point.position,
                    });
                } else {
                    gestures.push(GestureEvent::Tap {
                        position: pending.position,
                    });
                    self.pending_tap = Some(PendingTap {
                        position: point.position,
                        up_time: now_millis,
                    });
                }
            } else {
                self.pending_tap = Some(PendingTap {
                    position: point.position,
                    up_time: now_millis,
                });
            }
        }

        if self.active.is_empty() {
            self.multi_touch = false;
            self.last_centroid = None;
            self.last_distance = None;
            self.last_angle = None;
        } else {
            self.last_centroid = None;
            self.last_distance = None;
            self.last_angle = None;
        }
    }

    fn emit_long_press(&mut self, now_millis: u64, gestures: &mut Vec<GestureEvent>) {
        if self.active.len() != 1 || self.multi_touch {
            return;
        }
        let Some(pointer) = self.active.values_mut().next() else {
            return;
        };
        if pointer.long_press || pointer.moved {
            return;
        }
        if now_millis.saturating_sub(pointer.down_time) >= self.config.long_press_delay_ms {
            pointer.long_press = true;
            gestures.push(GestureEvent::LongPress {
                position: pointer.last,
            });
        }
    }

    fn emit_transform_gestures(&mut self, gestures: &mut Vec<GestureEvent>) {
        let points: Vec<_> = self.active.values().map(|pointer| pointer.last).collect();
        match points.len() {
            0 => {
                self.last_centroid = None;
                self.last_distance = None;
                self.last_angle = None;
            }
            1 if self
                .active
                .values()
                .next()
                .is_some_and(|pointer| pointer.moved) =>
            {
                let position = points[0];
                if let Some(previous) = self.last_centroid {
                    let delta = position - previous;
                    if delta.length_squared() > 0.0001 {
                        gestures.push(GestureEvent::Pan { position, delta });
                    }
                }
                self.last_centroid = Some(position);
                self.last_distance = None;
                self.last_angle = None;
            }
            1 => {
                self.last_centroid = Some(points[0]);
                self.last_distance = None;
                self.last_angle = None;
            }
            _ => {
                let p0 = points[0];
                let p1 = points[1];
                let centroid = (p0 + p1) * 0.5;
                let distance = p0.distance_to(p1);
                let angle = (p1 - p0).angle();
                if let (Some(previous_centroid), Some(previous_distance), Some(previous_angle)) =
                    (self.last_centroid, self.last_distance, self.last_angle)
                {
                    let delta = centroid - previous_centroid;
                    if delta.length_squared() > 0.0001 {
                        gestures.push(GestureEvent::Pan {
                            position: centroid,
                            delta,
                        });
                    }
                    if previous_distance > 0.0 {
                        let scale = distance / previous_distance;
                        if (scale - 1.0).abs() > 0.001 {
                            gestures.push(GestureEvent::Pinch {
                                center: centroid,
                                scale,
                            });
                        }
                    }
                    let radians = wrap_angle(angle - previous_angle);
                    if radians.abs() > 0.001 {
                        gestures.push(GestureEvent::Rotate {
                            center: centroid,
                            radians,
                        });
                    }
                }
                self.last_centroid = Some(centroid);
                self.last_distance = Some(distance);
                self.last_angle = Some(angle);
            }
        }
    }

    fn reset(&mut self) {
        self.active.clear();
        self.pending_tap = None;
        self.last_centroid = None;
        self.last_distance = None;
        self.last_angle = None;
        self.multi_touch = false;
    }
}

fn wrap_angle(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}

#[derive(Clone, Debug, Default)]
pub struct TouchInput {
    tracker: TouchTracker,
    gestures: GestureRecognizer,
}

impl TouchInput {
    pub fn new(config: GestureConfig) -> Self {
        Self {
            tracker: TouchTracker::new(),
            gestures: GestureRecognizer::new(config),
        }
    }

    pub fn tracker(&self) -> &TouchTracker {
        &self.tracker
    }

    pub fn gestures(&self) -> &GestureRecognizer {
        &self.gestures
    }

    pub fn process(&mut self, frame: &MotionFrame) -> Result<Vec<MobileInputEvent>, InputError> {
        let touches = self.tracker.apply(frame)?;
        let gestures = self.gestures.process(&touches, frame.time_millis);
        let mut events = Vec::with_capacity(touches.len() + gestures.len());
        events.extend(touches.into_iter().map(MobileInputEvent::Touch));
        events.extend(gestures.into_iter().map(MobileInputEvent::Gesture));
        Ok(events)
    }

    pub fn advance(&mut self, now_millis: u64) -> Vec<MobileInputEvent> {
        self.gestures
            .advance(now_millis)
            .into_iter()
            .map(MobileInputEvent::Gesture)
            .collect()
    }

    pub fn cancel(&mut self) -> Vec<MobileInputEvent> {
        let mut events: Vec<_> = self
            .tracker
            .cancel_all()
            .into_iter()
            .map(MobileInputEvent::Touch)
            .collect();
        self.gestures.cancel();
        events.shrink_to_fit();
        events
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GamepadState {
    pub connected: bool,
    pub buttons: u64,
    pub left_stick: Vector2,
    pub right_stick: Vector2,
    pub left_trigger: f32,
    pub right_trigger: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GamepadFilter {
    pub deadzone: f32,
    pub trigger_deadzone: f32,
}

impl Default for GamepadFilter {
    fn default() -> Self {
        Self {
            deadzone: 0.2,
            trigger_deadzone: 0.05,
        }
    }
}

impl GamepadFilter {
    pub fn new(deadzone: f32) -> Self {
        Self {
            deadzone: deadzone.clamp(0.0, 0.95),
            ..Self::default()
        }
    }

    pub fn apply(&self, raw: GamepadState) -> GamepadState {
        if !raw.connected {
            return GamepadState::default();
        }
        GamepadState {
            connected: true,
            buttons: raw.buttons,
            left_stick: normalize_stick(raw.left_stick, self.deadzone),
            right_stick: normalize_stick(raw.right_stick, self.deadzone),
            left_trigger: normalize_trigger(raw.left_trigger, self.trigger_deadzone),
            right_trigger: normalize_trigger(raw.right_trigger, self.trigger_deadzone),
        }
    }
}

/// Radial deadzone with rescaling, so a stick held just outside the deadzone
/// starts at zero instead of jumping to the deadzone value.
pub fn normalize_stick(value: Vector2, deadzone: f32) -> Vector2 {
    let deadzone = deadzone.clamp(0.0, 0.95);
    let length = value.length();
    if length <= deadzone || length == 0.0 {
        return Vector2::ZERO;
    }
    let scale = ((length - deadzone) / (1.0 - deadzone)).min(1.0);
    value.normalized() * scale
}

pub fn normalize_trigger(value: f32, deadzone: f32) -> f32 {
    let deadzone = deadzone.clamp(0.0, 0.95);
    if value <= deadzone {
        0.0
    } else {
        ((value - deadzone) / (1.0 - deadzone)).clamp(0.0, 1.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HapticKind {
    Tick,
    Click,
    LongPress,
    Reject,
    Confirm,
    Custom,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HapticRequest {
    pub kind: HapticKind,
    pub duration_ms: u32,
    pub amplitude: f32,
}

impl HapticRequest {
    pub fn new(kind: HapticKind, duration_ms: u32, amplitude: f32) -> Self {
        Self {
            kind,
            duration_ms,
            amplitude: amplitude.clamp(0.0, 1.0),
        }
    }

    pub fn tick() -> Self {
        Self::new(HapticKind::Tick, 8, 25.0 / 255.0)
    }

    pub fn long_press() -> Self {
        Self::new(HapticKind::LongPress, 24, 0.55)
    }
}

/// Bounded queue. When a game spams feedback on a slow frame the oldest request
/// is dropped rather than growing without limit or delaying current input.
#[derive(Clone, Debug)]
pub struct Haptics {
    pending: VecDeque<HapticRequest>,
    max_pending: usize,
    dropped: u64,
}

impl Default for Haptics {
    fn default() -> Self {
        Self::new(16)
    }
}

impl Haptics {
    pub fn new(max_pending: usize) -> Self {
        Self {
            pending: VecDeque::new(),
            max_pending: max_pending.max(1),
            dropped: 0,
        }
    }

    pub fn enqueue(&mut self, request: HapticRequest) {
        if self.pending.len() >= self.max_pending {
            self.pending.pop_front();
            self.dropped = self.dropped.saturating_add(1);
        }
        self.pending.push_back(request);
    }

    pub fn drain(&mut self) -> Vec<HapticRequest> {
        self.pending.drain(..).collect()
    }

    pub fn pending(&self) -> usize {
        self.pending.len()
    }

    pub fn dropped(&self) -> u64 {
        self.dropped
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn down(ids: &[(u64, f32, f32)], time: u64) -> MotionFrame {
        MotionFrame {
            action: MotionAction::Down,
            changed_pointer: ids.first().map(|(id, _, _)| *id),
            pointers: ids
                .iter()
                .map(|(id, x, y)| PointerSample::finger(*id, Vector2::new(*x, *y)))
                .collect(),
            time_millis: time,
        }
    }

    fn action(action: MotionAction, id: u64, x: f32, y: f32, time: u64) -> MotionFrame {
        MotionFrame {
            action,
            changed_pointer: Some(id),
            pointers: vec![PointerSample::finger(id, Vector2::new(x, y))],
            time_millis: time,
        }
    }

    fn two_pointer_move(p0: (f32, f32), p1: (f32, f32), time: u64) -> MotionFrame {
        MotionFrame {
            action: MotionAction::Move,
            changed_pointer: None,
            pointers: vec![
                PointerSample::finger(0, Vector2::new(p0.0, p0.1)),
                PointerSample::finger(1, Vector2::new(p1.0, p1.1)),
            ],
            time_millis: time,
        }
    }

    #[test]
    fn simultaneous_pointers_keep_stable_ids_through_move_and_up() {
        let mut tracker = TouchTracker::new();
        let events = tracker
            .apply(&down(&[(0, 10.0, 20.0), (1, 30.0, 40.0)], 1))
            .unwrap();
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].phase, TouchPhase::Down);
        assert_eq!(events[0].point.id, 0);
        assert_eq!(events[1].point.id, 1);

        let moved = tracker
            .apply(&two_pointer_move((11.0, 20.0), (33.0, 44.0), 2))
            .unwrap();
        assert_eq!(moved.len(), 2);
        assert_eq!(moved[0].point.id, 0);
        assert_eq!(moved[1].point.id, 1);
        assert_eq!(tracker.len(), 2);

        let up = tracker
            .apply(&MotionFrame {
                action: MotionAction::Up,
                changed_pointer: None,
                pointers: vec![
                    PointerSample::finger(0, Vector2::new(11.0, 20.0)),
                    PointerSample::finger(1, Vector2::new(33.0, 44.0)),
                ],
                time_millis: 3,
            })
            .unwrap();
        assert_eq!(up.len(), 2);
        assert!(up.iter().all(|event| event.phase == TouchPhase::Up));
        assert!(tracker.is_empty());
    }

    #[test]
    fn pointer_cancel_mid_gesture_clears_everything() {
        let mut input = TouchInput::default();
        input.process(&down(&[(1, 0.0, 0.0)], 0)).unwrap();
        input
            .process(&action(MotionAction::Move, 1, 40.0, 0.0, 20))
            .unwrap();
        input
            .process(&down(&[(1, 40.0, 0.0), (2, 80.0, 0.0)], 30))
            .unwrap();
        let cancelled = input
            .process(&MotionFrame {
                action: MotionAction::Cancel,
                changed_pointer: None,
                pointers: vec![
                    PointerSample::finger(1, Vector2::new(40.0, 0.0)),
                    PointerSample::finger(2, Vector2::new(80.0, 0.0)),
                ],
                time_millis: 40,
            })
            .unwrap();
        assert_eq!(cancelled.len(), 2);
        assert!(cancelled.iter().all(
            |event| matches!(event, MobileInputEvent::Touch(t) if t.phase == TouchPhase::Cancel)
        ));
        assert!(input.advance(1000).is_empty());
        assert!(input.tracker().is_empty());
    }

    #[test]
    fn tap_is_delayed_until_the_double_tap_window_closes() {
        let mut input = TouchInput::default();
        input.process(&down(&[(1, 10.0, 10.0)], 0)).unwrap();
        input
            .process(&action(MotionAction::Up, 1, 10.0, 10.0, 50))
            .unwrap();
        assert!(input.advance(329).is_empty());
        assert_eq!(
            input.advance(330),
            vec![MobileInputEvent::Gesture(GestureEvent::Tap {
                position: Vector2::new(10.0, 10.0)
            })]
        );
    }

    #[test]
    fn double_tap_suppresses_the_pending_single_tap() {
        let mut input = TouchInput::default();
        input.process(&down(&[(1, 10.0, 10.0)], 0)).unwrap();
        input
            .process(&action(MotionAction::Up, 1, 10.0, 10.0, 50))
            .unwrap();
        input.process(&down(&[(1, 12.0, 11.0)], 150)).unwrap();
        let events = input
            .process(&action(MotionAction::Up, 1, 12.0, 11.0, 200))
            .unwrap();
        assert!(events.iter().any(|event| matches!(
            event,
            MobileInputEvent::Gesture(GestureEvent::DoubleTap { .. })
        )));
        assert!(input.advance(1000).is_empty());
    }

    #[test]
    fn long_press_fires_on_time_and_prevents_tap() {
        let mut input = TouchInput::default();
        input.process(&down(&[(1, 10.0, 10.0)], 0)).unwrap();
        assert!(input.advance(499).is_empty());
        assert_eq!(
            input.advance(500),
            vec![MobileInputEvent::Gesture(GestureEvent::LongPress {
                position: Vector2::new(10.0, 10.0)
            })]
        );
        input
            .process(&action(MotionAction::Up, 1, 10.0, 10.0, 520))
            .unwrap();
        assert!(input.advance(2000).is_empty());
    }

    #[test]
    fn one_finger_drag_emits_pan_and_not_tap() {
        let mut input = TouchInput::default();
        input.process(&down(&[(1, 0.0, 0.0)], 0)).unwrap();
        input
            .process(&action(MotionAction::Move, 1, 10.0, 0.0, 10))
            .unwrap();
        let events = input
            .process(&action(MotionAction::Move, 1, 30.0, 0.0, 20))
            .unwrap();
        let pan = events.iter().find_map(|event| match event {
            MobileInputEvent::Gesture(GestureEvent::Pan { delta, .. }) => Some(*delta),
            _ => None,
        });
        assert_eq!(pan, Some(Vector2::new(20.0, 0.0)));
        input
            .process(&action(MotionAction::Up, 1, 30.0, 0.0, 40))
            .unwrap();
        assert!(input.advance(1000).is_empty());
    }

    #[test]
    fn pinch_pan_and_rotate_use_the_complete_two_pointer_frame() {
        let mut input = TouchInput::default();
        input
            .process(&down(&[(0, 100.0, 100.0), (1, 200.0, 100.0)], 0))
            .unwrap();
        let moved = input
            .process(&two_pointer_move((90.0, 100.0), (230.0, 100.0), 10))
            .unwrap();
        let gestures: Vec<_> = moved
            .iter()
            .filter_map(|event| match event {
                MobileInputEvent::Gesture(gesture) => Some(*gesture),
                _ => None,
            })
            .collect();
        assert!(gestures.iter().any(|gesture| matches!(
            gesture,
            GestureEvent::Pan { delta, .. } if *delta == Vector2::new(10.0, 0.0)
        )));
        assert!(gestures.iter().any(|gesture| matches!(
            gesture,
            GestureEvent::Pinch { scale, .. } if (*scale - 1.4).abs() < 0.0001
        )));

        let rotated = input
            .process(&two_pointer_move((150.0, 50.0), (150.0, 150.0), 20))
            .unwrap();
        let rotate = rotated.iter().find_map(|event| match event {
            MobileInputEvent::Gesture(GestureEvent::Rotate { radians, .. }) => Some(*radians),
            _ => None,
        });
        assert!((rotate.unwrap() - std::f32::consts::FRAC_PI_2).abs() < 0.0001);
    }

    #[test]
    fn stylus_pressure_tilt_and_orientation_survive_the_tracker() {
        let mut input = TouchInput::default();
        let press = PointerSample::stylus(
            9,
            Vector2::new(4.0, 5.0),
            0.73,
            Vector2::new(-0.2, 0.4),
            1.25,
        );
        let moved = PointerSample::stylus(
            9,
            Vector2::new(8.0, 9.0),
            0.81,
            Vector2::new(-0.25, 0.5),
            1.30,
        );
        input
            .process(&MotionFrame {
                action: MotionAction::Down,
                changed_pointer: Some(9),
                pointers: vec![press],
                time_millis: 0,
            })
            .unwrap();
        let events = input
            .process(&MotionFrame {
                action: MotionAction::Move,
                changed_pointer: None,
                pointers: vec![moved],
                time_millis: 10,
            })
            .unwrap();
        let touch = events
            .iter()
            .find_map(|event| match event {
                MobileInputEvent::Touch(touch) if touch.phase == TouchPhase::Move => Some(*touch),
                _ => None,
            })
            .unwrap();
        assert!(touch.point.stylus);
        assert_eq!(touch.point.pressure, 0.81);
        assert_eq!(touch.point.tilt, Vector2::new(-0.25, 0.5));
        assert_eq!(touch.point.orientation, 1.30);
    }

    #[test]
    fn duplicate_and_unknown_pointers_are_rejected() {
        let mut tracker = TouchTracker::new();
        let duplicate = MotionFrame {
            action: MotionAction::Down,
            changed_pointer: Some(1),
            pointers: vec![
                PointerSample::finger(1, Vector2::ZERO),
                PointerSample::finger(1, Vector2::ZERO),
            ],
            time_millis: 0,
        };
        assert_eq!(
            tracker.apply(&duplicate),
            Err(InputError::DuplicatePointer { id: 1 })
        );
        assert_eq!(
            tracker.apply(&action(MotionAction::PointerUp, 4, 0.0, 0.0, 1)),
            Err(InputError::UnknownPointer { id: 4 })
        );
    }

    #[test]
    fn gamepad_radial_deadzone_rescales_and_triggers_are_independent() {
        assert_eq!(normalize_stick(Vector2::new(0.1, 0.1), 0.2), Vector2::ZERO);
        let stick = normalize_stick(Vector2::new(0.4, 0.0), 0.2);
        assert!((stick.x - 0.25).abs() < 0.0001);
        assert_eq!(stick.y, 0.0);

        let filter = GamepadFilter::default();
        let filtered = filter.apply(GamepadState {
            connected: true,
            buttons: 1 << 3,
            left_stick: Vector2::new(0.6, 0.8),
            right_stick: Vector2::new(0.0, 0.0),
            left_trigger: 0.5,
            right_trigger: 0.02,
        });
        assert!((filtered.left_stick.length() - 1.0).abs() < 0.0001);
        assert_eq!(filtered.buttons, 1 << 3);
        assert!((filtered.left_trigger - 0.473_684_2).abs() < 0.0001);
        assert_eq!(filtered.right_trigger, 0.0);
    }

    #[test]
    fn haptics_queue_is_bounded_and_drops_the_oldest_request() {
        let mut haptics = Haptics::new(2);
        haptics.enqueue(HapticRequest::new(HapticKind::Tick, 1, 0.1));
        haptics.enqueue(HapticRequest::new(HapticKind::Click, 2, 0.2));
        haptics.enqueue(HapticRequest::new(HapticKind::LongPress, 3, 0.3));
        assert_eq!(haptics.dropped(), 1);
        let drained = haptics.drain();
        assert_eq!(drained.len(), 2);
        assert_eq!(drained[0].kind, HapticKind::Click);
        assert_eq!(drained[1].kind, HapticKind::LongPress);
        assert_eq!(haptics.pending(), 0);
    }
}
