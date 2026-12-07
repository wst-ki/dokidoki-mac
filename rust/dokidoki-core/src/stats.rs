use std::fs;
use std::os::raw::{c_char, c_int, c_long};
use std::path::Path;

#[repr(C)]
struct Tm {
    tm_sec: c_int,
    tm_min: c_int,
    tm_hour: c_int,
    tm_mday: c_int,
    tm_mon: c_int,
    tm_year: c_int,
    tm_wday: c_int,
    tm_yday: c_int,
    tm_isdst: c_int,
    tm_gmtoff: c_long,
    tm_zone: *const c_char,
}

extern "C" {
    fn time(tloc: *mut c_long) -> c_long;
    fn localtime_r(timep: *const c_long, result: *mut Tm) -> *mut Tm;
}

/// Returns the current local calendar date as `"YYYY-MM-DD"`.
pub fn current_local_date() -> String {
    unsafe {
        let now: c_long = time(std::ptr::null_mut());
        let mut tm = std::mem::zeroed::<Tm>();
        if localtime_r(&now, &mut tm).is_null() {
            return String::from("1970-01-01");
        }
        format!(
            "{:04}-{:02}-{:02}",
            tm.tm_year + 1900,
            tm.tm_mon + 1,
            tm.tm_mday
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DailyStats {
    pub date: String,
    pub today_focus_sec: u64,
    pub today_micro_count: u32,
    pub total_focus_sec: u64,
    pub total_micro_count: u32,
}

impl DailyStats {
    pub fn for_date(date: &str) -> Self {
        Self {
            date: date.to_string(),
            today_focus_sec: 0,
            today_micro_count: 0,
            total_focus_sec: 0,
            total_micro_count: 0,
        }
    }

    pub fn load_for_date(path: &Path, today: &str) -> Self {
        let Ok(raw) = fs::read_to_string(path) else {
            return Self::for_date(today);
        };
        let Some(loaded) = Self::from_json_str(&raw) else {
            return Self::for_date(today);
        };
        if loaded.date == today {
            loaded
        } else {
            Self {
                date: today.to_string(),
                today_focus_sec: 0,
                today_micro_count: 0,
                total_focus_sec: loaded.total_focus_sec,
                total_micro_count: loaded.total_micro_count,
            }
        }
    }

    pub fn from_json_str(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        if !trimmed.starts_with('{') {
            return None;
        }
        let inner = trimmed
            .strip_prefix('{')
            .and_then(|s| s.strip_suffix('}'))
            .unwrap_or(trimmed);

        let mut stats = Self::for_date("");
        let mut saw_date = false;

        for entry in inner.split(',') {
            let Some((raw_key, raw_val)) = entry.split_once(':') else {
                continue;
            };
            let key = raw_key.trim().trim_matches('"');
            let val = raw_val.trim();
            match key {
                "date" => {
                    let unquoted = val.trim_matches('"').trim();
                    if !unquoted.is_empty() {
                        stats.date = unquoted.to_string();
                        saw_date = true;
                    }
                }
                "today_focus_sec" => {
                    if let Ok(v) = val.parse::<u64>() {
                        stats.today_focus_sec = v;
                    }
                }
                "today_micro_count" => {
                    if let Ok(v) = val.parse::<u32>() {
                        stats.today_micro_count = v;
                    }
                }
                "total_focus_sec" => {
                    if let Ok(v) = val.parse::<u64>() {
                        stats.total_focus_sec = v;
                    }
                }
                "total_micro_count" => {
                    if let Ok(v) = val.parse::<u32>() {
                        stats.total_micro_count = v;
                    }
                }
                _ => {}
            }
        }

        if saw_date {
            if stats.total_focus_sec < stats.today_focus_sec {
                stats.total_focus_sec = stats.today_focus_sec;
            }
            if stats.total_micro_count < stats.today_micro_count {
                stats.total_micro_count = stats.today_micro_count;
            }
            Some(stats)
        } else {
            None
        }
    }

    pub fn save_to_path(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = format!(
            concat!(
                "{{\n",
                "  \"date\": \"{}\",\n",
                "  \"today_focus_sec\": {},\n",
                "  \"today_micro_count\": {},\n",
                "  \"total_focus_sec\": {},\n",
                "  \"total_micro_count\": {}\n",
                "}}\n"
            ),
            self.date,
            self.today_focus_sec,
            self.today_micro_count,
            self.total_focus_sec,
            self.total_micro_count
        );
        let tmp_path = path.with_extension("json.tmp");
        fs::write(&tmp_path, json)?;
        fs::rename(&tmp_path, path)?;
        Ok(())
    }
}
