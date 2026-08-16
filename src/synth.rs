use rand::Rng;
use std::sync::Arc;

// #[derive(Clone, Debug)]
// pub struct SampleData {
//     pub samples: Arc<Vec<f32>>,
//     pub sample_rate: u32,
//     pub name: String,
// }

/// Number of samples summarised per entry in `SampleData::peaks`.
pub const PEAK_BLOCK: usize = 64;

#[derive(Clone, Debug)]
pub struct SampleData {
    pub samples: Arc<Vec<f32>>,
    /// Precomputed (min, max) per `PEAK_BLOCK` samples, used by the waveform
    /// display so redrawing doesn't have to scan the whole file every frame.
    pub peaks: Arc<Vec<(f32, f32)>>,
    pub sample_rate: u32,
    pub name: String,
}

impl SampleData {
    pub fn new(samples: Vec<f32>, sample_rate: u32, name: String) -> Self {
        let peaks: Vec<(f32, f32)> = samples
            .chunks(PEAK_BLOCK)
            .map(|chunk| {
                chunk
                    .iter()
                    .fold((f32::MAX, f32::MIN), |(lo, hi), &s| (lo.min(s), hi.max(s)))
            })
            .collect();

        Self {
            samples: Arc::new(samples),
            peaks: Arc::new(peaks),
            sample_rate,
            name,
        }
    }

    /// Convert a normalized (0..=1) position into seconds.
    pub fn norm_to_seconds(&self, norm: f32) -> f32 {
        if self.sample_rate == 0 {
            return 0.0;
        }
        norm.clamp(0.0, 1.0) * self.samples.len() as f32 / self.sample_rate as f32
    }
}

/// Must match the `FloatRange` used for the per-voice `Speed` params.
pub const SPEED_MIN: f32 = 0.1;
pub const SPEED_MAX: f32 = 4.0;

pub fn speed_to_semitones(speed: f32) -> f32 {
    12.0 * speed.max(1.0e-6).log2()
}

pub fn semitones_to_speed(semitones: f32) -> f32 {
    2.0f32.powf(semitones / 12.0)
}

/// Snap a playback speed to the nearest exact semitone re-pitch, staying
/// inside the speed param's range.
pub fn quantize_speed(speed: f32) -> f32 {
    let min_st = speed_to_semitones(SPEED_MIN).ceil();
    let max_st = speed_to_semitones(SPEED_MAX).floor();
    let st = speed_to_semitones(speed).round().clamp(min_st, max_st);
    semitones_to_speed(st).clamp(SPEED_MIN, SPEED_MAX)
}

/// Snap a semitone offset (e.g. grain pitch) to whole semitones.
pub fn quantize_semitones(semitones: f32) -> f32 {
    semitones.round()
}

#[derive(Clone)]
pub struct BiquadFilter {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
    last_freq: f32,
    last_q: f32,
    sample_rate: f32,
}

impl BiquadFilter {
    pub fn new(cutoff_hz: f32, q: f32, sample_rate: f32) -> Self {
        let mut filter = Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
            last_freq: -1.0,
            last_q: -1.0,
            sample_rate,
        };
        filter.set_params(cutoff_hz, q);
        filter
    }

    pub fn set_params(&mut self, cutoff_hz: f32, q: f32) {
        if (self.last_freq - cutoff_hz).abs() < 0.5 && (self.last_q - q).abs() < 0.01 {
            return;
        }
        self.last_freq = cutoff_hz;
        self.last_q = q;
        let cutoff = cutoff_hz.clamp(20.0, self.sample_rate * 0.49);
        let q = q.clamp(0.1, 30.0);
        let omega = 2.0 * std::f32::consts::PI * cutoff / self.sample_rate;
        let sin_omega = omega.sin();
        let cos_omega = omega.cos();
        let alpha = sin_omega / (2.0 * q);
        let a0 = 1.0 + alpha;
        self.b0 = ((1.0 - cos_omega) / 2.0) / a0;
        self.b1 = (1.0 - cos_omega) / a0;
        self.b2 = ((1.0 - cos_omega) / 2.0) / a0;
        self.a1 = (-2.0 * cos_omega) / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    pub fn process(&mut self, input: f32) -> f32 {
        let output = self.b0 * input + self.z1;
        self.z1 = self.b1 * input - self.a1 * output + self.z2;
        self.z2 = self.b2 * input - self.a2 * output;
        output
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SingleVoiceParams {
    pub start: f32,
    pub end: f32,
    pub speed: f32,
    pub loop_mode: bool,
    pub reverse: bool,
    pub hold: bool,
    pub filter_cutoff: f32,
    pub filter_q: f32,
    pub volume: f32,
    pub grain_size: f32,
    pub grain_pitch: f32,
    pub grain_density: f32,
    pub grain_spray: f32,
    pub grain_feedback: f32,
    pub grain_direction: i32,
    pub grain_mix: f32,
}

#[derive(Clone)]
struct Grain {
    position: f64,
    age: f32,
    max_age: f32,
    direction: i32,
}

impl Grain {
    fn new(start_pos: f64, grain_size: f32, direction: i32) -> Self {
        let max_age = (grain_size / 1000.0).max(0.001);
        Self {
            position: start_pos,
            age: 0.0,
            max_age,
            direction,
        }
    }

    fn window(&self) -> f32 {
        let t = (self.age / self.max_age).clamp(0.0, 1.0);
        ((t * std::f32::consts::PI).sin()).max(0.0)
    }
}

fn ring_sample_at(buffer: &[f32], pos: f64) -> f32 {
    let len = buffer.len();
    if len < 2 {
        return 0.0;
    }
    let len_f = len as f64;
    let wrapped = pos.rem_euclid(len_f);
    let idx = (wrapped as usize).min(len - 1);
    let frac = (wrapped - idx as f64) as f32;
    let next = (idx + 1) % len;
    let s0 = buffer[idx];
    let s1 = buffer[next];
    s0 + frac * (s1 - s0)
}

// #[derive(Clone)]
// pub struct SingleVoiceState {
//     position: f64,
//     pub playhead: f32,
//     pub active: bool,
//     playing: bool,
//     note_on: bool,
//     grains: Vec<Grain>,
//     filter: BiquadFilter,
//     grain_counter: f32,
//     grain_buffer: Vec<f32>,
//     grain_write_pos: usize,
//     sample_data: Option<Arc<Vec<f32>>>,
// }

// impl SingleVoiceState {
//     fn new(sample_rate: f32) -> Self {
//         let buf_len = ((sample_rate * 2.0).max(2.0)) as usize;
//         Self {
//             position: 0.0,
//             playhead: 0.0,
//             active: false,
//             playing: false,
//             note_on: false,
//             grains: Vec::new(),
//             filter: BiquadFilter::new(20000.0, 0.707, sample_rate),
//             grain_counter: 0.0,
//             grain_buffer: vec![0.0; buf_len],
//             grain_write_pos: 0,
//             sample_data: None,
//         }
//     }

//     fn reset(&mut self) {
//         self.position = 0.0;
//         self.active = false;
//         self.playhead = 0.0;
//         self.playing = false;
//         self.note_on = false;
//         self.grains.clear();
//         self.filter.reset();
//         self.grain_counter = 0.0;
//         self.grain_write_pos = 0;
//         self.grain_buffer.iter_mut().for_each(|s| *s = 0.0);
//     }
// }

#[derive(Clone)]
pub struct SingleVoiceState {
    position: f64,
    /// Absolute position in the sample, normalized 0..=1 (NOT relative to the
    /// start/end region), so the editor can place it directly on the waveform.
    pub playhead: f32,
    /// Whether the playhead should be shown (voice is actually sounding).
    pub playhead_visible: bool,
    pub active: bool,
    playing: bool,
    note_on: bool,
    grains: Vec<Grain>,
    filter: BiquadFilter,
    grain_counter: f32,
    grain_buffer: Vec<f32>,
    grain_write_pos: usize,
    sample_data: Option<Arc<Vec<f32>>>,
}

impl SingleVoiceState {
    fn new(sample_rate: f32) -> Self {
        let buf_len = ((sample_rate * 2.0).max(2.0)) as usize;
        Self {
            position: 0.0,
            playhead: 0.0,
            playhead_visible: false,
            active: false,
            playing: false,
            note_on: false,
            grains: Vec::new(),
            filter: BiquadFilter::new(20000.0, 0.707, sample_rate),
            grain_counter: 0.0,
            grain_buffer: vec![0.0; buf_len],
            grain_write_pos: 0,
            sample_data: None,
        }
    }

    fn reset(&mut self) {
        self.position = 0.0;
        self.playhead = 0.0;
        self.playhead_visible = false;
        self.active = false;
        self.playing = false;
        self.note_on = false;
        self.grains.clear();
        self.filter.reset();
        self.grain_counter = 0.0;
        self.grain_write_pos = 0;
        self.grain_buffer.iter_mut().for_each(|s| *s = 0.0);
    }
}

#[derive(Clone)]
pub struct VoicePool {
    voices: [SingleVoiceState; 8],
    sample_rate: f32,
}

impl VoicePool {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            voices: [
                SingleVoiceState::new(sample_rate),
                SingleVoiceState::new(sample_rate),
                SingleVoiceState::new(sample_rate),
                SingleVoiceState::new(sample_rate),
                SingleVoiceState::new(sample_rate),
                SingleVoiceState::new(sample_rate),
                SingleVoiceState::new(sample_rate),
                SingleVoiceState::new(sample_rate),
            ],
            sample_rate,
        }
    }

    pub fn voice_active(&self, idx: usize) -> bool {
        self.voices[idx].active
    }

    // pub fn voice_playhead(&self, idx: usize) -> f32 {
    //     self.voices[idx].playhead
    // }

    /// Absolute normalized (0..=1) playhead for the voice, or `None` if the
    /// voice isn't currently sounding.
    pub fn voice_playhead(&self, idx: usize) -> Option<f32> {
        let voice = self.voices.get(idx)?;
        if voice.playhead_visible {
            Some(voice.playhead)
        } else {
            None
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        self.sample_rate = sample_rate;
        let buf_len = ((sample_rate * 2.0).max(2.0)) as usize;
        for voice in &mut self.voices {
            voice.filter = BiquadFilter::new(20000.0, 0.707, sample_rate);
            voice.grain_buffer = vec![0.0; buf_len];
            voice.grain_write_pos = 0;
        }
    }

    pub fn reset(&mut self) {
        for voice in &mut self.voices {
            voice.reset();
        }
    }

    // pub fn trigger_voice(
    //     &mut self,
    //     idx: usize,
    //     sample_data: Option<&SampleData>,
    //     _velocity: f32,
    //     params: &SingleVoiceParams,
    // ) {
    //     if idx >= 8 {
    //         return;
    //     }
    //     let voice = &mut self.voices[idx];
    //     voice.note_on = true;
    //     voice.playing = true;
    //     voice.grains.clear();
    //     voice.active = true;

    //     if let Some(data) = sample_data {
    //         let len = data.samples.len() as f32;
    //         let start_sample = (params.start * len).max(0.0);
    //         let end_sample = (params.end * len).max(0.0);

    //         if params.reverse {
    //             voice.position = (end_sample - 1.0).max(start_sample) as f64;
    //         } else {
    //             voice.position = start_sample as f64;
    //         }
    //         voice.sample_data = Some(data.samples.clone());
    //     }
    // }

    pub fn trigger_voice(
        &mut self,
        idx: usize,
        sample_data: Option<&SampleData>,
        _velocity: f32,
        params: &SingleVoiceParams,
    ) {
        if idx >= 8 {
            return;
        }
        let voice = &mut self.voices[idx];
        voice.note_on = true;
        voice.playing = true;
        voice.grains.clear();
        voice.active = true;
        voice.playhead_visible = false;

        if let Some(data) = sample_data {
            let len = data.samples.len() as f32;
            if len <= 0.0 {
                return;
            }
            let start_sample = (params.start * len).max(0.0);
            let end_sample = (params.end * len).max(0.0);
            if params.reverse {
                voice.position = (end_sample - 1.0).max(start_sample) as f64;
            } else {
                voice.position = start_sample as f64;
            }
            voice.playhead = (voice.position as f32 / len).clamp(0.0, 1.0);
            voice.playhead_visible = true;
            voice.sample_data = Some(data.samples.clone());
        }
    }

    pub fn release_voice(&mut self, idx: usize) {
        if idx < 8 {
            self.voices[idx].note_on = false;
            if !self.voices[idx].note_on {
                self.voices[idx].active = false;
            }
        }
    }

    // pub fn process_voice(&mut self, idx: usize, params: &SingleVoiceParams) -> f32 {
    //     if idx >= 8 {
    //         return 0.0;
    //     }

    //     {
    //         let voice = &mut self.voices[idx];
    //         voice
    //             .filter
    //             .set_params(params.filter_cutoff, params.filter_q);

    //         if !voice.playing && !voice.note_on {
    //             return 0.0;
    //         }
    //     }

    //     let sample_data = self.voices[idx].sample_data.clone();

    //     let mut output = if let Some(sample_data) = sample_data {
    //         // The granular engine is now a post-effect on the already
    //         // speed/pitch-shifted sampler output, not a re-read of the raw
    //         // sample — so Speed stays intact and Mix controls how much of the
    //         // chopped/re-pitched grain texture is blended in.
    //         let dry = self.process_sampler(idx, params, &sample_data);
    //         let wet = self.process_granular(idx, params, dry);
    //         let mix = params.grain_mix.clamp(0.0, 1.0);
    //         dry + (wet - dry) * mix
    //     } else {
    //         0.0
    //     };

    //     {
    //         let voice = &mut self.voices[idx];

    //         output = voice.filter.process(output);
    //         output *= params.volume;

    //         if !voice.note_on && !params.hold {
    //             voice.playing = false;
    //             voice.active = false;
    //         }
    //     }

    //     output
    // }

    pub fn process_voice(&mut self, idx: usize, params: &SingleVoiceParams) -> f32 {
        if idx >= 8 {
            return 0.0;
        }
        {
            let voice = &mut self.voices[idx];
            voice
                .filter
                .set_params(params.filter_cutoff, params.filter_q);
            if !voice.playing && !voice.note_on {
                voice.playhead_visible = false;
                return 0.0;
            }
        }
        let sample_data = self.voices[idx].sample_data.clone();
        let mut output = if let Some(sample_data) = sample_data {
            // The granular engine is a post-effect on the already
            // speed/pitch-shifted sampler output; Mix blends it in.
            let dry = self.process_sampler(idx, params, &sample_data);
            let wet = self.process_granular(idx, params, dry);
            let mix = params.grain_mix.clamp(0.0, 1.0);
            dry + (wet - dry) * mix
        } else {
            0.0
        };
        {
            let voice = &mut self.voices[idx];
            output = voice.filter.process(output);
            output *= params.volume;
            if !voice.note_on && !params.hold {
                voice.playing = false;
                voice.active = false;
                voice.playhead_visible = false;
            }
        }
        output
    }

    // fn process_sampler(
    //     &mut self,
    //     idx: usize,
    //     params: &SingleVoiceParams,
    //     sample_data: &Arc<Vec<f32>>,
    // ) -> f32 {
    //     let voice = &mut self.voices[idx];

    //     let len = sample_data.len() as f64;
    //     let start_sample = (params.start as f64 * len).floor();
    //     let end_sample = (params.end as f64 * len).floor();

    //     let range = end_sample - start_sample;
    //     if range <= 1.0 {
    //         return 0.0;
    //     }

    //     let speed = params.speed.max(0.001) as f64;
    //     let step = if params.reverse { -speed } else { speed };

    //     // Check bounds before reading
    //     if params.reverse {
    //         if voice.position <= start_sample {
    //             if params.loop_mode && (voice.note_on || params.hold) {
    //                 voice.position = end_sample - 1.0;
    //             } else {
    //                 voice.playing = params.hold;
    //                 return 0.0;
    //             }
    //         }
    //     } else {
    //         if voice.position >= end_sample {
    //             if params.loop_mode && (voice.note_on || params.hold) {
    //                 voice.position = start_sample;
    //             } else {
    //                 voice.playing = params.hold;
    //                 return 0.0;
    //             }
    //         }
    //     }

    //     let idx_pos = voice.position as usize;
    //     if idx_pos + 1 >= sample_data.len() {
    //         return 0.0;
    //     }

    //     let frac = (voice.position - idx_pos as f64) as f32;
    //     let s0 = sample_data[idx_pos];
    //     let s1 = sample_data[(idx_pos + 1).min(sample_data.len() - 1)];

    //     let output = s0 + frac * (s1 - s0);

    //     voice.position += step;
    //     voice.playhead = ((voice.position - start_sample) / range).clamp(0.0, 1.0) as f32;

    //     output
    // }

    fn process_sampler(
        &mut self,
        idx: usize,
        params: &SingleVoiceParams,
        sample_data: &Arc<Vec<f32>>,
    ) -> f32 {
        let voice = &mut self.voices[idx];
        let len = sample_data.len() as f64;
        let start_sample = (params.start as f64 * len).floor();
        let end_sample = (params.end as f64 * len).floor();
        let range = end_sample - start_sample;
        if range <= 1.0 {
            voice.playhead_visible = false;
            return 0.0;
        }
        let speed = params.speed.max(0.001) as f64;
        let step = if params.reverse { -speed } else { speed };

        // Region boundary handling.
        let hit_boundary = if params.reverse {
            voice.position <= start_sample
        } else {
            voice.position >= end_sample
        };
        if hit_boundary {
            if params.loop_mode && (voice.note_on || params.hold) {
                voice.position = if params.reverse {
                    end_sample - 1.0
                } else {
                    start_sample
                };
            } else {
                voice.playing = params.hold;
                voice.playhead_visible = false;
                return 0.0;
            }
        }

        let idx_pos = voice.position.max(0.0) as usize;
        if idx_pos + 1 >= sample_data.len() {
            voice.playhead_visible = false;
            return 0.0;
        }
        let frac = (voice.position - idx_pos as f64) as f32;
        let s0 = sample_data[idx_pos];
        let s1 = sample_data[idx_pos + 1];
        let output = s0 + frac * (s1 - s0);

        voice.position += step;
        voice.playhead = (voice.position / len).clamp(0.0, 1.0) as f32;
        voice.playhead_visible = true;
        output
    }

    fn process_granular(&mut self, idx: usize, params: &SingleVoiceParams, dry_input: f32) -> f32 {
        let voice = &mut self.voices[idx];
        let buf_len = voice.grain_buffer.len();
        if buf_len < 2 {
            return 0.0;
        }

        let grain_interval = (self.sample_rate / (params.grain_density * 100.0 + 1.0)).max(1.0);
        voice.grain_counter += 1.0;

        if voice.grain_counter > grain_interval && params.grain_density > 0.0 {
            voice.grain_counter = 0.0;
            let mut rng = rand::thread_rng();
            let max_spray = params.grain_spray * self.sample_rate * 0.3;
            let spray = (rng.gen::<f32>() - 0.5) * max_spray * 2.0;
            // Stay just behind the write head so grains only ever read
            // already-recorded (i.e. already speed/pitch-shifted) audio.
            let base_delay = (self.sample_rate * 0.03) as f64;
            let grain_pos = voice.grain_write_pos as f64 - base_delay - spray as f64;

            if voice.grains.len() < 16 {
                voice.grains.push(Grain::new(
                    grain_pos,
                    params.grain_size,
                    params.grain_direction,
                ));
            }
        }

        let pitch_shift = 2.0f32.powf(params.grain_pitch / 12.0);
        let grains = &mut voice.grains;
        let grain_buffer = &voice.grain_buffer;
        let mut wet = 0.0f32;

        grains.retain_mut(|grain| {
            grain.age += 1.0 / self.sample_rate;
            if grain.age < grain.max_age {
                let mut grain_output = ring_sample_at(grain_buffer, grain.position);
                grain_output *= grain.window();
                wet += grain_output * 0.5;

                match grain.direction {
                    0 => grain.position += pitch_shift as f64,
                    1 => grain.position -= pitch_shift as f64,
                    _ => {
                        if grain.age < grain.max_age * 0.5 {
                            grain.position += pitch_shift as f64;
                        } else {
                            grain.position -= pitch_shift as f64;
                        }
                    }
                }
                true
            } else {
                false
            }
        });

        // Record the dry (speed-shifted) signal for future grains, with a touch
        // of the wet signal fed back in so `Feedback` produces evolving,
        // repeating textures instead of one static loop.
        let write_pos = voice.grain_write_pos;
        voice.grain_buffer[write_pos] = dry_input + wet * params.grain_feedback;
        voice.grain_write_pos = (write_pos + 1) % buf_len;

        wet
    }
}

pub fn load_sample_from_file(path: &std::path::Path) -> Result<SampleData, String> {
    use symphonia::core::audio::SampleBuffer;
    use symphonia::core::codecs::DecoderOptions;
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::probe::Hint;

    let file = std::fs::File::open(path).map_err(|e| format!("Failed to open: {}", e))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|e| format!("Probe failed: {}", e))?;

    let mut format = probed.format;
    let track = format.default_track().ok_or("No audio track")?;
    let track_id = track.id;
    let sample_rate = track.codec_params.sample_rate.ok_or("No sample rate")?;
    let channels = track.codec_params.channels.map(|c| c.count()).unwrap_or(1);

    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| format!("Decoder failed: {}", e))?;

    let mut all_samples: Vec<f32> = Vec::new();
    loop {
        match format.next_packet() {
            Ok(packet) => {
                if packet.track_id() != track_id {
                    continue;
                }
                match decoder.decode(&packet) {
                    Ok(decoded) => {
                        let spec = *decoded.spec();
                        let frames = decoded.frames();
                        let mut buf = SampleBuffer::<f32>::new(frames as u64, spec);
                        buf.copy_interleaved_ref(decoded);
                        let samples = buf.samples();
                        if channels > 1 {
                            for i in 0..frames {
                                let sum: f32 =
                                    (0..channels).map(|c| samples[i * channels + c]).sum();
                                all_samples.push(sum / channels as f32);
                            }
                        } else {
                            all_samples.extend_from_slice(samples);
                        }
                    }
                    Err(e) => eprintln!("Decode error (skipping): {}", e),
                }
            }
            Err(symphonia::core::errors::Error::IoError(ref e))
                if e.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break
            }
            Err(e) => return Err(format!("Read error: {}", e)),
        }
    }

    if all_samples.is_empty() {
        return Err("No audio data decoded".to_string());
    }

    let peak = all_samples.iter().map(|s| s.abs()).fold(0.0f32, f32::max);
    if peak > 0.0 {
        let scale = 1.0 / peak;
        for s in all_samples.iter_mut() {
            *s *= scale;
        }
    }

    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("unknown")
        .to_string();

    // Ok(SampleData {
    //     samples: Arc::new(all_samples),
    //     sample_rate,
    //     name,
    // })
    Ok(SampleData::new(all_samples, sample_rate, name))
}
