use nih_plug::prelude::*;
use nih_plug_egui::{create_egui_editor, EguiState};
use parking_lot::RwLock;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

mod editor;
mod synth;

use synth::{SampleData, VoicePool};

const NUM_VOICES: usize = 8;

const PLAYHEAD_NONE: u32 = u32::MAX;

/// Lock-free bridge carrying each voice's playhead from the audio thread to
/// the editor. Positions are stored as f32 bit patterns; `u32::MAX` (a NaN
/// pattern, so it can never collide with a real position) means "not playing".
// pub struct PlayheadState {
//     positions: [AtomicU32; NUM_VOICES],
// }

// impl Default for PlayheadState {
//     fn default() -> Self {
//         Self::new()
//     }
// }

// impl PlayheadState {
//     pub fn new() -> Self {
//         Self {
//             positions: std::array::from_fn(|_| AtomicU32::new(PLAYHEAD_NONE)),
//         }
//     }

//     pub fn set(&self, idx: usize, pos: Option<f32>) {
//         if let Some(slot) = self.positions.get(idx) {
//             slot.store(pos.map_or(PLAYHEAD_NONE, f32::to_bits), Ordering::Relaxed);
//         }
//     }

//     pub fn get(&self, idx: usize) -> Option<f32> {
//         let bits = self.positions.get(idx)?.load(Ordering::Relaxed);
//         (bits != PLAYHEAD_NONE).then(|| f32::from_bits(bits))
//     }

//     pub fn clear(&self) {
//         for slot in &self.positions {
//             slot.store(PLAYHEAD_NONE, Ordering::Relaxed);
//         }
//     }
// }

/// Lock-free bridge from the audio thread to the editor: per-voice playheads
/// plus the host's tempo / time signature. Floats are stored as bit patterns;
/// `u32::MAX` (a NaN pattern) means "no playhead".
pub struct PlayheadState {
    positions: [AtomicU32; NUM_VOICES],
    tempo_bits: AtomicU32,
    beats_per_bar: AtomicU32,
}

impl Default for PlayheadState {
    fn default() -> Self {
        Self::new()
    }
}

impl PlayheadState {
    pub fn new() -> Self {
        Self {
            positions: std::array::from_fn(|_| AtomicU32::new(PLAYHEAD_NONE)),
            tempo_bits: AtomicU32::new(0.0f32.to_bits()),
            beats_per_bar: AtomicU32::new(4),
        }
    }

    pub fn set(&self, idx: usize, pos: Option<f32>) {
        if let Some(slot) = self.positions.get(idx) {
            slot.store(pos.map_or(PLAYHEAD_NONE, f32::to_bits), Ordering::Relaxed);
        }
    }

    pub fn get(&self, idx: usize) -> Option<f32> {
        let bits = self.positions.get(idx)?.load(Ordering::Relaxed);
        (bits != PLAYHEAD_NONE).then(|| f32::from_bits(bits))
    }

    pub fn clear(&self) {
        for slot in &self.positions {
            slot.store(PLAYHEAD_NONE, Ordering::Relaxed);
        }
    }

    /// Called from the audio thread with the host transport info.
    pub fn set_transport(&self, tempo: Option<f64>, time_sig_numerator: Option<i32>) {
        let tempo = tempo.filter(|t| t.is_finite() && *t > 0.0).unwrap_or(0.0) as f32;
        self.tempo_bits.store(tempo.to_bits(), Ordering::Relaxed);
        let numerator = time_sig_numerator.filter(|n| *n > 0).unwrap_or(4) as u32;
        self.beats_per_bar.store(numerator, Ordering::Relaxed);
    }

    /// Host tempo in BPM, or `None` if the host hasn't reported one.
    pub fn tempo(&self) -> Option<f32> {
        let tempo = f32::from_bits(self.tempo_bits.load(Ordering::Relaxed));
        (tempo.is_finite() && tempo > 0.0).then_some(tempo)
    }

    pub fn beats_per_bar(&self) -> u32 {
        self.beats_per_bar.load(Ordering::Relaxed).max(1)
    }
}

#[derive(Params)]
pub struct SampleSynthParams {
    #[persist = "editor-state"]
    editor_state: Arc<EguiState>,

    #[persist = "selected-voice"]
    pub selected_voice: Arc<parking_lot::Mutex<usize>>,

    #[persist = "sample-path"]
    pub sample_path: Arc<parking_lot::Mutex<Option<String>>>,

    #[id = "master_volume"]
    pub master_volume: FloatParam,

    // Voice 0
    #[id = "v0_start"]
    pub v0_start: FloatParam,
    #[id = "v0_end"]
    pub v0_end: FloatParam,
    #[id = "v0_speed"]
    pub v0_speed: FloatParam,
    #[id = "v0_loop"]
    pub v0_loop: BoolParam,
    #[id = "v0_reverse"]
    pub v0_reverse: BoolParam,
    #[id = "v0_hold"]
    pub v0_hold: BoolParam,
    #[id = "v0_filter_cutoff"]
    pub v0_filter_cutoff: FloatParam,
    #[id = "v0_filter_q"]
    pub v0_filter_q: FloatParam,
    #[id = "v0_volume"]
    pub v0_volume: FloatParam,
    #[id = "v0_grain_size"]
    pub v0_grain_size: FloatParam,
    #[id = "v0_grain_pitch"]
    pub v0_grain_pitch: FloatParam,
    #[id = "v0_grain_density"]
    pub v0_grain_density: FloatParam,
    #[id = "v0_grain_spray"]
    pub v0_grain_spray: FloatParam,
    #[id = "v0_grain_feedback"]
    pub v0_grain_feedback: FloatParam,
    #[id = "v0_grain_direction"]
    pub v0_grain_direction: IntParam,
    #[id = "v0_grain_mix"]
    pub v0_grain_mix: FloatParam,
    #[id = "v0_speed_step"]
    pub v0_speed_step: BoolParam,
    #[id = "v0_grain_pitch_step"]
    pub v0_grain_pitch_step: BoolParam,

    // Voice 1
    #[id = "v1_start"]
    pub v1_start: FloatParam,
    #[id = "v1_end"]
    pub v1_end: FloatParam,
    #[id = "v1_speed"]
    pub v1_speed: FloatParam,
    #[id = "v1_loop"]
    pub v1_loop: BoolParam,
    #[id = "v1_reverse"]
    pub v1_reverse: BoolParam,
    #[id = "v1_hold"]
    pub v1_hold: BoolParam,
    #[id = "v1_filter_cutoff"]
    pub v1_filter_cutoff: FloatParam,
    #[id = "v1_filter_q"]
    pub v1_filter_q: FloatParam,
    #[id = "v1_volume"]
    pub v1_volume: FloatParam,
    #[id = "v1_grain_size"]
    pub v1_grain_size: FloatParam,
    #[id = "v1_grain_pitch"]
    pub v1_grain_pitch: FloatParam,
    #[id = "v1_grain_density"]
    pub v1_grain_density: FloatParam,
    #[id = "v1_grain_spray"]
    pub v1_grain_spray: FloatParam,
    #[id = "v1_grain_feedback"]
    pub v1_grain_feedback: FloatParam,
    #[id = "v1_grain_direction"]
    pub v1_grain_direction: IntParam,
    #[id = "v1_grain_mix"]
    pub v1_grain_mix: FloatParam,
    #[id = "v1_speed_step"]
    pub v1_speed_step: BoolParam,
    #[id = "v1_grain_pitch_step"]
    pub v1_grain_pitch_step: BoolParam,

    // Voice 2
    #[id = "v2_start"]
    pub v2_start: FloatParam,
    #[id = "v2_end"]
    pub v2_end: FloatParam,
    #[id = "v2_speed"]
    pub v2_speed: FloatParam,
    #[id = "v2_loop"]
    pub v2_loop: BoolParam,
    #[id = "v2_reverse"]
    pub v2_reverse: BoolParam,
    #[id = "v2_hold"]
    pub v2_hold: BoolParam,
    #[id = "v2_filter_cutoff"]
    pub v2_filter_cutoff: FloatParam,
    #[id = "v2_filter_q"]
    pub v2_filter_q: FloatParam,
    #[id = "v2_volume"]
    pub v2_volume: FloatParam,
    #[id = "v2_grain_size"]
    pub v2_grain_size: FloatParam,
    #[id = "v2_grain_pitch"]
    pub v2_grain_pitch: FloatParam,
    #[id = "v2_grain_density"]
    pub v2_grain_density: FloatParam,
    #[id = "v2_grain_spray"]
    pub v2_grain_spray: FloatParam,
    #[id = "v2_grain_feedback"]
    pub v2_grain_feedback: FloatParam,
    #[id = "v2_grain_direction"]
    pub v2_grain_direction: IntParam,
    #[id = "v2_grain_mix"]
    pub v2_grain_mix: FloatParam,
    #[id = "v2_speed_step"]
    pub v2_speed_step: BoolParam,
    #[id = "v2_grain_pitch_step"]
    pub v2_grain_pitch_step: BoolParam,

    // Voice 3
    #[id = "v3_start"]
    pub v3_start: FloatParam,
    #[id = "v3_end"]
    pub v3_end: FloatParam,
    #[id = "v3_speed"]
    pub v3_speed: FloatParam,
    #[id = "v3_loop"]
    pub v3_loop: BoolParam,
    #[id = "v3_reverse"]
    pub v3_reverse: BoolParam,
    #[id = "v3_hold"]
    pub v3_hold: BoolParam,
    #[id = "v3_filter_cutoff"]
    pub v3_filter_cutoff: FloatParam,
    #[id = "v3_filter_q"]
    pub v3_filter_q: FloatParam,
    #[id = "v3_volume"]
    pub v3_volume: FloatParam,
    #[id = "v3_grain_size"]
    pub v3_grain_size: FloatParam,
    #[id = "v3_grain_pitch"]
    pub v3_grain_pitch: FloatParam,
    #[id = "v3_grain_density"]
    pub v3_grain_density: FloatParam,
    #[id = "v3_grain_spray"]
    pub v3_grain_spray: FloatParam,
    #[id = "v3_grain_feedback"]
    pub v3_grain_feedback: FloatParam,
    #[id = "v3_grain_direction"]
    pub v3_grain_direction: IntParam,
    #[id = "v3_grain_mix"]
    pub v3_grain_mix: FloatParam,
    #[id = "v3_speed_step"]
    pub v3_speed_step: BoolParam,
    #[id = "v3_grain_pitch_step"]
    pub v3_grain_pitch_step: BoolParam,

    // Voice 4
    #[id = "v4_start"]
    pub v4_start: FloatParam,
    #[id = "v4_end"]
    pub v4_end: FloatParam,
    #[id = "v4_speed"]
    pub v4_speed: FloatParam,
    #[id = "v4_loop"]
    pub v4_loop: BoolParam,
    #[id = "v4_reverse"]
    pub v4_reverse: BoolParam,
    #[id = "v4_hold"]
    pub v4_hold: BoolParam,
    #[id = "v4_filter_cutoff"]
    pub v4_filter_cutoff: FloatParam,
    #[id = "v4_filter_q"]
    pub v4_filter_q: FloatParam,
    #[id = "v4_volume"]
    pub v4_volume: FloatParam,
    #[id = "v4_grain_size"]
    pub v4_grain_size: FloatParam,
    #[id = "v4_grain_pitch"]
    pub v4_grain_pitch: FloatParam,
    #[id = "v4_grain_density"]
    pub v4_grain_density: FloatParam,
    #[id = "v4_grain_spray"]
    pub v4_grain_spray: FloatParam,
    #[id = "v4_grain_feedback"]
    pub v4_grain_feedback: FloatParam,
    #[id = "v4_grain_direction"]
    pub v4_grain_direction: IntParam,
    #[id = "v4_grain_mix"]
    pub v4_grain_mix: FloatParam,
    #[id = "v4_speed_step"]
    pub v4_speed_step: BoolParam,
    #[id = "v4_grain_pitch_step"]
    pub v4_grain_pitch_step: BoolParam,

    // Voice 5
    #[id = "v5_start"]
    pub v5_start: FloatParam,
    #[id = "v5_end"]
    pub v5_end: FloatParam,
    #[id = "v5_speed"]
    pub v5_speed: FloatParam,
    #[id = "v5_loop"]
    pub v5_loop: BoolParam,
    #[id = "v5_reverse"]
    pub v5_reverse: BoolParam,
    #[id = "v5_hold"]
    pub v5_hold: BoolParam,
    #[id = "v5_filter_cutoff"]
    pub v5_filter_cutoff: FloatParam,
    #[id = "v5_filter_q"]
    pub v5_filter_q: FloatParam,
    #[id = "v5_volume"]
    pub v5_volume: FloatParam,
    #[id = "v5_grain_size"]
    pub v5_grain_size: FloatParam,
    #[id = "v5_grain_pitch"]
    pub v5_grain_pitch: FloatParam,
    #[id = "v5_grain_density"]
    pub v5_grain_density: FloatParam,
    #[id = "v5_grain_spray"]
    pub v5_grain_spray: FloatParam,
    #[id = "v5_grain_feedback"]
    pub v5_grain_feedback: FloatParam,
    #[id = "v5_grain_direction"]
    pub v5_grain_direction: IntParam,
    #[id = "v5_grain_mix"]
    pub v5_grain_mix: FloatParam,
    #[id = "v5_speed_step"]
    pub v5_speed_step: BoolParam,
    #[id = "v5_grain_pitch_step"]
    pub v5_grain_pitch_step: BoolParam,

    // Voice 6
    #[id = "v6_start"]
    pub v6_start: FloatParam,
    #[id = "v6_end"]
    pub v6_end: FloatParam,
    #[id = "v6_speed"]
    pub v6_speed: FloatParam,
    #[id = "v6_loop"]
    pub v6_loop: BoolParam,
    #[id = "v6_reverse"]
    pub v6_reverse: BoolParam,
    #[id = "v6_hold"]
    pub v6_hold: BoolParam,
    #[id = "v6_filter_cutoff"]
    pub v6_filter_cutoff: FloatParam,
    #[id = "v6_filter_q"]
    pub v6_filter_q: FloatParam,
    #[id = "v6_volume"]
    pub v6_volume: FloatParam,
    #[id = "v6_grain_size"]
    pub v6_grain_size: FloatParam,
    #[id = "v6_grain_pitch"]
    pub v6_grain_pitch: FloatParam,
    #[id = "v6_grain_density"]
    pub v6_grain_density: FloatParam,
    #[id = "v6_grain_spray"]
    pub v6_grain_spray: FloatParam,
    #[id = "v6_grain_feedback"]
    pub v6_grain_feedback: FloatParam,
    #[id = "v6_grain_direction"]
    pub v6_grain_direction: IntParam,
    #[id = "v6_grain_mix"]
    pub v6_grain_mix: FloatParam,
    #[id = "v6_speed_step"]
    pub v6_speed_step: BoolParam,
    #[id = "v6_grain_pitch_step"]
    pub v6_grain_pitch_step: BoolParam,

    // Voice 7
    #[id = "v7_start"]
    pub v7_start: FloatParam,
    #[id = "v7_end"]
    pub v7_end: FloatParam,
    #[id = "v7_speed"]
    pub v7_speed: FloatParam,
    #[id = "v7_loop"]
    pub v7_loop: BoolParam,
    #[id = "v7_reverse"]
    pub v7_reverse: BoolParam,
    #[id = "v7_hold"]
    pub v7_hold: BoolParam,
    #[id = "v7_filter_cutoff"]
    pub v7_filter_cutoff: FloatParam,
    #[id = "v7_filter_q"]
    pub v7_filter_q: FloatParam,
    #[id = "v7_volume"]
    pub v7_volume: FloatParam,
    #[id = "v7_grain_size"]
    pub v7_grain_size: FloatParam,
    #[id = "v7_grain_pitch"]
    pub v7_grain_pitch: FloatParam,
    #[id = "v7_grain_density"]
    pub v7_grain_density: FloatParam,
    #[id = "v7_grain_spray"]
    pub v7_grain_spray: FloatParam,
    #[id = "v7_grain_feedback"]
    pub v7_grain_feedback: FloatParam,
    #[id = "v7_grain_direction"]
    pub v7_grain_direction: IntParam,
    #[id = "v7_grain_mix"]
    pub v7_grain_mix: FloatParam,
    #[id = "v7_speed_step"]
    pub v7_speed_step: BoolParam,
    #[id = "v7_grain_pitch_step"]
    pub v7_grain_pitch_step: BoolParam,
}

impl Default for SampleSynthParams {
    fn default() -> Self {
        Self {
            editor_state: EguiState::from_size(900, 600),
            selected_voice: Arc::new(parking_lot::Mutex::new(0)),
            sample_path: Arc::new(parking_lot::Mutex::new(None)),
            master_volume: FloatParam::new(
                "Master",
                0.8,
                FloatRange::Linear { min: 0.0, max: 1.2 },
            )
            .with_value_to_string(formatters::v2s_f32_percentage(1)),

            v0_start: FloatParam::new("Start", 0.0, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v0_end: FloatParam::new("End", 1.0, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v0_speed: FloatParam::new(
                "Speed",
                1.0,
                FloatRange::Skewed {
                    min: 0.1,
                    max: 4.0,
                    factor: FloatRange::skew_factor(-1.0),
                },
            )
            .with_value_to_string(formatters::v2s_f32_rounded(2)),
            v0_loop: BoolParam::new("Loop", false),
            v0_reverse: BoolParam::new("Reverse", false),
            v0_hold: BoolParam::new("Hold", false),
            v0_filter_cutoff: FloatParam::new(
                "Cutoff",
                20000.0,
                FloatRange::Skewed {
                    min: 20.0,
                    max: 20000.0,
                    factor: FloatRange::skew_factor(-2.0),
                },
            )
            .with_unit(" Hz")
            .with_value_to_string(formatters::v2s_f32_hz_then_khz(1)),
            v0_filter_q: FloatParam::new(
                "Resonance",
                0.707,
                FloatRange::Skewed {
                    min: 0.1,
                    max: 20.0,
                    factor: FloatRange::skew_factor(-1.5),
                },
            )
            .with_value_to_string(formatters::v2s_f32_rounded(3)),
            v0_volume: FloatParam::new("Volume", 0.8, FloatRange::Linear { min: 0.0, max: 1.2 })
                .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v0_grain_size: FloatParam::new(
                "Grain Size",
                50.0,
                FloatRange::Linear {
                    min: 5.0,
                    max: 200.0,
                },
            )
            .with_unit(" ms")
            .with_value_to_string(formatters::v2s_f32_rounded(1)),
            v0_grain_pitch: FloatParam::new(
                "Grain Pitch",
                0.0,
                FloatRange::Linear {
                    min: -24.0,
                    max: 24.0,
                },
            )
            .with_unit(" st")
            .with_value_to_string(formatters::v2s_f32_rounded(1)),
            v0_grain_density: FloatParam::new(
                "Density",
                0.0,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )
            .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v0_grain_spray: FloatParam::new(
                "Spray",
                0.0,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )
            .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v0_grain_feedback: FloatParam::new(
                "Feedback",
                0.0,
                FloatRange::Linear { min: 0.0, max: 0.8 },
            )
            .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v0_grain_direction: IntParam::new("Direction", 0, IntRange::Linear { min: 0, max: 2 }),
            v0_grain_mix: FloatParam::new(
                "Grain Mix",
                0.0,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )
            .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v0_speed_step: BoolParam::new("Speed Pitch Steps", false),
            v0_grain_pitch_step: BoolParam::new("Grain Pitch Steps", false),

            v1_start: FloatParam::new("Start", 0.0, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v1_end: FloatParam::new("End", 1.0, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v1_speed: FloatParam::new(
                "Speed",
                1.0,
                FloatRange::Skewed {
                    min: 0.1,
                    max: 4.0,
                    factor: FloatRange::skew_factor(-1.0),
                },
            )
            .with_value_to_string(formatters::v2s_f32_rounded(2)),
            v1_loop: BoolParam::new("Loop", false),
            v1_reverse: BoolParam::new("Reverse", false),
            v1_hold: BoolParam::new("Hold", false),
            v1_filter_cutoff: FloatParam::new(
                "Cutoff",
                20000.0,
                FloatRange::Skewed {
                    min: 20.0,
                    max: 20000.0,
                    factor: FloatRange::skew_factor(-2.0),
                },
            )
            .with_unit(" Hz")
            .with_value_to_string(formatters::v2s_f32_hz_then_khz(1)),
            v1_filter_q: FloatParam::new(
                "Resonance",
                0.707,
                FloatRange::Skewed {
                    min: 0.1,
                    max: 20.0,
                    factor: FloatRange::skew_factor(-1.5),
                },
            )
            .with_value_to_string(formatters::v2s_f32_rounded(3)),
            v1_volume: FloatParam::new("Volume", 0.8, FloatRange::Linear { min: 0.0, max: 1.2 })
                .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v1_grain_size: FloatParam::new(
                "Grain Size",
                50.0,
                FloatRange::Linear {
                    min: 5.0,
                    max: 200.0,
                },
            )
            .with_unit(" ms")
            .with_value_to_string(formatters::v2s_f32_rounded(1)),
            v1_grain_pitch: FloatParam::new(
                "Grain Pitch",
                0.0,
                FloatRange::Linear {
                    min: -24.0,
                    max: 24.0,
                },
            )
            .with_unit(" st")
            .with_value_to_string(formatters::v2s_f32_rounded(1)),
            v1_grain_density: FloatParam::new(
                "Density",
                0.0,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )
            .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v1_grain_spray: FloatParam::new(
                "Spray",
                0.0,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )
            .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v1_grain_feedback: FloatParam::new(
                "Feedback",
                0.0,
                FloatRange::Linear { min: 0.0, max: 0.8 },
            )
            .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v1_grain_direction: IntParam::new("Direction", 0, IntRange::Linear { min: 0, max: 2 }),
            v1_grain_mix: FloatParam::new(
                "Grain Mix",
                0.0,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )
            .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v1_speed_step: BoolParam::new("Speed Pitch Steps", false),
            v1_grain_pitch_step: BoolParam::new("Grain Pitch Steps", false),

            v2_start: FloatParam::new("Start", 0.0, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v2_end: FloatParam::new("End", 1.0, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v2_speed: FloatParam::new(
                "Speed",
                1.0,
                FloatRange::Skewed {
                    min: 0.1,
                    max: 4.0,
                    factor: FloatRange::skew_factor(-1.0),
                },
            )
            .with_value_to_string(formatters::v2s_f32_rounded(2)),
            v2_loop: BoolParam::new("Loop", false),
            v2_reverse: BoolParam::new("Reverse", false),
            v2_hold: BoolParam::new("Hold", false),
            v2_filter_cutoff: FloatParam::new(
                "Cutoff",
                20000.0,
                FloatRange::Skewed {
                    min: 20.0,
                    max: 20000.0,
                    factor: FloatRange::skew_factor(-2.0),
                },
            )
            .with_unit(" Hz")
            .with_value_to_string(formatters::v2s_f32_hz_then_khz(1)),
            v2_filter_q: FloatParam::new(
                "Resonance",
                0.707,
                FloatRange::Skewed {
                    min: 0.1,
                    max: 20.0,
                    factor: FloatRange::skew_factor(-1.5),
                },
            )
            .with_value_to_string(formatters::v2s_f32_rounded(3)),
            v2_volume: FloatParam::new("Volume", 0.8, FloatRange::Linear { min: 0.0, max: 1.2 })
                .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v2_grain_size: FloatParam::new(
                "Grain Size",
                50.0,
                FloatRange::Linear {
                    min: 5.0,
                    max: 200.0,
                },
            )
            .with_unit(" ms")
            .with_value_to_string(formatters::v2s_f32_rounded(1)),
            v2_grain_pitch: FloatParam::new(
                "Grain Pitch",
                0.0,
                FloatRange::Linear {
                    min: -24.0,
                    max: 24.0,
                },
            )
            .with_unit(" st")
            .with_value_to_string(formatters::v2s_f32_rounded(1)),
            v2_grain_density: FloatParam::new(
                "Density",
                0.0,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )
            .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v2_grain_spray: FloatParam::new(
                "Spray",
                0.0,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )
            .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v2_grain_feedback: FloatParam::new(
                "Feedback",
                0.0,
                FloatRange::Linear { min: 0.0, max: 0.8 },
            )
            .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v2_grain_direction: IntParam::new("Direction", 0, IntRange::Linear { min: 0, max: 2 }),
            v2_grain_mix: FloatParam::new(
                "Grain Mix",
                0.0,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )
            .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v2_speed_step: BoolParam::new("Speed Pitch Steps", false),
            v2_grain_pitch_step: BoolParam::new("Grain Pitch Steps", false),

            v3_start: FloatParam::new("Start", 0.0, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v3_end: FloatParam::new("End", 1.0, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v3_speed: FloatParam::new(
                "Speed",
                1.0,
                FloatRange::Skewed {
                    min: 0.1,
                    max: 4.0,
                    factor: FloatRange::skew_factor(-1.0),
                },
            )
            .with_value_to_string(formatters::v2s_f32_rounded(2)),
            v3_loop: BoolParam::new("Loop", false),
            v3_reverse: BoolParam::new("Reverse", false),
            v3_hold: BoolParam::new("Hold", false),
            v3_filter_cutoff: FloatParam::new(
                "Cutoff",
                20000.0,
                FloatRange::Skewed {
                    min: 20.0,
                    max: 20000.0,
                    factor: FloatRange::skew_factor(-2.0),
                },
            )
            .with_unit(" Hz")
            .with_value_to_string(formatters::v2s_f32_hz_then_khz(1)),
            v3_filter_q: FloatParam::new(
                "Resonance",
                0.707,
                FloatRange::Skewed {
                    min: 0.1,
                    max: 20.0,
                    factor: FloatRange::skew_factor(-1.5),
                },
            )
            .with_value_to_string(formatters::v2s_f32_rounded(3)),
            v3_volume: FloatParam::new("Volume", 0.8, FloatRange::Linear { min: 0.0, max: 1.2 })
                .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v3_grain_size: FloatParam::new(
                "Grain Size",
                50.0,
                FloatRange::Linear {
                    min: 5.0,
                    max: 200.0,
                },
            )
            .with_unit(" ms")
            .with_value_to_string(formatters::v2s_f32_rounded(1)),
            v3_grain_pitch: FloatParam::new(
                "Grain Pitch",
                0.0,
                FloatRange::Linear {
                    min: -24.0,
                    max: 24.0,
                },
            )
            .with_unit(" st")
            .with_value_to_string(formatters::v2s_f32_rounded(1)),
            v3_grain_density: FloatParam::new(
                "Density",
                0.0,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )
            .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v3_grain_spray: FloatParam::new(
                "Spray",
                0.0,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )
            .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v3_grain_feedback: FloatParam::new(
                "Feedback",
                0.0,
                FloatRange::Linear { min: 0.0, max: 0.8 },
            )
            .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v3_grain_direction: IntParam::new("Direction", 0, IntRange::Linear { min: 0, max: 2 }),
            v3_grain_mix: FloatParam::new(
                "Grain Mix",
                0.0,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )
            .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v3_speed_step: BoolParam::new("Speed Pitch Steps", false),
            v3_grain_pitch_step: BoolParam::new("Grain Pitch Steps", false),

            v4_start: FloatParam::new("Start", 0.0, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v4_end: FloatParam::new("End", 1.0, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v4_speed: FloatParam::new(
                "Speed",
                1.0,
                FloatRange::Skewed {
                    min: 0.1,
                    max: 4.0,
                    factor: FloatRange::skew_factor(-1.0),
                },
            )
            .with_value_to_string(formatters::v2s_f32_rounded(2)),
            v4_loop: BoolParam::new("Loop", false),
            v4_reverse: BoolParam::new("Reverse", false),
            v4_hold: BoolParam::new("Hold", false),
            v4_filter_cutoff: FloatParam::new(
                "Cutoff",
                20000.0,
                FloatRange::Skewed {
                    min: 20.0,
                    max: 20000.0,
                    factor: FloatRange::skew_factor(-2.0),
                },
            )
            .with_unit(" Hz")
            .with_value_to_string(formatters::v2s_f32_hz_then_khz(1)),
            v4_filter_q: FloatParam::new(
                "Resonance",
                0.707,
                FloatRange::Skewed {
                    min: 0.1,
                    max: 20.0,
                    factor: FloatRange::skew_factor(-1.5),
                },
            )
            .with_value_to_string(formatters::v2s_f32_rounded(3)),
            v4_volume: FloatParam::new("Volume", 0.8, FloatRange::Linear { min: 0.0, max: 1.2 })
                .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v4_grain_size: FloatParam::new(
                "Grain Size",
                50.0,
                FloatRange::Linear {
                    min: 5.0,
                    max: 200.0,
                },
            )
            .with_unit(" ms")
            .with_value_to_string(formatters::v2s_f32_rounded(1)),
            v4_grain_pitch: FloatParam::new(
                "Grain Pitch",
                0.0,
                FloatRange::Linear {
                    min: -24.0,
                    max: 24.0,
                },
            )
            .with_unit(" st")
            .with_value_to_string(formatters::v2s_f32_rounded(1)),
            v4_grain_density: FloatParam::new(
                "Density",
                0.0,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )
            .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v4_grain_spray: FloatParam::new(
                "Spray",
                0.0,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )
            .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v4_grain_feedback: FloatParam::new(
                "Feedback",
                0.0,
                FloatRange::Linear { min: 0.0, max: 0.8 },
            )
            .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v4_grain_direction: IntParam::new("Direction", 0, IntRange::Linear { min: 0, max: 2 }),
            v4_grain_mix: FloatParam::new(
                "Grain Mix",
                0.0,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )
            .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v4_speed_step: BoolParam::new("Speed Pitch Steps", false),
            v4_grain_pitch_step: BoolParam::new("Grain Pitch Steps", false),

            v5_start: FloatParam::new("Start", 0.0, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v5_end: FloatParam::new("End", 1.0, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v5_speed: FloatParam::new(
                "Speed",
                1.0,
                FloatRange::Skewed {
                    min: 0.1,
                    max: 4.0,
                    factor: FloatRange::skew_factor(-1.0),
                },
            )
            .with_value_to_string(formatters::v2s_f32_rounded(2)),
            v5_loop: BoolParam::new("Loop", false),
            v5_reverse: BoolParam::new("Reverse", false),
            v5_hold: BoolParam::new("Hold", false),
            v5_filter_cutoff: FloatParam::new(
                "Cutoff",
                20000.0,
                FloatRange::Skewed {
                    min: 20.0,
                    max: 20000.0,
                    factor: FloatRange::skew_factor(-2.0),
                },
            )
            .with_unit(" Hz")
            .with_value_to_string(formatters::v2s_f32_hz_then_khz(1)),
            v5_filter_q: FloatParam::new(
                "Resonance",
                0.707,
                FloatRange::Skewed {
                    min: 0.1,
                    max: 20.0,
                    factor: FloatRange::skew_factor(-1.5),
                },
            )
            .with_value_to_string(formatters::v2s_f32_rounded(3)),
            v5_volume: FloatParam::new("Volume", 0.8, FloatRange::Linear { min: 0.0, max: 1.2 })
                .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v5_grain_size: FloatParam::new(
                "Grain Size",
                50.0,
                FloatRange::Linear {
                    min: 5.0,
                    max: 200.0,
                },
            )
            .with_unit(" ms")
            .with_value_to_string(formatters::v2s_f32_rounded(1)),
            v5_grain_pitch: FloatParam::new(
                "Grain Pitch",
                0.0,
                FloatRange::Linear {
                    min: -24.0,
                    max: 24.0,
                },
            )
            .with_unit(" st")
            .with_value_to_string(formatters::v2s_f32_rounded(1)),
            v5_grain_density: FloatParam::new(
                "Density",
                0.0,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )
            .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v5_grain_spray: FloatParam::new(
                "Spray",
                0.0,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )
            .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v5_grain_feedback: FloatParam::new(
                "Feedback",
                0.0,
                FloatRange::Linear { min: 0.0, max: 0.8 },
            )
            .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v5_grain_direction: IntParam::new("Direction", 0, IntRange::Linear { min: 0, max: 2 }),
            v5_grain_mix: FloatParam::new(
                "Grain Mix",
                0.0,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )
            .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v5_speed_step: BoolParam::new("Speed Pitch Steps", false),
            v5_grain_pitch_step: BoolParam::new("Grain Pitch Steps", false),

            v6_start: FloatParam::new("Start", 0.0, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v6_end: FloatParam::new("End", 1.0, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v6_speed: FloatParam::new(
                "Speed",
                1.0,
                FloatRange::Skewed {
                    min: 0.1,
                    max: 4.0,
                    factor: FloatRange::skew_factor(-1.0),
                },
            )
            .with_value_to_string(formatters::v2s_f32_rounded(2)),
            v6_loop: BoolParam::new("Loop", false),
            v6_reverse: BoolParam::new("Reverse", false),
            v6_hold: BoolParam::new("Hold", false),
            v6_filter_cutoff: FloatParam::new(
                "Cutoff",
                20000.0,
                FloatRange::Skewed {
                    min: 20.0,
                    max: 20000.0,
                    factor: FloatRange::skew_factor(-2.0),
                },
            )
            .with_unit(" Hz")
            .with_value_to_string(formatters::v2s_f32_hz_then_khz(1)),
            v6_filter_q: FloatParam::new(
                "Resonance",
                0.707,
                FloatRange::Skewed {
                    min: 0.1,
                    max: 20.0,
                    factor: FloatRange::skew_factor(-1.5),
                },
            )
            .with_value_to_string(formatters::v2s_f32_rounded(3)),
            v6_volume: FloatParam::new("Volume", 0.8, FloatRange::Linear { min: 0.0, max: 1.2 })
                .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v6_grain_size: FloatParam::new(
                "Grain Size",
                50.0,
                FloatRange::Linear {
                    min: 5.0,
                    max: 200.0,
                },
            )
            .with_unit(" ms")
            .with_value_to_string(formatters::v2s_f32_rounded(1)),
            v6_grain_pitch: FloatParam::new(
                "Grain Pitch",
                0.0,
                FloatRange::Linear {
                    min: -24.0,
                    max: 24.0,
                },
            )
            .with_unit(" st")
            .with_value_to_string(formatters::v2s_f32_rounded(1)),
            v6_grain_density: FloatParam::new(
                "Density",
                0.0,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )
            .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v6_grain_spray: FloatParam::new(
                "Spray",
                0.0,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )
            .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v6_grain_feedback: FloatParam::new(
                "Feedback",
                0.0,
                FloatRange::Linear { min: 0.0, max: 0.8 },
            )
            .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v6_grain_direction: IntParam::new("Direction", 0, IntRange::Linear { min: 0, max: 2 }),
            v6_grain_mix: FloatParam::new(
                "Grain Mix",
                0.0,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )
            .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v6_speed_step: BoolParam::new("Speed Pitch Steps", false),
            v6_grain_pitch_step: BoolParam::new("Grain Pitch Steps", false),

            v7_start: FloatParam::new("Start", 0.0, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v7_end: FloatParam::new("End", 1.0, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v7_speed: FloatParam::new(
                "Speed",
                1.0,
                FloatRange::Skewed {
                    min: 0.1,
                    max: 4.0,
                    factor: FloatRange::skew_factor(-1.0),
                },
            )
            .with_value_to_string(formatters::v2s_f32_rounded(2)),
            v7_loop: BoolParam::new("Loop", false),
            v7_reverse: BoolParam::new("Reverse", false),
            v7_hold: BoolParam::new("Hold", false),
            v7_filter_cutoff: FloatParam::new(
                "Cutoff",
                20000.0,
                FloatRange::Skewed {
                    min: 20.0,
                    max: 20000.0,
                    factor: FloatRange::skew_factor(-2.0),
                },
            )
            .with_unit(" Hz")
            .with_value_to_string(formatters::v2s_f32_hz_then_khz(1)),
            v7_filter_q: FloatParam::new(
                "Resonance",
                0.707,
                FloatRange::Skewed {
                    min: 0.1,
                    max: 20.0,
                    factor: FloatRange::skew_factor(-1.5),
                },
            )
            .with_value_to_string(formatters::v2s_f32_rounded(3)),
            v7_volume: FloatParam::new("Volume", 0.8, FloatRange::Linear { min: 0.0, max: 1.2 })
                .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v7_grain_size: FloatParam::new(
                "Grain Size",
                50.0,
                FloatRange::Linear {
                    min: 5.0,
                    max: 200.0,
                },
            )
            .with_unit(" ms")
            .with_value_to_string(formatters::v2s_f32_rounded(1)),
            v7_grain_pitch: FloatParam::new(
                "Grain Pitch",
                0.0,
                FloatRange::Linear {
                    min: -24.0,
                    max: 24.0,
                },
            )
            .with_unit(" st")
            .with_value_to_string(formatters::v2s_f32_rounded(1)),
            v7_grain_density: FloatParam::new(
                "Density",
                0.0,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )
            .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v7_grain_spray: FloatParam::new(
                "Spray",
                0.0,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )
            .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v7_grain_feedback: FloatParam::new(
                "Feedback",
                0.0,
                FloatRange::Linear { min: 0.0, max: 0.8 },
            )
            .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v7_grain_direction: IntParam::new("Direction", 0, IntRange::Linear { min: 0, max: 2 }),
            v7_grain_mix: FloatParam::new(
                "Grain Mix",
                0.0,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )
            .with_value_to_string(formatters::v2s_f32_percentage(1)),
            v7_speed_step: BoolParam::new("Speed Pitch Steps", false),
            v7_grain_pitch_step: BoolParam::new("Grain Pitch Steps", false),
        }
    }
}

// pub struct SampleSlicer {
//     params: Arc<SampleSynthParams>,
//     sample_data: Arc<RwLock<Option<SampleData>>>,
//     voice_pool: VoicePool,
// }

// impl Default for SampleSlicer {
//     fn default() -> Self {
//         Self {
//             params: Arc::new(SampleSynthParams::default()),
//             sample_data: Arc::new(RwLock::new(None)),
//             voice_pool: VoicePool::new(44100.0),
//         }
//     }
// }

pub struct SampleSlicer {
    params: Arc<SampleSynthParams>,
    sample_data: Arc<RwLock<Option<SampleData>>>,
    voice_pool: VoicePool,
    playheads: Arc<PlayheadState>,
}

impl Default for SampleSlicer {
    fn default() -> Self {
        Self {
            params: Arc::new(SampleSynthParams::default()),
            sample_data: Arc::new(RwLock::new(None)),
            voice_pool: VoicePool::new(44100.0),
            playheads: Arc::new(PlayheadState::new()),
        }
    }
}

impl Plugin for SampleSlicer {
    const NAME: &'static str = "Sample Slicer";
    const VENDOR: &'static str = "Custom";
    const URL: &'static str = "https://example.com";
    const EMAIL: &'static str = "email@example.com";
    const VERSION: &'static str = "0.1.0";

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[AudioIOLayout {
        main_input_channels: None,
        main_output_channels: NonZeroU32::new(2),
        ..AudioIOLayout::const_default()
    }];

    const MIDI_INPUT: MidiConfig = MidiConfig::Basic;
    const MIDI_OUTPUT: MidiConfig = MidiConfig::None;
    const SAMPLE_ACCURATE_AUTOMATION: bool = true;

    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    // fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Box<dyn Editor>> {
    //     let params = self.params.clone();
    //     let sample_data_editor = self.sample_data.clone();
    //     create_egui_editor(
    //         self.params.editor_state.clone(),
    //         (params, sample_data_editor),
    //         |_ctx, _state| {},
    //         move |ctx, setter, (params, sample_data)| {
    //             let mut load_requested = false;
    //             editor::build_ui(ctx, setter, params, sample_data, &mut load_requested);
    //             if load_requested {
    //                 if let Some(path) = rfd::FileDialog::new()
    //                     .add_filter(
    //                         "Audio files",
    //                         &["wav", "aif", "aiff", "flac", "mp3", "ogg", "m4a"],
    //                     )
    //                     .set_title("Load Sample")
    //                     .pick_file()
    //                 {
    //                     match synth::load_sample_from_file(&path) {
    //                         Ok(data) => {
    //                             *params.sample_path.lock() =
    //                                 Some(path.to_string_lossy().to_string());
    //                             let mut guard = sample_data.write();
    //                             *guard = Some(data);
    //                         }
    //                         Err(e) => {
    //                             eprintln!("Failed to load sample: {}", e);
    //                         }
    //                     }
    //                 }
    //             }
    //         },
    //     )
    // }

    // fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Box<dyn Editor>> {
    //     let params = self.params.clone();
    //     let sample_data_editor = self.sample_data.clone();
    //     // Guards against opening more than one file dialog at a time.
    //     let dialog_open = Arc::new(std::sync::atomic::AtomicBool::new(false));

    //     create_egui_editor(
    //         self.params.editor_state.clone(),
    //         (params, sample_data_editor, dialog_open),
    //         |_ctx, _state| {},
    //         move |ctx, setter, (params, sample_data, dialog_open)| {
    //             let mut load_requested = false;
    //             editor::build_ui(ctx, setter, params, sample_data, &mut load_requested);

    //             // IMPORTANT: never open a blocking native file dialog on the
    //             // GUI thread. On Windows this re-enters the host's message
    //             // loop and fights the host over COM initialization, which
    //             // crashes Reaper. Instead, spawn a dedicated thread; rfd can
    //             // set up COM on it however it likes, and the UI stays live.
    //             if load_requested && !dialog_open.swap(true, std::sync::atomic::Ordering::SeqCst) {
    //                 let params = params.clone();
    //                 let sample_data = sample_data.clone();
    //                 let dialog_open = dialog_open.clone();
    //                 let ctx = ctx.clone();

    //                 std::thread::spawn(move || {
    //                     if let Some(path) = rfd::FileDialog::new()
    //                         .add_filter(
    //                             "Audio files",
    //                             &["wav", "aif", "aiff", "flac", "mp3", "ogg", "m4a"],
    //                         )
    //                         .set_title("Load Sample")
    //                         .pick_file()
    //                     {
    //                         // Decode on this thread too, so large files don't
    //                         // stall the editor.
    //                         match synth::load_sample_from_file(&path) {
    //                             Ok(data) => {
    //                                 *params.sample_path.lock() =
    //                                     Some(path.to_string_lossy().to_string());
    //                                 *sample_data.write() = Some(data);
    //                             }
    //                             Err(e) => {
    //                                 eprintln!("Failed to load sample: {}", e);
    //                             }
    //                         }
    //                     }

    //                     dialog_open.store(false, std::sync::atomic::Ordering::SeqCst);
    //                     // Make sure the waveform view refreshes promptly even
    //                     // if the editor is idle.
    //                     ctx.request_repaint();
    //                 });
    //             }
    //         },
    //     )
    // }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Box<dyn Editor>> {
        let params = self.params.clone();
        let sample_data_editor = self.sample_data.clone();
        let playheads = self.playheads.clone();
        // Guards against opening more than one file dialog at a time.
        let dialog_open = Arc::new(std::sync::atomic::AtomicBool::new(false));

        create_egui_editor(
            self.params.editor_state.clone(),
            (params, sample_data_editor, dialog_open, playheads),
            |_ctx, _state| {},
            move |ctx, setter, (params, sample_data, dialog_open, playheads)| {
                let mut load_requested = false;
                editor::build_ui(
                    ctx,
                    setter,
                    params,
                    sample_data,
                    playheads,
                    &mut load_requested,
                );

                // Never open a blocking native file dialog on the GUI thread
                // (crashes Reaper on Windows) — run it on its own thread.
                if load_requested && !dialog_open.swap(true, std::sync::atomic::Ordering::SeqCst) {
                    let params = params.clone();
                    let sample_data = sample_data.clone();
                    let dialog_open = dialog_open.clone();
                    let ctx = ctx.clone();

                    std::thread::spawn(move || {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter(
                                "Audio files",
                                &["wav", "aif", "aiff", "flac", "mp3", "ogg", "m4a"],
                            )
                            .set_title("Load Sample")
                            .pick_file()
                        {
                            match synth::load_sample_from_file(&path) {
                                Ok(data) => {
                                    *params.sample_path.lock() =
                                        Some(path.to_string_lossy().to_string());
                                    *sample_data.write() = Some(data);
                                }
                                Err(e) => {
                                    eprintln!("Failed to load sample: {}", e);
                                }
                            }
                        }

                        dialog_open.store(false, std::sync::atomic::Ordering::SeqCst);
                        ctx.request_repaint();
                    });
                }
            },
        )
    }

    fn initialize(
        &mut self,
        _audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        _context: &mut impl InitContext<Self>,
    ) -> bool {
        self.voice_pool.set_sample_rate(buffer_config.sample_rate);

        // Re-load the sample from its saved path (e.g. after a project/session
        // reload) if we don't already have audio data resident.
        if self.sample_data.read().is_none() {
            if let Some(path) = self.params.sample_path.lock().clone() {
                match synth::load_sample_from_file(std::path::Path::new(&path)) {
                    Ok(data) => {
                        *self.sample_data.write() = Some(data);
                    }
                    Err(e) => {
                        eprintln!("Failed to reload sample from '{}': {}", path, e);
                    }
                }
            }
        }

        true
    }

    // fn reset(&mut self) {
    //     self.voice_pool.reset();
    // }

    fn reset(&mut self) {
        self.voice_pool.reset();
        self.playheads.clear();
    }

    // fn process(
    //     &mut self,
    //     buffer: &mut Buffer,
    //     _aux: &mut AuxiliaryBuffers,
    //     context: &mut impl ProcessContext<Self>,
    // ) -> ProcessStatus {
    //     let sample_guard = self.sample_data.read();
    //     let sample_ref = sample_guard.as_ref();

    //     let mut next_event = context.next_event();
    //     for (sample_id, channel_samples) in buffer.iter_samples().enumerate() {
    //         loop {
    //             match next_event {
    //                 Some(event) if event.timing() <= sample_id as u32 => {
    //                     match event {
    //                         NoteEvent::NoteOn { note, velocity, .. } => {
    //                             if note >= 36 && note < 36 + NUM_VOICES as u8 {
    //                                 let voice_idx = (note - 36) as usize;
    //                                 let voice_params = self.get_voice_params(voice_idx);
    //                                 self.voice_pool.trigger_voice(
    //                                     voice_idx,
    //                                     sample_ref,
    //                                     velocity,
    //                                     &voice_params,
    //                                 );
    //                             }
    //                         }
    //                         NoteEvent::NoteOff { note, .. } => {
    //                             if note >= 36 && note < 36 + NUM_VOICES as u8 {
    //                                 let voice_idx = (note - 36) as usize;
    //                                 self.voice_pool.release_voice(voice_idx);
    //                             }
    //                         }
    //                         _ => {}
    //                     }
    //                     next_event = context.next_event();
    //                 }
    //                 _ => break,
    //             }
    //         }

    //         let mut output = 0.0f32;
    //         for voice_idx in 0..NUM_VOICES {
    //             let voice_params = self.get_voice_params(voice_idx);
    //             output += self.voice_pool.process_voice(voice_idx, &voice_params);
    //         }

    //         output *= self.params.master_volume.smoothed.next();
    //         output = output.tanh();

    //         for sample in channel_samples {
    //             *sample = output;
    //         }
    //     }

    //     ProcessStatus::Normal
    // }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        {
            let transport = context.transport();
            self.playheads
                .set_transport(transport.tempo, transport.time_sig_numerator);
        }
        let sample_guard = self.sample_data.read();
        let sample_ref = sample_guard.as_ref();
        let mut next_event = context.next_event();

        for (sample_id, channel_samples) in buffer.iter_samples().enumerate() {
            loop {
                match next_event {
                    Some(event) if event.timing() <= sample_id as u32 => {
                        match event {
                            NoteEvent::NoteOn { note, velocity, .. } => {
                                if note >= 36 && note < 36 + NUM_VOICES as u8 {
                                    let voice_idx = (note - 36) as usize;
                                    let voice_params = self.get_voice_params(voice_idx);
                                    self.voice_pool.trigger_voice(
                                        voice_idx,
                                        sample_ref,
                                        velocity,
                                        &voice_params,
                                    );
                                }
                            }
                            NoteEvent::NoteOff { note, .. } => {
                                if note >= 36 && note < 36 + NUM_VOICES as u8 {
                                    let voice_idx = (note - 36) as usize;
                                    self.voice_pool.release_voice(voice_idx);
                                }
                            }
                            _ => {}
                        }
                        next_event = context.next_event();
                    }
                    _ => break,
                }
            }

            let mut output = 0.0f32;
            for voice_idx in 0..NUM_VOICES {
                let voice_params = self.get_voice_params(voice_idx);
                output += self.voice_pool.process_voice(voice_idx, &voice_params);
            }
            output *= self.params.master_volume.smoothed.next();
            output = output.tanh();
            for sample in channel_samples {
                *sample = output;
            }
        }

        // Publish playheads once per block for the editor (lock-free).
        for voice_idx in 0..NUM_VOICES {
            self.playheads
                .set(voice_idx, self.voice_pool.voice_playhead(voice_idx));
        }

        ProcessStatus::Normal
    }
}

// impl SampleSlicer {
//     fn get_voice_params(&self, idx: usize) -> synth::SingleVoiceParams {
//         match idx {
//             0 => synth::SingleVoiceParams {
//                 start: self.params.v0_start.smoothed.next(),
//                 end: self.params.v0_end.smoothed.next(),
//                 speed: self.params.v0_speed.smoothed.next(),
//                 loop_mode: self.params.v0_loop.value(),
//                 reverse: self.params.v0_reverse.value(),
//                 hold: self.params.v0_hold.value(),
//                 filter_cutoff: self.params.v0_filter_cutoff.smoothed.next(),
//                 filter_q: self.params.v0_filter_q.smoothed.next(),
//                 volume: self.params.v0_volume.smoothed.next(),
//                 grain_size: self.params.v0_grain_size.smoothed.next(),
//                 grain_pitch: self.params.v0_grain_pitch.smoothed.next(),
//                 grain_density: self.params.v0_grain_density.smoothed.next(),
//                 grain_spray: self.params.v0_grain_spray.smoothed.next(),
//                 grain_feedback: self.params.v0_grain_feedback.smoothed.next(),
//                 grain_direction: self.params.v0_grain_direction.value(),
//                 grain_mix: self.params.v0_grain_mix.smoothed.next(),
//             },
//             1 => synth::SingleVoiceParams {
//                 start: self.params.v1_start.smoothed.next(),
//                 end: self.params.v1_end.smoothed.next(),
//                 speed: self.params.v1_speed.smoothed.next(),
//                 loop_mode: self.params.v1_loop.value(),
//                 reverse: self.params.v1_reverse.value(),
//                 hold: self.params.v1_hold.value(),
//                 filter_cutoff: self.params.v1_filter_cutoff.smoothed.next(),
//                 filter_q: self.params.v1_filter_q.smoothed.next(),
//                 volume: self.params.v1_volume.smoothed.next(),
//                 grain_size: self.params.v1_grain_size.smoothed.next(),
//                 grain_pitch: self.params.v1_grain_pitch.smoothed.next(),
//                 grain_density: self.params.v1_grain_density.smoothed.next(),
//                 grain_spray: self.params.v1_grain_spray.smoothed.next(),
//                 grain_feedback: self.params.v1_grain_feedback.smoothed.next(),
//                 grain_direction: self.params.v1_grain_direction.value(),
//                 grain_mix: self.params.v1_grain_mix.smoothed.next(),
//             },
//             2 => synth::SingleVoiceParams {
//                 start: self.params.v2_start.smoothed.next(),
//                 end: self.params.v2_end.smoothed.next(),
//                 speed: self.params.v2_speed.smoothed.next(),
//                 loop_mode: self.params.v2_loop.value(),
//                 reverse: self.params.v2_reverse.value(),
//                 hold: self.params.v2_hold.value(),
//                 filter_cutoff: self.params.v2_filter_cutoff.smoothed.next(),
//                 filter_q: self.params.v2_filter_q.smoothed.next(),
//                 volume: self.params.v2_volume.smoothed.next(),
//                 grain_size: self.params.v2_grain_size.smoothed.next(),
//                 grain_pitch: self.params.v2_grain_pitch.smoothed.next(),
//                 grain_density: self.params.v2_grain_density.smoothed.next(),
//                 grain_spray: self.params.v2_grain_spray.smoothed.next(),
//                 grain_feedback: self.params.v2_grain_feedback.smoothed.next(),
//                 grain_direction: self.params.v2_grain_direction.value(),
//                 grain_mix: self.params.v2_grain_mix.smoothed.next(),
//             },
//             3 => synth::SingleVoiceParams {
//                 start: self.params.v3_start.smoothed.next(),
//                 end: self.params.v3_end.smoothed.next(),
//                 speed: self.params.v3_speed.smoothed.next(),
//                 loop_mode: self.params.v3_loop.value(),
//                 reverse: self.params.v3_reverse.value(),
//                 hold: self.params.v3_hold.value(),
//                 filter_cutoff: self.params.v3_filter_cutoff.smoothed.next(),
//                 filter_q: self.params.v3_filter_q.smoothed.next(),
//                 volume: self.params.v3_volume.smoothed.next(),
//                 grain_size: self.params.v3_grain_size.smoothed.next(),
//                 grain_pitch: self.params.v3_grain_pitch.smoothed.next(),
//                 grain_density: self.params.v3_grain_density.smoothed.next(),
//                 grain_spray: self.params.v3_grain_spray.smoothed.next(),
//                 grain_feedback: self.params.v3_grain_feedback.smoothed.next(),
//                 grain_direction: self.params.v3_grain_direction.value(),
//                 grain_mix: self.params.v3_grain_mix.smoothed.next(),
//             },
//             4 => synth::SingleVoiceParams {
//                 start: self.params.v4_start.smoothed.next(),
//                 end: self.params.v4_end.smoothed.next(),
//                 speed: self.params.v4_speed.smoothed.next(),
//                 loop_mode: self.params.v4_loop.value(),
//                 reverse: self.params.v4_reverse.value(),
//                 hold: self.params.v4_hold.value(),
//                 filter_cutoff: self.params.v4_filter_cutoff.smoothed.next(),
//                 filter_q: self.params.v4_filter_q.smoothed.next(),
//                 volume: self.params.v4_volume.smoothed.next(),
//                 grain_size: self.params.v4_grain_size.smoothed.next(),
//                 grain_pitch: self.params.v4_grain_pitch.smoothed.next(),
//                 grain_density: self.params.v4_grain_density.smoothed.next(),
//                 grain_spray: self.params.v4_grain_spray.smoothed.next(),
//                 grain_feedback: self.params.v4_grain_feedback.smoothed.next(),
//                 grain_direction: self.params.v4_grain_direction.value(),
//                 grain_mix: self.params.v4_grain_mix.smoothed.next(),
//             },
//             5 => synth::SingleVoiceParams {
//                 start: self.params.v5_start.smoothed.next(),
//                 end: self.params.v5_end.smoothed.next(),
//                 speed: self.params.v5_speed.smoothed.next(),
//                 loop_mode: self.params.v5_loop.value(),
//                 reverse: self.params.v5_reverse.value(),
//                 hold: self.params.v5_hold.value(),
//                 filter_cutoff: self.params.v5_filter_cutoff.smoothed.next(),
//                 filter_q: self.params.v5_filter_q.smoothed.next(),
//                 volume: self.params.v5_volume.smoothed.next(),
//                 grain_size: self.params.v5_grain_size.smoothed.next(),
//                 grain_pitch: self.params.v5_grain_pitch.smoothed.next(),
//                 grain_density: self.params.v5_grain_density.smoothed.next(),
//                 grain_spray: self.params.v5_grain_spray.smoothed.next(),
//                 grain_feedback: self.params.v5_grain_feedback.smoothed.next(),
//                 grain_direction: self.params.v5_grain_direction.value(),
//                 grain_mix: self.params.v5_grain_mix.smoothed.next(),
//             },
//             6 => synth::SingleVoiceParams {
//                 start: self.params.v6_start.smoothed.next(),
//                 end: self.params.v6_end.smoothed.next(),
//                 speed: self.params.v6_speed.smoothed.next(),
//                 loop_mode: self.params.v6_loop.value(),
//                 reverse: self.params.v6_reverse.value(),
//                 hold: self.params.v6_hold.value(),
//                 filter_cutoff: self.params.v6_filter_cutoff.smoothed.next(),
//                 filter_q: self.params.v6_filter_q.smoothed.next(),
//                 volume: self.params.v6_volume.smoothed.next(),
//                 grain_size: self.params.v6_grain_size.smoothed.next(),
//                 grain_pitch: self.params.v6_grain_pitch.smoothed.next(),
//                 grain_density: self.params.v6_grain_density.smoothed.next(),
//                 grain_spray: self.params.v6_grain_spray.smoothed.next(),
//                 grain_feedback: self.params.v6_grain_feedback.smoothed.next(),
//                 grain_direction: self.params.v6_grain_direction.value(),
//                 grain_mix: self.params.v6_grain_mix.smoothed.next(),
//             },
//             _ => synth::SingleVoiceParams {
//                 start: self.params.v7_start.smoothed.next(),
//                 end: self.params.v7_end.smoothed.next(),
//                 speed: self.params.v7_speed.smoothed.next(),
//                 loop_mode: self.params.v7_loop.value(),
//                 reverse: self.params.v7_reverse.value(),
//                 hold: self.params.v7_hold.value(),
//                 filter_cutoff: self.params.v7_filter_cutoff.smoothed.next(),
//                 filter_q: self.params.v7_filter_q.smoothed.next(),
//                 volume: self.params.v7_volume.smoothed.next(),
//                 grain_size: self.params.v7_grain_size.smoothed.next(),
//                 grain_pitch: self.params.v7_grain_pitch.smoothed.next(),
//                 grain_density: self.params.v7_grain_density.smoothed.next(),
//                 grain_spray: self.params.v7_grain_spray.smoothed.next(),
//                 grain_feedback: self.params.v7_grain_feedback.smoothed.next(),
//                 grain_direction: self.params.v7_grain_direction.value(),
//                 grain_mix: self.params.v7_grain_mix.smoothed.next(),
//             },
//         }
//     }
// }

impl SampleSlicer {
    fn get_voice_params(&self, idx: usize) -> synth::SingleVoiceParams {
        let p = &*self.params;

        macro_rules! voice {
            (
                $start:ident, $end:ident, $speed:ident, $speed_step:ident,
                $lp:ident, $reverse:ident, $hold:ident,
                $cutoff:ident, $q:ident, $volume:ident,
                $gsize:ident, $gpitch:ident, $gpitch_step:ident, $gdensity:ident,
                $gspray:ident, $gfeedback:ident, $gdir:ident, $gmix:ident
            ) => {{
                let raw_speed = p.$speed.smoothed.next();
                let speed = if p.$speed_step.value() {
                    synth::quantize_speed(raw_speed)
                } else {
                    raw_speed
                };
                let raw_pitch = p.$gpitch.smoothed.next();
                let grain_pitch = if p.$gpitch_step.value() {
                    synth::quantize_semitones(raw_pitch)
                } else {
                    raw_pitch
                };
                synth::SingleVoiceParams {
                    start: p.$start.smoothed.next(),
                    end: p.$end.smoothed.next(),
                    speed,
                    loop_mode: p.$lp.value(),
                    reverse: p.$reverse.value(),
                    hold: p.$hold.value(),
                    filter_cutoff: p.$cutoff.smoothed.next(),
                    filter_q: p.$q.smoothed.next(),
                    volume: p.$volume.smoothed.next(),
                    grain_size: p.$gsize.smoothed.next(),
                    grain_pitch,
                    grain_density: p.$gdensity.smoothed.next(),
                    grain_spray: p.$gspray.smoothed.next(),
                    grain_feedback: p.$gfeedback.smoothed.next(),
                    grain_direction: p.$gdir.value(),
                    grain_mix: p.$gmix.smoothed.next(),
                }
            }};
        }

        match idx {
            0 => voice!(
                v0_start,
                v0_end,
                v0_speed,
                v0_speed_step,
                v0_loop,
                v0_reverse,
                v0_hold,
                v0_filter_cutoff,
                v0_filter_q,
                v0_volume,
                v0_grain_size,
                v0_grain_pitch,
                v0_grain_pitch_step,
                v0_grain_density,
                v0_grain_spray,
                v0_grain_feedback,
                v0_grain_direction,
                v0_grain_mix
            ),
            1 => voice!(
                v1_start,
                v1_end,
                v1_speed,
                v1_speed_step,
                v1_loop,
                v1_reverse,
                v1_hold,
                v1_filter_cutoff,
                v1_filter_q,
                v1_volume,
                v1_grain_size,
                v1_grain_pitch,
                v1_grain_pitch_step,
                v1_grain_density,
                v1_grain_spray,
                v1_grain_feedback,
                v1_grain_direction,
                v1_grain_mix
            ),
            2 => voice!(
                v2_start,
                v2_end,
                v2_speed,
                v2_speed_step,
                v2_loop,
                v2_reverse,
                v2_hold,
                v2_filter_cutoff,
                v2_filter_q,
                v2_volume,
                v2_grain_size,
                v2_grain_pitch,
                v2_grain_pitch_step,
                v2_grain_density,
                v2_grain_spray,
                v2_grain_feedback,
                v2_grain_direction,
                v2_grain_mix
            ),
            3 => voice!(
                v3_start,
                v3_end,
                v3_speed,
                v3_speed_step,
                v3_loop,
                v3_reverse,
                v3_hold,
                v3_filter_cutoff,
                v3_filter_q,
                v3_volume,
                v3_grain_size,
                v3_grain_pitch,
                v3_grain_pitch_step,
                v3_grain_density,
                v3_grain_spray,
                v3_grain_feedback,
                v3_grain_direction,
                v3_grain_mix
            ),
            4 => voice!(
                v4_start,
                v4_end,
                v4_speed,
                v4_speed_step,
                v4_loop,
                v4_reverse,
                v4_hold,
                v4_filter_cutoff,
                v4_filter_q,
                v4_volume,
                v4_grain_size,
                v4_grain_pitch,
                v4_grain_pitch_step,
                v4_grain_density,
                v4_grain_spray,
                v4_grain_feedback,
                v4_grain_direction,
                v4_grain_mix
            ),
            5 => voice!(
                v5_start,
                v5_end,
                v5_speed,
                v5_speed_step,
                v5_loop,
                v5_reverse,
                v5_hold,
                v5_filter_cutoff,
                v5_filter_q,
                v5_volume,
                v5_grain_size,
                v5_grain_pitch,
                v5_grain_pitch_step,
                v5_grain_density,
                v5_grain_spray,
                v5_grain_feedback,
                v5_grain_direction,
                v5_grain_mix
            ),
            6 => voice!(
                v6_start,
                v6_end,
                v6_speed,
                v6_speed_step,
                v6_loop,
                v6_reverse,
                v6_hold,
                v6_filter_cutoff,
                v6_filter_q,
                v6_volume,
                v6_grain_size,
                v6_grain_pitch,
                v6_grain_pitch_step,
                v6_grain_density,
                v6_grain_spray,
                v6_grain_feedback,
                v6_grain_direction,
                v6_grain_mix
            ),
            _ => voice!(
                v7_start,
                v7_end,
                v7_speed,
                v7_speed_step,
                v7_loop,
                v7_reverse,
                v7_hold,
                v7_filter_cutoff,
                v7_filter_q,
                v7_volume,
                v7_grain_size,
                v7_grain_pitch,
                v7_grain_pitch_step,
                v7_grain_density,
                v7_grain_spray,
                v7_grain_feedback,
                v7_grain_direction,
                v7_grain_mix
            ),
        }
    }
}

impl ClapPlugin for SampleSlicer {
    const CLAP_ID: &'static str = "com.custom.sample-slicer";
    const CLAP_DESCRIPTION: Option<&'static str> =
        Some("8-voice sample playback with granular synthesis");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::Instrument,
        ClapFeature::Sampler,
        ClapFeature::Stereo,
    ];
}

impl Vst3Plugin for SampleSlicer {
    const VST3_CLASS_ID: [u8; 16] = *b"SampleSlicerAAAA";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] = &[
        Vst3SubCategory::Instrument,
        Vst3SubCategory::Sampler,
        Vst3SubCategory::Stereo,
    ];
}

nih_export_clap!(SampleSlicer);
nih_export_vst3!(SampleSlicer);
