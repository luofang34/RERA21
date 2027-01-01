//! Relative pointer clamping, pointer-lock policy, and trackpad scroll math.

/// Letterboxed content rectangle inside a physical host surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewportRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// True when the session can accept pointer lock if a software cursor exists.
pub const fn pointer_lock_available(running: bool, has_cursor: bool) -> bool {
    running && has_cursor
}

/// True when a native surface can acquire pointer lock right now.
pub const fn pointer_lock_eligible(running: bool, painted: bool, has_position: bool) -> bool {
    pointer_lock_available(running, painted) && has_position
}

/// Advance a virtual cursor in physical surface coordinates using a delta in
/// host points, discarding overshoot past the letterboxed canvas bounds so
/// reversing direction leaves the edge immediately.
pub fn clamp_advance(
    rect: ViewportRect,
    canvas: (u32, u32),
    scale: f64,
    at: (f64, f64),
    delta: (f64, f64),
) -> Option<(f64, f64)> {
    if rect.width == 0
        || rect.height == 0
        || canvas.0 == 0
        || canvas.1 == 0
        || !scale.is_finite()
        || scale <= 0.0
    {
        return None;
    }
    let axis = |origin: u32, length: u32, pixels: u32, p: f64, d: f64| {
        let pos = d.mul_add(scale, p);
        let min = f64::from(origin);
        let max = min + f64::from(length) * (1.0 - 0.5 / f64::from(pixels));
        pos.is_finite().then(|| pos.clamp(min, max))
    };
    Some((
        axis(rect.x, rect.width, canvas.0, at.0, delta.0)?,
        axis(rect.y, rect.height, canvas.1, at.1, delta.1)?,
    ))
}

/// Snapshot of runtime conditions driving [`PointerLockPolicy`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PointerLockInputs {
    pub live_input: bool,
    pub measuring: bool,
    pub finished: bool,
    pub running: bool,
    pub cursor_painted: bool,
    pub has_pointer_pos: bool,
    pub super_held: bool,
}

/// Shared pointer-lock state machine across platforms with OS pointer lock.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PointerLockPolicy {
    pointer_active: bool,
    requested: bool,
    locked: bool,
    disabled_by_user: bool,
}

impl PointerLockPolicy {
    pub const fn pointer_active(self) -> bool {
        self.pointer_active
    }

    pub const fn requested(self) -> bool {
        self.requested
    }

    pub const fn locked(self) -> bool {
        self.locked
    }

    pub const fn disabled_by_user(self) -> bool {
        self.disabled_by_user
    }

    pub fn on_pointer_activity(&mut self) {
        self.pointer_active = true;
    }

    pub fn on_pointer_left(&mut self) {
        self.pointer_active = false;
    }

    pub fn on_touch(&mut self) {
        self.pointer_active = false;
    }

    pub fn on_lock_changed(&mut self, locked: bool) {
        self.locked = locked;
    }

    pub fn toggle_user_disabled(&mut self) {
        self.disabled_by_user = !self.disabled_by_user;
    }

    /// Evaluate whether OS pointer lock should be requested.
    ///
    /// Returns `Some(want)` only when the desired lock request changed.
    pub fn sync(&mut self, inputs: PointerLockInputs) -> Option<bool> {
        let want = inputs.live_input
            && !inputs.measuring
            && !inputs.finished
            && self.pointer_active
            && pointer_lock_eligible(
                inputs.running,
                inputs.cursor_painted,
                inputs.has_pointer_pos,
            )
            && !inputs.super_held
            && !self.disabled_by_user;
        if want == self.requested {
            None
        } else {
            self.requested = want;
            Some(want)
        }
    }
}

/// Converts high-frequency continuous trackpad scroll deltas (in points) into
/// crisp discrete scroll steps while resetting accumulated travel on reversal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollAccumulator {
    step_pt: f64,
    accum: f64,
}

impl Default for ScrollAccumulator {
    fn default() -> Self {
        Self::new(24.0)
    }
}

impl ScrollAccumulator {
    pub const fn new(step_pt: f64) -> Self {
        Self {
            step_pt,
            accum: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.accum = 0.0;
    }

    pub fn push(&mut self, delta_pt: f64) -> f32 {
        if !delta_pt.is_finite()
            || delta_pt == 0.0
            || !self.step_pt.is_finite()
            || self.step_pt <= 0.0
        {
            return 0.0;
        }
        if self.accum != 0.0 && self.accum.signum() != delta_pt.signum() {
            self.accum = 0.0;
        }
        self.accum += delta_pt;
        let steps = (self.accum / self.step_pt).trunc();
        if steps != 0.0 {
            self.accum -= steps * self.step_pt;
        }
        steps as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamp_advance_discards_overshoot_and_rejects_invalid_inputs() {
        let rect = ViewportRect {
            x: 160,
            y: 0,
            width: 1600,
            height: 900,
        };
        let pushed = clamp_advance(rect, (1280, 960), 1.0, (800.0, 450.0), (5000.0, 5000.0))
            .expect("valid advance");
        assert!(pushed.0 > 1759.0 && pushed.0 < 1760.0);
        assert!(pushed.1 > 899.0 && pushed.1 < 900.0);

        let back =
            clamp_advance(rect, (1280, 960), 1.0, pushed, (-1.0, -2.0)).expect("reverse from edge");
        assert!((back.0 - (pushed.0 - 1.0)).abs() < 1e-9);
        assert!((back.1 - (pushed.1 - 2.0)).abs() < 1e-9);

        assert_eq!(
            clamp_advance(rect, (1280, 960), 0.0, (0.0, 0.0), (1.0, 1.0)),
            None
        );
        assert_eq!(
            clamp_advance(rect, (1280, 960), 1.0, (0.0, 0.0), (f64::NAN, 0.0)),
            None
        );
    }

    #[test]
    fn pointer_lock_policy_transitions_cleanly() {
        let base = PointerLockInputs {
            live_input: true,
            measuring: false,
            finished: false,
            running: true,
            cursor_painted: true,
            has_pointer_pos: true,
            super_held: false,
        };
        let mut policy = PointerLockPolicy::default();
        assert_eq!(policy.sync(base), None);

        policy.on_pointer_activity();
        assert_eq!(policy.sync(base), Some(true));
        assert_eq!(policy.sync(base), None);

        policy.on_lock_changed(true);
        assert!(policy.locked());

        policy.toggle_user_disabled();
        assert_eq!(policy.sync(base), Some(false));
        policy.toggle_user_disabled();
        assert_eq!(policy.sync(base), Some(true));

        let with_super = PointerLockInputs {
            super_held: true,
            ..base
        };
        assert_eq!(policy.sync(with_super), Some(false));
        assert_eq!(policy.sync(base), Some(true));

        policy.on_touch();
        assert_eq!(policy.sync(base), Some(false));
    }

    #[test]
    fn scroll_accumulator_steps_and_resets_on_reversal() {
        let mut scroll = ScrollAccumulator::default();
        assert_eq!(scroll.push(10.0), 0.0);
        assert_eq!(scroll.push(16.0), 1.0);
        assert_eq!(scroll.push(-24.0), -1.0);
        assert_eq!(scroll.push(f64::NAN), 0.0);
        scroll.reset();
        assert_eq!(scroll.push(23.0), 0.0);
        assert_eq!(scroll.push(1.0), 1.0);
    }
}
