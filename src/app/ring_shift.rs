//! BIGBANG's hue follows the trail in simulation coordinates. Terminal resizing,
//! motion blur and palette changes therefore cannot move the collapse cue.

use crate::simulation::trail_map::TrailMap;
use crate::terminal::state::PaletteShiftSpeed;

// Only a small minority of the visible trail may sit outside the loop.
const MIN_RING_SHARE: f32 = 0.9;
const MIN_CONTRACTING_SHARE: f32 = 0.7;
const LOST_SECONDS: f32 = 0.75;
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
    footprint: Footprint,
    held: f32,
    lost: f32,
    smallest_radius: Option<f32>,
    burst_elapsed: f32,
    pub(crate) hue: f32,
}

impl RingShift {
    fn reset(&mut self) {
        *self = Self {
            footprint: std::mem::take(&mut self.footprint),
            ..Self::default()
        };
    }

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
            self.reset();
        }
    }

    /// Advance once per simulation step, including steps between exported frames.
    pub(crate) fn update(&mut self, trail: &TrailMap, mut dt: f32) {
        let follow_jets = self.smallest_radius.is_some_and(|r| r <= RAMP_END);
        let share = self.footprint.select(trail, follow_jets);
        if self.burst_elapsed > 0.0 {
            self.advance_burst(dt);
            return;
        }
        if self.held < HOLD_SECONDS && share < MIN_RING_SHARE {
            self.held = 0.0;
            return;
        }
        // The contracting ring covers fewer samples as it gets brighter.
        // Once armed, keep tracking it while it still has a clear majority.
        if !follow_jets && share < MIN_CONTRACTING_SHARE {
            // Don't mistake a split into two arcs for a sudden collapse
            // or transfer the color to an unrelated patch.
            self.footprint.queue.clear();
            self.lost += dt;
            if self.lost >= LOST_SECONDS {
                self.reset();
            }
            return;
        }
        let Some(ring) = Ring::measure(&self.footprint) else {
            self.reset();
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
        if self.lost >= LOST_SECONDS {
            self.reset();
            return;
        }

        let ease = smoothstep((RAMP_START - *smallest) / (RAMP_START - RAMP_END));
        let medium = PaletteShiftSpeed::Medium.degrees_per_second();
        let fast = PaletteShiftSpeed::Fast.degrees_per_second();
        self.hue = (self.hue + (medium + (fast - medium) * ease) * dt) % 360.0;
    }
}

/// Project only when drawing, at the current simulation viewport size.
/// A terminal cell can cover several samples, and an export can be larger
/// than the simulation. Mark every cell touched by a selected sample.
#[derive(Default)]
pub(crate) struct RingTint {
    mask: Vec<bool>,
    hue: f32,
    white: f32,
}

impl RingTint {
    pub(crate) fn update(&mut self, shift: Option<&RingShift>, width: usize, height: usize) {
        self.mask.clear();
        let Some(shift) = shift else { return };
        self.hue = shift.hue;
        self.white = shift.white_mix();
        if self.hue == 0.0 && self.white == 0.0 {
            return;
        }
        let f = &shift.footprint;
        self.mask.resize(width * height, false);
        let span = |sample: usize, source: usize, target: usize| {
            let center = 2 * sample;
            let start = center.saturating_sub(1) * target / source;
            let end = ((center + 2).min(source) * target + source - 1) / source;
            start..end
        };
        for &i in &f.queue {
            let xs = span(i % f.stride - 1, f.width, width);
            for y in span(i / f.stride - 1, f.height, height) {
                let row = y * width;
                self.mask[row + xs.start..row + xs.end].fill(true);
            }
        }
    }

    pub(crate) fn view(&self, manual: f32) -> crate::render::palette::TrailTint<'_> {
        if self.mask.is_empty() {
            return manual.into();
        }
        crate::render::palette::TrailTint {
            hue: self.hue,
            white: self.white,
            mask: &self.mask,
        }
    }
}

/// Label connected patches on the same every-other-cell samples used to
/// measure the ring. One empty sample around the edges keeps neighbors
/// from wrapping across a wall. All buffers are reused between ticks.
#[derive(Clone, Debug, Default)]
struct Footprint {
    width: usize,
    height: usize,
    stride: usize,
    weights: Vec<f32>,
    // Flood-fill work queue, then just the selected sample indices.
    queue: Vec<usize>,
}

impl Footprint {
    fn select(&mut self, trail: &TrailMap, follow_jets: bool) -> f32 {
        let stride = (trail.width() + 1) / 2 + 2;
        let len = stride * ((trail.height() + 1) / 2 + 2);
        if (self.width, self.height) != (trail.width(), trail.height()) {
            self.width = trail.width();
            self.height = trail.height();
            self.stride = stride;
            self.weights.resize(len, 0.0);
            self.weights.fill(0.0);
            self.queue.clear();
        }
        // After the hole closes, track the jets within one sample (two
        // cells) of the previous tick. A faint bridge can't flash an
        // entire stray at once. Negative weights mark reachable samples.
        if follow_jets {
            self.weights.fill(0.0);
            for &i in &self.queue {
                for center in [i - stride, i, i + stride] {
                    self.weights[center - 1..=center + 1].fill(-1.0);
                }
            }
        }
        self.queue.clear();
        // Let the dim edges of the Gaussian trail connect a thin arc and
        // carry its color. Keep the original 1..10 weights for geometry
        // so those edges and bright knots don't pull the center around.
        let mut total = 0.0;
        for (y, row) in trail
            .current()
            .chunks_exact(trail.width())
            .step_by(2)
            .enumerate()
        {
            let start = (y + 1) * stride + 1;
            for (x, &value) in row.iter().step_by(2).enumerate() {
                let weight = if value >= 0.2 { value.min(10.0) } else { 0.0 };
                let i = start + x;
                if follow_jets {
                    if weight > 0.0 && self.weights[i] < 0.0 {
                        self.queue.push(i);
                        self.weights[i] = -weight;
                    }
                } else {
                    self.weights[i] = weight;
                    if weight >= 1.0 {
                        total += weight;
                    }
                }
            }
        }

        if follow_jets {
            // All reachable jets count together once the ring has closed.
            return 1.0;
        }
        self.select_largest(total)
    }

    fn select_largest(&mut self, total: f32) -> f32 {
        let stride = self.stride;
        let len = self.weights.len();
        if total == 0.0 {
            return 0.0;
        }
        let mut largest = 0..0;
        let mut largest_weight = 0.0;
        for seed in stride..len - stride {
            if self.weights[seed] <= 0.0 {
                continue;
            }
            let start = self.queue.len();
            self.queue.push(seed);
            // Negating the weight marks a sample visited without losing it.
            self.weights[seed] *= -1.0;
            let mut weight = 0.0;
            let mut pos = start;
            while pos < self.queue.len() {
                let i = self.queue[pos];
                pos += 1;
                if self.weights[i] <= -1.0 {
                    weight -= self.weights[i];
                }
                for j in [
                    i - stride - 1,
                    i - stride,
                    i - stride + 1,
                    i - 1,
                    i + 1,
                    i + stride - 1,
                    i + stride,
                    i + stride + 1,
                ] {
                    if self.weights[j] > 0.0 {
                        self.weights[j] *= -1.0;
                        self.queue.push(j);
                    }
                }
            }
            if weight > largest_weight {
                largest = start..self.queue.len();
                largest_weight = weight;
            }
        }
        self.queue.copy_within(largest.clone(), 0);
        self.queue.truncate(largest.len());
        largest_weight / total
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
    fn measure(footprint: &Footprint) -> Option<Self> {
        let samples = footprint
            .queue
            .iter()
            .copied()
            .filter(|&i| footprint.weights[i] <= -1.0)
            .map(|i| {
                let x = (i % footprint.stride - 1) * 2;
                let y = (i / footprint.stride - 1) * 2;
                (x as f32, y as f32, -footprint.weights[i])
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
    fn detached_streak_does_not_block_collapse() {
        let mut shift = RingShift::default();
        let with_streak = |radius| {
            let mut trail = rings(&[radius]);
            for y in 100..130 {
                for x in 212..218 {
                    trail.current_mut()[y * 240 + x] = 4.0;
                }
            }
            trail
        };
        let large = with_streak(55.0);
        for _ in 0..60 {
            shift.update(&large, 1.0 / 30.0);
        }
        assert!(shift.hue > 0.0, "the dominant ring should be shifting");
        let mut tint = RingTint::default();
        // Project into both a smaller terminal viewport and an enlarged export.
        for (w, h) in [(120, 80), (480, 320)] {
            tint.update(Some(&shift), w, h);
            let at = |x: usize, y: usize| tint.view(0.0).at(y * h / 160 * w + x * w / 240);
            assert_eq!(at(140, 74), (shift.hue, 0.0));
            assert_eq!(at(214, 110), (0.0, 0.0));
            assert_eq!(at(85, 74), (0.0, 0.0));
        }
        shift.update(&with_streak(10.0), 0.05);
        shift.update(&with_streak(15.0), 0.05);
        assert!(shift.burst_elapsed > 0.0);

        // Split the expanding core into two jets. Both must flash, even
        // when there's no longer a connected path between them.
        let mut jets = with_streak(15.0);
        for (i, value) in jets.current_mut().iter_mut().enumerate() {
            if (i % 240).abs_diff(85) < 9 {
                *value = 0.0;
            }
        }
        // A transient dim path from the right jet must not carry its
        // flash all the way to the detached streak in one tick.
        for x in 100..=214 {
            jets.current_mut()[74 * 240 + x] = 0.4;
        }
        for y in 74..=100 {
            jets.current_mut()[y * 240 + 214] = 0.4;
        }
        shift.update(&jets, BURST_RISE - 0.05);
        tint.update(Some(&shift), 240, 160);
        for x in [70, 100] {
            assert_eq!(tint.view(0.0).at(74 * 240 + x), (0.0, 1.0));
        }
        assert_eq!(tint.view(0.0).at(110 * 240 + 214), (0.0, 0.0));
        tint.update(None, 240, 160);
        assert_eq!(tint.view(90.0).at(110 * 240 + 214), (90.0, 0.0));
    }

    #[test]
    fn a_competing_patch_blocks_the_hold_even_if_the_largest_loop_is_complete() {
        let mut shift = RingShift::default();
        let mut trail = rings(&[55.0]);
        for y in 100..130 {
            for x in 200..230 {
                trail.current_mut()[y * 240 + x] = 10.0;
            }
        }
        shift.update(&trail, HOLD_SECONDS + 0.5);
        assert_eq!(shift.held, 0.0);
        assert_eq!(shift.hue, 0.0);
    }

    #[test]
    fn dim_arcs_connect_the_ring_without_changing_its_radius() {
        let mut trail = rings(&[55.0]);
        for (i, value) in trail.current_mut().iter_mut().enumerate() {
            if (i % 240).abs_diff(85) <= 3 {
                *value = value.min(0.4);
            }
        }
        let mut shift = RingShift::default();
        shift.update(&trail, HOLD_SECONDS + 0.5);
        assert!(shift.hue > 0.0);
        assert!((shift.smallest_radius.unwrap() - 55.0).abs() < 0.5);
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
