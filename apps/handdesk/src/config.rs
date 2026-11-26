//! Application configuration and persistence.

use directories::ProjectDirs;
use filter::OneEuroParams;
use gestures::CustomGestureTemplate;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use tracing::{info, warn};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FunctionBindings {
    pub cursor_clutch: String,
    pub primary_click: String,
    pub secondary_click: String,
    pub action_slot_1: String,
    pub action_slot_2: String,
}

impl Default for FunctionBindings {
    fn default() -> Self {
        Self {
            cursor_clutch: "Point".into(),
            primary_click: "Pinch".into(),
            secondary_click: "Peace".into(),
            action_slot_1: "ThumbsUp".into(),
            action_slot_2: "OpenPalm".into(),
        }
    }
}

fn default_match_threshold() -> f32 {
    0.75
}

fn default_cursor_enabled() -> bool {
    true
}

fn default_cursor_speed() -> f32 {
    1.2
}

fn default_cursor_acceleration() -> f32 {
    1.3
}

fn default_box_scale() -> f32 {
    0.65
}

fn default_middle_click_gesture() -> String {
    "(None)".into()
}

fn default_true() -> bool {
    true
}

fn default_astral_density() -> f32 {
    1.0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AstralTheme {
    CosmicNebula,
    EldritchMagic,
    CyberNeon,
    CelestialAurora,
}

impl Default for AstralTheme {
    fn default() -> Self {
        Self::CosmicNebula
    }
}

impl AstralTheme {
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::CosmicNebula => "Cosmic Nebula (Cyan / Violet)",
            Self::EldritchMagic => "Eldritch Sorcery (Dr. Strange Gold)",
            Self::CyberNeon => "Cyberpunk Neon (Pink / Cyan)",
            Self::CelestialAurora => "Celestial Aurora (Emerald / Teal)",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedWebsite {
    pub id: String,
    pub name: String,
    pub display_name: String,
    pub url: String,
    #[serde(default = "default_web_icon")]
    pub icon: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_web_category")]
    pub category: String,
    #[serde(default = "default_browser_name")]
    pub browser: String,
    #[serde(default)]
    pub new_window: bool,
    #[serde(default)]
    pub private_mode: bool,
}

fn default_web_icon() -> String { "🔗".into() }
fn default_web_category() -> String { "General".into() }
fn default_browser_name() -> String { "Default".into() }

pub fn default_saved_websites() -> Vec<SavedWebsite> {
    vec![
        SavedWebsite {
            id: "yt_01".into(),
            name: "YouTube".into(),
            display_name: "YouTube".into(),
            url: "https://www.youtube.com".into(),
            icon: "▶".into(),
            description: "Online video streaming and music".into(),
            category: "Entertainment".into(),
            browser: "Default".into(),
            new_window: false,
            private_mode: false,
        },
        SavedWebsite {
            id: "spotify_01".into(),
            name: "Spotify".into(),
            display_name: "Spotify Web".into(),
            url: "https://open.spotify.com".into(),
            icon: "🎵".into(),
            description: "Music, playlists, and podcasts".into(),
            category: "Entertainment".into(),
            browser: "Default".into(),
            new_window: false,
            private_mode: false,
        },
        SavedWebsite {
            id: "chatgpt_01".into(),
            name: "ChatGPT".into(),
            display_name: "ChatGPT".into(),
            url: "https://chatgpt.com".into(),
            icon: "🤖".into(),
            description: "AI conversational assistant".into(),
            category: "AI".into(),
            browser: "Default".into(),
            new_window: false,
            private_mode: false,
        },
        SavedWebsite {
            id: "gmail_01".into(),
            name: "Gmail".into(),
            display_name: "Google Mail".into(),
            url: "https://mail.google.com".into(),
            icon: "📧".into(),
            description: "Personal and work email".into(),
            category: "Productivity".into(),
            browser: "Default".into(),
            new_window: false,
            private_mode: false,
        },
        SavedWebsite {
            id: "github_01".into(),
            name: "GitHub".into(),
            display_name: "GitHub".into(),
            url: "https://github.com".into(),
            icon: "💻".into(),
            description: "Code repositories and version control".into(),
            category: "Development".into(),
            browser: "Default".into(),
            new_window: false,
            private_mode: false,
        },
        SavedWebsite {
            id: "google_01".into(),
            name: "Google Search".into(),
            display_name: "Google".into(),
            url: "https://www.google.com".into(),
            icon: "🔍".into(),
            description: "Search engine".into(),
            category: "Productivity".into(),
            browser: "Default".into(),
            new_window: false,
            private_mode: false,
        },
        SavedWebsite {
            id: "reddit_01".into(),
            name: "Reddit".into(),
            display_name: "Reddit".into(),
            url: "https://www.reddit.com".into(),
            icon: "🌐".into(),
            description: "Internet communities and news".into(),
            category: "Social".into(),
            browser: "Default".into(),
            new_window: false,
            private_mode: false,
        },
        SavedWebsite {
            id: "netflix_01".into(),
            name: "Netflix".into(),
            display_name: "Netflix".into(),
            url: "https://www.netflix.com".into(),
            icon: "🎬".into(),
            description: "Streaming films and series".into(),
            category: "Entertainment".into(),
            browser: "Default".into(),
            new_window: false,
            private_mode: false,
        },
    ]
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GestureProfile {
    pub id: String,
    pub name: String,
    pub description: String,
    pub icon: String,
    #[serde(default)]
    pub auto_app_triggers: Vec<String>,
}

pub fn default_profiles() -> Vec<GestureProfile> {
    vec![
        GestureProfile {
            id: "general".into(),
            name: "General".into(),
            description: "Default profile for daily desktop computing and multitasking".into(),
            icon: "🌐".into(),
            auto_app_triggers: Vec::new(),
        },
        GestureProfile {
            id: "development".into(),
            name: "Development".into(),
            description: "Optimized for programming, code editors, and terminals".into(),
            icon: "💻".into(),
            auto_app_triggers: vec!["code.exe".into(), "visual studio".into(), "windowsterminal.exe".into()],
        },
        GestureProfile {
            id: "entertainment".into(),
            name: "Entertainment".into(),
            description: "Video streaming, media playback, and audio control".into(),
            icon: "🎬".into(),
            auto_app_triggers: vec!["spotify.exe".into(), "vlc.exe".into(), "chrome.exe".into()],
        },
        GestureProfile {
            id: "creative".into(),
            name: "Creative".into(),
            description: "Shortcuts for digital art, 3D modeling, and video editing".into(),
            icon: "🎨".into(),
            auto_app_triggers: vec!["photoshop.exe".into(), "blender.exe".into(), "figma.exe".into()],
        },
        GestureProfile {
            id: "gaming".into(),
            name: "Gaming".into(),
            description: "Game bar overlays, screenshots, and push to talk".into(),
            icon: "🎮".into(),
            auto_app_triggers: vec!["steam.exe".into(), "discord.exe".into()],
        },
        GestureProfile {
            id: "presentation".into(),
            name: "Presentation".into(),
            description: "Slide deck navigation and fullscreen controls".into(),
            icon: "📊".into(),
            auto_app_triggers: vec!["powerpnt.exe".into()],
        },
    ]
}

fn default_active_profile() -> String {
    "general".into()
}

pub fn default_action_rules() -> Vec<actions::dispatcher::GestureActionRule> {
    let mut swipe_next = actions::dispatcher::GestureActionRule::new(
        "Next Track (Swipe Right)",
        "SwipeRight",
        actions::dispatcher::HandFilter::Any,
        actions::dispatcher::ActionType::MediaNextTrack,
        actions::dispatcher::TriggerMode::OnTrigger,
    );
    swipe_next.is_dynamic = true;

    let mut swipe_prev = actions::dispatcher::GestureActionRule::new(
        "Previous Track (Swipe Left)",
        "SwipeLeft",
        actions::dispatcher::HandFilter::Any,
        actions::dispatcher::ActionType::MediaPrevTrack,
        actions::dispatcher::TriggerMode::OnTrigger,
    );
    swipe_prev.is_dynamic = true;

    vec![
        actions::dispatcher::GestureActionRule::new(
            "Play / Pause Media",
            "ThumbsUp",
            actions::dispatcher::HandFilter::Any,
            actions::dispatcher::ActionType::MediaPlayPause,
            actions::dispatcher::TriggerMode::OnTrigger,
        ),
        actions::dispatcher::GestureActionRule::new(
            "Volume Up",
            "Fist",
            actions::dispatcher::HandFilter::Any,
            actions::dispatcher::ActionType::VolumeUp,
            actions::dispatcher::TriggerMode::RepeatWhileHeld { interval_ms: 200 },
        ),
        actions::dispatcher::GestureActionRule::new(
            "Volume Down",
            "OpenPalm",
            actions::dispatcher::HandFilter::Any,
            actions::dispatcher::ActionType::VolumeDown,
            actions::dispatcher::TriggerMode::RepeatWhileHeld { interval_ms: 200 },
        ),
        swipe_next,
        swipe_prev,
        actions::dispatcher::GestureActionRule::new(
            "Open YouTube",
            "ThreeFingers",
            actions::dispatcher::HandFilter::Right,
            actions::dispatcher::ActionType::LaunchUrl {
                url: "https://www.youtube.com".into(),
                browser: "Default".into(),
                new_window: false,
                private_mode: false,
            },
            actions::dispatcher::TriggerMode::OnTrigger,
        ),
        actions::dispatcher::GestureActionRule::new(
            "Task View (Win+Tab)",
            "Peace",
            actions::dispatcher::HandFilter::Left,
            actions::dispatcher::ActionType::TaskView,
            actions::dispatcher::TriggerMode::OnTrigger,
        ),
        actions::dispatcher::GestureActionRule::new(
            "Show Desktop (Win+D)",
            "Peace",
            actions::dispatcher::HandFilter::Right,
            actions::dispatcher::ActionType::ShowDesktop,
            actions::dispatcher::TriggerMode::OnTrigger,
        ),
        // Bimanual and Continuous Motion Actions
        actions::dispatcher::GestureActionRule::new(
            "Two-Hand Pinch to Zoom / Magnify Screen",
            "BimanualPinchZoom",
            actions::dispatcher::HandFilter::Both,
            actions::dispatcher::ActionType::ContinuousZoom {
                mode: actions::dispatcher::ZoomMode::Magnifier,
            },
            actions::dispatcher::TriggerMode::OnTrigger,
        ),
        actions::dispatcher::GestureActionRule::new(
            "Two-Hand Open Palm (Show Desktop)",
            "BothOpenPalm",
            actions::dispatcher::HandFilter::Both,
            actions::dispatcher::ActionType::ShowDesktop,
            actions::dispatcher::TriggerMode::OnTrigger,
        ),
        actions::dispatcher::GestureActionRule::new(
            "Left Fist + Right Point (Open Terminal)",
            "LeftFistRightPoint",
            actions::dispatcher::HandFilter::Both,
            actions::dispatcher::ActionType::OpenTerminal,
            actions::dispatcher::TriggerMode::OnTrigger,
        ),
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub camera_index: u32,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub mirror: bool,
    pub max_hands: usize,
    pub show_camera_feed: bool,
    pub joint_radius: f32,
    pub fingertip_radius: f32,
    pub bone_thickness: f32,
    pub smoothing: OneEuroParams,
    pub left_hand_color: [u8; 3],
    pub right_hand_color: [u8; 3],
    #[serde(default = "default_match_threshold")]
    pub gesture_match_threshold: f32,
    #[serde(default = "default_cursor_enabled")]
    pub enable_cursor_control: bool,
    #[serde(default = "default_cursor_speed")]
    pub cursor_speed: f32,
    #[serde(default = "default_cursor_acceleration")]
    pub cursor_acceleration: f32,
    #[serde(default = "default_box_scale")]
    pub interaction_box_scale: f32,
    #[serde(default)]
    pub clutch_mode: actions::cursor::ClutchMode,
    #[serde(default)]
    pub cursor_anchor: actions::cursor::CursorAnchor,
    #[serde(default)]
    pub cursor_tracking_hand: actions::cursor::CursorTrackingHand,
    #[serde(default)]
    pub clutch_hand: actions::cursor::CursorTriggerHand,
    #[serde(default)]
    pub primary_click_hand: actions::cursor::CursorTriggerHand,
    #[serde(default)]
    pub secondary_click_hand: actions::cursor::CursorTriggerHand,
    #[serde(default)]
    pub middle_click_hand: actions::cursor::CursorTriggerHand,
    #[serde(default = "default_middle_click_gesture")]
    pub middle_click_gesture: String,
    #[serde(default)]
    pub bindings: FunctionBindings,
    #[serde(default = "default_action_rules")]
    pub action_rules: Vec<actions::dispatcher::GestureActionRule>,
    #[serde(default = "default_saved_websites")]
    pub saved_websites: Vec<SavedWebsite>,
    #[serde(default = "default_profiles")]
    pub profiles: Vec<GestureProfile>,
    #[serde(default = "default_active_profile")]
    pub active_profile: String,
    #[serde(default)]
    pub auto_profile_switching: bool,
    #[serde(default)]
    pub enable_astral_animation: bool,
    #[serde(default)]
    pub astral_theme: AstralTheme,
    #[serde(default = "default_true")]
    pub astral_mandalas: bool,
    #[serde(default = "default_true")]
    pub astral_constellations: bool,
    #[serde(default = "default_astral_density")]
    pub astral_particle_density: f32,
    #[serde(default = "default_true")]
    pub close_to_tray: bool,
    #[serde(default = "default_true")]
    pub enable_double_clap_toggle: bool,
}

impl AppConfig {
    pub fn to_cursor_pipeline_config(&self) -> crate::pipeline::CursorPipelineConfig {
        crate::pipeline::CursorPipelineConfig {
            enabled: self.enable_cursor_control,
            speed: self.cursor_speed,
            acceleration: self.cursor_acceleration,
            box_scale: self.interaction_box_scale,
            clutch_mode: self.clutch_mode,
            anchor: self.cursor_anchor,
            mirror: self.mirror,
            tracking_hand: self.cursor_tracking_hand,
            clutch_hand: self.clutch_hand,
            primary_click_hand: self.primary_click_hand,
            secondary_click_hand: self.secondary_click_hand,
            middle_click_hand: self.middle_click_hand,
            middle_click_gesture: self.middle_click_gesture.clone(),
            bindings: self.bindings.clone(),
        }
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            camera_index: 0,
            width: 640,
            height: 480,
            fps: 30,
            mirror: true,
            max_hands: 2,
            show_camera_feed: true,
            joint_radius: 4.5,
            fingertip_radius: 7.5,
            bone_thickness: 2.5,
            smoothing: OneEuroParams {
                min_cutoff: 0.8,
                beta: 2.0,
                d_cutoff: 1.0,
            },
            left_hand_color: [0, 220, 255],   // Cyan for left hand
            right_hand_color: [255, 120, 0],  // Orange for right hand
            gesture_match_threshold: 0.75,
            enable_cursor_control: true,
            cursor_speed: 1.2,
            cursor_acceleration: 1.3,
            interaction_box_scale: 0.65,
            clutch_mode: actions::cursor::ClutchMode::Hold,
            cursor_anchor: actions::cursor::CursorAnchor::IndexTip,
            cursor_tracking_hand: actions::cursor::CursorTrackingHand::Auto,
            clutch_hand: actions::cursor::CursorTriggerHand::Any,
            primary_click_hand: actions::cursor::CursorTriggerHand::Any,
            secondary_click_hand: actions::cursor::CursorTriggerHand::Any,
            middle_click_hand: actions::cursor::CursorTriggerHand::Any,
            middle_click_gesture: "(None)".into(),
            bindings: FunctionBindings::default(),
            action_rules: default_action_rules(),
            saved_websites: default_saved_websites(),
            profiles: default_profiles(),
            active_profile: default_active_profile(),
            auto_profile_switching: false,
            enable_astral_animation: false,
            astral_theme: AstralTheme::CosmicNebula,
            astral_mandalas: true,
            astral_constellations: true,
            astral_particle_density: 1.0,
            close_to_tray: true,
            enable_double_clap_toggle: true,
        }
    }
}

fn config_path() -> Option<PathBuf> {
    ProjectDirs::from("com", "HandDesk", "HandDesk").map(|dirs| {
        let dir = dirs.config_dir();
        dir.join("config.toml")
    })
}

fn gestures_path() -> Option<PathBuf> {
    ProjectDirs::from("com", "HandDesk", "HandDesk").map(|dirs| {
        let dir = dirs.config_dir();
        dir.join("gestures.json")
    })
}

pub fn load_custom_templates() -> Vec<CustomGestureTemplate> {
    if let Some(path) = gestures_path() {
        if path.exists() {
            if let Ok(content) = fs::read_to_string(&path) {
                if let Ok(templates) = serde_json::from_str::<Vec<CustomGestureTemplate>>(&content) {
                    info!("Loaded {} custom gestures from {}", templates.len(), path.display());
                    return templates;
                }
            }
        }
    }
    Vec::new()
}

pub fn save_custom_templates(templates: &[CustomGestureTemplate]) {
    if let Some(path) = gestures_path() {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(content) = serde_json::to_string_pretty(templates) {
            let _ = fs::write(&path, content);
            info!("Saved {} custom gestures to {}", templates.len(), path.display());
        }
    }
}

pub fn load_config() -> AppConfig {
    if let Some(path) = config_path() {
        if path.exists() {
            match fs::read_to_string(&path) {
                Ok(content) => match toml::from_str::<AppConfig>(&content) {
                    Ok(mut cfg) => {
                        info!("Loaded configuration from {}", path.display());
                        // Normalize smoothing params if old configuration had excessive or tiny beta
                        if cfg.smoothing.beta > 10.0 || cfg.smoothing.beta < 0.1 {
                            cfg.smoothing.beta = 2.0;
                        }
                        if cfg.smoothing.min_cutoff > 3.0 || cfg.smoothing.min_cutoff < 0.1 {
                            cfg.smoothing.min_cutoff = 0.8;
                        }
                        if cfg.gesture_match_threshold < 0.50 || cfg.gesture_match_threshold > 0.95 {
                            cfg.gesture_match_threshold = 0.75;
                        }
                        if cfg.cursor_speed < 0.2 || cfg.cursor_speed > 5.0 {
                            cfg.cursor_speed = 1.2;
                        }
                        if cfg.interaction_box_scale < 0.30 || cfg.interaction_box_scale > 0.95 {
                            cfg.interaction_box_scale = 0.65;
                        }
                        if cfg.saved_websites.is_empty() {
                            cfg.saved_websites = default_saved_websites();
                        }
                        if cfg.profiles.is_empty() {
                            cfg.profiles = default_profiles();
                        }
                        if cfg.active_profile.is_empty() {
                            cfg.active_profile = "general".into();
                        }
                        return cfg;
                    }
                    Err(e) => warn!("Failed to parse config file: {e}. Using defaults."),
                },
                Err(e) => warn!("Failed to read config file: {e}. Using defaults."),
            }
        }
    }
    AppConfig::default()
}

pub fn save_config(config: &AppConfig) {
    if let Some(path) = config_path() {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        match toml::to_string_pretty(config) {
            Ok(content) => {
                if let Err(e) = fs::write(&path, content) {
                    warn!("Failed to write config file {}: {e}", path.display());
                } else {
                    info!("Saved configuration to {}", path.display());
                }
            }
            Err(e) => warn!("Failed to serialize config: {e}"),
        }
    }
}
