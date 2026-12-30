//! BIGBANG's hue follows the trail in simulation coordinates. Terminal resizing,
//! motion blur and palette changes therefore cannot move the collapse cue.

use crate::simulation::trail_map::TrailMap;
use crate::terminal::state::PaletteShiftSpeed;

const HOLD_SECONDS: f32 = 1.5;
// Radii in simulation cells. With BIGBANG's sensor distance and diffusion,
// the ring closes into a bright core about ten cells in radius.
const RAMP_START: f32 = 36.0;
const RAMP_END: f32 = 18.0;
const BURST_RISE: f32 = 0.2;
const BURST_COOL: f32 = 1.0;

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[derive(Clone, Debug, Default)]
pub(crate) struct RingShift {
    held: f32,
    lost: f32,
    smallest_radius: Option<f32>,
    burst_elapsed: f32,
    pub(crate) hue: f32,
}

impl RingShift {
    /// The last few cells of contraction turn the core pastel. Leave some
    /// color until the jets actually separate, even if the core lingers.
    pub(crate) fn white_mix(&self) -> f32 {
        if self.burst_elapsed >= BURST_RISE {
            return 1.0 - smoothstep((self.burst_elapsed - BURST_RISE) / BURST_COOL);
        }
        let radius = self.smallest_radius.unwrap_or(RAMP_START);
        let core = 0.45 * smoothstep((14.0 - radius) / 4.0);
        core + (1.0 - core) * smoothstep(self.burst_elapsed / BURST_RISE)
    }

    fn advance_burst(&mut self, dt: f32) {
        self.burst_elapsed += dt;
        // At peak white, all hues look the same. Change back to the base
        // palette here so the jets can cool without reversing the hue wheel.
        if self.burst_elapsed >= BURST_RISE {
            self.hue = 0.0;
        }
        if self.burst_elapsed >= BURST_RISE + BURST_COOL {
            *self = Self::default();
        }
    }

    /// Advance once per simulation step, including steps between exported frames.
    pub(crate) fn update(&mut self, trail: &TrailMap, mut dt: f32) {
        if self.burst_elapsed > 0.0 {
            self.advance_burst(dt);
            return;
        }
        let Some(ring) = Ring::measure(trail) else {
            *self = Self::default();
            return;
        };

        if self.held < HOLD_SECONDS {
            // Require a broad, continuous loop for the whole hold. Two opposing
            // jets can have a very tight radius but leave empty angular sectors.
            if ring.radius < RAMP_START || ring.thickness >= 8.0 || ring.coverage <= 0.25 {
                self.held = 0.0;
                return;
            }
            self.held += dt;
            if self.held <= HOLD_SECONDS {
                return;
            }
            dt = self.held - HOLD_SECONDS;
        }

        // Latch the contraction through wobbles. Once the hole closes, the
        // first clear expansion of the core marks dispersal.
        let smallest = self.smallest_radius.get_or_insert(ring.radius);
        *smallest = smallest.min(ring.radius);
        if *smallest <= RAMP_END && ring.radius > *smallest + 2.5 {
            self.advance_burst(dt);
            return;
        }

        // A large loop can break up before reaching the core. Allow temporary
        // gaps and distortion, especially as it flattens against a wall.
        if ring.radius > RAMP_END && (ring.thickness > 14.0 || ring.coverage < 0.08) {
            self.lost += dt;
        } else {
            self.lost = 0.0;
        }
        if self.lost >= 0.75 {
            *self = Self::default();
            return;
        }

        let ease = smoothstep((RAMP_START - *smallest) / (RAMP_START - RAMP_END));
        let medium = PaletteShiftSpeed::Medium.degrees_per_second();
        let fast = PaletteShiftSpeed::Fast.degrees_per_second();
        self.hue = (self.hue + (medium + (fast - medium) * ease) * dt) % 360.0;
    }
}

struct Ring {
    radius: f32,
    /// Within-sector standard deviation of the trail radius, in cells.
    thickness: f32,
    /// Trail weight in the sparsest sector relative to the average sector.
    coverage: f32,
}

impl Ring {
    fn measure(trail: &TrailMap) -> Option<Self> {
        // A stride of two still samples across the Gaussian trail. Suppress
        // faint residue and cap bright knots so they don't drag the center
        // away from the dimmer side of the loop.
        let samples = trail
            .current()
            .chunks_exact(trail.width())
            .enumerate()
            .step_by(2)
            .flat_map(|(y, row)| {
                row.iter()
                    .enumerate()
                    .step_by(2)
                    .filter_map(move |(x, &v)| {
                        (v >= 1.0).then_some((x as f32, y as f32, v.min(10.0)))
                    })
            });
        let (mut x_sum, mut y_sum, mut total) = (0.0, 0.0, 0.0);
        for (x, y, weight) in samples.clone() {
            x_sum += x * weight;
            y_sum += y * weight;
            total += weight;
        }
        if total == 0.0 {
            return None;
        }
        let center = (x_sum / total, y_sum / total);
        // Measure thickness around each sector's own mean radius. A tilted
        // oval is thin in each direction, but two loops at different radii
        // occupy a wide band even if their shared center is empty.
        let mut sectors = [(0.0, 0.0); 24];
        let mut sum = 0.0;
        let mut squares = 0.0;
        for (x, y, weight) in samples {
            let dx = x - center.0;
            let dy = y - center.1;
            let distance_sq = dx * dx + dy * dy;
            let weighted_radius = weight * distance_sq.sqrt();
            sum += weighted_radius;
            squares += weight * distance_sq;
            let angle = dy.atan2(dx) / std::f32::consts::TAU + 0.5;
            let sector = (angle * sectors.len() as f32) as usize % sectors.len();
            sectors[sector].0 += weight;
            sectors[sector].1 += weighted_radius;
        }
        let radius = sum / total;
        let mut minimum = total;
        for (weight, radial_sum) in sectors {
            minimum = minimum.min(weight);
            if weight > 0.0 {
                squares -= radial_sum * radial_sum / weight;
            }
        }
        Some(Self {
            radius,
            thickness: (squares / total).max(0.0).sqrt(),
            coverage: minimum * sectors.len() as f32 / total,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Deliberately off center and brighter on one side.
    fn rings(radii: &[f32]) -> TrailMap {
        let mut trail = TrailMap::new(240, 160);
        for (i, cell) in trail.current_mut().iter_mut().enumerate() {
            let x = (i % 240) as f32 - 85.0;
            let y = (i / 240) as f32 - 74.0;
            let distance = x.hypot(y);
            if radii.iter().any(|r| (distance - r).abs() <= 3.0) {
                *cell = if x < 0.0 { 100.0 } else { 12.0 };
            }
        }
        trail
    }

    #[test]
    fn waits_for_one_persistent_ring_and_rearms_after_expansion() {
        let mut shift = RingShift::default();
        let double = rings(&[40.0, 66.0]);
        let large = rings(&[55.0]);
        let contracting = rings(&[27.0]);
        let core = rings(&[10.0]);
        let expanding = rings(&[15.0]);
        for dt in [0.05, 0.025] {
            for _ in 0..80 {
                shift.update(&double, dt);
            }
            shift.update(&large, 1.0);
            shift.update(&double, dt);
            for _ in 0..(HOLD_SECONDS / dt).round() as usize {
                shift.update(&large, dt);
                assert!(shift.hue < 0.001);
            }
            shift.update(&large, dt);
            shift.update(&large, dt);
            let medium = shift.hue;
            assert!((medium - 2.0 * 15.0 * dt).abs() < 0.001);
            shift.update(&contracting, dt);
            let ramp = (shift.hue - medium) / dt;
            assert!((25.0..35.0).contains(&ramp));
            let before = shift.hue;
            shift.update(&core, dt);
            assert!((shift.hue - before - 45.0 * dt).abs() < 0.001);
            let core_mix = shift.white_mix();
            assert!((0.0..0.5).contains(&core_mix));
            let last_hue = shift.hue;
            shift.update(&expanding, dt);
            assert_eq!(
                shift.hue, last_hue,
                "keep the final hue as the burst begins"
            );
            assert!(shift.white_mix() > core_mix);
            for _ in 1..(BURST_RISE / dt).round() as usize {
                shift.update(&expanding, dt);
            }
            assert!(shift.white_mix() > 0.999);
            assert_eq!(shift.hue, 0.0);
            let mut previous = shift.white_mix();
            for _ in 0..=(BURST_COOL / dt).round() as usize {
                shift.update(&expanding, dt);
                assert!(shift.white_mix() <= previous);
                previous = shift.white_mix();
            }
            assert_eq!(shift.white_mix(), 0.0);
            assert_eq!(shift.hue, 0.0);
        }
    }

    #[test]
    fn broken_ring_aborts_only_after_a_sustained_gap() {
        let mut shift = RingShift::default();
        let mut trail = rings(&[60.0]);
        shift.update(&trail, HOLD_SECONDS);
        shift.update(&trail, 0.1);
        for (i, value) in trail.current_mut().iter_mut().enumerate() {
            if (i % 240).abs_diff(85) < 20 {
                *value = 0.0;
            }
        }
        shift.update(&trail, 0.25);
        assert!(shift.hue > 0.0);
        shift.update(&trail, 0.5);
        assert_eq!(shift.hue, 0.0);
    }
}
