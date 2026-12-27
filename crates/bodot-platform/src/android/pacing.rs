//! Frame pacing for low-end Android devices.
//!
//! Upstream Android delegates presentation to the platform swapchain and does
//! not model thermal or battery pressure in one place. Bodot keeps a small,
//! deterministic controller so a game can lower its target before the OS
//! starts killing frames: thermal caps apply immediately, battery caps apply
//! immediately, and cooling raises the cap one step at a time.

/// Android `PowerManager` thermal status, ordered by severity.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThermalStatus {
    #[default]
    Nominal,
    Light,
    Moderate,
    Severe,
    Critical,
    Emergency,
    Shutdown,
}

impl ThermalStatus {
    /// Maps `PowerManager.THERMAL_STATUS_*`. Unknown values are treated as
    /// nominal so a new Android release cannot silently throttle the game.
    pub const fn from_android_status(status: i32) -> Self {
        match status {
            1 => Self::Light,
            2 => Self::Moderate,
            3 => Self::Severe,
            4 => Self::Critical,
            5 => Self::Emergency,
            6 => Self::Shutdown,
            _ => Self::Nominal,
        }
    }

    pub const fn is_warning(self) -> bool {
        matches!(
            self,
            Self::Moderate | Self::Severe | Self::Critical | Self::Emergency | Self::Shutdown
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PacingConfig {
    pub target_fps: u32,
    pub min_fps: u32,
    /// Delay between recovery steps once the device has cooled.
    pub recovery_interval_secs: f32,
    /// How many target FPS are restored per recovery step.
    pub recovery_step_fps: u32,
    pub low_battery_percent: u8,
    pub critical_battery_percent: u8,
    pub low_battery_fps: u32,
    pub critical_battery_fps: u32,
}

impl Default for PacingConfig {
    fn default() -> Self {
        Self {
            target_fps: 60,
            min_fps: 10,
            recovery_interval_secs: 0.5,
            recovery_step_fps: 5,
            low_battery_percent: 20,
            critical_battery_percent: 5,
            low_battery_fps: 30,
            critical_battery_fps: 15,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FramePolicy {
    pub target_fps: u32,
    pub effective_fps: u32,
    pub frame_budget_ms: f32,
}

/// Pacing state. Times are supplied by the caller so tests are deterministic.
#[derive(Clone, Debug)]
pub struct FramePacer {
    config: PacingConfig,
    thermal: ThermalStatus,
    thermal_cap: f32,
    battery_percent: u8,
    charging: bool,
    battery_cap: f32,
    recovery_elapsed: f32,
}

impl FramePacer {
    pub fn new(config: PacingConfig) -> Self {
        let target = config.target_fps.max(1);
        let min = config.min_fps.clamp(1, target);
        let mut config = config;
        config.target_fps = target;
        config.min_fps = min;
        config.recovery_step_fps = config.recovery_step_fps.max(1);
        config.recovery_interval_secs = config.recovery_interval_secs.max(0.01);
        config.low_battery_percent = config.low_battery_percent.min(100);
        config.critical_battery_percent = config
            .critical_battery_percent
            .min(config.low_battery_percent);
        config.low_battery_fps = config.low_battery_fps.clamp(min, target);
        config.critical_battery_fps = config
            .critical_battery_fps
            .clamp(min, config.low_battery_fps);
        Self {
            thermal_cap: target as f32,
            battery_cap: target as f32,
            thermal: ThermalStatus::Nominal,
            battery_percent: 100,
            charging: false,
            recovery_elapsed: 0.0,
            config,
        }
    }

    pub fn config(&self) -> &PacingConfig {
        &self.config
    }

    pub fn thermal_status(&self) -> ThermalStatus {
        self.thermal
    }

    /// A warning lowers the cap immediately. Cooling raises it gradually in
    /// [`Self::update`] so a burst of idle frames cannot spike to 60 FPS while
    /// the device is still hot.
    pub fn set_thermal_status(&mut self, status: ThermalStatus) {
        self.thermal = status;
        let desired = self.thermal_target(status);
        if desired < self.thermal_cap {
            self.thermal_cap = desired;
            self.recovery_elapsed = 0.0;
        }
    }

    pub fn set_battery(&mut self, percent: u8, charging: bool) {
        self.battery_percent = percent.min(100);
        self.charging = charging;
        self.battery_cap = if charging || percent > self.config.low_battery_percent {
            self.config.target_fps as f32
        } else if percent <= self.config.critical_battery_percent {
            self.config.critical_battery_fps as f32
        } else {
            self.config.low_battery_fps as f32
        };
    }

    pub fn battery_percent(&self) -> u8 {
        self.battery_percent
    }

    pub fn is_charging(&self) -> bool {
        self.charging
    }

    /// Advances cooling recovery. Call once per frame with the elapsed time.
    pub fn update(&mut self, delta_secs: f32) {
        let desired = self.thermal_target(self.thermal);
        if self.thermal_cap > desired {
            self.thermal_cap = desired;
            self.recovery_elapsed = 0.0;
            return;
        }
        if self.thermal_cap >= desired {
            self.recovery_elapsed = 0.0;
            return;
        }
        self.recovery_elapsed += delta_secs.max(0.0);
        while self.recovery_elapsed >= self.config.recovery_interval_secs
            && self.thermal_cap < desired
        {
            self.recovery_elapsed -= self.config.recovery_interval_secs;
            self.thermal_cap =
                (self.thermal_cap + self.config.recovery_step_fps as f32).min(desired);
        }
    }

    pub fn policy(&self) -> FramePolicy {
        let cap = self.thermal_cap.min(self.battery_cap);
        let effective = cap.floor().max(self.config.min_fps as f32) as u32;
        FramePolicy {
            target_fps: self.config.target_fps,
            effective_fps: effective,
            frame_budget_ms: 1000.0 / effective as f32,
        }
    }

    fn thermal_target(&self, status: ThermalStatus) -> f32 {
        let target = self.config.target_fps as f32;
        let min = self.config.min_fps as f32;
        let scaled = match status {
            ThermalStatus::Nominal | ThermalStatus::Light => target,
            ThermalStatus::Moderate => target * 0.75,
            ThermalStatus::Severe => target * 0.5,
            ThermalStatus::Critical => target * 0.25,
            ThermalStatus::Emergency => target * 0.125,
            ThermalStatus::Shutdown => min,
        };
        scaled.max(min)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thermal_caps_step_down_by_severity() {
        let mut pacer = FramePacer::new(PacingConfig::default());
        assert_eq!(pacer.policy().effective_fps, 60);

        pacer.set_thermal_status(ThermalStatus::Moderate);
        assert_eq!(pacer.policy().effective_fps, 45);

        pacer.set_thermal_status(ThermalStatus::Severe);
        assert_eq!(pacer.policy().effective_fps, 30);

        pacer.set_thermal_status(ThermalStatus::Critical);
        assert_eq!(pacer.policy().effective_fps, 15);
        assert!((pacer.policy().frame_budget_ms - 66.666_664).abs() < 0.01);
    }

    #[test]
    fn cooling_recovers_in_steps_not_instantly() {
        let mut pacer = FramePacer::new(PacingConfig::default());
        pacer.set_thermal_status(ThermalStatus::Critical);
        assert_eq!(pacer.policy().effective_fps, 15);

        pacer.set_thermal_status(ThermalStatus::Nominal);
        assert_eq!(pacer.policy().effective_fps, 15);

        pacer.update(0.5);
        assert_eq!(pacer.policy().effective_fps, 20);
        pacer.update(0.5);
        assert_eq!(pacer.policy().effective_fps, 25);

        for _ in 0..20 {
            pacer.update(0.5);
        }
        assert_eq!(pacer.policy().effective_fps, 60);
    }

    #[test]
    fn low_and_critical_battery_cap_frames_and_charging_restores() {
        let mut pacer = FramePacer::new(PacingConfig::default());
        pacer.set_battery(15, false);
        assert_eq!(pacer.policy().effective_fps, 30);

        pacer.set_battery(3, false);
        assert_eq!(pacer.policy().effective_fps, 15);

        pacer.set_battery(3, true);
        assert_eq!(pacer.policy().effective_fps, 60);
    }

    #[test]
    fn thermal_and_battery_caps_combine_by_minimum() {
        let mut pacer = FramePacer::new(PacingConfig::default());
        pacer.set_thermal_status(ThermalStatus::Severe);
        pacer.set_battery(15, false);
        assert_eq!(pacer.policy().effective_fps, 30);

        pacer.set_thermal_status(ThermalStatus::Critical);
        assert_eq!(pacer.policy().effective_fps, 15);
    }

    #[test]
    fn shutdown_respects_configured_floor() {
        let mut pacer = FramePacer::new(PacingConfig {
            target_fps: 30,
            min_fps: 12,
            ..PacingConfig::default()
        });
        pacer.set_thermal_status(ThermalStatus::Shutdown);
        assert_eq!(pacer.policy().effective_fps, 12);
    }
}
