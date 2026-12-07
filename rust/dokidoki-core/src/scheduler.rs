use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::config::DokiConfig;
use crate::rng::Xoshiro256PlusPlus;
use crate::stats::{current_local_date, DailyStats};

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DokiPhase {
    Idle = 0,
    Focusing = 1,
    MicroBreak = 2,
    LongRest = 3,
    Paused = 4,
}

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DokiEvent {
    None = 0,
    MicroBreakStart = 1,
    MicroBreakEnd = 2,
    FocusEnd = 3,
    RestEnd = 4,
}

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DokiAlgorithm {
    FlowRhythm = 0,
    TrueRandom = 1,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DokiSnapshot {
    pub phase: u32,
    pub paused_from_phase: u32,
    pub session_elapsed_sec: u64,
    pub session_remaining_sec: u64,
    pub micro_remaining_sec: u32,
    pub micro_total_sec: u32,
    pub session_micro_count: u32,
    pub today_micro_count: u32,
    pub today_focus_sec: u64,
    pub is_infinite: bool,
    pub last_event: u32,
}

pub struct Scheduler {
    config: DokiConfig,
    rng: Xoshiro256PlusPlus,
    phase: DokiPhase,
    paused_from: DokiPhase,
    last_tick: Option<Instant>,
    session_elapsed: Duration,
    session_remaining: Duration,
    next_micro_remaining: Duration,
    micro_remaining: Duration,
    session_micro_count: u32,
    today_micro_count: u32,
    today_focus: Duration,
    last_interval_ratio: Option<f64>,
    pending_event: DokiEvent,
    config_path: Option<PathBuf>,
    stats_path: Option<PathBuf>,
    stats_date: String,
    base_total_focus_sec: u64,
    base_total_micro_count: u32,
    last_saved_focus_sec: u64,
    last_saved_micro_count: u32,
    last_date_check: Instant,
    stats_dirty: bool,
}

impl Scheduler {
    pub fn new(config_path: Option<PathBuf>) -> Self {
        let mut config = match &config_path {
            Some(path) => DokiConfig::load_from_path(path),
            None => DokiConfig::default(),
        };
        config.sanitize();
        let stats_path = config_path.as_ref().map(|p| p.with_file_name("stats.json"));
        let today = current_local_date();
        let loaded_stats = match &stats_path {
            Some(path) => DailyStats::load_for_date(path, &today),
            None => DailyStats::for_date(&today),
        };
        let base_total_focus_sec = loaded_stats
            .total_focus_sec
            .saturating_sub(loaded_stats.today_focus_sec);
        let base_total_micro_count = loaded_stats
            .total_micro_count
            .saturating_sub(loaded_stats.today_micro_count);
        let rolled_over = loaded_stats.today_focus_sec == 0
            && loaded_stats.today_micro_count == 0
            && (loaded_stats.total_focus_sec > 0 || loaded_stats.total_micro_count > 0);
        Self {
            config,
            rng: Xoshiro256PlusPlus::from_os_entropy(),
            phase: DokiPhase::Idle,
            paused_from: DokiPhase::Idle,
            last_tick: None,
            session_elapsed: Duration::ZERO,
            session_remaining: Duration::ZERO,
            next_micro_remaining: Duration::ZERO,
            micro_remaining: Duration::ZERO,
            session_micro_count: 0,
            today_micro_count: loaded_stats.today_micro_count,
            today_focus: Duration::from_secs(loaded_stats.today_focus_sec),
            last_interval_ratio: None,
            pending_event: DokiEvent::None,
            config_path,
            stats_path,
            stats_date: loaded_stats.date,
            base_total_focus_sec,
            base_total_micro_count,
            last_saved_focus_sec: loaded_stats.today_focus_sec,
            last_saved_micro_count: loaded_stats.today_micro_count,
            last_date_check: Instant::now(),
            stats_dirty: rolled_over,
        }
    }

    #[cfg(test)]
    pub fn with_seed(seed: u64, config: DokiConfig) -> Self {
        let mut cfg = config;
        cfg.sanitize();
        Self {
            config: cfg,
            rng: Xoshiro256PlusPlus::from_seed(seed),
            phase: DokiPhase::Idle,
            paused_from: DokiPhase::Idle,
            last_tick: None,
            session_elapsed: Duration::ZERO,
            session_remaining: Duration::ZERO,
            next_micro_remaining: Duration::ZERO,
            micro_remaining: Duration::ZERO,
            session_micro_count: 0,
            today_micro_count: 0,
            today_focus: Duration::ZERO,
            last_interval_ratio: None,
            pending_event: DokiEvent::None,
            config_path: None,
            stats_path: None,
            stats_date: String::from("2026-12-07"),
            base_total_focus_sec: 0,
            base_total_micro_count: 0,
            last_saved_focus_sec: 0,
            last_saved_micro_count: 0,
            last_date_check: Instant::now(),
            stats_dirty: false,
        }
    }

    /// Rolls over daily counters if the calendar date changed and persists immediately.
    pub fn sync_date(&mut self, current_date: &str) {
        if current_date == self.stats_date {
            return;
        }
        self.base_total_focus_sec = self
            .base_total_focus_sec
            .saturating_add(self.today_focus.as_secs());
        self.base_total_micro_count = self
            .base_total_micro_count
            .saturating_add(self.today_micro_count);
        self.today_focus = Duration::ZERO;
        self.today_micro_count = 0;
        self.stats_date = current_date.to_string();
        self.stats_dirty = true;
        self.flush_stats();
    }

    /// Atomically persists daily & lifetime stats to `stats.json` if any counter changed.
    pub fn flush_stats(&mut self) {
        let Some(path) = &self.stats_path else {
            return;
        };
        let today_sec = self.today_focus.as_secs();
        if !self.stats_dirty
            && today_sec == self.last_saved_focus_sec
            && self.today_micro_count == self.last_saved_micro_count
        {
            return;
        }
        let payload = DailyStats {
            date: self.stats_date.clone(),
            today_focus_sec: today_sec,
            today_micro_count: self.today_micro_count,
            total_focus_sec: self.base_total_focus_sec.saturating_add(today_sec),
            total_micro_count: self
                .base_total_micro_count
                .saturating_add(self.today_micro_count),
        };
        if payload.save_to_path(path).is_ok() {
            self.last_saved_focus_sec = today_sec;
            self.last_saved_micro_count = self.today_micro_count;
            self.stats_dirty = false;
        }
    }

    pub fn config(&self) -> DokiConfig {
        self.config
    }

    pub fn set_config(&mut self, mut cfg: DokiConfig) {
        cfg.sanitize();
        let prev_focus_min = self.config.focus_minutes;
        self.config = cfg;
        if let Some(path) = &self.config_path {
            let _ = self.config.save_to_path(path);
        }
        if self.phase == DokiPhase::Focusing {
            let max_d = Duration::from_secs(self.config.max_interval_sec as u64);
            let min_d = Duration::from_secs(self.config.min_interval_sec as u64);
            if self.next_micro_remaining > max_d {
                self.next_micro_remaining = self.sample_next_interval();
            } else if self.next_micro_remaining < min_d && self.session_micro_count == 0 {
                // Keep current countdown unless interval minimum grew past current remaining.
                self.next_micro_remaining = self.next_micro_remaining.clamp(Duration::from_secs(1), max_d);
            }
            if prev_focus_min != self.config.focus_minutes {
                if self.config.focus_minutes == 0 {
                    self.session_remaining = Duration::ZERO;
                } else {
                    let target = Duration::from_secs(self.config.focus_minutes as u64 * 60);
                    self.session_remaining = target.saturating_sub(self.session_elapsed);
                }
            }
        }
    }

    /// Samples the next inter-chime interval according to the configured algorithm.
    pub fn sample_next_interval(&mut self) -> Duration {
        let min = self.config.min_interval_sec as f64;
        let max = self.config.max_interval_sec as f64;
        if (max - min).abs() < f64::EPSILON {
            return Duration::from_secs(self.config.min_interval_sec as u64);
        }

        let ratio = if self.config.algorithm == DokiAlgorithm::TrueRandom as u32 {
            self.rng.next_f64()
        } else {
            // FlowRhythm: smooth triangular variable-ratio schedule with warm-up & anti-clumping.
            let mut r = 0.5 * (self.rng.next_f64() + self.rng.next_f64());
            if self.session_micro_count == 0 {
                // Warm-up protection: map [0, 1) -> [0.40, 1.0) so first chime never fires too early.
                r = 0.40 + 0.60 * r;
            } else if matches!(self.last_interval_ratio, Some(prev) if prev < 0.30) && r < 0.30 {
                // Anti-clumping: redraw once if two short intervals happen back-to-back.
                r = 0.5 * (self.rng.next_f64() + self.rng.next_f64());
            }
            r
        };

        let clamped_ratio = ratio.clamp(0.0, 1.0);
        self.last_interval_ratio = Some(clamped_ratio);
        let secs = (min + clamped_ratio * (max - min)).round().clamp(min, max);
        Duration::from_secs(secs as u64)
    }

    pub fn start_focus(&mut self, now: Instant) {
        self.phase = DokiPhase::Focusing;
        self.paused_from = DokiPhase::Idle;
        self.last_tick = Some(now);
        self.session_elapsed = Duration::ZERO;
        self.session_micro_count = 0;
        self.last_interval_ratio = None;
        self.micro_remaining = Duration::ZERO;
        self.pending_event = DokiEvent::None;
        self.session_remaining = if self.config.focus_minutes == 0 {
            Duration::ZERO
        } else {
            Duration::from_secs(self.config.focus_minutes as u64 * 60)
        };
        self.next_micro_remaining = self.sample_next_interval();
    }

    pub fn pause(&mut self, now: Instant) {
        if matches!(
            self.phase,
            DokiPhase::Focusing | DokiPhase::MicroBreak | DokiPhase::LongRest
        ) {
            let _ = self.tick_at(now);
            if matches!(
                self.phase,
                DokiPhase::Focusing | DokiPhase::MicroBreak | DokiPhase::LongRest
            ) {
                self.paused_from = self.phase;
                self.phase = DokiPhase::Paused;
                self.flush_stats();
            }
        }
    }

    pub fn resume(&mut self, now: Instant) {
        if self.phase == DokiPhase::Paused {
            self.phase = self.paused_from;
            self.paused_from = DokiPhase::Idle;
            self.last_tick = Some(now);
        }
    }

    pub fn stop(&mut self) {
        self.phase = DokiPhase::Idle;
        self.paused_from = DokiPhase::Idle;
        self.last_tick = None;
        self.session_elapsed = Duration::ZERO;
        self.session_remaining = Duration::ZERO;
        self.next_micro_remaining = Duration::ZERO;
        self.micro_remaining = Duration::ZERO;
        self.pending_event = DokiEvent::None;
        self.flush_stats();
    }

    pub fn skip_rest(&mut self, now: Instant) {
        if self.phase == DokiPhase::LongRest
            || (self.phase == DokiPhase::Paused && self.paused_from == DokiPhase::LongRest)
        {
            self.start_focus(now);
        }
    }

    pub fn trigger_micro_break_now(&mut self, now: Instant) {
        if matches!(self.phase, DokiPhase::Idle | DokiPhase::LongRest) {
            self.start_focus(now);
        } else if self.phase == DokiPhase::Paused {
            self.phase = DokiPhase::Focusing;
            self.paused_from = DokiPhase::Idle;
        }
        self.phase = DokiPhase::MicroBreak;
        self.micro_remaining = Duration::from_secs(self.config.micro_break_sec as u64);
        self.last_tick = Some(now);
        self.pending_event = DokiEvent::MicroBreakStart;
    }

    pub fn tick_at(&mut self, now: Instant) -> DokiSnapshot {
        if self.stats_path.is_some()
            && now.saturating_duration_since(self.last_date_check) >= Duration::from_secs(60)
        {
            self.last_date_check = now;
            let today = current_local_date();
            self.sync_date(&today);
        }

        if self.pending_event != DokiEvent::None {
            let ev = self.pending_event;
            self.pending_event = DokiEvent::None;
            self.last_tick = Some(now);
            return self.build_snapshot(ev);
        }

        let dt = match self.last_tick {
            Some(prev) => now.saturating_duration_since(prev),
            None => Duration::ZERO,
        };
        self.last_tick = Some(now);

        let mut event = DokiEvent::None;

        match self.phase {
            DokiPhase::Focusing => {
                let is_finite = self.config.focus_minutes > 0;
                if is_finite && dt >= self.session_remaining {
                    let used = self.session_remaining;
                    self.session_elapsed += used;
                    self.today_focus += used;
                    self.session_remaining = Duration::ZERO;
                    event = DokiEvent::FocusEnd;
                    if self.config.auto_rest && self.config.rest_minutes > 0 {
                        self.phase = DokiPhase::LongRest;
                        self.session_remaining =
                            Duration::from_secs(self.config.rest_minutes as u64 * 60);
                    } else {
                        self.phase = DokiPhase::Idle;
                    }
                } else {
                    self.session_elapsed += dt;
                    self.today_focus += dt;
                    if is_finite {
                        self.session_remaining = self.session_remaining.saturating_sub(dt);
                    }

                    if dt >= self.next_micro_remaining {
                        // Guard against system sleep jumps (> 120s in a single tick) so we don't fire a stale chime on wake.
                        if dt > Duration::from_secs(120) {
                            self.next_micro_remaining = self.sample_next_interval();
                        } else if !is_finite
                            || self.session_remaining
                                > Duration::from_secs(self.config.micro_break_sec as u64 + 15)
                        {
                            self.phase = DokiPhase::MicroBreak;
                            self.micro_remaining =
                                Duration::from_secs(self.config.micro_break_sec as u64);
                            event = DokiEvent::MicroBreakStart;
                        } else {
                            // Suppress micro-break right before the focus session completes.
                            self.next_micro_remaining =
                                self.session_remaining + Duration::from_secs(60);
                        }
                    } else {
                        self.next_micro_remaining -= dt;
                    }
                }
            }
            DokiPhase::MicroBreak => {
                if dt >= self.micro_remaining {
                    self.micro_remaining = Duration::ZERO;
                    self.session_micro_count += 1;
                    self.today_micro_count += 1;
                    self.next_micro_remaining = self.sample_next_interval();
                    self.phase = DokiPhase::Focusing;
                    event = DokiEvent::MicroBreakEnd;
                } else {
                    self.micro_remaining -= dt;
                }
            }
            DokiPhase::LongRest => {
                if dt >= self.session_remaining {
                    self.session_remaining = Duration::ZERO;
                    self.phase = DokiPhase::Idle;
                    event = DokiEvent::RestEnd;
                } else {
                    self.session_remaining -= dt;
                }
            }
            DokiPhase::Idle | DokiPhase::Paused => {}
        }

        if matches!(event, DokiEvent::MicroBreakEnd | DokiEvent::FocusEnd)
            || self.today_focus.as_secs() >= self.last_saved_focus_sec.saturating_add(60)
        {
            self.flush_stats();
        }

        self.build_snapshot(event)
    }

    pub fn snapshot(&self) -> DokiSnapshot {
        self.build_snapshot(DokiEvent::None)
    }

    fn build_snapshot(&self, event: DokiEvent) -> DokiSnapshot {
        DokiSnapshot {
            phase: self.phase as u32,
            paused_from_phase: self.paused_from as u32,
            session_elapsed_sec: self.session_elapsed.as_secs(),
            session_remaining_sec: self.session_remaining.as_secs(),
            micro_remaining_sec: self.micro_remaining.as_secs() as u32,
            micro_total_sec: self.config.micro_break_sec,
            session_micro_count: self.session_micro_count,
            today_micro_count: self.today_micro_count,
            today_focus_sec: self.today_focus.as_secs(),
            is_infinite: self.config.focus_minutes == 0,
            last_event: event as u32,
        }
    }
}
