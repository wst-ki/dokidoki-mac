mod config;
mod rng;
mod scheduler;
mod stats;
mod synth;

use std::ffi::CStr;
use std::os::raw::c_char;
use std::path::PathBuf;
use std::time::Instant;

pub use config::DokiConfig;
pub use scheduler::{DokiAlgorithm, DokiEvent, DokiPhase, DokiSnapshot, Scheduler};
pub use synth::{synthesize_cue_wav, DokiCueKind, DokiSoundPreset};

/// Opaque engine handle passed across the Swift/C ABI boundary.
pub struct DokiEngine {
    scheduler: Scheduler,
}

#[repr(C)]
pub struct DokiByteBuffer {
    pub data: *mut u8,
    pub len: usize,
}

#[no_mangle]
pub extern "C" fn doki_engine_new(config_path: *const c_char) -> *mut DokiEngine {
    let path = if config_path.is_null() {
        None
    } else {
        unsafe { CStr::from_ptr(config_path) }
            .to_str()
            .ok()
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
    };
    let engine = Box::new(DokiEngine {
        scheduler: Scheduler::new(path),
    });
    Box::into_raw(engine)
}

#[no_mangle]
pub extern "C" fn doki_engine_free(engine: *mut DokiEngine) {
    if !engine.is_null() {
        unsafe {
            let mut boxed = Box::from_raw(engine);
            boxed.scheduler.flush_stats();
            drop(boxed);
        }
    }
}

#[no_mangle]
pub extern "C" fn doki_flush_stats(engine: *mut DokiEngine) {
    if engine.is_null() {
        return;
    }
    unsafe {
        (*engine).scheduler.flush_stats();
    }
}

#[no_mangle]
pub extern "C" fn doki_get_config(engine: *const DokiEngine) -> DokiConfig {
    if engine.is_null() {
        return DokiConfig::default();
    }
    unsafe { (*engine).scheduler.config() }
}

#[no_mangle]
pub extern "C" fn doki_set_config(engine: *mut DokiEngine, config: DokiConfig) {
    if engine.is_null() {
        return;
    }
    unsafe {
        (*engine).scheduler.set_config(config);
    }
}

#[no_mangle]
pub extern "C" fn doki_start_focus(engine: *mut DokiEngine) {
    if engine.is_null() {
        return;
    }
    unsafe {
        (*engine).scheduler.start_focus(Instant::now());
    }
}

#[no_mangle]
pub extern "C" fn doki_pause(engine: *mut DokiEngine) {
    if engine.is_null() {
        return;
    }
    unsafe {
        (*engine).scheduler.pause(Instant::now());
    }
}

#[no_mangle]
pub extern "C" fn doki_resume(engine: *mut DokiEngine) {
    if engine.is_null() {
        return;
    }
    unsafe {
        (*engine).scheduler.resume(Instant::now());
    }
}

#[no_mangle]
pub extern "C" fn doki_stop(engine: *mut DokiEngine) {
    if engine.is_null() {
        return;
    }
    unsafe {
        (*engine).scheduler.stop();
    }
}

#[no_mangle]
pub extern "C" fn doki_skip_rest(engine: *mut DokiEngine) {
    if engine.is_null() {
        return;
    }
    unsafe {
        (*engine).scheduler.skip_rest(Instant::now());
    }
}

#[no_mangle]
pub extern "C" fn doki_trigger_micro_break_now(engine: *mut DokiEngine) {
    if engine.is_null() {
        return;
    }
    unsafe {
        (*engine).scheduler.trigger_micro_break_now(Instant::now());
    }
}

#[no_mangle]
pub extern "C" fn doki_tick(engine: *mut DokiEngine) -> DokiSnapshot {
    if engine.is_null() {
        return Scheduler::new(None).snapshot();
    }
    unsafe { (*engine).scheduler.tick_at(Instant::now()) }
}

#[no_mangle]
pub extern "C" fn doki_snapshot(engine: *const DokiEngine) -> DokiSnapshot {
    if engine.is_null() {
        return Scheduler::new(None).snapshot();
    }
    unsafe { (*engine).scheduler.snapshot() }
}

#[no_mangle]
pub extern "C" fn doki_synth_cue_wav(preset: u32, cue: u32) -> DokiByteBuffer {
    let bytes = synthesize_cue_wav(DokiSoundPreset::from_u32(preset), DokiCueKind::from_u32(cue));
    let boxed = bytes.into_boxed_slice();
    let len = boxed.len();
    let data = Box::into_raw(boxed) as *mut u8;
    DokiByteBuffer { data, len }
}

#[no_mangle]
pub extern "C" fn doki_free_buffer(buf: DokiByteBuffer) {
    if !buf.data.is_null() && buf.len > 0 {
        unsafe {
            let slice_ptr = std::ptr::slice_from_raw_parts_mut(buf.data, buf.len);
            drop(Box::from_raw(slice_ptr));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn test_true_random_and_flow_rhythm_bounds() {
        for algo in [DokiAlgorithm::FlowRhythm as u32, DokiAlgorithm::TrueRandom as u32] {
            let cfg = DokiConfig {
                min_interval_sec: 180,
                max_interval_sec: 300,
                algorithm: algo,
                ..Default::default()
            };
            let mut sched = Scheduler::with_seed(42, cfg);
            for i in 0..200 {
                let d = sched.sample_next_interval();
                assert!(
                    d.as_secs() >= 180 && d.as_secs() <= 300,
                    "interval out of bounds for algo={algo}: {d:?}"
                );
                if algo == DokiAlgorithm::FlowRhythm as u32 && i == 0 {
                    // Warm-up protection maps first interval to >= 40% of range (180 + 0.4*120 = 228s).
                    assert!(d.as_secs() >= 228, "first interval should respect warm-up: {d:?}");
                }
            }
        }
    }

    #[test]
    fn test_deterministic_lifecycle() {
        let cfg = DokiConfig {
            focus_minutes: 2,
            rest_minutes: 1,
            min_interval_sec: 20,
            max_interval_sec: 20,
            micro_break_sec: 10,
            auto_rest: true,
            ..Default::default()
        };
        let mut sched = Scheduler::with_seed(7, cfg);
        let t0 = Instant::now();
        sched.start_focus(t0);
        assert_eq!(sched.snapshot().phase, DokiPhase::Focusing as u32);

        // Advance 20s -> triggers MicroBreakStart
        let snap1 = sched.tick_at(t0 + Duration::from_secs(20));
        assert_eq!(snap1.last_event, DokiEvent::MicroBreakStart as u32);
        assert_eq!(snap1.phase, DokiPhase::MicroBreak as u32);
        assert_eq!(snap1.micro_remaining_sec, 10);

        // Advance 10s -> triggers MicroBreakEnd (100s remaining in focus session)
        let snap2 = sched.tick_at(t0 + Duration::from_secs(30));
        assert_eq!(snap2.last_event, DokiEvent::MicroBreakEnd as u32);
        assert_eq!(snap2.phase, DokiPhase::Focusing as u32);
        assert_eq!(snap2.session_micro_count, 1);

        // Advance in 10s steps until FocusEnd -> LongRest (second micro-break at +50s..+60s, plus remaining 80s)
        let mut cursor = t0 + Duration::from_secs(30);
        let mut focus_end_snap = None;
        for _ in 0..20 {
            cursor += Duration::from_secs(10);
            let s = sched.tick_at(cursor);
            if s.last_event == DokiEvent::FocusEnd as u32 {
                focus_end_snap = Some(s);
                break;
            }
        }
        let snap3 = focus_end_snap.expect("expected FocusEnd");
        assert_eq!(snap3.phase, DokiPhase::LongRest as u32);
        assert_eq!(snap3.session_remaining_sec, 60);

        // Advance 60s -> RestEnd -> Idle
        let snap4 = sched.tick_at(cursor + Duration::from_secs(60));
        assert_eq!(snap4.last_event, DokiEvent::RestEnd as u32);
        assert_eq!(snap4.phase, DokiPhase::Idle as u32);
    }

    #[test]
    fn test_pause_resume_and_sleep_spike_safety() {
        let cfg = DokiConfig {
            focus_minutes: 0, // infinite
            min_interval_sec: 30,
            max_interval_sec: 30,
            micro_break_sec: 10,
            ..Default::default()
        };
        let mut sched = Scheduler::with_seed(99, cfg);
        let t0 = Instant::now();
        sched.start_focus(t0);
        let _ = sched.tick_at(t0 + Duration::from_secs(10));
        sched.pause(t0 + Duration::from_secs(12));
        assert_eq!(sched.snapshot().phase, DokiPhase::Paused as u32);

        // Time passes while paused -> ignored
        let _ = sched.tick_at(t0 + Duration::from_secs(500));
        assert_eq!(sched.snapshot().session_elapsed_sec, 12);

        sched.resume(t0 + Duration::from_secs(500));
        assert_eq!(sched.snapshot().phase, DokiPhase::Focusing as u32);

        // Simulate Mac sleep spike (>120s in one tick): should NOT emit stale chime
        let spike_snap = sched.tick_at(t0 + Duration::from_secs(800));
        assert_eq!(spike_snap.last_event, DokiEvent::None as u32);
        assert_eq!(spike_snap.phase, DokiPhase::Focusing as u32);
    }

    #[test]
    fn test_config_sanitize_and_json_roundtrip() {
        let mut bad = DokiConfig {
            focus_minutes: 9999,
            rest_minutes: 999,
            min_interval_sec: 1,
            max_interval_sec: 2,
            micro_break_sec: 1,
            algorithm: 9,
            sound_preset: 9,
            volume: 2.5,
            muted: true,
            auto_rest: false,
            show_hud: false,
            show_seconds_in_menubar: true,
        };
        bad.sanitize();
        assert_eq!(bad.focus_minutes, 600);
        assert_eq!(bad.rest_minutes, 180);
        assert_eq!(bad.min_interval_sec, 5);
        assert_eq!(bad.max_interval_sec, 5);
        assert_eq!(bad.micro_break_sec, 3);
        assert_eq!(bad.algorithm, 0);
        assert_eq!(bad.sound_preset, 0);
        assert!((bad.volume - 1.0).abs() < 1e-6);

        let dir = std::env::temp_dir().join("dokidoki_test_cfg");
        let path = dir.join("config.json");
        let _ = std::fs::remove_file(&path);
        bad.save_to_path(&path).expect("save config");
        let loaded = DokiConfig::load_from_path(&path);
        assert_eq!(loaded, bad);
        let legacy = DokiConfig::from_json_str("{\"focus_minutes\": 45, \"muted\": true}");
        assert_eq!(legacy.focus_minutes, 45);
        assert!(legacy.muted);
        assert!(!legacy.show_seconds_in_menubar);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_all_9_wav_syntheses_pop_free_and_soft() {
        for preset in [0u32, 1, 2] {
            for cue in [0u32, 1, 2] {
                let buf = doki_synth_cue_wav(preset, cue);
                assert!(!buf.data.is_null() && buf.len > 44);
                let wav = unsafe { std::slice::from_raw_parts(buf.data, buf.len) }.to_vec();
                doki_free_buffer(buf);

                assert_eq!(&wav[0..4], b"RIFF");
                assert_eq!(&wav[8..12], b"WAVE");
                assert_eq!(&wav[12..16], b"fmt ");
                let channels = u16::from_le_bytes([wav[22], wav[23]]);
                let sample_rate = u32::from_le_bytes([wav[24], wav[25], wav[26], wav[27]]);
                let bits = u16::from_le_bytes([wav[34], wav[35]]);
                let data_len = u32::from_le_bytes([wav[40], wav[41], wav[42], wav[43]]) as usize;
                assert_eq!(channels, 2);
                assert_eq!(sample_rate, 48_000);
                assert_eq!(bits, 16);
                assert_eq!(wav.len(), 44 + data_len);

                let samples: Vec<i16> = wav[44..]
                    .chunks_exact(2)
                    .map(|c| i16::from_le_bytes([c[0], c[1]]))
                    .collect();

                // First 40ms (1920 stereo frames = 3840 samples) must be quiet (anti-pop pre-roll).
                let preroll_max = samples[..3840].iter().map(|s| s.unsigned_abs()).max().unwrap();
                assert!(preroll_max <= 5, "pre-roll not silent for p={preset} c={cue}: {preroll_max}");

                // Final 200 samples must be strictly zero.
                assert!(
                    samples[samples.len() - 200..].iter().all(|&s| s == 0),
                    "tail not zero for p={preset} c={cue}"
                );

                // Peak between 6% and 65% of full scale (soft, non-clipping).
                let peak = samples.iter().map(|s| s.unsigned_abs() as f64).fold(0.0, f64::max);
                let norm_peak = peak / i16::MAX as f64;
                assert!(
                    (0.06..=0.65).contains(&norm_peak),
                    "peak out of soft range for p={preset} c={cue}: {norm_peak:.3}"
                );

                // Near-zero DC offset.
                let mean = samples.iter().map(|&s| s as f64).sum::<f64>() / samples.len() as f64;
                assert!(mean.abs() < 20.0, "DC offset too high for p={preset} c={cue}: {mean:.2}");
            }
        }
    }

    #[test]
    fn test_current_local_date_format() {
        let d = stats::current_local_date();
        assert_eq!(d.len(), 10);
        assert_eq!(&d[4..5], "-");
        assert_eq!(&d[7..8], "-");
        assert!(d[0..4].chars().all(|c| c.is_ascii_digit()));
        assert!(d[5..7].chars().all(|c| c.is_ascii_digit()));
        assert!(d[8..10].chars().all(|c| c.is_ascii_digit()));
    }

    #[test]
    fn test_stats_roundtrip_and_day_rollover() {
        let dir = std::env::temp_dir().join("dokidoki_test_stats");
        let _ = std::fs::remove_dir_all(&dir);
        let cfg_path = dir.join("config.json");
        let stats_path = dir.join("stats.json");

        let today = stats::current_local_date();
        let initial = stats::DailyStats {
            date: today.clone(),
            today_focus_sec: 10500,
            today_micro_count: 42,
            total_focus_sec: 20500,
            total_micro_count: 80,
        };
        initial.save_to_path(&stats_path).expect("save stats");

        // Same day reload restores today_* and total_*
        let loaded_same = stats::DailyStats::load_for_date(&stats_path, &today);
        assert_eq!(loaded_same, initial);

        // Next day reload resets today_* to 0 while keeping lifetime totals
        let loaded_next = stats::DailyStats::load_for_date(&stats_path, "2099-01-01");
        assert_eq!(loaded_next.today_focus_sec, 0);
        assert_eq!(loaded_next.today_micro_count, 0);
        assert_eq!(loaded_next.total_focus_sec, 20500);
        assert_eq!(loaded_next.total_micro_count, 80);

        // Scheduler loads today's stats, increments, and persists across restart
        let mut sched = Scheduler::new(Some(cfg_path.clone()));
        assert_eq!(sched.snapshot().today_focus_sec, 10500);
        assert_eq!(sched.snapshot().today_micro_count, 42);
        sched.sync_date("2099-01-02");
        assert_eq!(sched.snapshot().today_focus_sec, 0);
        assert_eq!(sched.snapshot().today_micro_count, 0);
        let after_rollover = stats::DailyStats::load_for_date(&stats_path, "2099-01-02");
        assert_eq!(after_rollover.total_focus_sec, 20500);
        assert_eq!(after_rollover.total_micro_count, 80);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
