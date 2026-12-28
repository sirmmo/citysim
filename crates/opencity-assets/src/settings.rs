//! User settings (replaces the legacy `config/opencity.xml`).

use std::path::{Path, PathBuf};

use opencity_mapgen::MapParams;
use serde::{Deserialize, Serialize};

use crate::AssetError;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub window: WindowSettings,
    pub audio: AudioSettings,
    pub graphics: GraphicsSettings,
    /// Map used for new cities.
    pub map: MapParams,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WindowSettings {
    pub width: u32,
    pub height: u32,
    pub fullscreen: bool,
    /// Multisample anti-aliasing samples (0 disables).
    pub msaa: u8,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AudioSettings {
    pub enabled: bool,
    /// 0.0 ..= 1.0
    pub volume: f32,
}

/// How much detail the streets are drawn with (`[graphics] roads`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoadDetail {
    /// Kerbs, footways, markings, junctions and street furniture (lamps,
    /// traffic lights, trees, railings).
    #[default]
    Full,
    /// The same streets without furniture, with smaller textures: for
    /// weak machines and phones.
    Simple,
    /// OpenCity's own road pieces.
    Classic,
}

impl RoadDetail {
    pub const ALL: [RoadDetail; 3] = [RoadDetail::Full, RoadDetail::Simple, RoadDetail::Classic];

    pub const fn id(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Simple => "simple",
            Self::Classic => "classic",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|d| d.id() == id)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GraphicsSettings {
    /// Street detail: `full`, `simple` or `classic`.
    pub roads: RoadDetail,
    /// Draw the homes and shops of ancient towns as Roman blocks, when
    /// the Roman kit pack is installed (docs/ROMAN.md).
    pub roman_blocks: bool,
}

impl Default for WindowSettings {
    fn default() -> Self {
        Self { width: 1280, height: 800, fullscreen: false, msaa: 4 }
    }
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self { enabled: true, volume: 0.6 }
    }
}

impl Settings {
    /// `$XDG_CONFIG_HOME/opencity/settings.toml`, `~/.config/...` or `%APPDATA%\opencity\...`.
    pub fn default_path() -> Option<PathBuf> {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("APPDATA").map(PathBuf::from))
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
        Some(base.join("opencity").join("settings.toml"))
    }

    /// Loads settings; a missing file yields the defaults.
    pub fn load(path: &Path) -> Result<Self, AssetError> {
        match std::fs::read_to_string(path) {
            Ok(text) => toml::from_str(&text).map_err(|source| AssetError::Settings { path: path.to_owned(), source }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(source) => Err(AssetError::Io { path: path.to_owned(), source }),
        }
    }

    pub fn to_toml(&self) -> String {
        toml::to_string_pretty(self).expect("settings serialise")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_file_uses_defaults() {
        let s: Settings = toml::from_str("[map]\nwidth = 80\nlength = 60\nrelief = \"hill\"\n").unwrap();
        assert_eq!(s.map.width, 80);
        assert_eq!(s.map.relief, opencity_mapgen::Relief::Hill);
        assert_eq!(s.window, WindowSettings::default());
        assert_eq!(s.graphics.roads, RoadDetail::Full);
        let g: Settings = toml::from_str("[graphics]\nroads = \"simple\"\n").unwrap();
        assert_eq!(g.graphics.roads, RoadDetail::Simple);
        assert!(!g.graphics.roman_blocks);
        let r: Settings = toml::from_str("[graphics]\nroman_blocks = true\n").unwrap();
        assert!(r.graphics.roman_blocks);
        let back: Settings = toml::from_str(&s.to_toml()).unwrap();
        assert_eq!(back, s);
    }
}
