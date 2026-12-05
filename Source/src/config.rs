use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub wallpaper_fps: u32,
    pub window_fps: u32,
    pub background_volume: u8,
    pub blink_volume: u8,
    pub background_sound: bool,
    pub blink_sound: bool,
    pub pause_on_fullscreen: bool,
    pub pause_on_lock: bool,
    pub topmost: bool,
    pub taskbar_autohide: bool,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            wallpaper_fps: 30,
            window_fps: 60,
            background_volume: 30,
            blink_volume: 55,
            background_sound: true,
            blink_sound: true,
            pause_on_fullscreen: true,
            pause_on_lock: true,
            topmost: false,
            taskbar_autohide: true,
        }
    }
}
impl Config {
    pub fn load(path: &Path) -> Self {
        let mut s: Self = fs::read(path)
            .ok()
            .and_then(|a| serde_json::from_slice(&a).ok())
            .unwrap_or_default();
        if ![15, 30, 60].contains(&s.wallpaper_fps) {
            s.wallpaper_fps = 30;
        }
        if ![15, 30, 60].contains(&s.window_fps) {
            s.window_fps = 60;
        }
        s.background_volume = s.background_volume.min(100);
        s.blink_volume = s.blink_volume.min(100);
        s
    }
    pub fn save(&self, path: &Path) {
        if let Ok(value) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, value);
        }
    }
}
