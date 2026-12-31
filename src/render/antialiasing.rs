//! Color anti-aliasing for subcell-shape charsets.
//!
//! Subcell-shape charsets (Braille/Quadrant/HalfBlock/Ascii) render shape at
//! 2–4× resolution but carry one fg color per terminal cell, so a thin diagonal
//! vein staircases in color at cell frequency. Low-passing the per-cell color
//! field washes that into a gradient while the glyph (shape) stays crisp.

use serde::{Deserialize, Serialize};

use crate::render::charset::Charset;

/// Per-charset color anti-aliasing strength.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AaStrength {
    /// No color blur — raw per-cell color.
    #[default]
    Off,
    /// Weighted-center 3×3: `0.5·self + 0.5·mean(neighbors)`. Gentle.
    Subtle,
    /// Uniform 3×3 box blur.
    Strong,
    /// Strong blur with a small, spatially varied exchange between neighbors.
    Noise,
}

impl AaStrength {
    /// Cycle Off → Subtle → Strong → Noise → Off.
    pub fn cycle(self) -> Self {
        match self {
            AaStrength::Off => AaStrength::Subtle,
            AaStrength::Subtle => AaStrength::Strong,
            AaStrength::Strong => AaStrength::Noise,
            AaStrength::Noise => AaStrength::Off,
        }
    }

    /// Title-case label for UI/notifications.
    pub fn as_label(self) -> &'static str {
        match self {
            AaStrength::Off => "Off",
            AaStrength::Subtle => "Subtle",
            AaStrength::Strong => "Strong",
            AaStrength::Noise => "Noise",
        }
    }

    /// Lowercase token for CLI/config serialization.
    pub fn as_cli(self) -> &'static str {
        match self {
            AaStrength::Off => "off",
            AaStrength::Subtle => "subtle",
            AaStrength::Strong => "strong",
            AaStrength::Noise => "noise",
        }
    }

    /// Parse a CLI/config token (case-insensitive). `None` if unrecognized.
    pub fn parse_cli(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "off" => Some(AaStrength::Off),
            "subtle" => Some(AaStrength::Subtle),
            "strong" => Some(AaStrength::Strong),
            "noise" => Some(AaStrength::Noise),
            _ => None,
        }
    }
}

impl std::str::FromStr for AaStrength {
    type Err = String;

    /// Parse a CLI token, rejecting unrecognized values with a helpful message
    /// (used by clap so bad `--color-aa` input errors instead of silently
    /// falling back).
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse_cli(s).ok_or_else(|| {
            format!("invalid color-aa mode: {s}. Valid options: off, subtle, strong, noise")
        })
    }
}

/// True for charsets whose shape resolution exceeds their color resolution and
/// therefore benefit from color anti-aliasing.
pub fn charset_aa_eligible(charset: &Charset) -> bool {
    matches!(
        charset,
        Charset::Braille | Charset::Quadrant | Charset::HalfBlock | Charset::Ascii
    )
}

/// Low-pass a row-major `width*height` color field with the selected filter.
///
/// Edge cells average only the neighbors that exist (no wrap, no padding). The
/// shape/glyph path does NOT use this — only the per-cell color does. Allocates
/// exactly one output `Vec<f32>`; no per-cell allocation.
pub fn blur_field(src: &[f32], width: usize, height: usize, strength: AaStrength) -> Vec<f32> {
    if strength == AaStrength::Off || width == 0 || height == 0 {
        return src.to_vec();
    }
    // src must be the row-major width*height field so idx = y*width+x is valid.
    debug_assert_eq!(
        src.len(),
        width * height,
        "blur_field: src must be width*height"
    );
    let mut out = vec![0.0_f32; src.len()];
    for y in 0..height {
        for x in 0..width {
            let idx = y * width + x;
            let center = src[idx];
            // Keep the same row-major sum for the interior without checking
            // eight sets of bounds per cell. Only the outer border needs clipping.
            let (neighbor_sum, neighbor_count) =
                if x > 0 && x + 1 < width && y > 0 && y + 1 < height {
                    let above = idx - width;
                    let below = idx + width;
                    (
                        src[above - 1]
                            + src[above]
                            + src[above + 1]
                            + src[idx - 1]
                            + src[idx + 1]
                            + src[below - 1]
                            + src[below]
                            + src[below + 1],
                        8,
                    )
                } else {
                    let mut sum = 0.0;
                    let mut count = 0;
                    for ny in y.saturating_sub(1)..=(y + 1).min(height - 1) {
                        for nx in x.saturating_sub(1)..=(x + 1).min(width - 1) {
                            let i = ny * width + nx;
                            if i != idx {
                                sum += src[i];
                                count += 1;
                            }
                        }
                    }
                    (sum, count)
                };
            out[idx] = match strength {
                AaStrength::Strong | AaStrength::Noise => {
                    // Uniform mean over self + present neighbors.
                    (center + neighbor_sum) / (neighbor_count as f32 + 1.0)
                }
                AaStrength::Subtle => {
                    let neighbor_avg = if neighbor_count > 0 {
                        neighbor_sum / neighbor_count as f32
                    } else {
                        center
                    };
                    0.5 * center + 0.5 * neighbor_avg
                }
                AaStrength::Off => center,
            };
        }
    }
    if strength == AaStrength::Noise {
        // Mix across each edge once. Remember the unmodified sample so
        // brightness cannot propagate down an entire row or column.
        for (y, row) in out.chunks_exact_mut(width).enumerate() {
            mix_line(row, 1, y);
        }
        for x in 0..width {
            // Complement the column index so the axes use different patterns.
            mix_line(&mut out[x..], width, !x);
        }
    }
    out
}

/// Split a little of each brightness difference equally across its edge.
/// The pattern is fixed in cell coordinates so a static trail cannot flicker.
/// Identical weights also keep the temporal accent aligned with the base tone.
fn mix_line(field: &mut [f32], stride: usize, line: usize) {
    let mut previous = field[0];
    for (pos, i) in (stride..field.len()).step_by(stride).enumerate() {
        let current = field[i];
        let key = (line as u32).wrapping_mul(0x9e37_79b9) ^ (pos as u32).wrapping_mul(0x85eb_ca6b);
        let noise = (key ^ (key >> 16)).wrapping_mul(0x7feb_352d) >> 24;
        // Each neighbor gets 14–32% of the difference. Even between
        // two bright neighbors the center keeps a positive weight.
        let weight = 0.14 + noise as f32 * (0.18 / 255.0);
        let transfer = (current - previous) * weight;
        field[i - stride] += transfer;
        field[i] -= transfer;
        previous = current;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::charset::Charset;

    #[test]
    fn off_returns_clone() {
        let src = vec![0.1, 0.9, 0.4, 0.6];
        let out = blur_field(&src, 2, 2, AaStrength::Off);
        assert_eq!(out, src);
    }

    #[test]
    fn uniform_field_is_unchanged() {
        let src = vec![0.5_f32; 9];
        let strong = blur_field(&src, 3, 3, AaStrength::Strong);
        for v in strong {
            assert!((v - 0.5).abs() < 1e-6);
        }
    }

    #[test]
    fn strong_spreads_a_center_spike() {
        // 3×3, only the center is lit.
        let mut src = vec![0.0_f32; 9];
        src[4] = 1.0;
        let out = blur_field(&src, 3, 3, AaStrength::Strong);
        // Center is averaged over all 9 neighbors → 1/9.
        assert!((out[4] - (1.0 / 9.0)).abs() < 1e-6);
        // A corner sees 4 neighbors (incl. itself); the spike is one of them → 1/4.
        assert!((out[0] - 0.25).abs() < 1e-6);
    }

    #[test]
    fn subtle_preserves_center_more_than_strong() {
        let mut src = vec![0.0_f32; 9];
        src[4] = 1.0;
        let subtle = blur_field(&src, 3, 3, AaStrength::Subtle);
        let strong = blur_field(&src, 3, 3, AaStrength::Strong);
        // Subtle keeps half the center weight, so its center stays brighter.
        assert!(subtle[4] > strong[4]);
        assert!((subtle[4] - 0.5).abs() < 1e-6); // 0.5*1.0 + 0.5*neighbor_avg(=0)
    }

    #[test]
    fn noise_is_stable_local_and_preserves_the_blurred_total() {
        let (w, h) = (13, 9);
        let mut src = vec![0.0; w * h];
        src[4 * w + 6] = 1.0;
        let strong = blur_field(&src, w, h, AaStrength::Strong);
        let noise = blur_field(&src, w, h, AaStrength::Noise);
        assert_eq!(noise, blur_field(&src, w, h, AaStrength::Noise));
        assert_ne!(noise, strong);
        assert!((noise.iter().sum::<f32>() - strong.iter().sum::<f32>()).abs() < 1e-6);
        // The box reaches one cell and the exchange reaches one more.
        for (i, &v) in noise.iter().enumerate() {
            assert!((0.0..=1.0).contains(&v));
            if (i % w).abs_diff(6) > 2 || (i / w).abs_diff(4) > 2 {
                assert_eq!(v, 0.0);
            }
        }
    }

    #[test]
    fn noise_breaks_up_a_straight_color_step_without_grain_on_flat_regions() {
        let (w, h) = (11, 8);
        let src: Vec<_> = (0..w * h)
            .map(|i| if i % w >= 5 { 1.0 } else { 0.0 })
            .collect();
        let noise = blur_field(&src, w, h, AaStrength::Noise);
        assert!(noise.chunks_exact(w).any(|row| row[3] != noise[3]));
        for row in noise.chunks_exact(w) {
            assert_eq!(&row[..3], &[0.0; 3]);
            assert!(row[3] > 0.0 && row[6] < 1.0);
            assert_eq!(&row[7..], &[1.0; 4]);
            assert!(row.windows(2).all(|p| p[0] <= p[1]));
        }
    }

    #[test]
    fn noise_handles_empty_and_single_cell_axes() {
        for (w, h) in [(0, 3), (5, 0), (1, 1), (1, 6), (5, 1)] {
            let src = vec![-0.25; w * h];
            assert_eq!(blur_field(&src, w, h, AaStrength::Noise), src);
        }
    }

    #[test]
    fn cycle_wraps() {
        assert_eq!(AaStrength::Off.cycle(), AaStrength::Subtle);
        assert_eq!(AaStrength::Subtle.cycle(), AaStrength::Strong);
        assert_eq!(AaStrength::Strong.cycle(), AaStrength::Noise);
        assert_eq!(AaStrength::Noise.cycle(), AaStrength::Off);
    }

    #[test]
    fn parse_cli_roundtrip() {
        for s in [
            AaStrength::Off,
            AaStrength::Subtle,
            AaStrength::Strong,
            AaStrength::Noise,
        ] {
            assert_eq!(AaStrength::parse_cli(s.as_cli()), Some(s));
        }
        assert_eq!(AaStrength::parse_cli("STRONG"), Some(AaStrength::Strong));
        assert_eq!(AaStrength::parse_cli("nope"), None);
    }

    #[test]
    fn eligibility() {
        assert!(charset_aa_eligible(&Charset::Braille));
        assert!(charset_aa_eligible(&Charset::Quadrant));
        assert!(charset_aa_eligible(&Charset::HalfBlock));
        assert!(charset_aa_eligible(&Charset::Ascii));
        assert!(!charset_aa_eligible(&Charset::HalfBlockDual));
        assert!(!charset_aa_eligible(&Charset::Sculpted));
        assert!(!charset_aa_eligible(&Charset::Shade));
    }
}
