use std::fs;
use std::path::Path;

/// C-compatible configuration for the DokiDoki focus scheduler and soft chime synthesizer.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DokiConfig {
    pub focus_minutes: u32,
    pub rest_minutes: u32,
    pub min_interval_sec: u32,
    pub max_interval_sec: u32,
    pub micro_break_sec: u32,
    pub algorithm: u32,
    pub sound_preset: u32,
    pub volume: f32,
    pub muted: bool,
    pub auto_rest: bool,
    pub show_hud: bool,
    pub show_seconds_in_menubar: bool,
}

impl Default for DokiConfig {
    fn default() -> Self {
        Self {
            focus_minutes: 90,
            rest_minutes: 20,
            min_interval_sec: 180,
            max_interval_sec: 300,
            micro_break_sec: 10,
            algorithm: 0,
            sound_preset: 0,
            volume: 0.45,
            muted: false,
            auto_rest: true,
            show_hud: true,
            show_seconds_in_menubar: false,
        }
    }
}

impl DokiConfig {
    /// Clamps all configuration values into safe, usable ranges.
    pub fn sanitize(&mut self) {
        self.focus_minutes = self.focus_minutes.min(600);
        self.rest_minutes = self.rest_minutes.min(180);
        self.min_interval_sec = self.min_interval_sec.clamp(5, 3600);
        self.max_interval_sec = self.max_interval_sec.max(self.min_interval_sec).min(3600);
        self.micro_break_sec = self.micro_break_sec.clamp(3, 120);
        if self.algorithm > 1 {
            self.algorithm = 0;
        }
        if self.sound_preset > 2 {
            self.sound_preset = 0;
        }
        if !self.volume.is_finite() {
            self.volume = 0.45;
        } else {
            self.volume = self.volume.clamp(0.0, 1.0);
        }
    }

    /// Serializes configuration as flat JSON and writes atomically via a `.tmp` file.
    pub fn save_to_path(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = format!(
            concat!(
                "{{\n",
                "  \"focus_minutes\": {},\n",
                "  \"rest_minutes\": {},\n",
                "  \"min_interval_sec\": {},\n",
                "  \"max_interval_sec\": {},\n",
                "  \"micro_break_sec\": {},\n",
                "  \"algorithm\": {},\n",
                "  \"sound_preset\": {},\n",
                "  \"volume\": {:.4},\n",
                "  \"muted\": {},\n",
                "  \"auto_rest\": {},\n",
                "  \"show_hud\": {},\n",
                "  \"show_seconds_in_menubar\": {}\n",
                "}}\n"
            ),
            self.focus_minutes,
            self.rest_minutes,
            self.min_interval_sec,
            self.max_interval_sec,
            self.micro_break_sec,
            self.algorithm,
            self.sound_preset,
            self.volume,
            self.muted,
            self.auto_rest,
            self.show_hud,
            self.show_seconds_in_menubar
        );
        let tmp_path = path.with_extension("json.tmp");
        fs::write(&tmp_path, json)?;
        fs::rename(&tmp_path, path)?;
        Ok(())
    }

    /// Loads configuration from flat JSON, falling back to defaults for missing/invalid fields.
    pub fn load_from_path(path: &Path) -> Self {
        let Ok(raw) = fs::read_to_string(path) else {
            return Self::default();
        };
        Self::from_json_str(&raw)
    }

    /// Parses flat JSON key-value pairs cleanly without external crate dependencies.
    pub fn from_json_str(raw: &str) -> Self {
        let mut cfg = Self::default();
        let trimmed = raw.trim();
        let inner = trimmed
            .strip_prefix('{')
            .and_then(|s| s.strip_suffix('}'))
            .unwrap_or(trimmed);

        for entry in inner.split(',') {
            let Some((raw_key, raw_val)) = entry.split_once(':') else {
                continue;
            };
            let key = raw_key.trim().trim_matches('"');
            let val = raw_val.trim();
            match key {
                "focus_minutes" => {
                    if let Ok(v) = val.parse::<u32>() {
                        cfg.focus_minutes = v;
                    }
                }
                "rest_minutes" => {
                    if let Ok(v) = val.parse::<u32>() {
                        cfg.rest_minutes = v;
                    }
                }
                "min_interval_sec" => {
                    if let Ok(v) = val.parse::<u32>() {
                        cfg.min_interval_sec = v;
                    }
                }
                "max_interval_sec" => {
                    if let Ok(v) = val.parse::<u32>() {
                        cfg.max_interval_sec = v;
                    }
                }
                "micro_break_sec" => {
                    if let Ok(v) = val.parse::<u32>() {
                        cfg.micro_break_sec = v;
                    }
                }
                "algorithm" => {
                    if let Ok(v) = val.parse::<u32>() {
                        cfg.algorithm = v;
                    }
                }
                "sound_preset" => {
                    if let Ok(v) = val.parse::<u32>() {
                        cfg.sound_preset = v;
                    }
                }
                "volume" => {
                    if let Ok(v) = val.parse::<f32>() {
                        cfg.volume = v;
                    }
                }
                "muted" => {
                    if let Ok(v) = val.parse::<bool>() {
                        cfg.muted = v;
                    }
                }
                "auto_rest" => {
                    if let Ok(v) = val.parse::<bool>() {
                        cfg.auto_rest = v;
                    }
                }
                "show_hud" => {
                    if let Ok(v) = val.parse::<bool>() {
                        cfg.show_hud = v;
                    }
                }
                "show_seconds_in_menubar" => {
                    if let Ok(v) = val.parse::<bool>() {
                        cfg.show_seconds_in_menubar = v;
                    }
                }
                _ => {}
            }
        }
        cfg.sanitize();
        cfg
    }
}
