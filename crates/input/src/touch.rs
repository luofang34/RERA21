//! HUD-independent multi-touch gesture router for canvas-based games.
//!
//! Operates strictly on caller-supplied physical/logical projections, zone
//! classification, and monotonic millisecond timestamps (`u64`), with no
//! dependency on any windowing crate, clock, or mobile HUD overlay.

const DRAG_SLOP_PX: i32 = 12;
const RADAR_DRAG_PX: i32 = 10;
const SCROLL_STEP_PX: f64 = 28.0;
const TWO_FINGER_PAN_PX: i32 = 10;
const PINCH_MIN_DIST: f64 = 20.0;
const PINCH_DEADZONE: f64 = 0.08;
pub const LONG_PRESS_MS: u64 = 380;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchPhase {
    Started,
    Moved,
    Ended,
    Cancelled,
}

/// Semantic region hit-tested by the host game before gesture dispatch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchZone {
    Field,
    FieldAiming,
    Radar,
    Sidebar,
    ScrollableUi,
    Other,
}

/// High-level canvas action emitted by [`CanvasTouch`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TouchAction {
    Tap { lx: i32, ly: i32 },
    Start { lx: i32, ly: i32 },
    Move { lx: i32, ly: i32 },
    End { lx: i32, ly: i32 },
    Hover { lx: i32, ly: i32 },
    AimEnd { lx: i32, ly: i32 },
    RightClick { lx: i32, ly: i32 },
    Pan { from: (i32, i32), to: (i32, i32) },
    Zoom { ratio: f64, lx: i32, ly: i32 },
    Scroll { lines: f32 },
    RadarPan { lx: i32, ly: i32 },
    Cancel,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum TouchMode {
    #[default]
    Idle,
    Pending {
        zone: TouchZone,
        start_logical: (i32, i32),
        started_at_ms: u64,
    },
    SingleDrag {
        last_logical: (i32, i32),
    },
    Aiming {
        last_logical: (i32, i32),
    },
    SwipeScroll {
        last_y: f64,
        accum: f64,
    },
    RadarDrag,
    TwoFinger {
        zone: TouchZone,
        start_logical: (i32, i32),
        last_logical: (i32, i32),
        last_midpoint_y: f64,
        scroll_accum: f64,
        start_dist: f64,
        last_dist: f64,
        engaged: bool,
    },
    Suppressed,
}

/// Pure canvas touch state machine:
/// - Defers single-finger `down` until tap/drag resolves so two-finger
///   gestures, swipe scrolling, and 380 ms long-press right-click never leak
///   stray clicks.
/// - Supports single-finger marquee drag, live aim preview, sidebar/UI vertical
///   swipe scrolling (with horizontal slider passthrough), minimap scrubbing,
///   two-finger tap right-click, 1:1 two-finger pan, and anchored pinch zoom.
#[derive(Clone, Copy, Debug, Default)]
pub struct CanvasTouch {
    primary: Option<(u64, (f64, f64))>,
    secondary: Option<(u64, (f64, f64))>,
    mode: TouchMode,
}

impl CanvasTouch {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    fn midpoint_and_dist(&self) -> Option<((f64, f64), f64)> {
        let (_, (x1, y1)) = self.primary?;
        let (_, (x2, y2)) = self.secondary?;
        let mid = ((x1 + x2) * 0.5, (y1 + y2) * 0.5);
        let dist = (x2 - x1).hypot(y2 - y1);
        Some((mid, dist))
    }

    fn remove_finger(&mut self, id: u64) -> bool {
        if self.primary.is_some_and(|(p, _)| p == id) {
            self.primary = self.secondary.take();
            true
        } else if self.secondary.is_some_and(|(s, _)| s == id) {
            self.secondary = None;
            true
        } else {
            false
        }
    }

    fn moved_at_least(a: (i32, i32), b: (i32, i32), threshold: i32) -> bool {
        let dx = a.0.abs_diff(b.0) as i64;
        let dy = a.1.abs_diff(b.1) as i64;
        let t = threshold as i64;
        dx * dx + dy * dy >= t * t
    }

    /// Monotonic timestamp (ms) when a pending long-press will trigger.
    pub fn long_press_deadline_ms(&self) -> Option<u64> {
        match self.mode {
            TouchMode::Pending {
                zone,
                started_at_ms,
                ..
            } if !matches!(zone, TouchZone::ScrollableUi) => {
                Some(started_at_ms.saturating_add(LONG_PRESS_MS))
            }
            _ => None,
        }
    }

    /// Poll for a pending long-press right-click or radar scrub at `now_ms`.
    pub fn poll_long_press(&mut self, now_ms: u64) -> Vec<TouchAction> {
        let TouchMode::Pending {
            zone,
            start_logical: (lx, ly),
            started_at_ms,
        } = self.mode
        else {
            return Vec::new();
        };
        if matches!(zone, TouchZone::ScrollableUi)
            || now_ms.saturating_sub(started_at_ms) < LONG_PRESS_MS
        {
            return Vec::new();
        }
        if zone == TouchZone::Radar {
            self.mode = TouchMode::RadarDrag;
            vec![TouchAction::RadarPan { lx, ly }]
        } else {
            self.mode = TouchMode::Suppressed;
            vec![TouchAction::RightClick { lx, ly }]
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn handle(
        &mut self,
        id: u64,
        phase: TouchPhase,
        pos: (f64, f64),
        now_ms: u64,
        to_logical: impl Fn(f64, f64) -> Option<(i32, i32)>,
        zone_at: impl Fn(i32, i32) -> TouchZone,
        radar_action: impl Fn(i32, i32) -> bool,
    ) -> Vec<TouchAction> {
        let mut out = Vec::new();
        match (self.mode, phase) {
            (TouchMode::Idle, TouchPhase::Started) => {
                if let Some((lx, ly)) = to_logical(pos.0, pos.1) {
                    let zone = zone_at(lx, ly);
                    self.primary = Some((id, pos));
                    self.secondary = None;
                    match zone {
                        TouchZone::FieldAiming => {
                            self.mode = TouchMode::Aiming {
                                last_logical: (lx, ly),
                            };
                            out.push(TouchAction::Hover { lx, ly });
                        }
                        TouchZone::Radar if !radar_action(lx, ly) => {
                            self.mode = TouchMode::RadarDrag;
                            out.push(TouchAction::RadarPan { lx, ly });
                        }
                        _ => {
                            self.mode = TouchMode::Pending {
                                zone,
                                start_logical: (lx, ly),
                                started_at_ms: now_ms,
                            };
                        }
                    }
                }
            }
            (
                TouchMode::Pending { .. }
                | TouchMode::SingleDrag { .. }
                | TouchMode::Aiming { .. }
                | TouchMode::SwipeScroll { .. }
                | TouchMode::RadarDrag,
                TouchPhase::Started,
            ) => {
                if self.primary.is_some_and(|(p, _)| p != id) {
                    let prev_mode = self.mode;
                    if matches!(
                        prev_mode,
                        TouchMode::SingleDrag { .. } | TouchMode::Aiming { .. }
                    ) {
                        out.push(TouchAction::Cancel);
                    }
                    self.secondary = Some((id, pos));
                    if let Some(((mx, my), dist)) = self.midpoint_and_dist()
                        && let Some((lx, ly)) = to_logical(mx, my)
                    {
                        let effective_zone = match prev_mode {
                            TouchMode::Pending { zone, .. } => zone,
                            _ => zone_at(lx, ly),
                        };
                        self.mode = TouchMode::TwoFinger {
                            zone: effective_zone,
                            start_logical: (lx, ly),
                            last_logical: (lx, ly),
                            last_midpoint_y: my,
                            scroll_accum: 0.0,
                            start_dist: dist,
                            last_dist: dist,
                            engaged: false,
                        };
                    } else {
                        self.mode = TouchMode::Suppressed;
                        if !matches!(
                            prev_mode,
                            TouchMode::SingleDrag { .. } | TouchMode::Aiming { .. }
                        ) {
                            out.push(TouchAction::Cancel);
                        }
                    }
                }
            }
            (
                TouchMode::Pending {
                    zone,
                    start_logical,
                    started_at_ms: _,
                },
                TouchPhase::Moved,
            ) => {
                if let Some((p, ref mut saved)) = self.primary
                    && p == id
                {
                    let prev_y = saved.1;
                    *saved = pos;
                    let Some((lx, ly)) = to_logical(pos.0, pos.1) else {
                        return out;
                    };
                    match zone {
                        TouchZone::Field => {
                            if Self::moved_at_least(start_logical, (lx, ly), DRAG_SLOP_PX) {
                                self.mode = TouchMode::SingleDrag {
                                    last_logical: (lx, ly),
                                };
                                out.push(TouchAction::Start {
                                    lx: start_logical.0,
                                    ly: start_logical.1,
                                });
                                out.push(TouchAction::Move { lx, ly });
                            }
                        }
                        TouchZone::Sidebar => {
                            if (ly - start_logical.1).abs() >= DRAG_SLOP_PX {
                                let accum = pos.1 - prev_y;
                                let lines = (accum / SCROLL_STEP_PX).trunc();
                                let rem = accum - lines * SCROLL_STEP_PX;
                                self.mode = TouchMode::SwipeScroll {
                                    last_y: pos.1,
                                    accum: rem,
                                };
                                if lines != 0.0 {
                                    out.push(TouchAction::Scroll {
                                        lines: lines as f32,
                                    });
                                }
                            }
                        }
                        TouchZone::ScrollableUi => {
                            let dx = (lx - start_logical.0).abs();
                            let dy = (ly - start_logical.1).abs();
                            if Self::moved_at_least(start_logical, (lx, ly), DRAG_SLOP_PX) {
                                if dy as f64 > dx as f64 * 1.5 {
                                    let accum = pos.1 - prev_y;
                                    let lines = (accum / SCROLL_STEP_PX).trunc();
                                    let rem = accum - lines * SCROLL_STEP_PX;
                                    self.mode = TouchMode::SwipeScroll {
                                        last_y: pos.1,
                                        accum: rem,
                                    };
                                    if lines != 0.0 {
                                        out.push(TouchAction::Scroll {
                                            lines: lines as f32,
                                        });
                                    }
                                } else {
                                    self.mode = TouchMode::SingleDrag {
                                        last_logical: (lx, ly),
                                    };
                                    out.push(TouchAction::Start {
                                        lx: start_logical.0,
                                        ly: start_logical.1,
                                    });
                                    out.push(TouchAction::Move { lx, ly });
                                }
                            }
                        }
                        TouchZone::Radar => {
                            if Self::moved_at_least(start_logical, (lx, ly), RADAR_DRAG_PX) {
                                self.mode = TouchMode::RadarDrag;
                                out.push(TouchAction::RadarPan { lx, ly });
                            }
                        }
                        TouchZone::FieldAiming | TouchZone::Other => {}
                    }
                }
            }
            (TouchMode::Pending { start_logical, .. }, TouchPhase::Ended) => {
                if self.primary.is_some_and(|(p, _)| p == id) {
                    self.primary = None;
                    self.secondary = None;
                    self.mode = TouchMode::Idle;
                    out.push(TouchAction::Tap {
                        lx: start_logical.0,
                        ly: start_logical.1,
                    });
                }
            }
            (TouchMode::Pending { .. }, TouchPhase::Cancelled) => {
                if self.primary.is_some_and(|(p, _)| p == id) {
                    self.primary = None;
                    self.secondary = None;
                    self.mode = TouchMode::Idle;
                    out.push(TouchAction::Cancel);
                }
            }
            (TouchMode::SingleDrag { .. }, TouchPhase::Moved) => {
                if let Some((p, ref mut saved)) = self.primary
                    && p == id
                {
                    *saved = pos;
                    if let Some((lx, ly)) = to_logical(pos.0, pos.1) {
                        self.mode = TouchMode::SingleDrag {
                            last_logical: (lx, ly),
                        };
                        out.push(TouchAction::Move { lx, ly });
                    }
                }
            }
            (TouchMode::SingleDrag { .. }, TouchPhase::Ended) => {
                if self.primary.is_some_and(|(p, _)| p == id) {
                    self.primary = None;
                    self.secondary = None;
                    self.mode = TouchMode::Idle;
                    match to_logical(pos.0, pos.1) {
                        Some((lx, ly)) => out.push(TouchAction::End { lx, ly }),
                        None => out.push(TouchAction::Cancel),
                    }
                }
            }
            (TouchMode::SingleDrag { .. }, TouchPhase::Cancelled) => {
                if self.primary.is_some_and(|(p, _)| p == id) {
                    self.primary = None;
                    self.secondary = None;
                    self.mode = TouchMode::Idle;
                    out.push(TouchAction::Cancel);
                }
            }
            (TouchMode::Aiming { .. }, TouchPhase::Moved) => {
                if let Some((p, ref mut saved)) = self.primary
                    && p == id
                {
                    *saved = pos;
                    if let Some((lx, ly)) = to_logical(pos.0, pos.1) {
                        self.mode = TouchMode::Aiming {
                            last_logical: (lx, ly),
                        };
                        out.push(TouchAction::Hover { lx, ly });
                    }
                }
            }
            (TouchMode::Aiming { last_logical }, TouchPhase::Ended) => {
                if self.primary.is_some_and(|(p, _)| p == id) {
                    self.primary = None;
                    self.secondary = None;
                    self.mode = TouchMode::Idle;
                    let (lx, ly) = to_logical(pos.0, pos.1).unwrap_or(last_logical);
                    out.push(TouchAction::AimEnd { lx, ly });
                }
            }
            (TouchMode::Aiming { .. }, TouchPhase::Cancelled) => {
                if self.primary.is_some_and(|(p, _)| p == id) {
                    self.primary = None;
                    self.secondary = None;
                    self.mode = TouchMode::Idle;
                    out.push(TouchAction::Cancel);
                }
            }
            (TouchMode::SwipeScroll { last_y, mut accum }, TouchPhase::Moved) => {
                if let Some((p, ref mut saved)) = self.primary
                    && p == id
                {
                    *saved = pos;
                    accum += pos.1 - last_y;
                    let lines = (accum / SCROLL_STEP_PX).trunc();
                    accum -= lines * SCROLL_STEP_PX;
                    self.mode = TouchMode::SwipeScroll {
                        last_y: pos.1,
                        accum,
                    };
                    if lines != 0.0 {
                        out.push(TouchAction::Scroll {
                            lines: lines as f32,
                        });
                    }
                }
            }
            (TouchMode::SwipeScroll { .. }, TouchPhase::Ended | TouchPhase::Cancelled) => {
                if self.primary.is_some_and(|(p, _)| p == id) {
                    self.primary = None;
                    self.secondary = None;
                    self.mode = TouchMode::Idle;
                }
            }
            (TouchMode::RadarDrag, TouchPhase::Moved) => {
                if let Some((p, ref mut saved)) = self.primary
                    && p == id
                {
                    *saved = pos;
                    if let Some((lx, ly)) = to_logical(pos.0, pos.1) {
                        out.push(TouchAction::RadarPan { lx, ly });
                    }
                }
            }
            (TouchMode::RadarDrag, TouchPhase::Ended | TouchPhase::Cancelled) => {
                if self.primary.is_some_and(|(p, _)| p == id) {
                    self.primary = None;
                    self.secondary = None;
                    self.mode = TouchMode::Idle;
                }
            }
            (
                TouchMode::TwoFinger {
                    zone,
                    start_logical,
                    mut last_logical,
                    last_midpoint_y,
                    mut scroll_accum,
                    start_dist,
                    mut last_dist,
                    mut engaged,
                },
                TouchPhase::Moved,
            ) => {
                let updated = if let Some((p, ref mut saved)) = self.primary
                    && p == id
                {
                    *saved = pos;
                    true
                } else if let Some((s, ref mut saved)) = self.secondary
                    && s == id
                {
                    *saved = pos;
                    true
                } else {
                    false
                };
                if !updated {
                    return out;
                }
                if let Some(((mx, my), dist)) = self.midpoint_and_dist()
                    && let Some((lx, ly)) = to_logical(mx, my)
                {
                    let is_ui = matches!(zone, TouchZone::Sidebar | TouchZone::ScrollableUi);
                    if is_ui {
                        scroll_accum += my - last_midpoint_y;
                        let lines = (scroll_accum / SCROLL_STEP_PX).trunc();
                        scroll_accum -= lines * SCROLL_STEP_PX;
                        if lines != 0.0 {
                            engaged = true;
                            out.push(TouchAction::Scroll {
                                lines: lines as f32,
                            });
                        }
                        last_logical = (lx, ly);
                    } else {
                        let pan_ready = engaged
                            || Self::moved_at_least(start_logical, (lx, ly), TWO_FINGER_PAN_PX);
                        let pinch_ready = start_dist >= PINCH_MIN_DIST
                            && ((dist - start_dist).abs() / start_dist) >= PINCH_DEADZONE;
                        if pan_ready && last_logical != (lx, ly) {
                            engaged = true;
                            out.push(TouchAction::Pan {
                                from: last_logical,
                                to: (lx, ly),
                            });
                            last_logical = (lx, ly);
                        }
                        if (engaged || pinch_ready)
                            && last_dist >= PINCH_MIN_DIST
                            && dist >= PINCH_MIN_DIST
                        {
                            let ratio = dist / last_dist;
                            if ratio.is_finite() && (ratio - 1.0).abs() >= 0.01 {
                                engaged = true;
                                out.push(TouchAction::Zoom { ratio, lx, ly });
                                last_dist = dist;
                            }
                        } else if !engaged && dist >= PINCH_MIN_DIST && last_dist < PINCH_MIN_DIST {
                            last_dist = dist;
                        }
                    }
                    self.mode = TouchMode::TwoFinger {
                        zone,
                        start_logical,
                        last_logical,
                        last_midpoint_y: my,
                        scroll_accum,
                        start_dist,
                        last_dist,
                        engaged,
                    };
                }
            }
            (
                TouchMode::TwoFinger {
                    start_logical,
                    engaged,
                    ..
                },
                TouchPhase::Ended,
            ) => {
                if self.remove_finger(id) {
                    if !engaged {
                        out.push(TouchAction::RightClick {
                            lx: start_logical.0,
                            ly: start_logical.1,
                        });
                    }
                    self.mode = if self.primary.is_some() {
                        TouchMode::Suppressed
                    } else {
                        TouchMode::Idle
                    };
                }
            }
            (TouchMode::TwoFinger { .. }, TouchPhase::Cancelled) => {
                if self.remove_finger(id) {
                    self.mode = if self.primary.is_some() {
                        TouchMode::Suppressed
                    } else {
                        TouchMode::Idle
                    };
                }
            }
            (TouchMode::Suppressed, TouchPhase::Ended | TouchPhase::Cancelled) => {
                if self.remove_finger(id) && self.primary.is_none() {
                    self.mode = TouchMode::Idle;
                }
            }
            (TouchMode::Suppressed, TouchPhase::Moved) => {
                if let Some((p, ref mut saved)) = self.primary
                    && p == id
                {
                    *saved = pos;
                } else if let Some((s, ref mut saved)) = self.secondary
                    && s == id
                {
                    *saved = pos;
                }
            }
            _ => {}
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_and_two_finger_canvas_gestures() {
        let mut ts = CanvasTouch::default();
        let map = |x: f64, y: f64| Some((x as i32, y as i32));
        let field = |_: i32, _: i32| TouchZone::Field;
        let aiming = |_: i32, _: i32| TouchZone::FieldAiming;
        let sidebar = |_: i32, _: i32| TouchZone::Sidebar;
        let scrollable_ui = |_: i32, _: i32| TouchZone::ScrollableUi;
        let radar = |_: i32, _: i32| TouchZone::Radar;
        let no_radar_action = |_: i32, _: i32| false;

        // Tap defers down until release.
        assert!(
            ts.handle(
                1,
                TouchPhase::Started,
                (100.0, 200.0),
                0,
                map,
                field,
                no_radar_action
            )
            .is_empty()
        );
        assert_eq!(
            ts.handle(
                1,
                TouchPhase::Ended,
                (104.0, 202.0),
                50,
                map,
                field,
                no_radar_action
            ),
            vec![TouchAction::Tap { lx: 100, ly: 200 }]
        );

        // Drag >= 12px opens marquee selection.
        assert!(
            ts.handle(
                1,
                TouchPhase::Started,
                (100.0, 200.0),
                0,
                map,
                field,
                no_radar_action
            )
            .is_empty()
        );
        assert_eq!(
            ts.handle(
                1,
                TouchPhase::Moved,
                (120.0, 200.0),
                20,
                map,
                field,
                no_radar_action
            ),
            vec![
                TouchAction::Start { lx: 100, ly: 200 },
                TouchAction::Move { lx: 120, ly: 200 },
            ]
        );
        assert_eq!(
            ts.handle(
                1,
                TouchPhase::Ended,
                (130.0, 210.0),
                40,
                map,
                field,
                no_radar_action
            ),
            vec![TouchAction::End { lx: 130, ly: 210 }]
        );

        // Long press emits right-click and suppresses release.
        assert!(
            ts.handle(
                1,
                TouchPhase::Started,
                (50.0, 60.0),
                100,
                map,
                field,
                no_radar_action
            )
            .is_empty()
        );
        assert_eq!(ts.long_press_deadline_ms(), Some(100 + LONG_PRESS_MS));
        assert!(ts.poll_long_press(200).is_empty());
        assert_eq!(
            ts.poll_long_press(100 + LONG_PRESS_MS),
            vec![TouchAction::RightClick { lx: 50, ly: 60 }]
        );
        assert!(
            ts.handle(
                1,
                TouchPhase::Ended,
                (50.0, 60.0),
                100 + LONG_PRESS_MS,
                map,
                field,
                no_radar_action
            )
            .is_empty()
        );

        // Aiming previews Hover and commits via AimEnd.
        assert_eq!(
            ts.handle(
                1,
                TouchPhase::Started,
                (200.0, 200.0),
                0,
                map,
                aiming,
                no_radar_action
            ),
            vec![TouchAction::Hover { lx: 200, ly: 200 }]
        );
        assert_eq!(
            ts.handle(
                1,
                TouchPhase::Ended,
                (240.0, 210.0),
                30,
                map,
                aiming,
                no_radar_action
            ),
            vec![TouchAction::AimEnd { lx: 240, ly: 210 }]
        );

        // Radar pans immediately when no action icon is under finger.
        assert_eq!(
            ts.handle(
                1,
                TouchPhase::Started,
                (1180.0, 80.0),
                0,
                map,
                radar,
                no_radar_action
            ),
            vec![TouchAction::RadarPan { lx: 1180, ly: 80 }]
        );
        assert!(
            ts.handle(
                1,
                TouchPhase::Ended,
                (1180.0, 80.0),
                10,
                map,
                radar,
                no_radar_action
            )
            .is_empty()
        );

        // Sidebar vertical swipe emits Scroll.
        assert!(
            ts.handle(
                1,
                TouchPhase::Started,
                (1180.0, 400.0),
                0,
                map,
                sidebar,
                no_radar_action
            )
            .is_empty()
        );
        assert_eq!(
            ts.handle(
                1,
                TouchPhase::Moved,
                (1180.0, 440.0),
                10,
                map,
                sidebar,
                no_radar_action
            ),
            vec![TouchAction::Scroll { lines: 1.0 }]
        );
        assert!(
            ts.handle(
                1,
                TouchPhase::Ended,
                (1180.0, 440.0),
                20,
                map,
                sidebar,
                no_radar_action
            )
            .is_empty()
        );

        // ScrollableUi horizontal drag passes through as slider drag.
        assert!(
            ts.handle(
                1,
                TouchPhase::Started,
                (300.0, 300.0),
                0,
                map,
                scrollable_ui,
                no_radar_action
            )
            .is_empty()
        );
        assert_eq!(
            ts.handle(
                1,
                TouchPhase::Moved,
                (330.0, 302.0),
                10,
                map,
                scrollable_ui,
                no_radar_action
            ),
            vec![
                TouchAction::Start { lx: 300, ly: 300 },
                TouchAction::Move { lx: 330, ly: 302 },
            ]
        );
        assert_eq!(
            ts.handle(
                1,
                TouchPhase::Ended,
                (340.0, 302.0),
                20,
                map,
                scrollable_ui,
                no_radar_action
            ),
            vec![TouchAction::End { lx: 340, ly: 302 }]
        );

        // Two-finger pan and pinch zoom simultaneously.
        assert!(
            ts.handle(
                1,
                TouchPhase::Started,
                (100.0, 100.0),
                0,
                map,
                field,
                no_radar_action
            )
            .is_empty()
        );
        assert!(
            ts.handle(
                2,
                TouchPhase::Started,
                (200.0, 100.0),
                0,
                map,
                field,
                no_radar_action
            )
            .is_empty()
        );
        let moved = ts.handle(
            2,
            TouchPhase::Moved,
            (240.0, 120.0),
            10,
            map,
            field,
            no_radar_action,
        );
        assert!(moved.iter().any(|a| matches!(a, TouchAction::Pan { .. })));
        assert!(
            moved
                .iter()
                .any(|a| matches!(a, TouchAction::Zoom { ratio, .. } if *ratio > 1.0))
        );
    }
}
