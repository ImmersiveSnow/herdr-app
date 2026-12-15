//! Pane-local cursor motion. The corner decay follows the Kitty-style tail
//! in abhijit-s/herdr-app's `src/window/cursor_shapes.rs` (Apache-2.0).

use std::time::{Duration, Instant};

pub(super) type Point = (f32, f32);
pub(super) type Quad = [Point; 4];

const CAUGHT_UP: f32 = 0.5;

#[derive(Default)]
pub(super) struct Trail {
    target: Option<Quad>,
    motion: Option<Motion>,
}

struct Motion {
    corners: Quad,
    started: Instant,
    sampled: Instant,
}

impl Trail {
    /// Observe a cursor and return the outline to paint, while it is moving.
    /// A new move steers the current corners, preserving continuity as you type.
    pub(super) fn sample(
        &mut self,
        target: Quad,
        now: Instant,
        animate: bool,
        minimum: Point,
        duration: Duration,
    ) -> Option<Quad> {
        if let Some(previous) = self.target.replace(target)
            && previous != target
        {
            // Account for the last frame even if a new destination arrives on
            // every paint. Otherwise sustained key repeat freezes the tail.
            if let Some(motion) = &mut self.motion {
                motion.advance(previous, now, duration);
            }
            let dx = (target[0].0 - previous[0].0).abs();
            let dy = (target[0].1 - previous[0].1).abs();
            self.motion = (animate && (dx > minimum.0 + CAUGHT_UP || dy > minimum.1 + CAUGHT_UP))
                .then(|| Motion {
                    corners: self
                        .motion
                        .as_ref()
                        .map_or(previous, |motion| motion.corners),
                    started: now,
                    sampled: now,
                });
        }

        let motion = self.motion.as_mut()?;
        let elapsed = now.saturating_duration_since(motion.started);
        if elapsed >= duration * 3 || !motion.advance(target, now, duration) {
            self.motion = None;
            return None;
        }
        Some(motion.corners)
    }
}

impl Motion {
    fn advance(&mut self, target: Quad, now: Instant, duration: Duration) -> bool {
        let elapsed = now.saturating_duration_since(self.sampled).as_secs_f32();
        self.sampled = now;
        let decay = duration.as_secs_f32();
        let center = (
            (target[0].0 + target[2].0) * 0.5,
            (target[0].1 + target[2].1) * 0.5,
        );
        let diagonal = (target[2].0 - center.0)
            .hypot(target[2].1 - center.1)
            .max(1e-3);
        let gaps: Quad = std::array::from_fn(|i| {
            (
                target[i].0 - self.corners[i].0,
                target[i].1 - self.corners[i].1,
            )
        });
        let facing: [f32; 4] = std::array::from_fn(|i| {
            let (dx, dy) = gaps[i];
            let outward = (target[i].0 - center.0, target[i].1 - center.1);
            (dx * outward.0 + dy * outward.1) / (diagonal * dx.hypot(dy).max(1e-3))
        });
        let lo = facing.iter().copied().fold(f32::INFINITY, f32::min);
        let hi = facing.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        for (i, corner) in self.corners.iter_mut().enumerate() {
            // The corners facing the direction of movement catch up first.
            let lead = (facing[i] - lo) / (hi - lo).max(1e-3);
            let time = decay * (1.0 - 0.75 * lead);
            let step = 1.0 - (-10.0 * elapsed / time).exp2();
            corner.0 += gaps[i].0 * step;
            corner.1 += gaps[i].1 * step;
        }
        self.corners
            .iter()
            .zip(target)
            .any(|(a, b)| (a.0 - b.0).abs() >= CAUGHT_UP || (a.1 - b.1).abs() >= CAUGHT_UP)
    }
}

/// On a reversal or diagonal, the four independently moving corners can
/// change order. A convex hull keeps the filled path from crossing itself.
pub(super) fn outline(mut corners: Quad) -> Vec<Point> {
    corners.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));
    let mut hull: Vec<Point> = Vec::with_capacity(5);
    let mut min_len = 2;
    for side in [corners, [corners[3], corners[2], corners[1], corners[0]]] {
        for p in side {
            while hull.len() >= min_len {
                let a = hull[hull.len() - 2];
                let b = hull[hull.len() - 1];
                if (b.0 - a.0) * (p.1 - a.1) > (b.1 - a.1) * (p.0 - a.0) {
                    break;
                }
                hull.pop();
            }
            hull.push(p);
        }
        min_len = hull.len() + 1;
    }
    hull.pop();
    hull
}

#[cfg(test)]
mod tests {
    use super::*;

    const DECAY: Duration = Duration::from_millis(120);
    const EVERY_MOVE: Point = (0.0, 0.0);
    const START: Quad = [(0.0, 0.0), (10.0, 0.0), (10.0, 20.0), (0.0, 20.0)];
    const END: Quad = [(10.0, 0.0), (20.0, 0.0), (20.0, 20.0), (10.0, 20.0)];

    #[test]
    fn single_cell_motion_stretches_and_stops() {
        let mut trail = Trail::default();
        let now = Instant::now();
        assert!(trail.sample(START, now, true, EVERY_MOVE, DECAY).is_none());
        assert_eq!(trail.sample(END, now, true, EVERY_MOVE, DECAY), Some(START));
        let step = trail
            .sample(
                END,
                now + Duration::from_millis(10),
                true,
                EVERY_MOVE,
                DECAY,
            )
            .unwrap();
        assert!(step[0].0 > 0.0 && step[1].0 - step[0].0 > 10.0);
        assert!(
            trail
                .sample(END, now + DECAY, false, EVERY_MOVE, DECAY)
                .is_none()
        );
    }

    #[test]
    fn reversals_continue_from_the_visible_tail() {
        let mut trail = Trail::default();
        let now = Instant::now();
        let at = now + Duration::from_millis(10);
        trail.sample(START, now, true, EVERY_MOVE, DECAY);
        trail.sample(END, now, true, EVERY_MOVE, DECAY);
        let step = trail.sample(END, at, true, EVERY_MOVE, DECAY).unwrap();
        assert_eq!(trail.sample(START, at, true, EVERY_MOVE, DECAY), Some(step));
        assert_eq!(outline([step[2], step[0], step[3], step[1]]).len(), 4);
    }

    #[test]
    fn typing_on_every_frame_keeps_the_tail_moving() {
        let mut trail = Trail::default();
        let now = Instant::now();
        trail.sample(START, now, true, EVERY_MOVE, DECAY);
        trail.sample(END, now, true, EVERY_MOVE, DECAY);
        let mut last = 0.0;
        for frame in 1..=12 {
            let next = END.map(|(x, y)| (x + 10.0 * frame as f32, y));
            let at = now + Duration::from_millis(16 * frame);
            let corners = trail.sample(next, at, true, EVERY_MOVE, DECAY).unwrap();
            assert!(corners[0].0 > last && corners[0].0 < next[0].0);
            last = corners[0].0;
        }
    }

    #[test]
    fn program_output_and_new_view_resettle_without_motion() {
        let now = Instant::now();
        let mut trail = Trail::default();
        trail.sample(START, now, true, EVERY_MOVE, DECAY);
        assert!(trail.sample(END, now, false, EVERY_MOVE, DECAY).is_none());
        assert!(trail.sample(END, now, true, EVERY_MOVE, DECAY).is_none());
        assert!(
            Trail::default()
                .sample(START, now, true, EVERY_MOVE, DECAY)
                .is_none()
        );
        assert!(
            trail
                .sample(START, now, true, (10.0, 20.0), DECAY)
                .is_none()
        );
    }
}
