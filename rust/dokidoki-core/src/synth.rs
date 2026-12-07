use std::f64::consts::PI;

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DokiSoundPreset {
    WarmBowl = 0,
    WaterDrop = 1,
    SoftMarimba = 2,
}

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DokiCueKind {
    MicroStart = 0,
    MicroEnd = 1,
    SessionDone = 2,
}

const SAMPLE_RATE: u32 = 48_000;
const CHANNELS: u16 = 2;
const PRE_ROLL_SEC: f64 = 0.065; // 65ms silent pre-roll to let Bluetooth/DAC wake cleanly without pop.
const TAIL_FADE_SEC: f64 = 0.060;

struct ToneNote {
    start_sec: f64,
    duration_sec: f64,
    freq_hz: f64,
    gain: f64,
}

impl DokiSoundPreset {
    pub fn from_u32(v: u32) -> Self {
        match v {
            1 => Self::WaterDrop,
            2 => Self::SoftMarimba,
            _ => Self::WarmBowl,
        }
    }
}

impl DokiCueKind {
    pub fn from_u32(v: u32) -> Self {
        match v {
            1 => Self::MicroEnd,
            2 => Self::SessionDone,
            _ => Self::MicroStart,
        }
    }
}

/// Synthesizes a gentle, pop-free 48 kHz 16-bit stereo PCM WAV buffer in memory.
pub fn synthesize_cue_wav(preset: DokiSoundPreset, cue: DokiCueKind) -> Vec<u8> {
    let notes = notes_for(preset, cue);
    let end_sec = notes
        .iter()
        .map(|n| n.start_sec + n.duration_sec)
        .fold(0.5, f64::max)
        + TAIL_FADE_SEC;

    let total_frames = (end_sec * SAMPLE_RATE as f64).ceil() as usize;
    let mut left = vec![0.0f64; total_frames];
    let mut right = vec![0.0f64; total_frames];

    for note in &notes {
        render_note(preset, note, &mut left, &mut right);
    }

    // Soft master fade-out across final 60ms and strict zero on last 250 frames to eliminate tail clicks.
    let fade_frames = (TAIL_FADE_SEC * SAMPLE_RATE as f64) as usize;
    let fade_start = total_frames.saturating_sub(fade_frames + 250);
    for i in fade_start..total_frames {
        if i >= total_frames.saturating_sub(250) {
            left[i] = 0.0;
            right[i] = 0.0;
        } else {
            let pos = (i - fade_start) as f64 / (fade_frames as f64).max(1.0);
            let taper = 0.5 * (1.0 + (PI * pos.clamp(0.0, 1.0)).cos());
            left[i] *= taper;
            right[i] *= taper;
        }
    }

    encode_stereo_wav(&left, &right)
}

fn notes_for(preset: DokiSoundPreset, cue: DokiCueKind) -> Vec<ToneNote> {
    let p = PRE_ROLL_SEC;
    match (preset, cue) {
        // WarmBowl: serene warm fifths & singing bowl harmonics.
        (DokiSoundPreset::WarmBowl, DokiCueKind::MicroStart) => vec![
            ToneNote { start_sec: p, duration_sec: 1.45, freq_hz: 293.66, gain: 0.44 },       // D4
            ToneNote { start_sec: p + 0.275, duration_sec: 1.55, freq_hz: 440.00, gain: 0.36 }, // A4
        ],
        (DokiSoundPreset::WarmBowl, DokiCueKind::MicroEnd) => vec![
            ToneNote { start_sec: p, duration_sec: 1.25, freq_hz: 440.00, gain: 0.32 },       // A4
            ToneNote { start_sec: p + 0.065, duration_sec: 1.25, freq_hz: 659.25, gain: 0.26 }, // E5
        ],
        (DokiSoundPreset::WarmBowl, DokiCueKind::SessionDone) => vec![
            ToneNote { start_sec: p, duration_sec: 1.80, freq_hz: 293.66, gain: 0.42 },       // D4
            ToneNote { start_sec: p + 0.28, duration_sec: 1.80, freq_hz: 369.99, gain: 0.38 }, // F#4
            ToneNote { start_sec: p + 0.56, duration_sec: 1.95, freq_hz: 440.00, gain: 0.36 }, // A4
        ],

        // WaterDrop: pure airy droplets with subtle upward pitch bloom.
        (DokiSoundPreset::WaterDrop, DokiCueKind::MicroStart) => vec![
            ToneNote { start_sec: p, duration_sec: 0.72, freq_hz: 392.00, gain: 0.44 },       // G4
            ToneNote { start_sec: p + 0.24, duration_sec: 0.80, freq_hz: 523.25, gain: 0.40 }, // C5
        ],
        (DokiSoundPreset::WaterDrop, DokiCueKind::MicroEnd) => vec![
            ToneNote { start_sec: p, duration_sec: 0.78, freq_hz: 587.33, gain: 0.42 },       // D5
        ],
        (DokiSoundPreset::WaterDrop, DokiCueKind::SessionDone) => vec![
            ToneNote { start_sec: p, duration_sec: 0.85, freq_hz: 392.00, gain: 0.42 },       // G4
            ToneNote { start_sec: p + 0.24, duration_sec: 0.85, freq_hz: 493.88, gain: 0.38 }, // B4
            ToneNote { start_sec: p + 0.48, duration_sec: 0.95, freq_hz: 587.33, gain: 0.36 }, // D5
        ],

        // SoftMarimba: warm woody fundamental + delicate mallet partial.
        (DokiSoundPreset::SoftMarimba, DokiCueKind::MicroStart) => vec![
            ToneNote { start_sec: p, duration_sec: 1.05, freq_hz: 261.63, gain: 0.46 },       // C4
            ToneNote { start_sec: p + 0.22, duration_sec: 1.15, freq_hz: 392.00, gain: 0.40 }, // G4
        ],
        (DokiSoundPreset::SoftMarimba, DokiCueKind::MicroEnd) => vec![
            ToneNote { start_sec: p, duration_sec: 0.95, freq_hz: 329.63, gain: 0.40 },       // E4
            ToneNote { start_sec: p + 0.15, duration_sec: 1.05, freq_hz: 440.00, gain: 0.36 }, // A4
        ],
        (DokiSoundPreset::SoftMarimba, DokiCueKind::SessionDone) => vec![
            ToneNote { start_sec: p, duration_sec: 1.15, freq_hz: 261.63, gain: 0.42 },       // C4
            ToneNote { start_sec: p + 0.20, duration_sec: 1.15, freq_hz: 329.63, gain: 0.38 }, // E4
            ToneNote { start_sec: p + 0.40, duration_sec: 1.15, freq_hz: 392.00, gain: 0.36 }, // G4
            ToneNote { start_sec: p + 0.60, duration_sec: 1.25, freq_hz: 523.25, gain: 0.34 }, // C5
        ],
    }
}

fn render_note(preset: DokiSoundPreset, note: &ToneNote, left: &mut [f64], right: &mut [f64]) {
    let start_frame = (note.start_sec * SAMPLE_RATE as f64) as usize;
    let len_frames = (note.duration_sec * SAMPLE_RATE as f64) as usize;
    let stereo_offset_frames = (0.00035 * SAMPLE_RATE as f64).round() as usize; // ~0.35ms natural width

    for i in 0..len_frames {
        let t = i as f64 / SAMPLE_RATE as f64;
        let end_window = if i > len_frames.saturating_sub(1440) {
            let rem = (len_frames - i) as f64 / 1440.0;
            0.5 * (1.0 - (PI * rem.clamp(0.0, 1.0)).cos())
        } else {
            1.0
        };

        let (val_l, val_r) = match preset {
            DokiSoundPreset::WarmBowl => {
                let attack = raised_cosine_attack(t, 0.040);
                let breath = 0.94 + 0.06 * (2.0 * PI * 1.6 * t).sin();
                let env1 = attack * (-t / 0.58).exp() * breath * end_window;
                let env2 = attack * (-t / 0.34).exp() * end_window;
                let env3 = attack * (-t / 0.16).exp() * end_window;

                let f = note.freq_hz;
                let shimmer = 0.35;
                let s_l = 0.72 * env1 * (2.0 * PI * (f - shimmer) * t).sin()
                    + 0.20 * env2 * (2.0 * PI * (2.0 * f) * t).sin()
                    + 0.08 * env3 * (2.0 * PI * (2.756 * f) * t).sin();
                let s_r = 0.72 * env1 * (2.0 * PI * (f + shimmer) * t).sin()
                    + 0.20 * env2 * (2.0 * PI * (2.0 * f) * t).sin()
                    + 0.08 * env3 * (2.0 * PI * (2.756 * f) * t).sin();
                (s_l * note.gain, s_r * note.gain)
            }
            DokiSoundPreset::WaterDrop => {
                let attack = raised_cosine_attack(t, 0.025);
                let env = attack * (-t / 0.17).exp() * end_window;
                let env_oct = attack * (-t / 0.085).exp() * end_window;
                // Analytical integral of upward droplet pitch bloom:
                // f(t) = f0 * (1 + k * (1 - exp(-t / tau))) -> phase = 2*pi*f0*((1+k)*t + k*tau*(exp(-t/tau)-1))
                let k = 0.14;
                let tau = 0.045;
                let eff_t = (1.0 + k) * t + k * tau * ((-t / tau).exp() - 1.0);
                let phase = 2.0 * PI * note.freq_hz * eff_t;
                let sample = (0.86 * env * phase.sin() + 0.14 * env_oct * (2.0 * phase).sin()) * note.gain;
                (sample, sample)
            }
            DokiSoundPreset::SoftMarimba => {
                let attack = raised_cosine_attack(t, 0.026);
                let env1 = attack * (-t / 0.28).exp() * end_window;
                let env4 = attack * (-t / 0.055).exp() * end_window;
                let f = note.freq_hz;
                let sample = (0.84 * env1 * (2.0 * PI * f * t).sin()
                    + 0.16 * env4 * (2.0 * PI * (3.98 * f) * t).sin())
                    * note.gain;
                (sample, sample)
            }
        };

        let idx_l = start_frame + i;
        if idx_l < left.len() {
            left[idx_l] += val_l;
        }
        let idx_r = start_frame + i + stereo_offset_frames;
        if idx_r < right.len() {
            right[idx_r] += val_r;
        }
    }
}

#[inline]
fn raised_cosine_attack(t: f64, attack_sec: f64) -> f64 {
    if t >= attack_sec {
        1.0
    } else if t <= 0.0 {
        0.0
    } else {
        0.5 * (1.0 - (PI * t / attack_sec).cos())
    }
}

fn encode_stereo_wav(left: &[f64], right: &[f64]) -> Vec<u8> {
    let frames = left.len().min(right.len());
    let data_bytes = frames * CHANNELS as usize * 2;
    let riff_size = 36 + data_bytes as u32;
    let byte_rate = SAMPLE_RATE * CHANNELS as u32 * 2;
    let block_align = CHANNELS * 2;

    let mut out = Vec::with_capacity(44 + data_bytes);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_size.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // PCM chunk size
    out.extend_from_slice(&1u16.to_le_bytes()); // AudioFormat = 1 (PCM)
    out.extend_from_slice(&CHANNELS.to_le_bytes());
    out.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes()); // BitsPerSample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data_bytes as u32).to_le_bytes());

    for i in 0..frames {
        let l = soft_saturate_i16(left[i]);
        let r = soft_saturate_i16(right[i]);
        out.extend_from_slice(&l.to_le_bytes());
        out.extend_from_slice(&r.to_le_bytes());
    }
    out
}

#[inline]
fn soft_saturate_i16(x: f64) -> i16 {
    let shaped = 0.54 * (x * 0.85).tanh();
    (shaped * i16::MAX as f64)
        .round()
        .clamp(i16::MIN as f64, i16::MAX as f64) as i16
}
