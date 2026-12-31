//! `ProfileOverrides` — the single all-`Option` authored partial.
//!
//! A preset, a CLI invocation, and a saved TOML each produce a
//! `ProfileOverrides`; `resolve()` turns one into a [`Profile`]. It unifies the
//! sim-side partial (formerly `ConfigBuilder`) and the render-side partial
//! (formerly inline startup resolution of palette, charset, and art defaults). Field
//! shapes are CLI-ish (e.g. `brightness` is a user gain, `terrain` a string)
//! so `resolve()` can be a verbatim port of the old two-call resolution. See
//! `CONTEXT.md`.

use crate::app_config::AppRuntimeConfig;
use crate::cli::{Args, AttractorArg, ObstacleArg, SpeciesArg, WindArg};
use crate::profile::Profile;
use crate::render::antialiasing::AaStrength;
use crate::render::charset::{Charset, GlyphSelection};
use crate::render::grid::GridStyle;
use crate::render::palette::{IntensityMapping, Palette, PaletteCycle, RgbColor, TemporalMode};
use crate::render_art_defaults::ResolvedRenderConfig;
use crate::simulation::config::{
    Aspect, BorderRing, BoundaryMode, ChromeStyle, DepositCurve, DiffusionKernel, InitMode, Preset,
    SimConfig, TerminalSizeThreshold, TransitionStyle, WindowFrame, WindowPadding,
};
use serde::{Deserialize, Serialize};

/// The single all-`Option` authored partial (sim ⊕ render ⊕ seed). Sim fields
/// mirror the former `ConfigBuilder`; render fields mirror the startup
/// palette/charset/art-defaults resolution.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ProfileOverrides {
    // ── provenance / base selector ──
    pub preset: Option<Preset>,
    pub seed: Option<u64>,

    // ── sim levers (the sim-side authored partial) ──
    pub sensor_angle: Option<f32>,
    pub sensor_distance: Option<f32>,
    pub rotation_angle: Option<f32>,
    pub step_size: Option<f32>,
    pub decay_factor: Option<f32>,
    pub deposit_amount: Option<f32>,
    /// User-facing brightness GAIN (converted to white-point in resolve, as today).
    pub brightness: Option<f32>,
    pub diffusion_kernel: Option<DiffusionKernel>,
    pub diffusion_sigma: Option<f32>,
    pub time_scale: Option<f32>,
    pub population: Option<usize>,
    pub fps: Option<usize>,
    pub food_image_path: Option<String>,
    pub food_image_invert: Option<bool>,
    pub food_image_scale: Option<f32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attractors: Vec<AttractorArg>,
    pub attractor_strength: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub obstacles: Option<Vec<ObstacleArg>>,
    /// Ring of repelling obstacles along the border (`--border-ring`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_ring: Option<BorderRing>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub species: Vec<SpeciesArg>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub separate_species_trails: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub species_colors: bool,
    pub use_simd: Option<bool>,
    pub wind: Option<WindArg>,
    pub terrain: Option<String>,
    pub terrain_strength: Option<f32>,
    /// Inner-zone background hex: every cell inside the frame rect (simulation
    /// interior plus the frame matte).
    pub background_color_inner: Option<String>,
    /// Outer-zone background hex: every cell outside the frame rect.
    pub background_color_outer: Option<String>,
    /// Chrome accent hex (`--accent-color`). Unset, the accent is sampled from
    /// the palette.
    pub accent_color: Option<String>,
    /// Legacy single-zone `background_color` key. Accepted on read and folded
    /// into whichever of the pair is unset (so a specific key in the same file
    /// wins), then cleared — see
    /// [`ProfileOverrides::migrate_legacy_background`]. Never written back.
    #[serde(rename = "background_color", default, skip_serializing)]
    pub background_color_legacy: Option<String>,
    pub boundary_mode: Option<BoundaryMode>,
    #[serde(default, with = "serde_opt_window_frame")]
    pub window_frame: Option<WindowFrame>,
    pub chrome_style: Option<ChromeStyle>,
    pub transition_style: Option<TransitionStyle>,
    pub transition_tagline: Option<bool>,
    pub aspect: Option<Aspect>,
    pub window_padding: Option<WindowPadding>,
    pub frame_matte_cols: Option<usize>,
    pub frame_matte_rows: Option<usize>,
    pub show_status_bar: Option<bool>,
    pub min_sim_size: Option<TerminalSizeThreshold>,
    pub min_frame_size: Option<TerminalSizeThreshold>,
    pub respawn_interval: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub respawn_config: Option<crate::simulation::config::RespawnConfig>,
    pub decay_gamma: Option<f32>,
    pub diffuse_weight: Option<f32>,
    pub deposit_curve: Option<DepositCurve>,
    pub deposit_scale: Option<f32>,
    pub deposit_gamma: Option<f32>,
    pub deposit_cap: Option<f32>,

    // ── render levers (mirror startup resolution of palette, charset, art defaults) ──
    /// `Some` only when the CLI palette was explicitly set (see `palette_explicitly_set`).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "serde_opt_palette"
    )]
    pub palette: Option<Palette>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "serde_opt_charset"
    )]
    pub charset: Option<Charset>,
    pub color_aa: Option<AaStrength>,
    /// CLI `--palette-shift` (maps to hue_shift). `None` falls through to preset art.
    pub hue_shift: Option<f32>,
    /// Percentage override for BIGBANG's automatic palette shift.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bigbang_ring_share: Option<u8>,
    /// CLI `--normalize` (adaptive-brightness). `None` (CLI absent) falls through to
    /// preset art so a preset can default it ON; `Some(true)` forces it on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_normalize: Option<bool>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "serde_opt_intensity_mapping"
    )]
    pub intensity_mapping: Option<IntensityMapping>,
    pub palette_cycle: Option<PaletteCycle>,
    /// `Some` only when `--glyph-selection` was explicitly provided on the CLI.
    pub glyph_selection: Option<GlyphSelection>,
    /// `Some` only when `--glyph-edge-threshold` was explicitly provided on the CLI.
    pub glyph_edge_threshold: Option<f32>,
    pub temporal_color: Option<f32>,
    pub temporal_lag_frames: Option<f32>,
    pub temporal_mode: Option<TemporalMode>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "serde_opt_rgb_hex"
    )]
    pub temporal_accent: Option<RgbColor>,
    pub afterglow: Option<f32>,
    pub afterglow_rate: Option<f32>,

    // ── apply/persistence-only levers (NOT consumed by resolve_sim/resolve_render) ──
    /// Saved palette-reverse flag. Only written by `capture_overrides`; ignored by
    /// `resolve()`. `from_args` leaves this `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reverse_palette: Option<bool>,
    /// Saved palette-invert flag. Only written by `capture_overrides`; ignored by
    /// `resolve()`. `from_args` leaves this `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub invert_palette: Option<bool>,
    /// Saved food-persist flag. Only written by `capture_overrides`; ignored by
    /// `resolve()`. `from_args` leaves this `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub food_persist: Option<bool>,
    /// Apply/persist-only: full per-charset AA array for config save/load. NOT consumed by
    /// `resolve()` (the resolve-side `color_aa` single scalar is the CLI lever). When present,
    /// `RuntimeState::apply_color_aa_all` restores all slots from this Vec;
    /// the scalar `color_aa` is used as a fallback for the active charset only when this
    /// field is absent (back-compat for configs saved before this field was added).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color_aa_all: Option<Vec<AaStrength>>,

    // ── app-runtime levers (consumed by resolve_app; see AppRuntimeConfig) ──
    /// Preferred initial distribution of agents (resolves into `sim.preferred_init_mode`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub init_mode: Option<InitMode>,
    /// Number of warmup frames at simulation start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warmup_frames: Option<usize>,
    /// Skip the warmup phase entirely.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skip_warmup: Option<bool>,
    /// Brightness multiplier during warmup.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warmup_brightness_multiplier: Option<f32>,
    /// Enable automatic reset when the simulation collapses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_reset: Option<bool>,
    /// Entropy threshold below which the simulation is considered collapsed
    /// (brightness-value entropy is 0..8; healthy ~4-6, dead → 0).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_reset_entropy_threshold: Option<f32>,
    /// Number of frames the simulation must remain collapsed before auto-reset fires.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_reset_duration_frames: Option<usize>,
    /// Enable background grid rendering.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grid: Option<bool>,
    /// Visual style of the grid.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grid_style: Option<GridStyle>,
    /// Grid cell size (number of cells per dimension).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grid_size: Option<usize>,
    /// Grid line color (stored as hex string via serde helper).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "serde_opt_rgb_hex"
    )]
    pub grid_color: Option<RgbColor>,
    /// Base opacity of the grid (0.0–1.0).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grid_opacity: Option<f32>,
    /// Whether grid opacity adapts to trail density.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grid_adaptive: Option<bool>,
    /// Strength of persistent food attractors.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub food_persist_strength: Option<f32>,
    /// Radius of persistent food attractors.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub food_persist_radius: Option<f32>,
    /// Duration of food persistence in frames.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub food_persist_duration: Option<usize>,
}

impl ProfileOverrides {
    /// Fold a legacy `background_color` key into the inner/outer pair.
    ///
    /// The legacy key seeds both zones, but only where the file did not already
    /// carry the specific key — the same "specific beats general" rule the CLI
    /// applies to `--bg-color`. The legacy field is cleared afterwards, so it
    /// never round-trips back out and never affects dirty comparison.
    ///
    /// This is a one-way migration: files are upgraded on read, and `save`
    /// writes only the pair.
    pub(crate) fn migrate_legacy_background(&mut self) {
        let Some(legacy) = self.background_color_legacy.take() else {
            return;
        };
        if self.background_color_inner.is_none() {
            self.background_color_inner = Some(legacy.clone());
        }
        if self.background_color_outer.is_none() {
            self.background_color_outer = Some(legacy);
        }
    }

    /// Builds a `ProfileOverrides` from CLI args. Sim block mirrors the sim-field
    /// extraction that the former `ConfigBuilder::from_args` performed. Render block
    /// mirrors the palette/charset/art-defaults predicates from the startup resolution path.
    ///
    /// Returns `Err` on parse failures from invalid `--glyph-selection`, `--palette`,
    /// `--intensity-mapping`, `--palette-cycle-mode`, or `--temporal-accent`.
    pub(crate) fn from_args(args: &Args) -> Result<Self, String> {
        // Render: glyph — store the raw CLI-flag values separately so resolve_render
        // can apply them onto the PRESET's art.glyph exactly as glyph_config_parsed
        // does. Pre-parsing against GlyphConfig::default() would
        // make an explicit --glyph-edge-threshold 0.15 (== the default) indistinguishable
        // from "not set", silently dropping the override on presets with a different
        // default edge_threshold (e.g. Etching). Clamp edge_threshold here to mirror
        // the clamp inside glyph_config_parsed.
        let glyph_selection = args
            .glyph_selection
            .as_ref()
            .map(|s| s.parse::<GlyphSelection>())
            .transpose()?;
        let glyph_edge_threshold = args.glyph_edge_threshold.map(|t| t.clamp(0.0, 2.0));

        // Render: temporal_mode parsed from string, mirroring startup art-defaults resolution.
        // Uses a catch-all `_ => Hue` — never errors.
        let temporal_mode =
            args.temporal_mode
                .as_ref()
                .map(|m| match m.to_ascii_lowercase().as_str() {
                    "accent" => TemporalMode::Accent,
                    _ => TemporalMode::Hue,
                });

        // Render: temporal_accent parsed from hex string.
        let temporal_accent = args
            .temporal_accent
            .as_ref()
            .map(|hex| {
                u32::from_str_radix(hex.trim_start_matches('#'), 16)
                    .map(RgbColor::from_hex)
                    .map_err(|_| format!("invalid --temporal-accent hex: {hex}"))
            })
            .transpose()?;

        // Render: palette — Some only when explicitly set on CLI. Errors if the palette
        // name is not recognized.
        let palette = if args.palette_explicitly_set() {
            Some(args.palette()?)
        } else {
            None
        };

        // Render: palette_cycle — Some when either palette_cycles or palette_cycle_mode is set.
        // Errors if the cycle mode string is not recognized.
        let palette_cycle = if args.palette_cycles.is_some() || args.palette_cycle_mode.is_some() {
            // Build the PaletteCycle from CLI flags (same logic as startup art-defaults resolution).
            let mut pc = PaletteCycle::default();
            if let Some(n) = args.palette_cycles {
                pc.cycles = n;
            }
            if let Some(mode) = args.palette_cycle_mode_parsed()? {
                pc.mode = mode;
            }
            Some(pc)
        } else {
            None
        };

        // Render: intensity_mapping — Some when explicitly set on CLI.
        // Errors if the mapping string is not recognized.
        let intensity_mapping = if args.intensity_mapping.is_some() {
            Some(args.intensity_mapping()?)
        } else {
            None
        };

        Ok(Self {
            // SIM block: sim-field extraction (mirrors the former from_args sim block).
            preset: args.preset,
            seed: args.seed,
            sensor_angle: args.sensor_angle,
            sensor_distance: args.sensor_distance,
            rotation_angle: args.rotation_angle,
            step_size: args.step_size,
            decay_factor: args.decay_factor,
            deposit_amount: args.deposit_amount,
            brightness: args.brightness,
            diffusion_kernel: args.diffusion_kernel,
            diffusion_sigma: args.diffusion_sigma,
            time_scale: args.time_scale,
            population: args.population,
            fps: Some(args.fps),
            food_image_path: Some(args.food.clone()),
            food_image_invert: Some(args.food_invert),
            food_image_scale: Some(args.food_scale),
            attractors: args.attract.clone(),
            attractor_strength: args.attractor_strength,
            obstacles: if args.no_obstacles {
                Some(Vec::new())
            } else if args.obstacle.is_empty() {
                None
            } else {
                Some(args.obstacle.clone())
            },
            border_ring: args.border_ring.map(|mode| {
                let d = BorderRing::default();
                BorderRing {
                    mode,
                    radius: args.border_ring_radius.unwrap_or(d.radius),
                    gap: args.border_ring_gap.unwrap_or(d.gap),
                    strength: args.border_ring_strength.unwrap_or(d.strength),
                }
            }),
            species: args.species_list().to_vec(),
            separate_species_trails: args.separate_species_trails_enabled(),
            species_colors: args.species_colors_enabled(),
            use_simd: Some(!args.simd_off),
            wind: args.wind.clone(),
            terrain: args.terrain.clone(),
            terrain_strength: args.terrain_strength,
            background_color_inner: args.bg_color_inner(),
            background_color_outer: args.bg_color_outer(),
            accent_color: args.accent_color.clone(),
            background_color_legacy: None,
            boundary_mode: args.boundary_mode,
            window_frame: args.window_frame,
            chrome_style: if args.fullscreen {
                Some(ChromeStyle::Fullscreen)
            } else {
                args.chrome_style
            },
            transition_style: args.transition,
            transition_tagline: if args.transition_tagline {
                Some(true)
            } else {
                None
            },
            aspect: args.aspect,
            window_padding: args.window_padding,
            frame_matte_cols: args.frame_matte_cols,
            frame_matte_rows: args.frame_matte_rows,
            show_status_bar: if args.show_status_bar {
                Some(true)
            } else {
                None
            },
            min_sim_size: args.min_sim_size,
            min_frame_size: args.min_frame_size,
            respawn_interval: args.respawn_interval,
            respawn_config: None,
            decay_gamma: args.decay_gamma,
            diffuse_weight: args.diffuse_weight,
            deposit_curve: args.deposit_curve,
            deposit_scale: args.deposit_scale,
            deposit_gamma: args.deposit_gamma,
            deposit_cap: args.deposit_cap,

            // RENDER block: palette, charset, art defaults (temporal, glyph, afterglow, etc.).
            palette,
            charset: args.charset_parsed().ok().flatten(),
            color_aa: args.color_aa,
            hue_shift: args.palette_shift,
            bigbang_ring_share: args.bigbang_ring_share,
            // None-on-absent: emitting Some(false) would shadow a preset's
            // default-ON. `capture_overrides` serializes the explicit live value.
            auto_normalize: if args.auto_normalize {
                Some(true)
            } else {
                None
            },
            intensity_mapping,
            palette_cycle,
            glyph_selection,
            glyph_edge_threshold,
            temporal_color: args.temporal_color,
            temporal_lag_frames: args.temporal_lag,
            temporal_mode,
            temporal_accent,
            afterglow: args.afterglow,
            afterglow_rate: args.afterglow_rate,

            // apply/persistence-only levers — from_args leaves these None (they are
            // not CLI-resolution levers; only capture_overrides / TOML serde sets them).
            reverse_palette: None,
            invert_palette: None,
            food_persist: None,
            color_aa_all: None,

            // app-runtime levers — read directly from args.* (the real CLI field names).
            init_mode: args.init,
            warmup_frames: Some(args.warmup_frames),
            skip_warmup: Some(args.skip_warmup),
            warmup_brightness_multiplier: Some(args.warmup_brightness_multiplier),
            auto_reset: if args.auto_reset { Some(true) } else { None },
            auto_reset_entropy_threshold: args.collapse_entropy_threshold,
            auto_reset_duration_frames: Some(args.collapse_duration_frames),
            grid: Some(args.grid),
            grid_style: args.grid_style.parse::<GridStyle>().ok(),
            grid_size: Some(args.grid_size),
            grid_color: {
                let hex = args.grid_color.trim_start_matches('#');
                u32::from_str_radix(hex, 16).ok().map(RgbColor::from_hex)
            },
            grid_opacity: Some(args.grid_opacity),
            grid_adaptive: Some(args.grid_adaptive),
            food_persist_strength: Some(args.food_persist_strength),
            food_persist_radius: Some(args.food_persist_radius),
            food_persist_duration: Some(args.food_persist_duration),
        })
    }

    /// Classifies the overrides as a bare preset vs. a CLI-customised invocation.
    ///
    /// Returns `Some(preset)` when this `ProfileOverrides` carries only a preset
    /// selector (no seed pin, no other field set beyond what `--preset <p>` alone
    /// would produce). Returns `None` for any CLI that adds sim/render overrides or
    /// pins a seed — those are `StartupCli`.
    ///
    /// `template` must be built from `ProfileOverrides::from_args(&Args { preset:
    /// self.preset, ..Args::default() })` so the comparison is between "what `--preset
    /// <p>` alone produces" vs "what the actual launch CLI produced".
    pub(crate) fn bare_preset_against(&self, template: &ProfileOverrides) -> Option<Preset> {
        let p = self.preset?;
        if self.seed.is_none() && self == template {
            Some(p)
        } else {
            None
        }
    }

    /// Resolve to a concrete `Profile`. Byte-identical to the legacy startup
    /// two-call path (sim assemble → render resolution → validation).
    pub(crate) fn resolve(&self) -> Result<Profile, String> {
        let sim = self.resolve_sim().map_err(|e| e.to_string())?;
        // Validation parity: Profile::resolve_from_args calls validate() after assemble().
        // Keep the exact same call: crate::validation::Validatable::validate(&sim).
        crate::validation::Validatable::validate(&sim).map_err(|e| e.to_string())?;
        let render = self.resolve_render()?;
        let app = self.resolve_app();
        Ok(Profile {
            sim,
            render,
            app,
            seed: self.seed,
        })
    }

    /// Resolve the app-runtime levers into an `AppRuntimeConfig`.
    ///
    /// Each field falls back to its `AppRuntimeConfig::default()` when not set.
    pub(crate) fn resolve_app(&self) -> AppRuntimeConfig {
        let d = AppRuntimeConfig::default();
        let preset_app = self
            .preset
            .map(crate::preset_app_defaults::PresetAppDefaults::from)
            .unwrap_or_default();
        AppRuntimeConfig {
            warmup_frames: self.warmup_frames.unwrap_or(d.warmup_frames),
            skip_warmup: self.skip_warmup.unwrap_or(d.skip_warmup),
            warmup_brightness_multiplier: self
                .warmup_brightness_multiplier
                .unwrap_or(d.warmup_brightness_multiplier),
            auto_reset: self.auto_reset.unwrap_or(preset_app.auto_reset),
            auto_reset_entropy_threshold: self
                .auto_reset_entropy_threshold
                .unwrap_or(preset_app.entropy_threshold),
            auto_reset_duration_frames: self
                .auto_reset_duration_frames
                .unwrap_or(d.auto_reset_duration_frames),
            grid: self.grid.unwrap_or(d.grid),
            grid_style: self.grid_style.unwrap_or(d.grid_style),
            grid_size: self.grid_size.unwrap_or(d.grid_size),
            grid_color: self.grid_color.unwrap_or(d.grid_color),
            grid_opacity: self.grid_opacity.unwrap_or(d.grid_opacity),
            grid_adaptive: self.grid_adaptive.unwrap_or(d.grid_adaptive),
            food_persist_strength: self
                .food_persist_strength
                .unwrap_or(d.food_persist_strength),
            food_persist_radius: self.food_persist_radius.unwrap_or(d.food_persist_radius),
            food_persist_duration: self
                .food_persist_duration
                .unwrap_or(d.food_persist_duration),
        }
    }

    /// Resolves the sim-side `ProfileOverrides` fields into a `SimConfig`.
    /// Same order and special cases as the former assemble path; only field
    /// access source changed (`self.<field>` instead of builder fields).
    fn resolve_sim(&self) -> Result<SimConfig, crate::error::ValidationError> {
        use crate::config_defaults::population;
        use crate::preset_sim_defaults::PresetSimDefaults;
        use crate::simulation::config::{Attractor, SpeciesConfig, TerrainType, Wind};

        // No validation here — caller validates the assembled config once.

        // Start with preset or default
        let mut config = if let Some(preset) = self.preset {
            SimConfig::from(preset)
        } else {
            SimConfig::default()
        };

        // Apply overrides
        if let Some(v) = self.sensor_angle {
            config.sensor_angle = v;
        }
        if let Some(v) = self.sensor_distance {
            config.sensor_distance = v;
        }
        if let Some(v) = self.rotation_angle {
            config.rotation_angle = v;
        }
        if let Some(v) = self.step_size {
            config.step_size = v;
        }
        if let Some(v) = self.decay_factor {
            config.decay_factor = v;
        }
        if let Some(gain) = self.brightness {
            // CLI exposes a user-facing brightness gain; the engine stores a
            // normalization white-point that it divides by. Convert here so the
            // internal representation stays a white-point.
            config.max_brightness = crate::config_defaults::trail::white_point_from_gain(gain);
        }
        if let Some(v) = self.deposit_amount {
            config.deposit_amount = v;
        }

        // Food image settings
        if let Some(ref path) = self.food_image_path {
            config.food_image_path = Some(path.clone());
        }
        if let Some(invert) = self.food_image_invert {
            config.food_image_invert = invert;
        }
        if let Some(scale) = self.food_image_scale {
            config.food_image_scale = scale;
        }

        // Diffusion settings
        if let Some(kernel) = self.diffusion_kernel {
            config.diffusion_kernel = kernel;
        }
        if let Some(sigma) = self.diffusion_sigma {
            config.diffusion_sigma = sigma;
        }

        // Decay gamma (override only when explicitly set; else keep preset/default)
        if let Some(g) = self.decay_gamma {
            config.decay_gamma = g;
        }

        // Diffuse weight (Lague blend) — override only when explicitly set
        if let Some(w) = self.diffuse_weight {
            config.diffuse_weight = w;
        }

        // Deposit curve knobs (override only when explicitly set)
        if let Some(c) = self.deposit_curve {
            config.deposit_curve = c;
        }
        if let Some(s) = self.deposit_scale {
            config.deposit_scale = s;
        }
        if let Some(g) = self.deposit_gamma {
            config.deposit_gamma = g;
        }
        if let Some(cap) = self.deposit_cap {
            config.deposit_cap = cap;
        }

        // Time scale
        if let Some(scale) = self.time_scale {
            config.time_scale = scale;
        }

        // BIGBANG always diffuses at reference cadence, even on fast displays.
        if self.preset != Some(Preset::BigBang)
            && matches!(self.fps, Some(60..))
            && self.diffusion_kernel.is_none()
            && self.diffusion_sigma.is_none()
        {
            config.diffusion_kernel = DiffusionKernel::Gaussian;
            config.diffusion_sigma = 0.5;
        }

        // Attractors: CLI overrides; absent --attract, the preset's survive.
        if !self.attractors.is_empty() {
            config.attractors = self
                .attractors
                .iter()
                .map(|a| Attractor::new(a.x, a.y, a.strength))
                .collect();
        }

        if let Some(strength) = self.attractor_strength {
            config.attractor_strength = strength;
        }

        if let Some(obs) = &self.obstacles {
            config.obstacles = obs.iter().map(|o| o.obstacle.clone()).collect();
        }
        let _ = config.load_obstacle_masks();

        // Border ring: stored as a spec; the Simulation expands it once it knows
        // the grid size.
        if let Some(ring) = self.border_ring {
            config.border_ring = Some(ring);
        }

        // Separate trails: CLI/species-colors force-on; absent both, preset survives.
        if self.separate_species_trails || self.species_colors {
            config.separate_species_trails = true;
        }

        if let Some(use_simd) = self.use_simd {
            config.use_simd = use_simd;
        }

        if !self.species.is_empty() {
            // User explicitly provided species
            config.species_configs = self
                .species
                .iter()
                .map(|s| SpeciesConfig {
                    name: s.name.clone(),
                    count: s.count,
                    sensor_angle: s.sensor_angle,
                    rotation_angle: s.rotation_angle,
                    step_size: s.step_size,
                    deposit_amount: s.deposit_amount,
                    color: s.color,
                    trail_modulation: s.trail_modulation,
                })
                .collect();
        } else if self.preset.is_none() {
            // Only use default/CLI-overridden single species if NOT using a preset
            use crate::render::palette::RgbColor;
            config.species_configs = vec![SpeciesConfig {
                name: "default".to_string(),
                count: self.population.unwrap_or(population::DEFAULT_POPULATION),
                sensor_angle: self.sensor_angle.unwrap_or(config.sensor_angle),
                rotation_angle: self.rotation_angle.unwrap_or(config.rotation_angle),
                step_size: self.step_size.unwrap_or(config.step_size),
                deposit_amount: self.deposit_amount.unwrap_or(config.deposit_amount),
                color: RgbColor::from_hex(0x228b22),
                trail_modulation: None,
            }];
        } else if let Some(preset_species) = config.species_configs.first_mut() {
            // If using a preset, allow overriding the FIRST species' properties with CLI args if
            // provided
            if let Some(pop) = self.population {
                preset_species.count = pop;
            }
            if let Some(sa) = self.sensor_angle {
                preset_species.sensor_angle = sa;
            }
            if let Some(ra) = self.rotation_angle {
                preset_species.rotation_angle = ra;
            }
            if let Some(ss) = self.step_size {
                preset_species.step_size = ss;
            }
            if let Some(da) = self.deposit_amount {
                preset_species.deposit_amount = da;
            }
        }

        // Wind: CLI overrides; absent the flag, the preset's wind survives.
        if let Some(ref w) = self.wind {
            config.wind = Some(Wind::new(w.dx, w.dy));
        }

        // Terrain
        if let Some(ref terrain_str) = self.terrain {
            config.terrain = terrain_str.parse::<TerrainType>().map_err(|_| {
                crate::error::ValidationError::custom(format!(
                    "invalid terrain type: {terrain_str}"
                ))
            })?;
        }
        if let Some(strength) = self.terrain_strength {
            config.terrain_strength = strength;
        }

        // Background colors: CLI overrides; absent the flag, the preset's bg
        // survives. The two zones resolve independently, so passing only one
        // leaves the other at whatever the preset layer supplied.
        if let Some(ref bg) = self.background_color_inner {
            config.background_color_inner = Some(bg.clone());
        }
        if let Some(ref bg) = self.background_color_outer {
            config.background_color_outer = Some(bg.clone());
        }

        // Accent: CLI overrides; absent the flag the field stays unset and the
        // chrome keeps sampling the palette.
        if let Some(ref accent) = self.accent_color {
            config.accent_color = Some(accent.clone());
        }

        // Boundary mode: preset suggests (via PresetSimDefaults), CLI overrides.
        // The preset layer goes first so an explicit --boundary-mode still wins.
        if let Some(preset) = self.preset {
            config.boundary_mode = PresetSimDefaults::from(preset).boundary_mode;
        }
        if let Some(mode) = self.boundary_mode {
            config.boundary_mode = mode;
        }

        // Window frame mode
        if let Some(mode) = self.window_frame {
            config.window_frame = mode;
        }

        // Chrome style, aspect, padding, status bar, size thresholds
        if let Some(cs) = self.chrome_style {
            config.chrome_style = cs;
        }
        if let Some(ts) = self.transition_style {
            config.transition_style = ts;
        }
        if let Some(v) = self.transition_tagline {
            config.transition_tagline = v;
        }
        if let Some(a) = self.aspect {
            config.aspect = a;
        }
        if let Some(p) = self.window_padding {
            config.window_padding = p;
        }
        if let Some(c) = self.frame_matte_cols {
            config.frame_matte_cols = c;
        }
        if let Some(r) = self.frame_matte_rows {
            config.frame_matte_rows = r;
        }
        if let Some(v) = self.show_status_bar {
            config.show_status_bar = v;
        }
        if let Some(t) = self.min_sim_size {
            config.min_sim_size = t;
        }
        if let Some(t) = self.min_frame_size {
            config.min_frame_size = t;
        }

        // Respawn configuration
        // Apply the full config first (from save/load capture_overrides), then let
        // the CLI --respawn-interval scalar win on top if present.
        if let Some(rc) = self.respawn_config {
            config.respawn_config = rc;
        }
        if let Some(interval) = self.respawn_interval {
            config.respawn_config.interval = interval;
        }

        // init_mode: CLI --init overrides; absent the flag, the preset's preferred_init_mode
        // survives (or stays None if neither preset nor CLI sets it).
        config.preferred_init_mode = self.init_mode.or(config.preferred_init_mode);

        Ok(config)
    }

    /// Resolves render fields into a `ResolvedRenderConfig`, mirroring what the
    /// old startup two-call path (art-defaults → render-config resolution) computed.
    /// Reads `self` render fields instead of `Args` fields.
    fn resolve_render(&self) -> Result<ResolvedRenderConfig, String> {
        use crate::render::charset::ALL_CHARSETS;
        use crate::render_art_defaults::RenderArtDefaults;

        // ── art defaults: build from preset then apply per-field overrides ──
        let mut art = match self.preset {
            Some(preset) => RenderArtDefaults::from(preset),
            None => RenderArtDefaults::default(),
        };
        if let Some(ref im) = self.intensity_mapping {
            art.intensity_mapping = im.clone();
        }
        if let Some(ref pc) = self.palette_cycle {
            art.palette_cycle = *pc;
        }
        // Mirror glyph_config_parsed(art.glyph): only apply when at least one
        // glyph CLI flag was explicitly provided.
        if self.glyph_selection.is_some() || self.glyph_edge_threshold.is_some() {
            if let Some(sel) = self.glyph_selection {
                art.glyph.selection = Some(sel);
            }
            if let Some(t) = self.glyph_edge_threshold {
                // Already clamped in from_args; applied unconditionally.
                art.glyph.edge_threshold = t;
            }
        }
        if let Some(c) = self.temporal_color {
            art.temporal_color = c;
        }
        if let Some(l) = self.temporal_lag_frames {
            art.temporal_lag_frames = l;
        }
        if let Some(m) = self.temporal_mode {
            art.temporal_mode = m;
        }
        if let Some(accent) = self.temporal_accent {
            art.temporal_accent = Some(accent);
        }
        if let Some(a) = self.afterglow {
            art.afterglow = a;
        }
        if let Some(r) = self.afterglow_rate {
            art.afterglow_rate = r;
        }
        // Validate afterglow ranges (same bounds as the startup resolution path).
        crate::validation::rules::AFTERGLOW
            .validate_f32(art.afterglow)
            .map_err(|e| e.to_string())?;
        crate::validation::rules::AFTERGLOW_RATE
            .validate_f32(art.afterglow_rate)
            .map_err(|e| e.to_string())?;

        // ── resolve palette, charset, color-AA from art + overrides ──
        let palette = if let Some(ref p) = self.palette {
            // CLI explicitly set
            p.clone()
        } else {
            // Fallback: art.palette else the default-palette name. We parse
            // DEFAULT_PALETTE_NAME rather than hard-coding Palette::Moss so this
            // stays correct if the default is changed.
            // Invariant: crate::config_defaults::palette::DEFAULT_PALETTE_NAME == "moss"
            // → parse always succeeds; Palette::Moss is a safe fallback.
            art.palette.unwrap_or_else(|| {
                use crate::render::palette::PALETTES;
                PALETTES
                    .iter()
                    .find(|spec| {
                        spec.name.eq_ignore_ascii_case(
                            crate::config_defaults::palette::DEFAULT_PALETTE_NAME,
                        )
                    })
                    .map(|spec| spec.palette.clone())
                    .unwrap_or(crate::cli::Palette::Moss)
            })
        };
        let charset = self
            .charset
            .clone()
            .or(art.charset)
            .unwrap_or_else(|| ALL_CHARSETS[0].clone());
        let charset_index = ALL_CHARSETS.iter().position(|c| c == &charset).unwrap_or(0);
        let color_aa = self
            .color_aa
            .or(art.color_aa)
            .unwrap_or(crate::config_defaults::DEFAULT_COLOR_AA[charset_index]);
        let hue_shift = self.hue_shift.unwrap_or(art.hue_shift);
        if self.bigbang_ring_share.is_some_and(|share| share > 100) {
            return Err("BIGBANG ring share must be between 0 and 100".into());
        }
        let ring_share_percent = art
            .ring_share_percent
            .filter(|_| self.hue_shift.is_none())
            .map(|default| self.bigbang_ring_share.unwrap_or(default));
        let auto_normalize = self.auto_normalize.or(art.auto_normalize).unwrap_or(false);
        Ok(ResolvedRenderConfig {
            palette,
            charset,
            color_aa,
            hue_shift,
            ring_share_percent,
            auto_normalize,
            intensity_mapping: art.intensity_mapping,
            palette_cycle: art.palette_cycle,
            glyph: art.glyph,
            temporal_color: art.temporal_color,
            temporal_lag_frames: art.temporal_lag_frames,
            temporal_mode: art.temporal_mode,
            temporal_accent: art.temporal_accent,
            afterglow: art.afterglow,
            afterglow_rate: art.afterglow_rate,
        })
    }
}

/// Canonical projection of a [`ProfileOverrides`] — exactly what is observable in
/// a running session and persisted by a config save. Used for dirty-state detection
/// ([P1]): `dirty = project(capture_live) != project(active_overrides)`.
///
/// Resolved [`Profile`] equality is the WRONG comparison: it omits
/// `reverse/invert/food_persist`, collapses `color_aa` to a single scalar (dropping
/// the per-charset array), and keeps a raw `hue_shift` that the runtime only ever
/// exposes through a coarse [`PaletteShiftSpeed`] bucket. `Canonical` adds those
/// apply-only flags back, reproduces `apply_color_aa_all` semantics as a resolved
/// array, and replaces raw `hue_shift` with its observable bucket — so both sides
/// compare on exactly the levers a session can change and save.
#[cfg(feature = "terminal")]
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Canonical {
    sim: SimConfig,
    /// Resolved render config with raw `hue_shift` zeroed (the bucket carries it).
    render: ResolvedRenderConfig,
    app: AppRuntimeConfig,
    reverse: bool,
    invert: bool,
    food_persist: bool,
    /// Resolved per-charset AA array (reproduces `apply_color_aa_all` priority).
    color_aa: [AaStrength; crate::render::charset::NUM_CHARSETS],
    /// Bucketed observable form of `render.hue_shift`.
    shift_speed: crate::terminal::state::PaletteShiftSpeed,
}

/// Projects a [`ProfileOverrides`] into its [`Canonical`] form (see [`Canonical`]).
///
/// Returns `Err` when the overrides fail to resolve — callers treat a resolve
/// error as "prompt" rather than silently discarding live edits.
#[cfg(feature = "terminal")]
pub(crate) fn project(ov: &ProfileOverrides) -> Result<Canonical, String> {
    use crate::render::charset::ALL_CHARSETS;
    use crate::terminal::state::palette_shift_speed_of;

    let p = ov.resolve()?;
    // Bucket the resolved hue_shift via the SAME map apply_render_config uses, then
    // zero the raw value so only the bucket participates in the compare.
    let shift_speed = palette_shift_speed_of(p.render.hue_shift);
    let mut render = p.render.clone();
    render.hue_shift = 0.0;

    // `trail_modulation` is set by the preset layer (SpeciesConfig). It now
    // round-trips through capture (`SpeciesArg.trail_modulation`), but it is not
    // runtime-editable (no keybind mutates a species' trail_modulation), so it
    // can never legitimately drive the dirty guard.  Normalise it to None on BOTH
    // sides before the comparison so the guard stays blind to this field — only
    // Slime/Vines/Smoke/Vortex36/DynamicTendrils carry `Some(_)`, and a clean
    // swap to one of them must not read dirty.
    let mut sim = p.sim;
    for sc in sim.species_configs.iter_mut() {
        sc.trail_modulation = None; // un-capturable + not runtime-editable
    }

    // `respawn_config` now round-trips through capture/resolve for save/load
    // (capture_overrides serializes the full struct; resolve_sim applies it before
    // the scalar interval override).  It is still normalized here for the dirty
    // comparison because it is not runtime-editable (no keybind mutates it), so a
    // clean swap to a preset that sets it must not read dirty, and startup overrides
    // carry None while capture carries Some.
    sim.respawn_config = Default::default();

    // `constellation_restamp_floor` is set by the Constellation preset's sim-default
    // layer, but it has no `ProfileOverrides` field (capture can't read it back) and
    // is not runtime-editable. Capture therefore projects it to its default while a
    // clean Constellation swap resolves it to the preset value, making the swap read
    // falsely dirty. Normalize on BOTH sides so the guard stays blind to it.
    sim.constellation_restamp_floor = Default::default();

    // Reproduce apply_color_aa_all priority EXACTLY ([P1]):
    //   1. full per-charset array if color_aa_all present,
    //   2. else the FULLY RESOLVED color_aa on the RESOLVED charset's slot over defaults.
    // We use `p.render.color_aa` (not the raw `ov.color_aa` scalar) because resolve()
    // already merged scalar ⊕ preset-art ⊕ charset-default. Using the raw scalar would
    // make a clean preset-only swap dirty when the preset's art layer sets color_aa but
    // no scalar override is captured (e.g. Slime: charset=Quadrant, art color_aa=Strong).
    let color_aa = {
        let mut arr = crate::config_defaults::DEFAULT_COLOR_AA;
        if let Some(ref all) = ov.color_aa_all {
            for (slot, aa) in arr.iter_mut().zip(all.iter()) {
                *slot = *aa;
            }
        } else {
            let idx = ALL_CHARSETS
                .iter()
                .position(|c| *c == p.render.charset)
                .unwrap_or(0);
            arr[idx] = p.render.color_aa;
        }
        arr
    };

    Ok(Canonical {
        sim,
        render,
        app: p.app,
        reverse: ov.reverse_palette.unwrap_or(false),
        invert: ov.invert_palette.unwrap_or(false),
        food_persist: ov.food_persist.unwrap_or(false),
        color_aa,
        shift_speed,
    })
}

/// Deterministic dump of the assembled sim-relevant fields.
/// Used by the preset-config snapshot net (tests/preset_config_snapshot.rs).
pub(crate) fn dump_sim_config(config: &crate::simulation::config::SimConfig) -> String {
    use std::fmt::Write;
    let mut s = String::new();
    let _ = writeln!(s, "sensor_angle={:?}", config.sensor_angle);
    let _ = writeln!(s, "sensor_distance={:?}", config.sensor_distance);
    let _ = writeln!(s, "rotation_angle={:?}", config.rotation_angle);
    let _ = writeln!(s, "step_size={:?}", config.step_size);
    let _ = writeln!(s, "decay_factor={:?}", config.decay_factor);
    let _ = writeln!(s, "deposit_amount={:?}", config.deposit_amount);
    let _ = writeln!(s, "diffusion_kernel={:?}", config.diffusion_kernel);
    let _ = writeln!(s, "diffusion_sigma={:?}", config.diffusion_sigma);
    let _ = writeln!(s, "max_brightness={:?}", config.max_brightness);
    let _ = writeln!(s, "decay_gamma={:?}", config.decay_gamma);
    let _ = writeln!(s, "diffuse_weight={:?}", config.diffuse_weight);
    let _ = writeln!(s, "deposit_curve={:?}", config.deposit_curve);
    let _ = writeln!(s, "deposit_scale={:?}", config.deposit_scale);
    let _ = writeln!(s, "deposit_gamma={:?}", config.deposit_gamma);
    let _ = writeln!(s, "deposit_cap={:?}", config.deposit_cap);
    let _ = writeln!(s, "boundary_mode={:?}", config.boundary_mode);
    let _ = writeln!(s, "preferred_init_mode={:?}", config.preferred_init_mode);
    let _ = writeln!(s, "wind={:?}", config.wind);
    // Two lines, always emitted even when the values are equal, so the snapshot
    // shows each zone independently.
    let _ = writeln!(
        s,
        "background_color_inner={:?}",
        config.background_color_inner
    );
    let _ = writeln!(
        s,
        "background_color_outer={:?}",
        config.background_color_outer
    );
    let _ = writeln!(s, "accent_color={:?}", config.accent_color);
    let _ = writeln!(s, "obstacles={:?}", config.obstacles);
    let _ = writeln!(s, "attractors={:?}", config.attractors);
    let _ = writeln!(
        s,
        "separate_species_trails={:?}",
        config.separate_species_trails
    );
    let _ = writeln!(s, "sampling_mode={:?}", config.sampling_mode);
    let _ = writeln!(s, "respawn_config={:?}", config.respawn_config);
    for (i, sp) in config.species_configs.iter().enumerate() {
        let _ = writeln!(
            s,
            "species[{i}]: name={:?} count={} sa={:?} ra={:?} ss={:?} da={:?} color={:?} mod={}",
            sp.name,
            sp.count,
            sp.sensor_angle,
            sp.rotation_angle,
            sp.step_size,
            sp.deposit_amount,
            sp.color,
            sp.trail_modulation.is_some()
        );
        if let Some(ref m) = sp.trail_modulation {
            let _ = writeln!(s, "  modulation={m:?}");
        }
    }
    s
}

// ── serde helpers for fields needing custom (de)serialization ──

/// Serde module for `Option<RgbColor>` serialized as a `"rrggbb"` hex string.
mod serde_opt_rgb_hex {
    use crate::render::palette::RgbColor;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(color: &Option<RgbColor>, s: S) -> Result<S::Ok, S::Error> {
        match color {
            Some(c) => format!("{:02x}{:02x}{:02x}", c.r, c.g, c.b).serialize(s),
            None => s.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<RgbColor>, D::Error> {
        let hex = String::deserialize(d)?;
        let hex = hex.trim_start_matches('#');
        let v = u32::from_str_radix(hex, 16).map_err(serde::de::Error::custom)?;
        Ok(Some(RgbColor::from_hex(v)))
    }
}

/// Serde module for `Option<Palette>`.
/// Built-in palettes serialize as their lowercase name (e.g. `"heat"`, `"moss"`).
/// `Custom` serializes as `"custom:#rrggbb,#rrggbb,..."`.
mod serde_opt_palette {
    use crate::render::palette::{Palette, RgbColor, PALETTES};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(p: &Option<Palette>, s: S) -> Result<S::Ok, S::Error> {
        match p {
            None => s.serialize_none(),
            Some(Palette::Custom(colors)) => {
                let parts: Vec<String> = colors
                    .iter()
                    .map(|c| format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b))
                    .collect();
                format!("custom:{}", parts.join(",")).serialize(s)
            }
            Some(p) => {
                let name = PALETTES
                    .iter()
                    .find(|spec| &spec.palette == p)
                    .map(|spec| spec.name)
                    .ok_or_else(|| {
                        serde::ser::Error::custom(format!("palette not in PALETTES: {:?}", p))
                    })?;
                name.to_lowercase().serialize(s)
            }
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Palette>, D::Error> {
        let s = String::deserialize(d)?;
        if let Some(rest) = s.strip_prefix("custom:") {
            // Parse comma-separated hex colors
            if rest.is_empty() {
                return Ok(Some(Palette::Custom(vec![])));
            }
            let colors: Result<Vec<RgbColor>, _> = rest
                .split(',')
                .map(|hex| {
                    let hex = hex.trim_start_matches('#');
                    u32::from_str_radix(hex, 16)
                        .map(RgbColor::from_hex)
                        .map_err(|e| serde::de::Error::custom(format!("invalid hex color: {e}")))
                })
                .collect();
            return Ok(Some(Palette::Custom(colors?)));
        }
        PALETTES
            .iter()
            .find(|spec| spec.name.eq_ignore_ascii_case(&s))
            .map(|spec| Some(spec.palette.clone()))
            .ok_or_else(|| serde::de::Error::custom(format!("unknown palette: {s}")))
    }
}

/// Serde module for `Option<Charset>`.
/// Named charsets serialize as lowercase tokens (`"halfblock"`, `"braille"`, etc.).
/// `CustomAscii` serializes as `"custom:<chars>"`.
mod serde_opt_charset {
    use crate::render::charset::Charset;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(c: &Option<Charset>, s: S) -> Result<S::Ok, S::Error> {
        match c {
            None => s.serialize_none(),
            Some(Charset::CustomAscii(chars)) => {
                let encoded: String = chars.iter().collect();
                format!("custom:{encoded}").serialize(s)
            }
            Some(c) => {
                let name = match c {
                    Charset::HalfBlock => "halfblock",
                    Charset::HalfBlockDual => "halfblockdual",
                    Charset::Ascii => "ascii",
                    Charset::Braille => "braille",
                    Charset::Quadrant => "quadrant",
                    Charset::Shade => "shade",
                    Charset::Points => "points",
                    Charset::Sculpted => "sculpted",
                    Charset::CustomAscii(_) => unreachable!(),
                };
                name.serialize(s)
            }
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Charset>, D::Error> {
        let s = String::deserialize(d)?;
        if let Some(rest) = s.strip_prefix("custom:") {
            return Ok(Some(Charset::from_custom_string(rest)));
        }
        let charset = match s.as_str() {
            "halfblock" => Charset::HalfBlock,
            "halfblockdual" => Charset::HalfBlockDual,
            "ascii" => Charset::Ascii,
            "braille" => Charset::Braille,
            "quadrant" => Charset::Quadrant,
            "shade" => Charset::Shade,
            "points" => Charset::Points,
            "sculpted" => Charset::Sculpted,
            other => {
                return Err(serde::de::Error::custom(format!(
                    "unknown charset: {other}"
                )))
            }
        };
        Ok(Some(charset))
    }
}

/// Serde module for `Option<IntensityMapping>`.
///
/// Serializes as a TOML inline table with `name`, and optional `base`, `gamma`, `levels`
/// fields matching the `config_manager.rs` format. Perlin and split mappings are lossy
/// (serialized as nothing = deserializes to `None`).
mod serde_opt_intensity_mapping {
    use crate::render::palette::{IntensityMapping, MappingFunction};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[derive(Serialize, Deserialize)]
    struct Proxy {
        name: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        base: Option<f32>,
        #[serde(skip_serializing_if = "Option::is_none")]
        gamma: Option<f32>,
        #[serde(skip_serializing_if = "Option::is_none")]
        levels: Option<u8>,
    }

    pub fn serialize<S: Serializer>(m: &Option<IntensityMapping>, s: S) -> Result<S::Ok, S::Error> {
        let mapping = match m {
            None => return s.serialize_none(),
            Some(m) => m,
        };
        // Extract name + params from the single-segment case (multi-segment is lossy).
        let proxy = if mapping.segments().len() == 1 {
            match &mapping.segments()[0].function {
                MappingFunction::Linear => Some(Proxy {
                    name: "linear".to_string(),
                    base: None,
                    gamma: None,
                    levels: None,
                }),
                MappingFunction::Logarithmic { base } => Some(Proxy {
                    name: "logarithmic".to_string(),
                    base: Some(*base),
                    gamma: None,
                    levels: None,
                }),
                MappingFunction::Exponential { base } => Some(Proxy {
                    name: "exponential".to_string(),
                    base: Some(*base),
                    gamma: None,
                    levels: None,
                }),
                MappingFunction::Power { gamma } => Some(Proxy {
                    name: "power".to_string(),
                    base: None,
                    gamma: Some(*gamma),
                    levels: None,
                }),
                MappingFunction::SquareRoot => Some(Proxy {
                    name: "sqrt".to_string(),
                    base: None,
                    gamma: None,
                    levels: None,
                }),
                MappingFunction::Square => Some(Proxy {
                    name: "square".to_string(),
                    base: None,
                    gamma: None,
                    levels: None,
                }),
                MappingFunction::Sigmoid { steepness } => Some(Proxy {
                    name: "sigmoid".to_string(),
                    base: Some(*steepness),
                    gamma: None,
                    levels: None,
                }),
                MappingFunction::Smoothstep => Some(Proxy {
                    name: "smoothstep".to_string(),
                    base: None,
                    gamma: None,
                    levels: None,
                }),
                MappingFunction::Quantize { levels } => Some(Proxy {
                    name: "quantize".to_string(),
                    base: None,
                    gamma: None,
                    levels: Some(*levels),
                }),
                // Perlin is lossy — cannot faithfully round-trip via this format.
                MappingFunction::Perlin { .. } => None,
            }
        } else {
            // Multi-segment (e.g. linear_log_split) is lossy.
            None
        };
        match proxy {
            Some(p) => p.serialize(s),
            None => s.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<Option<IntensityMapping>, D::Error> {
        use crate::render::palette::{MappingFunction, MappingSegment};
        let proxy = Proxy::deserialize(d)?;
        let unit_seg = |function: MappingFunction| -> Option<IntensityMapping> {
            IntensityMapping::new(vec![MappingSegment {
                start: 0.0,
                end: 1.0,
                function,
            }])
            .ok()
        };
        let mapping = match proxy.name.as_str() {
            "linear" => Some(IntensityMapping::linear()),
            "logarithmic" | "log" => {
                Some(IntensityMapping::logarithmic(proxy.base.unwrap_or(10.0)))
            }
            "exponential" | "exp" => {
                Some(IntensityMapping::exponential(proxy.base.unwrap_or(10.0)))
            }
            "power" | "pow" => Some(IntensityMapping::power(proxy.gamma.unwrap_or(2.2))),
            "sqrt" | "squareroot" => unit_seg(MappingFunction::SquareRoot),
            "square" => unit_seg(MappingFunction::Square),
            "sigmoid" => Some(IntensityMapping::sigmoid(proxy.base.unwrap_or(10.0))),
            "smoothstep" => Some(IntensityMapping::smoothstep()),
            "quantize" => Some(IntensityMapping::quantize(proxy.levels.unwrap_or(8))),
            _ => None,
        };
        Ok(mapping)
    }
}

/// Serde module for `Option<WindowFrame>` that tolerates the legacy empty-string
/// encoding (`window_frame = ""`) emitted by pre-Phase-B `presets.toml` files.
/// Empty / missing → `None`; any other value parses via `WindowFrame::FromStr`.
/// Without this, one stale file makes the whole config unparseable, poisoning all
/// save/load.  Serialization is unchanged from the default `Option` behaviour.
mod serde_opt_window_frame {
    use crate::simulation::config::WindowFrame;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(v: &Option<WindowFrame>, s: S) -> Result<S::Ok, S::Error> {
        v.serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<WindowFrame>, D::Error> {
        match Option::<String>::deserialize(d)?.as_deref() {
            None | Some("") => Ok(None),
            Some(token) => token
                .parse::<WindowFrame>()
                .map(Some)
                .map_err(|_| serde::de::Error::custom(format!("unknown window_frame: {token}"))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::simulation::config::PRESETS;
    use clap::Parser;

    fn args(extra: &[&str]) -> Args {
        let mut v = vec!["tslime"];
        v.extend_from_slice(extra);
        Args::parse_from(v)
    }

    fn resolve(extra: &[&str]) -> crate::profile::Profile {
        ProfileOverrides::from_args(&args(extra))
            .and_then(|o| o.resolve())
            .expect("resolve")
    }

    #[test]
    fn test_build_default() {
        use crate::config_defaults::agent;
        use crate::config_defaults::population;
        let c = resolve(&[]).sim;
        assert_eq!(c.sensor_angle, agent::DEFAULT_SENSOR_ANGLE);
        assert_eq!(c.total_population(), population::DEFAULT_POPULATION);
    }

    #[test]
    fn empty_cli_attractors_keep_preset_base_then_override_lands() {
        let c = resolve(&["--preset", "organic"]).sim;
        assert!(c.attractors.is_empty());
        let c = resolve(&["--preset", "organic", "--attract", "5,5,1.0"]).sim;
        assert_eq!(c.attractors.len(), 1);
    }

    #[test]
    fn no_trail_flags_keep_preset_separate_trails() {
        let c = resolve(&["--preset", "organic"]).sim;
        assert!(!c.separate_species_trails);
    }

    #[cfg(feature = "multi-species")]
    #[test]
    fn species_colors_forces_separate_trails_on() {
        let c = resolve(&["--preset", "organic", "--species-colors"]).sim;
        assert!(c.separate_species_trails);
    }

    #[test]
    fn test_build_with_overrides() {
        let c = resolve(&["--sensor-angle", "30", "--population", "10000"]).sim;
        assert_eq!(c.sensor_angle, 30.0);
        assert_eq!(c.total_population(), 10000);
    }

    #[test]
    fn bigbang_ring_share_is_a_percentage_only_for_automatic_rings() {
        assert_eq!(
            resolve(&["--preset", "bigbang"]).render.ring_share_percent,
            Some(90)
        );
        for (value, expected) in [("0", 0), ("0%", 0), ("64", 64), ("100%", 100)] {
            let profile = resolve(&["--preset", "bigbang", "--bigbang-ring-share", value]);
            assert_eq!(profile.render.ring_share_percent, Some(expected));
        }
        for value in ["-1", "101", "0.9", "nan", "10%%"] {
            assert!(Args::try_parse_from(["tslime", "--bigbang-ring-share", value]).is_err());
        }
        assert_eq!(
            resolve(&["--preset", "organic", "--bigbang-ring-share", "0"])
                .render
                .ring_share_percent,
            None
        );
        assert_eq!(
            resolve(&[
                "--preset",
                "bigbang",
                "--palette-shift",
                "0",
                "--bigbang-ring-share",
                "0"
            ])
            .render
            .ring_share_percent,
            None
        );
        assert!(ProfileOverrides {
            bigbang_ring_share: Some(101),
            ..Default::default()
        }
        .resolve()
        .is_err());
    }

    #[test]
    fn explicit_shift_including_zero_overrides_bigbang_cycle() {
        for speed in ["0", "15"] {
            let profile = resolve(&["--preset", "BIGBANG", "--palette-shift", speed]);
            assert_eq!(profile.render.ring_share_percent, None);
            assert_eq!(profile.render.hue_shift, speed.parse::<f32>().unwrap());
        }
    }

    #[test]
    fn bigbang_uses_an_unpinned_annulus_and_honors_explicit_overrides() {
        let default = resolve(&["--preset", "bigbang"]);
        assert_eq!(default.seed, None);
        assert_eq!(default.sim.preferred_init_mode, Some(InitMode::Annulus));
        assert_eq!(
            default.sim,
            ProfileOverrides {
                preset: Some(Preset::BigBang),
                ..Default::default()
            }
            .resolve()
            .unwrap()
            .sim
        );
        let custom = resolve(&[
            "--preset",
            "bigbang",
            "--seed",
            "42",
            "--init",
            "food",
            "--population",
            "20000",
            "--step-size",
            "1.2",
        ]);
        assert_eq!(custom.seed, Some(42));
        assert_eq!(custom.sim.preferred_init_mode, Some(InitMode::Food));
        assert_eq!(custom.sim.total_population(), 20_000);
        assert_eq!(custom.sim.step_size, 1.2);
        assert_eq!(custom.sim.species_configs[0].step_size, 1.2);
    }

    #[test]
    fn bigbang_keeps_its_diffusion_at_high_fps() {
        let normal = resolve(&["--preset", "bigbang"]);
        let fast = resolve(&["--preset", "bigbang", "--fps", "60"]);
        assert_eq!(normal, fast);
    }

    #[test]
    fn test_with_preset_override() {
        let c = resolve(&["--preset", "organic", "--sensor-angle", "15"]).sim;
        assert_eq!(c.sensor_angle, 15.0);
    }

    #[test]
    fn test_preset_decay_gamma_survives_assemble() {
        let c = resolve(&["--preset", "wane"]).sim;
        assert_eq!(c.decay_gamma, 0.6);
    }

    #[test]
    fn test_preset_diffuse_weight_survives_assemble() {
        let c = resolve(&["--preset", "marble"]).sim;
        assert_eq!(c.diffuse_weight, 0.8);
    }

    #[test]
    fn test_cli_overrides_preset_decay_gamma_and_diffuse_weight() {
        let c = resolve(&[
            "--preset",
            "wane",
            "--decay-gamma",
            "0.3",
            "--diffuse-weight",
            "0.5",
        ])
        .sim;
        assert_eq!(c.decay_gamma, 0.3);
        assert_eq!(c.diffuse_weight, 0.5);
    }

    #[test]
    fn test_boundary_mode_defaults_to_bounce_without_preset_or_flag() {
        use crate::simulation::config::BoundaryMode;
        let c = resolve(&[]).sim;
        assert_eq!(c.boundary_mode, BoundaryMode::Bounce);
    }

    #[test]
    fn test_cli_boundary_mode_flag_wins() {
        use crate::simulation::config::BoundaryMode;
        let c = resolve(&["--boundary-mode", "wrap"]).sim;
        assert_eq!(c.boundary_mode, BoundaryMode::Wrap);
    }

    #[test]
    fn test_only_river_smoke_mold_resolve_to_wrap() {
        use crate::simulation::config::{BoundaryMode, Preset};
        for spec in PRESETS {
            let a = args(&["--preset", spec.name]);
            let c = ProfileOverrides::from_args(&a)
                .and_then(|o| o.resolve())
                .expect("resolve")
                .sim;
            let expected = match spec.preset {
                Preset::River | Preset::Smoke => BoundaryMode::Wrap,
                _ => BoundaryMode::Bounce,
            };
            assert_eq!(
                c.boundary_mode, expected,
                "{} boundary_mode resolved unexpectedly",
                spec.name
            );
        }
    }

    #[test]
    fn test_smoke_and_river_declare_boundary_wrap() {
        use crate::simulation::config::BoundaryMode;
        for name in ["smoke", "river"] {
            let c = resolve(&["--preset", name]).sim;
            assert_eq!(
                c.boundary_mode,
                BoundaryMode::Wrap,
                "{name} should declare boundary-mode wrap"
            );
        }
    }

    #[test]
    fn test_cli_boundary_mode_overrides_preset_wrap() {
        use crate::simulation::config::BoundaryMode;
        let c = resolve(&["--preset", "smoke", "--boundary-mode", "bounce"]).sim;
        assert_eq!(c.boundary_mode, BoundaryMode::Bounce);
    }

    #[test]
    fn test_no_preset_no_flag_uses_default_decay_gamma_and_diffuse_weight() {
        use crate::config_defaults::trail;
        let c = resolve(&[]).sim;
        assert_eq!(c.decay_gamma, trail::DEFAULT_DECAY_GAMMA);
        assert_eq!(c.diffuse_weight, trail::DEFAULT_DIFFUSE_WEIGHT);
    }

    #[test]
    fn river_preset_keeps_wind() {
        use crate::simulation::config::Wind;
        let c = resolve(&["--preset", "river"]).sim;
        assert_eq!(c.wind, Some(Wind::new(0.3, 0.0)));
    }

    #[test]
    fn cli_wind_overrides_preset_wind() {
        use crate::simulation::config::Wind;
        let c = resolve(&["--preset", "river", "--wind", "1,0"]).sim;
        assert_eq!(c.wind, Some(Wind::new(1.0, 0.0)));
    }

    #[test]
    fn petridish_preset_keeps_obstacle_and_bg() {
        let c = resolve(&["--preset", "petridish"]).sim;
        assert_eq!(c.obstacles.len(), 1);
        assert_eq!(c.background_color_inner.as_deref(), Some("000000"));
        assert_eq!(c.background_color_outer.as_deref(), Some("000000"));
    }

    #[test]
    fn a_bg_zone_flag_beats_a_preset_supplied_background() {
        // PetriDish is the only preset with a background opinion, so it is the
        // one place the CLI-vs-preset precedence is observable.
        let c = resolve(&["--preset", "petridish", "--bg-color-outer", "445566"]).sim;
        assert_eq!(
            c.background_color_inner.as_deref(),
            Some("000000"),
            "the untouched zone keeps the preset's value"
        );
        assert_eq!(
            c.background_color_outer.as_deref(),
            Some("445566"),
            "an explicit zone flag must win over the preset"
        );
    }

    #[test]
    fn accent_color_flag_reaches_the_sim_config() {
        let c = resolve(&["--accent-color", "ffb347"]).sim;
        assert_eq!(c.accent_color.as_deref(), Some("ffb347"));
    }

    #[test]
    fn accent_color_is_unset_without_the_flag() {
        let c = resolve(&["--preset", "petridish"]).sim;
        assert_eq!(
            c.accent_color, None,
            "no preset carries an accent, so the palette sample stays in charge"
        );
    }

    #[test]
    fn bg_color_overrides_both_preset_zones() {
        let c = resolve(&["--preset", "petridish", "--bg-color", "445566"]).sim;
        assert_eq!(c.background_color_inner.as_deref(), Some("445566"));
        assert_eq!(c.background_color_outer.as_deref(), Some("445566"));
    }

    #[test]
    fn empty_cli_obstacles_do_not_clear_preset_obstacles() {
        let c = resolve(&["--preset", "petridish"]).sim;
        assert!(!c.obstacles.is_empty());
    }

    #[test]
    fn no_obstacles_flag_clears_preset_obstacles() {
        let c = resolve(&["--preset", "petridish", "--no-obstacles"]).sim;
        assert!(c.obstacles.is_empty());
    }

    #[test]
    fn no_obstacles_sets_some_empty_override() {
        let o = ProfileOverrides::from_args(&args(&["--no-obstacles"])).unwrap();
        assert_eq!(o.obstacles, Some(Vec::new()));
    }

    #[test]
    fn no_cli_obstacles_leaves_override_none() {
        let o = ProfileOverrides::from_args(&args(&[])).unwrap();
        assert_eq!(o.obstacles, None);
    }

    /// #51: with no CLI flag, the four Tier-C levers must be `None` so they no
    /// longer clobber a preset/default value. (Before the fix, from_args emitted
    /// `Some(clap_default)`, overwriting whatever a preset declared.)
    #[test]
    fn no_cli_tier_c_levers_leave_override_none() {
        let o = ProfileOverrides::from_args(&args(&[])).unwrap();
        assert_eq!(
            o.time_scale, None,
            "time_scale must be unset without a flag"
        );
        assert_eq!(
            o.attractor_strength, None,
            "attractor_strength must be unset without a flag"
        );
        assert_eq!(o.terrain, None, "terrain must be unset without a flag");
        assert_eq!(
            o.terrain_strength, None,
            "terrain_strength must be unset without a flag"
        );
    }

    /// #51: when the flag IS present, from_args must carry the value through so
    /// explicit CLI input still wins.
    #[test]
    fn cli_tier_c_levers_pass_through() {
        let o = ProfileOverrides::from_args(&args(&[
            "--time-scale",
            "2.0",
            "--attractor-strength",
            "3.0",
            "--terrain",
            "turbulent",
            "--terrain-strength",
            "1.5",
        ]))
        .unwrap();
        assert_eq!(o.time_scale, Some(2.0));
        assert_eq!(o.attractor_strength, Some(3.0));
        assert_eq!(o.terrain.as_deref(), Some("turbulent"));
        assert_eq!(o.terrain_strength, Some(1.5));
    }

    /// #51: an unflagged (`None`) Tier-C override must NOT overwrite a value the
    /// resolved SimConfig already carries — proven via a preset-declared default.
    #[test]
    fn none_tier_c_override_does_not_clobber_resolved_value() {
        // Resolve a preset with no CLI tier-C flags; the resolved values must
        // equal the preset's PresetSimDefaults values (here: the global defaults),
        // never a CLI default injected by from_args.
        use crate::preset_sim_defaults::PresetSimDefaults;
        let spec = PresetSimDefaults::from(crate::simulation::config::Preset::Organic);
        let sim = resolve(&["--preset", "organic"]).sim;
        assert_eq!(sim.time_scale, spec.time_scale);
        assert_eq!(sim.attractor_strength, spec.attractor_strength);
        assert_eq!(sim.terrain, spec.terrain);
        assert_eq!(sim.terrain_strength, spec.terrain_strength);
    }

    #[test]
    fn obstacles_toml_array_deserializes_to_some() {
        // Back-compat: old configs wrote `obstacles = [...]` arrays.
        let toml = r#"
            obstacles = [{ obstacle = { Circle = { x = 200.0, y = 300.0, radius = 50.0 } } }]
        "#;
        let o: ProfileOverrides = toml::from_str(toml).unwrap();
        assert_eq!(o.obstacles.as_ref().map(|v| v.len()), Some(1));
    }

    #[test]
    fn omitted_obstacles_toml_deserializes_to_none() {
        // Back-compat: old configs omitted the key when empty -> inherit.
        let toml = "decay_factor = 0.9\n";
        let o: ProfileOverrides = toml::from_str(toml).unwrap();
        assert_eq!(o.obstacles, None);
    }

    /// Validation parity: invalid sensor_angle must be rejected.
    #[test]
    fn resolve_rejects_invalid_sensor_angle() {
        let a = args(&["--sensor-angle", "999"]);
        assert!(ProfileOverrides::from_args(&a)
            .and_then(|o| o.resolve())
            .is_err());
    }

    /// Seed passthrough.
    #[test]
    fn seed_passthrough() {
        assert_eq!(
            ProfileOverrides::from_args(&args(&[]))
                .and_then(|o| o.resolve())
                .unwrap()
                .seed,
            None
        );
        assert_eq!(
            ProfileOverrides::from_args(&args(&["--seed", "7"]))
                .and_then(|o| o.resolve())
                .unwrap()
                .seed,
            Some(7)
        );
    }

    /// Brightness gain→white-point: --brightness 2.0 must produce the white-point
    /// that `white_point_from_gain(2.0)` returns. Pins the conversion so it cannot
    /// silently break.
    #[test]
    fn brightness_gain_to_white_point_conversion() {
        use crate::config_defaults::trail;
        let gain = 2.0_f32;
        let expected = trail::white_point_from_gain(gain);
        let c = resolve(&["--brightness", "2.0"]).sim;
        assert_eq!(
            c.max_brightness, expected,
            "--brightness 2.0 should map to white_point_from_gain(2.0) = {expected}"
        );
    }

    /// High-FPS branch: --fps 60 (with no explicit kernel/sigma flags) must
    /// activate the Gaussian kernel with sigma 0.5. This branch previously had zero
    /// direct assertion.
    #[test]
    fn high_fps_activates_gaussian_kernel() {
        use crate::simulation::config::DiffusionKernel;
        let c = resolve(&["--fps", "60"]).sim;
        assert_eq!(
            c.diffusion_kernel,
            DiffusionKernel::Gaussian,
            "--fps 60 should switch diffusion kernel to Gaussian"
        );
        assert_eq!(
            c.diffusion_sigma, 0.5,
            "--fps 60 Gaussian branch should set sigma to 0.5"
        );
    }

    // ── serde TOML round-trip tests ──

    #[test]
    fn overrides_toml_round_trip_scalars() {
        let o = ProfileOverrides {
            sensor_angle: Some(33.0),
            decay_factor: Some(0.91),
            diffusion_kernel: Some(DiffusionKernel::Gaussian),
            palette: Some(Palette::Heat),
            temporal_color: Some(0.6),
            ..ProfileOverrides::default()
        };
        let s = toml::to_string(&o).expect("ser");
        let back: ProfileOverrides = toml::from_str(&s).expect("de");
        assert_eq!(o, back);
    }

    #[test]
    fn overrides_toml_omitted_fields_default_to_none() {
        let back: ProfileOverrides = toml::from_str("sensor_angle = 12.0\n").expect("de");
        assert_eq!(back.sensor_angle, Some(12.0));
        assert_eq!(back.decay_factor, None);
    }

    #[test]
    fn overrides_toml_intensity_mapping_round_trip() {
        let o = ProfileOverrides {
            intensity_mapping: Some(IntensityMapping::quantize(6)),
            ..ProfileOverrides::default()
        };
        let s = toml::to_string(&o).expect("ser");
        let back: ProfileOverrides = toml::from_str(&s).expect("de");
        assert_eq!(o.intensity_mapping, back.intensity_mapping);
    }

    #[test]
    fn overrides_toml_attractor_vec_round_trip() {
        use crate::cli::AttractorArg;
        let o = ProfileOverrides {
            attractors: vec![AttractorArg {
                x: 100.0,
                y: 200.0,
                strength: 1.5,
            }],
            ..ProfileOverrides::default()
        };
        let s = toml::to_string(&o).expect("ser");
        let back: ProfileOverrides = toml::from_str(&s).expect("de");
        assert_eq!(o, back);
    }

    #[test]
    fn overrides_toml_wind_round_trip() {
        use crate::cli::WindArg;
        let o = ProfileOverrides {
            wind: Some(WindArg { dx: 0.5, dy: -0.3 }),
            ..ProfileOverrides::default()
        };
        let s = toml::to_string(&o).expect("ser");
        let back: ProfileOverrides = toml::from_str(&s).expect("de");
        assert_eq!(o, back);
    }

    #[test]
    fn overrides_toml_temporal_accent_hex_round_trip() {
        let o = ProfileOverrides {
            temporal_accent: Some(RgbColor::new(0xff, 0xb3, 0x47)),
            ..ProfileOverrides::default()
        };
        let s = toml::to_string(&o).expect("ser");
        let back: ProfileOverrides = toml::from_str(&s).expect("de");
        assert_eq!(o.temporal_accent, back.temporal_accent);
        // verify it's stored as hex string
        assert!(s.contains("ffb347"), "expected hex 'ffb347' in: {s}");
    }

    #[test]
    fn overrides_toml_glyph_selection_round_trip() {
        use crate::render::charset::GlyphSelection;
        let o = ProfileOverrides {
            glyph_selection: Some(GlyphSelection::Hybrid),
            glyph_edge_threshold: Some(0.25),
            ..ProfileOverrides::default()
        };
        let s = toml::to_string(&o).expect("ser");
        let back: ProfileOverrides = toml::from_str(&s).expect("de");
        assert_eq!(o, back);
    }

    #[test]
    fn overrides_toml_palette_cycle_round_trip() {
        use crate::render::palette::{PaletteCycle, PaletteCycleMode};
        let o = ProfileOverrides {
            palette_cycle: Some(PaletteCycle {
                cycles: 3,
                mode: PaletteCycleMode::Wrap,
            }),
            ..ProfileOverrides::default()
        };
        let s = toml::to_string(&o).expect("ser");
        let back: ProfileOverrides = toml::from_str(&s).expect("de");
        assert_eq!(o, back);
    }

    #[test]
    fn overrides_toml_lossless_full_struct_round_trip() {
        // Round-trip with many losslessly-representable fields set.
        // Excludes IntensityMapping Perlin/Split (lossy).
        use crate::render::palette::TemporalMode;
        use crate::simulation::config::DepositCurve;
        let o = ProfileOverrides {
            preset: Some(Preset::Organic),
            seed: Some(42),
            sensor_angle: Some(22.5),
            decay_factor: Some(0.85),
            diffusion_kernel: Some(DiffusionKernel::Gaussian),
            palette: Some(Palette::Ocean),
            temporal_color: Some(0.5),
            temporal_mode: Some(TemporalMode::Accent),
            afterglow: Some(0.3),
            deposit_curve: Some(DepositCurve::Sqrt),
            intensity_mapping: Some(IntensityMapping::quantize(4)),
            ..ProfileOverrides::default()
        };
        let s = toml::to_string(&o).expect("ser");
        let back: ProfileOverrides = toml::from_str(&s).expect("de");
        assert_eq!(o, back);
    }

    #[test]
    fn overrides_toml_intensity_mapping_perlin_is_lossy() {
        let o = ProfileOverrides {
            intensity_mapping: Some(IntensityMapping::perlin(0.15, 4.0, 42)),
            ..ProfileOverrides::default()
        };
        let s = toml::to_string(&o).expect("ser");
        let back: ProfileOverrides = toml::from_str(&s).expect("de");
        // Perlin is lossy — serializes as None (no recognized name)
        assert_eq!(back.intensity_mapping, None);
    }

    // ── Vec fields must not emit empty arrays in minimal TOML ──

    #[test]
    fn overrides_toml_empty_vecs_not_emitted() {
        // A near-empty ProfileOverrides should NOT contain "attractors", "obstacles",
        // or "species" keys in the serialized TOML.
        let o = ProfileOverrides {
            sensor_angle: Some(30.0),
            ..ProfileOverrides::default()
        };
        let s = toml::to_string(&o).expect("ser");
        assert!(
            !s.contains("attractors"),
            "empty attractors must not be emitted; got: {s}"
        );
        assert!(
            !s.contains("obstacles"),
            "empty obstacles must not be emitted; got: {s}"
        );
        assert!(
            !s.contains("species"),
            "empty species must not be emitted; got: {s}"
        );
    }

    // ── serde_opt_charset named + CustomAscii round-trips ──

    #[test]
    fn overrides_toml_charset_braille_round_trip() {
        use crate::render::charset::Charset;
        let o = ProfileOverrides {
            charset: Some(Charset::Braille),
            ..ProfileOverrides::default()
        };
        let s = toml::to_string(&o).expect("ser");
        // Must serialize as lowercase "braille"
        assert!(s.contains("braille"), "expected 'braille' token in: {s}");
        let back: ProfileOverrides = toml::from_str(&s).expect("de");
        assert_eq!(back.charset, Some(Charset::Braille));
    }

    #[test]
    fn overrides_toml_charset_custom_ascii_round_trip() {
        use crate::render::charset::Charset;
        // Build a CustomAscii via from_custom_string so ordering is canonical.
        let original = Charset::from_custom_string("@#.!");
        let o = ProfileOverrides {
            charset: Some(original.clone()),
            ..ProfileOverrides::default()
        };
        let s = toml::to_string(&o).expect("ser");
        // Token must start with "custom:"
        assert!(s.contains("custom:"), "expected 'custom:' prefix in: {s}");
        let back: ProfileOverrides = toml::from_str(&s).expect("de");
        assert_eq!(back.charset, Some(original));
    }

    // ── serde_opt_palette Custom round-trip ──

    #[test]
    fn overrides_toml_palette_custom_round_trip() {
        use crate::render::palette::{Palette, RgbColor};
        let colors = vec![
            RgbColor::new(0xff, 0x00, 0x00),
            RgbColor::new(0x00, 0xff, 0x00),
            RgbColor::new(0x00, 0x00, 0xff),
        ];
        let o = ProfileOverrides {
            palette: Some(Palette::Custom(colors.clone())),
            ..ProfileOverrides::default()
        };
        let s = toml::to_string(&o).expect("ser");
        // Token must start with "custom:"
        assert!(s.contains("custom:"), "expected 'custom:' prefix in: {s}");
        let back: ProfileOverrides = toml::from_str(&s).expect("de");
        assert_eq!(back.palette, Some(Palette::Custom(colors)));
    }

    // ── linear_log_split lossy test ──

    #[test]
    fn overrides_toml_intensity_mapping_linear_log_split_is_lossy() {
        // linear_log_split is multi-segment — serializes as None (lossy, same as Perlin).
        let o = ProfileOverrides {
            intensity_mapping: Some(IntensityMapping::linear_log_split(10.0)),
            ..ProfileOverrides::default()
        };
        let s = toml::to_string(&o).expect("ser");
        let back: ProfileOverrides = toml::from_str(&s).expect("de");
        // Multi-segment is lossy — must come back as None
        assert_eq!(
            back.intensity_mapping, None,
            "linear_log_split must be lossy; serialized TOML: {s}"
        );
    }

    // ── AaStrength uses lowercase serde tokens ──

    #[test]
    fn overrides_toml_color_aa_lowercase_token_and_round_trip() {
        use crate::render::antialiasing::AaStrength;
        for (variant, expected_token) in [
            (AaStrength::Off, "off"),
            (AaStrength::Subtle, "subtle"),
            (AaStrength::Strong, "strong"),
            (AaStrength::Noise, "noise"),
        ] {
            let o = ProfileOverrides {
                color_aa: Some(variant),
                ..ProfileOverrides::default()
            };
            let s = toml::to_string(&o).expect("ser");
            assert!(
                s.contains(expected_token),
                "AaStrength::{variant:?} should serialize as '{expected_token}'; got: {s}"
            );
            let back: ProfileOverrides = toml::from_str(&s).expect("de");
            assert_eq!(
                back.color_aa,
                Some(variant),
                "AaStrength::{variant:?} must round-trip"
            );
        }
    }

    // ── AppRuntimeConfig / init_mode tests ──

    #[test]
    fn app_levers_round_trip() {
        use crate::render::grid::GridStyle;
        let o = ProfileOverrides {
            warmup_frames: Some(120),
            auto_reset: Some(true),
            grid: Some(true),
            grid_style: Some(GridStyle::Dots),
            ..Default::default()
        };
        let s = toml::to_string(&o).unwrap();
        assert_eq!(o, toml::from_str::<ProfileOverrides>(&s).unwrap());
    }

    #[test]
    fn app_levers_resolve() {
        let o = ProfileOverrides {
            warmup_frames: Some(120),
            grid: Some(true),
            ..Default::default()
        };
        let p = o.resolve().unwrap();
        assert_eq!(p.app.warmup_frames, 120);
        assert!(p.app.grid);
    }

    #[test]
    fn init_mode_resolves_into_sim() {
        use crate::simulation::config::InitMode;
        let p = ProfileOverrides {
            init_mode: Some(InitMode::Random),
            ..Default::default()
        }
        .resolve()
        .unwrap();
        assert_eq!(p.sim.preferred_init_mode, Some(InitMode::Random));
    }

    // ── bare_preset_against / startup classification ──

    /// `--preset organic` with no other overrides → `bare_preset_against` returns Some(Organic).
    #[test]
    fn bare_preset_classifies_preset_only() {
        let a = args(&["--preset", "organic"]);
        let ov = ProfileOverrides::from_args(&a).expect("from_args");
        // Template: the bare `--preset organic` invocation (same CLI, only preset set).
        let template =
            ProfileOverrides::from_args(&args(&["--preset", "organic"])).expect("template");
        assert_eq!(
            ov.bare_preset_against(&template),
            Some(Preset::Organic),
            "bare preset CLI should classify as Preset(Organic)"
        );
    }

    /// `--preset organic --sensor-angle 5` has a sim override → classifies as StartupCli.
    #[test]
    fn bare_preset_classifies_with_sim_override_as_none() {
        let a = args(&["--preset", "organic", "--sensor-angle", "5"]);
        let ov = ProfileOverrides::from_args(&a).expect("from_args");
        let template =
            ProfileOverrides::from_args(&args(&["--preset", "organic"])).expect("template");
        assert_eq!(
            ov.bare_preset_against(&template),
            None,
            "preset + sim override should classify as StartupCli (None)"
        );
    }

    /// `--preset organic --seed 7` has a seed pin → classifies as StartupCli.
    #[test]
    fn bare_preset_classifies_with_seed_as_none() {
        let a = args(&["--preset", "organic", "--seed", "7"]);
        let ov = ProfileOverrides::from_args(&a).expect("from_args");
        let template =
            ProfileOverrides::from_args(&args(&["--preset", "organic"])).expect("template");
        assert_eq!(
            ov.bare_preset_against(&template),
            None,
            "preset + explicit seed should classify as StartupCli (None)"
        );
    }

    // ── auto_normalize membrane ──

    /// CLI absent → `None` (must NOT shadow a preset default) → resolves `false`.
    #[test]
    fn auto_normalize_cli_absent_is_none_and_resolves_off() {
        let ov = ProfileOverrides::from_args(&args(&[])).expect("from_args");
        assert_eq!(ov.auto_normalize, None);
        assert!(!ov.resolve_render().unwrap().auto_normalize);
    }

    /// CLI `--auto-normalize` → `Some(true)` → resolves `true`.
    #[test]
    fn auto_normalize_cli_flag_sets_some_true_and_resolves_on() {
        let ov = ProfileOverrides::from_args(&args(&["--auto-normalize"])).expect("from_args");
        assert_eq!(ov.auto_normalize, Some(true));
        assert!(ov.resolve_render().unwrap().auto_normalize);
    }

    /// The resolve precedence: `RenderArtDefaults.auto_normalize` is the per-preset
    /// default; `self.or(art).unwrap_or(false)` lets a preset opt in (None CLI), and
    /// an explicit override wins. Driven through the real `resolve_render` path using
    /// `Preset::Slime` — a shipping preset that opts `auto_normalize` ON.
    #[test]
    fn auto_normalize_art_default_and_override_precedence() {
        use crate::render_art_defaults::RenderArtDefaults;
        // The field exists and defaults to None (off) on a plain preset.
        assert_eq!(RenderArtDefaults::default().auto_normalize, None);
        // A plain preset (no art opt-in) resolves OFF.
        let plain = ProfileOverrides {
            preset: Some(Preset::Network),
            ..Default::default()
        };
        assert!(!plain.resolve_render().unwrap().auto_normalize);
        // Slime opts in via RenderArtDefaults → CLI absent resolves ON.
        assert_eq!(
            RenderArtDefaults::from(Preset::Slime).auto_normalize,
            Some(true)
        );
        let preset_optin = ProfileOverrides {
            preset: Some(Preset::Slime),
            ..Default::default()
        };
        assert!(
            preset_optin.resolve_render().unwrap().auto_normalize,
            "Slime opts auto_normalize ON via its preset default"
        );
        // An explicit CLI override wins over the preset opt-in.
        let preset_override = ProfileOverrides {
            preset: Some(Preset::Slime),
            auto_normalize: Some(false),
            ..Default::default()
        };
        assert!(
            !preset_override.resolve_render().unwrap().auto_normalize,
            "explicit Some(false) override beats the Slime preset default"
        );
    }

    /// Dirty parity: the live value drives the `Canonical` projection through the
    /// `render.auto_normalize` field — capture reproduces it so a clean auto-normalized
    /// session is not falsely dirty, and toggling it flips the projection.
    #[test]
    #[cfg(feature = "terminal")]
    fn auto_normalize_capture_round_trips_for_dirty_parity() {
        let on = ProfileOverrides {
            auto_normalize: Some(true),
            ..Default::default()
        };
        let off = ProfileOverrides {
            auto_normalize: Some(false),
            ..Default::default()
        };
        assert!(project(&on).unwrap().render.auto_normalize);
        assert!(!project(&off).unwrap().render.auto_normalize);
        assert_ne!(project(&on).unwrap(), project(&off).unwrap());
    }

    // ── auto_reset membrane ──

    /// CLI `--preset constellation` absent `--auto-reset` flag → `auto_reset` is `None`
    /// (must NOT shadow the preset's own default).
    #[test]
    fn auto_reset_cli_absent_is_none() {
        let a = args(&["--preset", "constellation"]);
        let ov = ProfileOverrides::from_args(&a).expect("from_args");
        assert_eq!(
            ov.auto_reset, None,
            "from_args must emit None for auto_reset when --auto-reset flag is absent"
        );
    }

    /// Constellation resolves `auto_reset = false` (static hold) when CLI does not override it.
    #[test]
    fn resolve_app_uses_preset_auto_reset_default() {
        let ov = ProfileOverrides {
            preset: Some(crate::simulation::config::Preset::Constellation),
            ..Default::default()
        };
        assert!(
            !ov.resolve_app().auto_reset,
            "constellation auto_reset should be off by default (static hold)"
        );
        // Explicit override wins over the preset's default.
        let ov2 = ProfileOverrides {
            preset: Some(crate::simulation::config::Preset::Constellation),
            auto_reset: Some(true),
            ..Default::default()
        };
        assert!(
            ov2.resolve_app().auto_reset,
            "explicit Some(true) must override the preset default"
        );
    }

    /// `RespawnConfig` must round-trip through TOML serialization and `resolve_sim`.
    ///
    /// Saving a config derived from `--preset mold` and reloading it must preserve
    /// Mold's anti-collapse respawn (interval, base_probability, trail_dependent,
    /// max_probability_multiplier, trail_rescale) so a reloaded Mold cannot
    /// wall-collapse.
    #[test]
    fn test_respawn_config_round_trips_through_toml() {
        use crate::simulation::config::{Preset, RespawnConfig, SimConfig};

        let mold_rc = SimConfig::from(Preset::Mold).respawn_config;
        // Verify we're testing the right thing — Mold's values must differ from default.
        assert_ne!(
            mold_rc,
            RespawnConfig::default(),
            "Mold RespawnConfig must differ from default for this test to be meaningful"
        );

        let ov = ProfileOverrides {
            respawn_config: Some(mold_rc),
            ..Default::default()
        };

        let toml_str = toml::to_string(&ov).expect("serialize");
        let parsed: ProfileOverrides = toml::from_str(&toml_str).expect("deserialize");

        let resolved_rc = parsed.resolve_sim().expect("resolve_sim").respawn_config;

        assert_eq!(
            resolved_rc.interval, 90,
            "interval must round-trip (got {})",
            resolved_rc.interval
        );
        assert_eq!(
            resolved_rc.base_probability, 0.0067,
            "base_probability must round-trip"
        );
        assert!(
            resolved_rc.trail_dependent,
            "trail_dependent must round-trip"
        );
        assert_eq!(
            resolved_rc.max_probability_multiplier, 150.0,
            "max_probability_multiplier must round-trip"
        );
        assert_eq!(
            resolved_rc.trail_rescale, 0.0033,
            "trail_rescale must round-trip"
        );
    }
}
