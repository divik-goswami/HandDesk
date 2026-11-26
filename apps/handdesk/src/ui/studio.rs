//! Complete Gesture Mapping & Configuration Studio.

use actions::dispatcher::{ActionType, GestureActionRule, HandFilter, PalmOrientation, TriggerMode};
use actions::registry::{all_action_entries, ActionCategory, ActionEntry};
use crate::config::AppConfig;
use crate::pipeline::TrackerControl;
use egui::{Color32, CornerRadius, Frame, Margin, Stroke, Ui};
use gestures::{CustomGestureTemplate, DetectedGesture};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StudioStep {
    ActionSelection,
    ActionParameters,
    HandSelection,
    GestureSelection,
    BehaviorAndContext,
    ReviewAndTest,
}

impl StudioStep {
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::ActionSelection => "1. Action",
            Self::ActionParameters => "2. Parameters",
            Self::HandSelection => "3. Hand & Pose",
            Self::GestureSelection => "4. Gesture",
            Self::BehaviorAndContext => "5. Behavior",
            Self::ReviewAndTest => "6. Review & Test",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GestureModeTab {
    Library,
    RecordCustom,
}

pub struct GestureStudioUi {
    pub is_open: bool,
    pub current_step: StudioStep,
    pub editing_rule_id: Option<String>,

    // Step 1: Action
    pub rule_name: String,
    pub selected_category: Option<ActionCategory>,
    pub action_search_query: String,
    pub selected_action: ActionType,
    pub selected_action_name: String,
    pub selected_action_desc: String,
    pub selected_action_icon: String,

    // Step 2: Parameters
    pub url_input: String,
    pub url_browser: String,
    pub url_new_window: bool,
    pub url_private_mode: bool,
    pub combo_ctrl: bool,
    pub combo_shift: bool,
    pub combo_alt: bool,
    pub combo_win: bool,
    pub combo_key: String,
    pub volume_pct: u32,
    pub app_path: String,
    pub app_args: String,
    pub command_input: String,
    pub webhook_url: String,
    pub webhook_method: String,
    pub zoom_mode: actions::dispatcher::ZoomMode,

    // Step 3: Hand & Pose
    pub selected_hand: HandFilter,
    pub selected_palm_orientation: PalmOrientation,
    pub min_confidence: f32,

    // Step 4: Gesture
    pub gesture_tab: GestureModeTab,
    pub selected_gesture_name: String,
    pub is_dynamic_gesture: bool,
    pub custom_rec_name: String,

    // Step 5: Behavior & Context
    pub trigger_mode_type: usize, // 0 = OnTrigger, 1 = RepeatWhileHeld, 2 = OnRelease, 3 = DoubleActivation
    pub repeat_interval_ms: u64,
    pub double_window_ms: u64,
    pub hold_duration_ms: u64,
    pub cooldown_ms: u64,
    pub sound_feedback: bool,
    pub visual_feedback: bool,
    pub selected_profile_id: String,
    pub app_condition: String,
    pub priority: i32,

    // Step 6: Test feedback
    pub test_action_message: Option<(String, std::time::Instant)>,
}

impl GestureStudioUi {
    pub fn new() -> Self {
        Self {
            is_open: false,
            current_step: StudioStep::ActionSelection,
            editing_rule_id: None,
            rule_name: "New Gesture Action".into(),
            selected_category: None,
            action_search_query: String::new(),
            selected_action: ActionType::MediaPlayPause,
            selected_action_name: "Play / Pause Toggle".into(),
            selected_action_desc: "Toggle media playback on active player.".into(),
            selected_action_icon: "⏯".into(),

            url_input: "https://www.youtube.com".into(),
            url_browser: "Default".into(),
            url_new_window: false,
            url_private_mode: false,
            combo_ctrl: true,
            combo_shift: false,
            combo_alt: false,
            combo_win: false,
            combo_key: "C".into(),
            volume_pct: 50,
            app_path: "notepad.exe".into(),
            app_args: String::new(),
            command_input: "notepad".into(),
            webhook_url: "http://localhost:8123/api/webhook/sample".into(),
            webhook_method: "POST".into(),
            zoom_mode: actions::dispatcher::ZoomMode::Magnifier,

            selected_hand: HandFilter::Any,
            selected_palm_orientation: PalmOrientation::Any,
            min_confidence: 0.70,

            gesture_tab: GestureModeTab::Library,
            selected_gesture_name: "Point".into(),
            is_dynamic_gesture: false,
            custom_rec_name: "MyPose".into(),

            trigger_mode_type: 0,
            repeat_interval_ms: 200,
            double_window_ms: 450,
            hold_duration_ms: 0,
            cooldown_ms: 200,
            sound_feedback: true,
            visual_feedback: true,
            selected_profile_id: String::new(),
            app_condition: String::new(),
            priority: 0,

            test_action_message: None,
        }
    }

    pub fn open_create(&mut self, default_profile: &str) {
        self.is_open = true;
        self.current_step = StudioStep::ActionSelection;
        self.editing_rule_id = None;
        self.rule_name = "New Gesture Action".into();
        self.selected_action = ActionType::MediaPlayPause;
        self.selected_action_name = "Play / Pause Toggle".into();
        self.selected_action_desc = "Toggle playback on Spotify, YouTube, or active media player.".into();
        self.selected_action_icon = "⏯".into();
        self.selected_hand = HandFilter::Any;
        self.selected_palm_orientation = PalmOrientation::Any;
        self.selected_gesture_name = "Point".into();
        self.is_dynamic_gesture = false;
        self.trigger_mode_type = 0;
        self.selected_profile_id = default_profile.to_string();
        self.test_action_message = None;
    }

    pub fn open_edit(&mut self, rule: &GestureActionRule) {
        self.is_open = true;
        self.current_step = StudioStep::ActionSelection;
        self.editing_rule_id = Some(rule.id.clone());
        self.rule_name = rule.name.clone();
        self.selected_action = rule.action.clone();
        self.selected_hand = rule.hand;
        self.selected_palm_orientation = rule.palm_orientation;
        self.selected_gesture_name = rule.gesture_name.clone();
        self.is_dynamic_gesture = rule.is_dynamic;
        self.hold_duration_ms = rule.hold_duration_ms;
        self.cooldown_ms = rule.cooldown_ms;
        self.min_confidence = rule.min_confidence;
        self.sound_feedback = rule.sound_feedback;
        self.visual_feedback = rule.visual_feedback;
        self.selected_profile_id = rule.profile_id.clone();
        self.app_condition = rule.app_condition.clone();
        self.priority = rule.priority;

        match &rule.trigger_mode {
            TriggerMode::OnTrigger => self.trigger_mode_type = 0,
            TriggerMode::RepeatWhileHeld { interval_ms } => {
                self.trigger_mode_type = 1;
                self.repeat_interval_ms = *interval_ms;
            }
            TriggerMode::OnRelease => self.trigger_mode_type = 2,
            TriggerMode::DoubleActivation { window_ms } => {
                self.trigger_mode_type = 3;
                self.double_window_ms = *window_ms;
            }
            TriggerMode::ContinuousMotion { .. } => {
                self.trigger_mode_type = 4;
            }
        }

        // Populate parameters based on action
        match &rule.action {
            ActionType::LaunchUrl { url, browser, new_window, private_mode } => {
                self.url_input = url.clone();
                self.url_browser = browser.clone();
                self.url_new_window = *new_window;
                self.url_private_mode = *private_mode;
            }
            ActionType::KeyCombo(keys) => {
                self.combo_ctrl = keys.iter().any(|k| k.to_uppercase() == "CTRL");
                self.combo_shift = keys.iter().any(|k| k.to_uppercase() == "SHIFT");
                self.combo_alt = keys.iter().any(|k| k.to_uppercase() == "ALT");
                self.combo_win = keys.iter().any(|k| k.to_uppercase() == "WIN");
                if let Some(last) = keys.last() {
                    self.combo_key = last.clone();
                }
            }
            ActionType::LaunchTarget(target) => {
                self.app_path = target.clone();
            }
            ActionType::CustomCommand(cmd) => {
                self.command_input = cmd.clone();
            }
            ActionType::Webhook { url, method } => {
                self.webhook_url = url.clone();
                self.webhook_method = method.clone();
            }
            ActionType::ContinuousZoom { mode } => {
                self.zoom_mode = *mode;
            }
            _ => {}
        }

        let all_entries = all_action_entries();
        if let Some(entry) = all_entries.iter().find(|e| e.default_action == rule.action) {
            self.selected_action_name = entry.name.to_string();
            self.selected_action_desc = entry.description.to_string();
            self.selected_action_icon = entry.icon.to_string();
        } else {
            self.selected_action_name = rule.action.display_name();
            self.selected_action_desc = "Custom action".into();
            self.selected_action_icon = "⚡".into();
        }

        self.test_action_message = None;
    }

    /// Construct final ActionType taking configured parameters into account.
    pub fn build_current_action(&self) -> ActionType {
        let cur_action = self.selected_action.clone();
        match &cur_action {
            ActionType::LaunchUrl { .. } => {
                let clean_url = if self.url_input.starts_with("http://") || self.url_input.starts_with("https://") {
                    self.url_input.trim().to_string()
                } else {
                    format!("https://{}", self.url_input.trim())
                };
                ActionType::LaunchUrl {
                    url: clean_url,
                    browser: self.url_browser.clone(),
                    new_window: self.url_new_window,
                    private_mode: self.url_private_mode,
                }
            }
            ActionType::KeyCombo(_) => {
                let mut keys = Vec::new();
                if self.combo_ctrl { keys.push("CTRL".to_string()); }
                if self.combo_alt { keys.push("ALT".to_string()); }
                if self.combo_shift { keys.push("SHIFT".to_string()); }
                if self.combo_win { keys.push("WIN".to_string()); }
                if !self.combo_key.trim().is_empty() {
                    keys.push(self.combo_key.trim().to_uppercase());
                }
                ActionType::KeyCombo(keys)
            }
            ActionType::VolumeSetPercent(_) => {
                ActionType::VolumeSetPercent(self.volume_pct)
            }
            ActionType::LaunchTarget(_) => {
                let target = if self.app_args.trim().is_empty() {
                    self.app_path.trim().to_string()
                } else {
                    format!("{} {}", self.app_path.trim(), self.app_args.trim())
                };
                ActionType::LaunchTarget(target)
            }
            ActionType::CustomCommand(_) => {
                ActionType::CustomCommand(self.command_input.trim().to_string())
            }
            ActionType::Webhook { .. } => {
                ActionType::Webhook {
                    url: self.webhook_url.trim().to_string(),
                    method: self.webhook_method.clone(),
                }
            }
            ActionType::ContinuousZoom { .. } => {
                ActionType::ContinuousZoom { mode: self.zoom_mode }
            }
            other => other.clone(),
        }
    }

    /// Render the studio modal window.
    pub fn render(
        &mut self,
        ctx: &egui::Context,
        config: &mut AppConfig,
        custom_templates: &mut Vec<CustomGestureTemplate>,
        detected_gestures: &[Option<DetectedGesture>],
        tracker_control_tx: &crossbeam_channel::Sender<TrackerControl>,
        is_recording: bool,
        recording_progress: Option<f32>,
    ) -> bool {
        if !self.is_open {
            return false;
        }

        let mut config_changed = false;
        let mut is_open = self.is_open;

        egui::Window::new("🖐 Gesture Mapping & Configuration Studio")
            .collapsible(false)
            .resizable(true)
            .min_width(960.0)
            .min_height(640.0)
            .default_size([1040.0, 680.0])
            .open(&mut is_open)
            .show(ctx, |ui| {
                // Top Navigation Wizard Bar
                ui.horizontal(|ui| {
                    let steps = [
                        StudioStep::ActionSelection,
                        StudioStep::ActionParameters,
                        StudioStep::HandSelection,
                        StudioStep::GestureSelection,
                        StudioStep::BehaviorAndContext,
                        StudioStep::ReviewAndTest,
                    ];

                    for &st in &steps {
                        let is_active = self.current_step == st;
                        let fill = if is_active {
                            Color32::from_rgb(45, 90, 160)
                        } else {
                            Color32::from_rgb(26, 30, 42)
                        };
                        let text_color = if is_active { Color32::WHITE } else { Color32::from_gray(160) };

                        if ui
                            .add(
                                egui::Button::new(egui::RichText::new(st.display_name()).color(text_color).strong())
                                    .fill(fill)
                                    .corner_radius(CornerRadius::same(6)),
                            )
                            .clicked()
                        {
                            self.current_step = st;
                        }
                    }
                });

                ui.add_space(8.0);
                ui.separator();
                ui.add_space(6.0);

                // Main Step Content
                match self.current_step {
                    StudioStep::ActionSelection => {
                        self.render_step_action(ui, config);
                    }
                    StudioStep::ActionParameters => {
                        self.render_step_parameters(ui, config);
                    }
                    StudioStep::HandSelection => {
                        self.render_step_hand(ui);
                    }
                    StudioStep::GestureSelection => {
                        self.render_step_gesture(ui, custom_templates, tracker_control_tx, is_recording, recording_progress);
                    }
                    StudioStep::BehaviorAndContext => {
                        self.render_step_behavior(ui, config);
                    }
                    StudioStep::ReviewAndTest => {
                        config_changed |= self.render_step_review(ui, config, detected_gestures);
                    }
                }

                ui.add_space(10.0);
                ui.separator();
                ui.add_space(6.0);

                // Bottom Wizard Navigation Bar
                ui.horizontal(|ui| {
                    if self.current_step != StudioStep::ActionSelection {
                        if ui.button("⬅ Back").clicked() {
                            self.current_step = match self.current_step {
                                StudioStep::ActionSelection => StudioStep::ActionSelection,
                                StudioStep::ActionParameters => StudioStep::ActionSelection,
                                StudioStep::HandSelection => StudioStep::ActionParameters,
                                StudioStep::GestureSelection => StudioStep::HandSelection,
                                StudioStep::BehaviorAndContext => StudioStep::GestureSelection,
                                StudioStep::ReviewAndTest => StudioStep::BehaviorAndContext,
                            };
                        }
                    }

                    if self.current_step != StudioStep::ReviewAndTest {
                        if ui
                            .add(
                                egui::Button::new("Next ➔")
                                    .fill(Color32::from_rgb(35, 75, 135))
                                    .corner_radius(CornerRadius::same(6)),
                            )
                            .clicked()
                        {
                            self.current_step = match self.current_step {
                                StudioStep::ActionSelection => StudioStep::ActionParameters,
                                StudioStep::ActionParameters => StudioStep::HandSelection,
                                StudioStep::HandSelection => StudioStep::GestureSelection,
                                StudioStep::GestureSelection => StudioStep::BehaviorAndContext,
                                StudioStep::BehaviorAndContext => StudioStep::ReviewAndTest,
                                StudioStep::ReviewAndTest => StudioStep::ReviewAndTest,
                            };
                        }
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("✕ Cancel").clicked() {
                            self.is_open = false;
                        }

                        if ui
                            .add(
                                egui::Button::new("💾 Save Mapping")
                                    .fill(Color32::from_rgb(30, 140, 70))
                                    .corner_radius(CornerRadius::same(6)),
                            )
                            .clicked()
                        {
                            config_changed |= self.save_current_mapping(config);
                            self.is_open = false;
                        }

                        if let Some(rule_id) = &self.editing_rule_id {
                            if ui
                                .add(
                                    egui::Button::new("🗑 Delete Mapping")
                                        .fill(Color32::from_rgb(140, 40, 40))
                                        .corner_radius(CornerRadius::same(6)),
                                )
                                .on_hover_text("Permanently delete this gesture mapping")
                                .clicked()
                            {
                                config.action_rules.retain(|r| r.id != *rule_id);
                                config_changed = true;
                                self.is_open = false;
                            }
                        }

                        if ui
                            .add(
                                egui::Button::new("⚡ Test Action")
                                    .fill(Color32::from_rgb(180, 110, 30))
                                    .corner_radius(CornerRadius::same(6)),
                            )
                            .on_hover_text("Execute the configured action right now to test it")
                            .clicked()
                        {
                            let act = self.build_current_action();
                            actions::dispatcher::execute_action(&act);
                            self.test_action_message = Some((
                                format!("Executed: {}", act.display_name()),
                                std::time::Instant::now(),
                            ));
                        }
                    });
                });
            });

        self.is_open = is_open;
        config_changed
    }

    /// Step 1: Action Library & Search
    fn render_step_action(&mut self, ui: &mut Ui, _config: &AppConfig) {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Step 1: Choose What Should Happen").strong().size(16.0));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!("Selected: {} {}", self.selected_action_icon, self.selected_action_name))
                        .color(Color32::from_rgb(80, 240, 140))
                        .strong(),
                );
            });
        });
        ui.add_space(4.0);

        // Search Bar & Clear
        ui.horizontal(|ui| {
            ui.label("🔍 Search Actions:");
            ui.add(egui::TextEdit::singleline(&mut self.action_search_query).hint_text("Search by name, key, or function..."));
            if !self.action_search_query.is_empty() && ui.button("✕").clicked() {
                self.action_search_query.clear();
            }
        });
        ui.add_space(6.0);

        // Category Filter Chips
        ui.horizontal_wrapped(|ui| {
            let is_all = self.selected_category.is_none();
            if ui.selectable_label(is_all, "All Categories").clicked() {
                self.selected_category = None;
            }

            for cat in ActionCategory::all() {
                let is_sel = self.selected_category == Some(*cat);
                let label = format!("{} {}", cat.icon(), cat.display_name());
                if ui.selectable_label(is_sel, label).clicked() {
                    self.selected_category = Some(*cat);
                }
            }
        });
        ui.add_space(8.0);

        // Action Cards Grid
        egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
            let entries = all_action_entries();
            let q = self.action_search_query.to_lowercase();

            let filtered: Vec<&ActionEntry> = entries
                .iter()
                .filter(|e| {
                    if let Some(cat) = self.selected_category {
                        if e.category != cat {
                            return false;
                        }
                    }
                    if !q.is_empty()
                        && !e.name.to_lowercase().contains(&q)
                        && !e.description.to_lowercase().contains(&q)
                        && !e.category.display_name().to_lowercase().contains(&q)
                    {
                        return false;
                    }
                    true
                })
                .collect();

            if filtered.is_empty() {
                ui.label(egui::RichText::new("No matching actions found.").italics().color(Color32::from_gray(140)));
            } else {
                for entry in filtered {
                    let is_current = self.selected_action == entry.default_action
                        || (matches!(entry.default_action, ActionType::LaunchUrl { .. }) && matches!(self.selected_action, ActionType::LaunchUrl { .. }))
                        || (matches!(entry.default_action, ActionType::KeyCombo(_)) && matches!(self.selected_action, ActionType::KeyCombo(_)));

                    let frame_bg = if is_current {
                        Color32::from_rgb(28, 48, 72)
                    } else {
                        Color32::from_rgb(20, 24, 32)
                    };
                    let border_color = if is_current {
                        Color32::from_rgb(60, 160, 255)
                    } else {
                        Color32::from_rgb(38, 44, 56)
                    };

                    Frame::NONE
                        .fill(frame_bg)
                        .stroke(Stroke::new(if is_current { 2.0f32 } else { 1.0f32 }, border_color))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::same(8))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(entry.icon).size(20.0));
                                ui.vertical(|ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(egui::RichText::new(entry.name).strong().color(Color32::WHITE));
                                        ui.label(
                                            egui::RichText::new(format!("[{}]", entry.category.display_name()))
                                                .small()
                                                .color(Color32::from_rgb(120, 180, 240)),
                                        );
                                        ui.label(
                                            egui::RichText::new(entry.platform)
                                                .small()
                                                .color(Color32::from_gray(140)),
                                        );
                                    });
                                    ui.label(
                                        egui::RichText::new(entry.description)
                                            .small()
                                            .color(Color32::from_gray(170)),
                                    );
                                });

                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if is_current {
                                        ui.label(
                                            egui::RichText::new("✓ SELECTED")
                                                .color(Color32::from_rgb(80, 255, 120))
                                                .strong()
                                                .small(),
                                        );
                                    } else if ui.button("Select Action").clicked() {
                                        self.selected_action = entry.default_action.clone();
                                        self.selected_action_name = entry.name.to_string();
                                        self.selected_action_desc = entry.description.to_string();
                                        self.selected_action_icon = entry.icon.to_string();
                                        if self.rule_name == "New Gesture Action" {
                                            self.rule_name = entry.name.to_string();
                                        }
                                    }
                                });
                            });
                        });
                    ui.add_space(4.0);
                }
            }
        });
    }

    /// Step 2: Action-Specific Dynamic Parameters
    fn render_step_parameters(&mut self, ui: &mut Ui, config: &AppConfig) {
        ui.label(egui::RichText::new("Step 2: Configure Action Parameters").strong().size(16.0));
        ui.label(
            egui::RichText::new(format!("Fine-tune parameters for: {} {}", self.selected_action_icon, self.selected_action_name))
                .small()
                .color(Color32::from_gray(150)),
        );
        ui.add_space(8.0);

        let cur_action = self.selected_action.clone();
        match &cur_action {
            ActionType::LaunchUrl { .. } => {
                Frame::NONE
                    .fill(Color32::from_rgb(24, 30, 42))
                    .stroke(Stroke::new(1.0f32, Color32::from_rgb(45, 60, 90)))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(14))
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new("🔗 Website / URL Options").strong().color(Color32::WHITE));
                        ui.add_space(6.0);

                        // Pick from personal library if available
                        if !config.saved_websites.is_empty() {
                            ui.horizontal(|ui| {
                                ui.label("Saved Website Shortcut:");
                                egui::ComboBox::from_id_salt("saved_site_picker")
                                    .selected_text(
                                        config
                                            .saved_websites
                                            .iter()
                                            .find(|s| s.url == self.url_input)
                                            .map(|s| format!("{} {}", s.icon, s.name))
                                            .unwrap_or_else(|| "Custom URL / Link".into()),
                                    )
                                    .show_ui(ui, |ui| {
                                        for s in &config.saved_websites {
                                            let label = format!("{} {} ({})", s.icon, s.name, s.url);
                                            if ui.selectable_label(self.url_input == s.url, label).clicked() {
                                                self.url_input = s.url.clone();
                                                self.url_browser = s.browser.clone();
                                                self.url_new_window = s.new_window;
                                                self.url_private_mode = s.private_mode;
                                                self.rule_name = format!("Open {}", s.name);
                                            }
                                        }
                                    });
                            });
                            ui.add_space(4.0);
                        }

                        ui.horizontal(|ui| {
                            ui.label("Website URL:");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.url_input)
                                    .desired_width(ui.available_width() - 110.0)
                                    .hint_text("https://example.com"),
                            );

                            if ui.button("🧪 Test URL").clicked() {
                                actions::launch_url_in_browser(
                                    &self.url_input,
                                    &self.url_browser,
                                    self.url_new_window,
                                    self.url_private_mode,
                                );
                            }
                        });

                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.label("Web Browser:");
                            egui::ComboBox::from_id_salt("studio_url_browser_combo")
                                .selected_text(&self.url_browser)
                                .show_ui(ui, |ui| {
                                    for b in &["Default", "Chrome", "Edge", "Firefox", "Brave"] {
                                        if ui.selectable_label(self.url_browser == *b, *b).clicked() {
                                            self.url_browser = b.to_string();
                                        }
                                    }
                                });

                            ui.checkbox(&mut self.url_new_window, "Open in New Window");
                            ui.checkbox(&mut self.url_private_mode, "Private / Incognito");
                        });
                    });
            }
            ActionType::KeyCombo(_) => {
                Frame::NONE
                    .fill(Color32::from_rgb(24, 30, 42))
                    .stroke(Stroke::new(1.0f32, Color32::from_rgb(45, 60, 90)))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(14))
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new("⌨ Key Combination Modifiers").strong().color(Color32::WHITE));
                        ui.add_space(6.0);

                        ui.horizontal(|ui| {
                            ui.checkbox(&mut self.combo_ctrl, "Ctrl");
                            ui.checkbox(&mut self.combo_alt, "Alt");
                            ui.checkbox(&mut self.combo_shift, "Shift");
                            ui.checkbox(&mut self.combo_win, "Win");

                            ui.label("Key:");
                            ui.add(egui::TextEdit::singleline(&mut self.combo_key).desired_width(60.0));

                            let preview = {
                                let mut parts = Vec::new();
                                if self.combo_ctrl { parts.push("Ctrl"); }
                                if self.combo_alt { parts.push("Alt"); }
                                if self.combo_shift { parts.push("Shift"); }
                                if self.combo_win { parts.push("Win"); }
                                if !self.combo_key.trim().is_empty() { parts.push(self.combo_key.trim()); }
                                parts.join(" + ")
                            };

                            ui.label(
                                egui::RichText::new(format!("Shortcut: {}", preview))
                                    .color(Color32::from_rgb(80, 240, 140))
                                    .strong(),
                            );
                        });
                    });
            }
            ActionType::LaunchTarget(_) | ActionType::LaunchTargetWithArgs { .. } => {
                Frame::NONE
                    .fill(Color32::from_rgb(24, 30, 42))
                    .stroke(Stroke::new(1.0f32, Color32::from_rgb(45, 60, 90)))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(14))
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new("🚀 Application Path & Arguments").strong().color(Color32::WHITE));
                        ui.add_space(6.0);

                        ui.horizontal(|ui| {
                            ui.label("App Path / Executable:");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.app_path)
                                    .desired_width(ui.available_width() - 110.0)
                                    .hint_text("e.g. notepad.exe, code, C:\\Apps\\App.exe"),
                            );

                            if ui.button("🧪 Test Launch").clicked() {
                                let _ = actions::windows::send_input::open_target(&self.app_path);
                            }
                        });

                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label("Arguments (Optional):");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.app_args)
                                    .desired_width(ui.available_width() - 20.0)
                                    .hint_text("e.g. --new-window, my_file.txt"),
                            );
                        });
                    });
            }
            ActionType::VolumeSetPercent(_) => {
                Frame::NONE
                    .fill(Color32::from_rgb(24, 30, 42))
                    .stroke(Stroke::new(1.0f32, Color32::from_rgb(45, 60, 90)))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(14))
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new("🔊 Set Volume Percentage").strong().color(Color32::WHITE));
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.label("Target Volume Level:");
                            ui.add(egui::Slider::new(&mut self.volume_pct, 0..=100).suffix("%"));
                        });
                    });
            }
            ActionType::CustomCommand(_) => {
                Frame::NONE
                    .fill(Color32::from_rgb(34, 24, 24))
                    .stroke(Stroke::new(1.0f32, Color32::from_rgb(120, 50, 50)))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(14))
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new("⚙ Custom Shell Command").strong().color(Color32::WHITE));
                        ui.label(
                            egui::RichText::new("Notice: Only execute trusted commands. Arbitrary command execution is guarded.")
                                .small()
                                .color(Color32::from_rgb(255, 180, 100)),
                        );
                        ui.add_space(6.0);

                        ui.horizontal(|ui| {
                            ui.label("Command:");
                            ui.add(egui::TextEdit::singleline(&mut self.command_input).desired_width(ui.available_width() - 110.0));
                            if ui.button("🧪 Test").clicked() {
                                actions::dispatcher::execute_action(&ActionType::CustomCommand(self.command_input.clone()));
                            }
                        });
                    });
            }
            ActionType::Webhook { .. } => {
                Frame::NONE
                    .fill(Color32::from_rgb(24, 30, 42))
                    .stroke(Stroke::new(1.0f32, Color32::from_rgb(45, 60, 90)))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(14))
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new("💡 HTTP Webhook Endpoint").strong().color(Color32::WHITE));
                        ui.add_space(6.0);

                        ui.horizontal(|ui| {
                            ui.label("Method:");
                            egui::ComboBox::from_id_salt("webhook_method_combo")
                                .selected_text(&self.webhook_method)
                                .show_ui(ui, |ui| {
                                    if ui.selectable_label(self.webhook_method == "POST", "POST").clicked() {
                                        self.webhook_method = "POST".into();
                                    }
                                    if ui.selectable_label(self.webhook_method == "GET", "GET").clicked() {
                                        self.webhook_method = "GET".into();
                                    }
                                });

                            ui.label("URL:");
                            ui.add(egui::TextEdit::singleline(&mut self.webhook_url).desired_width(ui.available_width() - 110.0));

                            if ui.button("🧪 Test Webhook").clicked() {
                                actions::dispatcher::execute_action(&ActionType::Webhook {
                                    url: self.webhook_url.clone(),
                                    method: self.webhook_method.clone(),
                                });
                            }
                        });
                    });
            }
            ActionType::ContinuousZoom { .. } => {
                Frame::NONE
                    .fill(Color32::from_rgb(24, 30, 42))
                    .stroke(Stroke::new(1.0f32, Color32::from_rgb(45, 60, 90)))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(14))
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new("🔍 Two-Hand Pinch Zoom Engine").strong().color(Color32::WHITE));
                        ui.label(
                            egui::RichText::new("Choose which zoom system Windows should control when pulling hands apart or pushing them together:")
                                .small()
                                .color(Color32::from_gray(160)),
                        );
                        ui.add_space(8.0);

                        ui.horizontal(|ui| {
                            if ui.selectable_label(self.zoom_mode == actions::dispatcher::ZoomMode::Magnifier, "🖥 Windows Screen Magnifier (Win + / -)").clicked() {
                                self.zoom_mode = actions::dispatcher::ZoomMode::Magnifier;
                                self.selected_action = ActionType::ContinuousZoom { mode: self.zoom_mode };
                            }
                            if ui.selectable_label(self.zoom_mode == actions::dispatcher::ZoomMode::Application, "🌐 App / Canvas Zoom (Ctrl + Wheel)").clicked() {
                                self.zoom_mode = actions::dispatcher::ZoomMode::Application;
                                self.selected_action = ActionType::ContinuousZoom { mode: self.zoom_mode };
                            }
                            if ui.selectable_label(self.zoom_mode == actions::dispatcher::ZoomMode::Both, "⚡ Both Screen & App").clicked() {
                                self.zoom_mode = actions::dispatcher::ZoomMode::Both;
                                self.selected_action = ActionType::ContinuousZoom { mode: self.zoom_mode };
                            }
                        });
                    });
            }
            _ => {
                Frame::NONE
                    .fill(Color32::from_rgb(20, 24, 32))
                    .stroke(Stroke::new(1.0f32, Color32::from_rgb(38, 44, 58)))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(16))
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new("✓ No additional parameters required.")
                                .strong()
                                .color(Color32::from_rgb(120, 220, 160)),
                        );
                        ui.label(
                            egui::RichText::new("This standard desktop action executes immediately with native Windows integration.")
                                .small()
                                .color(Color32::from_gray(160)),
                        );
                    });
            }
        }
    }

    /// Step 3: Hand and Orientation Selector
    fn render_step_hand(&mut self, ui: &mut Ui) {
        ui.label(egui::RichText::new("Step 3: Select Hand & Orientation").strong().size(16.0));
        ui.label(
            egui::RichText::new("Specify which hand and palm facing triggers this action:")
                .small()
                .color(Color32::from_gray(150)),
        );
        ui.add_space(8.0);

        // Visual Hand Selection Cards
        ui.horizontal(|ui| {
            let hand_card = |ui: &mut Ui, label: &str, sub: &str, is_sel: bool| -> bool {
                let fill = if is_sel { Color32::from_rgb(35, 75, 125) } else { Color32::from_rgb(22, 26, 36) };
                let border = if is_sel { Color32::from_rgb(80, 180, 255) } else { Color32::from_rgb(40, 48, 64) };
                let mut clicked = false;

                Frame::NONE
                    .fill(fill)
                    .stroke(Stroke::new(if is_sel { 2.0f32 } else { 1.0f32 }, border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_min_width(140.0);
                        if ui.button(egui::RichText::new(label).strong().size(15.0)).clicked() {
                            clicked = true;
                        }
                        ui.label(egui::RichText::new(sub).small().color(Color32::from_gray(160)));
                    });
                clicked
            };

            if hand_card(ui, "🖐 Either Hand", "Any hand in frame", self.selected_hand == HandFilter::Any) {
                self.selected_hand = HandFilter::Any;
            }
            if hand_card(ui, "🖐 Left Hand", "Left hand only", self.selected_hand == HandFilter::Left) {
                self.selected_hand = HandFilter::Left;
            }
            if hand_card(ui, "🖐 Right Hand", "Right hand only", self.selected_hand == HandFilter::Right) {
                self.selected_hand = HandFilter::Right;
            }
            if hand_card(ui, "🤲 Both Hands", "Both hands together", self.selected_hand == HandFilter::Both) {
                self.selected_hand = HandFilter::Both;
            }
        });

        if self.selected_hand == HandFilter::Both {
            ui.add_space(8.0);
            Frame::NONE
                .fill(Color32::from_rgb(20, 36, 52))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(50, 120, 200)))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new("🤲 Dual-Hand Combinations & Continuous Motion Enabled")
                            .color(Color32::from_rgb(140, 220, 255))
                            .strong(),
                    );
                    ui.label(
                        egui::RichText::new("In Step 4, choose two-hand gestures such as 'Two-Hand Pinch Zoom', 'Both Open Palms', or mixed hand combinations (e.g. Left Fist + Right Point) to trigger actions or open applications.")
                            .small()
                            .color(Color32::from_gray(180)),
                    );
                });
        }

        ui.add_space(14.0);
        ui.separator();
        ui.add_space(8.0);

        // Palm Orientation Selector
        ui.label(egui::RichText::new("Palm Orientation:").strong());
        ui.horizontal(|ui| {
            let orientations = [
                PalmOrientation::Any,
                PalmOrientation::FacingCamera,
                PalmOrientation::FacingAway,
                PalmOrientation::FacingUp,
                PalmOrientation::FacingDown,
            ];
            for o in &orientations {
                let is_sel = self.selected_palm_orientation == *o;
                if ui.selectable_label(is_sel, o.display_name()).clicked() {
                    self.selected_palm_orientation = *o;
                }
            }
        });

        ui.add_space(12.0);
        ui.label(egui::RichText::new(format!("Minimum Confidence Threshold: {:.0}%", self.min_confidence * 100.0)).strong());
        ui.add(egui::Slider::new(&mut self.min_confidence, 0.50..=0.95).step_by(0.01));
    }

    /// Step 4: Gesture Selector (Library vs Record Custom)
    fn render_step_gesture(
        &mut self,
        ui: &mut Ui,
        custom_templates: &mut Vec<CustomGestureTemplate>,
        tracker_control_tx: &crossbeam_channel::Sender<TrackerControl>,
        is_recording: bool,
        recording_progress: Option<f32>,
    ) {
        ui.label(egui::RichText::new("Step 4: Select Trigger Gesture").strong().size(16.0));
        ui.add_space(4.0);

        // Mode switch tabs
        ui.horizontal(|ui| {
            if ui.selectable_label(self.gesture_tab == GestureModeTab::Library, "📚 Builtin & Custom Library").clicked() {
                self.gesture_tab = GestureModeTab::Library;
            }
            if ui.selectable_label(self.gesture_tab == GestureModeTab::RecordCustom, "🔴 Record New Custom Gesture").clicked() {
                self.gesture_tab = GestureModeTab::RecordCustom;
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!("Selected Gesture: {}", self.selected_gesture_name))
                        .color(Color32::from_rgb(80, 240, 140))
                        .strong(),
                );
            });
        });
        ui.add_space(8.0);

        match self.gesture_tab {
            GestureModeTab::Library => {
                egui::ScrollArea::vertical().max_height(380.0).show(ui, |ui| {
                    if self.selected_hand == HandFilter::Both {
                        ui.label(egui::RichText::new("🤲 Dual-Hand & Bimanual Gestures").strong().color(Color32::from_rgb(140, 220, 255)));
                        ui.add_space(4.0);

                        let bimanual_gestures = [
                            ("BimanualPinchZoom", "🔍 Two-Hand Pinch (Pull to Zoom In / Push to Zoom Out)"),
                            ("BothPinch", "🤏🤏 Both Hands Pinch"),
                            ("BothOpenPalm", "🖐🖐 Both Hands Open Palm"),
                            ("BothFist", "✊✊ Both Hands Fist"),
                            ("BothPeace", "✌✌ Both Hands Peace Sign"),
                            ("BothThumbsUp", "👍👍 Both Hands Thumbs Up"),
                            ("BothPoint", "☝☝ Both Hands Pointing"),
                            ("LeftFistRightPoint", "✊☝ Left Fist + Right Point"),
                            ("LeftPointRightPinch", "☝🤏 Left Point + Right Pinch"),
                            ("LeftOpenRightFist", "🖐✊ Left Open Palm + Right Fist"),
                            ("LeftPeaceRightPeace", "✌✌ Left Peace + Right Peace"),
                            ("LeftThumbsUpRightOpen", "👍🖐 Left Thumbs Up + Right Open Palm"),
                        ];

                        ui.horizontal_wrapped(|ui| {
                            for (id, label) in bimanual_gestures {
                                let is_sel = self.selected_gesture_name == id;
                                if ui.selectable_label(is_sel, label).clicked() {
                                    self.selected_gesture_name = id.to_string();
                                    self.is_dynamic_gesture = id == "BimanualPinchZoom";
                                }
                            }
                        });

                        ui.add_space(10.0);
                    }

                    ui.label(egui::RichText::new("Static Hand Poses").strong().color(Color32::WHITE));
                    ui.add_space(4.0);

                    // Static gestures grid
                    let static_gestures = [
                        ("OpenPalm", "Open Palm 🖐"),
                        ("Fist", "Closed Fist ✊"),
                        ("Point", "Pointing ☝"),
                        ("Pinch", "Pinch 🤏"),
                        ("Peace", "Peace Sign ✌"),
                        ("ThumbsUp", "Thumbs Up 👍"),
                        ("ThumbsDown", "Thumbs Down 👎"),
                        ("OkSign", "OK Sign 👌"),
                        ("TwoFingers", "Two Fingers ✌"),
                        ("ThreeFingers", "Three Fingers 🤟"),
                        ("FourFingers", "Four Fingers 🖐"),
                        ("ThumbPinky", "Thumb & Pinky 🤙"),
                    ];

                    ui.horizontal_wrapped(|ui| {
                        for (id, label) in static_gestures {
                            let is_sel = self.selected_gesture_name == id;
                            if ui.selectable_label(is_sel, label).clicked() {
                                self.selected_gesture_name = id.to_string();
                                self.is_dynamic_gesture = false;
                            }
                        }
                    });

                    ui.add_space(10.0);
                    ui.label(egui::RichText::new("Dynamic Motion Gestures").strong().color(Color32::WHITE));
                    ui.add_space(4.0);

                    // Dynamic gestures
                    let dynamic_gestures = [
                        ("SwipeLeft", "Swipe Left 👈"),
                        ("SwipeRight", "Swipe Right 👉"),
                        ("SwipeUp", "Swipe Up 👆"),
                        ("SwipeDown", "Swipe Down 👇"),
                        ("HandWave", "Hand Wave 👋"),
                        ("MoveCloser", "Push Forward 🫸"),
                        ("MoveFarther", "Pull Back 🫷"),
                    ];

                    ui.horizontal_wrapped(|ui| {
                        for (id, label) in dynamic_gestures {
                            let is_sel = self.selected_gesture_name == id;
                            if ui.selectable_label(is_sel, label).clicked() {
                                self.selected_gesture_name = id.to_string();
                                self.is_dynamic_gesture = true;
                            }
                        }
                    });

                    // Custom gestures if any recorded
                    if !custom_templates.is_empty() {
                        ui.add_space(10.0);
                        ui.label(egui::RichText::new("Custom Recorded Gestures").strong().color(Color32::WHITE));
                        ui.add_space(4.0);

                        let mut to_delete_custom: Option<String> = None;

                        ui.horizontal_wrapped(|ui| {
                            for tmpl in custom_templates.iter() {
                                let is_sel = self.selected_gesture_name == tmpl.name;
                                let label = format!("• {}", tmpl.name);
                                ui.horizontal(|ui| {
                                    if ui.selectable_label(is_sel, label).clicked() {
                                        self.selected_gesture_name = tmpl.name.clone();
                                        self.is_dynamic_gesture = false;
                                    }
                                    if ui.small_button("🗑").on_hover_text(format!("Delete custom gesture '{}'", tmpl.name)).clicked() {
                                        to_delete_custom = Some(tmpl.name.clone());
                                    }
                                });
                            }
                        });

                        if let Some(del_name) = to_delete_custom {
                            custom_templates.retain(|t| t.name != del_name);
                            crate::config::save_custom_templates(custom_templates);
                            let _ = tracker_control_tx.send(TrackerControl::SetCustomTemplates(custom_templates.clone()));
                            if self.selected_gesture_name == del_name {
                                self.selected_gesture_name = "Point".into();
                                self.is_dynamic_gesture = false;
                            }
                        }
                    }
                });
            }
            GestureModeTab::RecordCustom => {
                Frame::NONE
                    .fill(Color32::from_rgb(26, 18, 22))
                    .stroke(Stroke::new(1.0f32, Color32::from_rgb(180, 45, 60)))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(14))
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new("🔴 Interactive Hand Pose Recording Studio").strong().color(Color32::WHITE));
                        ui.label(
                            egui::RichText::new("Hold any unique static hand pose steady in front of the camera to record samples.")
                                .small()
                                .color(Color32::from_gray(160)),
                        );
                        ui.add_space(8.0);

                        if is_recording {
                            let progress = recording_progress.unwrap_or(0.0);
                            ui.label(
                                egui::RichText::new("● RECORDING IN PROGRESS — Hold steady!")
                                    .color(Color32::from_rgb(255, 100, 100))
                                    .strong(),
                            );
                            ui.add_space(4.0);
                            let bar_rect = ui.available_rect_before_wrap();
                            let progress_rect = egui::Rect::from_min_size(
                                bar_rect.min,
                                egui::vec2(ui.available_width() * progress, 8.0),
                            );
                            ui.painter().rect_filled(
                                egui::Rect::from_min_size(bar_rect.min, egui::vec2(ui.available_width(), 8.0)),
                                2.0,
                                Color32::from_gray(40),
                            );
                            ui.painter().rect_filled(progress_rect, 2.0, Color32::from_rgb(255, 80, 80));
                            ui.add_space(14.0);

                            if ui.button("✕ Cancel Recording").clicked() {
                                let _ = tracker_control_tx.send(TrackerControl::CancelRecording);
                            }
                        } else {
                            ui.horizontal(|ui| {
                                ui.label("Gesture Name:");
                                ui.add(egui::TextEdit::singleline(&mut self.custom_rec_name).hint_text("e.g. RockPose, VulcanSalute"));
                            });
                            ui.add_space(6.0);

                            if ui
                                .add(
                                    egui::Button::new("🔴 Start 1.5s Recording")
                                        .fill(Color32::from_rgb(180, 40, 40))
                                        .corner_radius(CornerRadius::same(6)),
                                )
                                .clicked()
                            {
                                let clean = self.custom_rec_name.trim();
                                if !clean.is_empty() {
                                    self.selected_gesture_name = clean.to_string();
                                    self.is_dynamic_gesture = false;
                                    let _ = tracker_control_tx.send(TrackerControl::StartRecording {
                                        name: clean.to_string(),
                                        target_samples: 45,
                                    });
                                }
                            }
                        }
                    });
            }
        }
    }

    /// Step 5: Behavior and Context Conditions
    fn render_step_behavior(&mut self, ui: &mut Ui, config: &AppConfig) {
        ui.label(egui::RichText::new("Step 5: Trigger Behavior & Activation Conditions").strong().size(16.0));
        ui.add_space(8.0);

        ui.label(egui::RichText::new("Trigger Mode:").strong());
        ui.horizontal(|ui| {
            if ui.selectable_label(self.trigger_mode_type == 0, "Fire Once on Gesture").clicked() {
                self.trigger_mode_type = 0;
            }
            if ui.selectable_label(self.trigger_mode_type == 1, "Repeat While Held").clicked() {
                self.trigger_mode_type = 1;
            }
            if ui.selectable_label(self.trigger_mode_type == 2, "Fire on Pose Release").clicked() {
                self.trigger_mode_type = 2;
            }
            if ui.selectable_label(self.trigger_mode_type == 3, "Double Activation (Double-Tap)").clicked() {
                self.trigger_mode_type = 3;
            }
            if ui.selectable_label(self.trigger_mode_type == 4, "Continuous Motion Control").clicked() {
                self.trigger_mode_type = 4;
            }
        });

        ui.add_space(6.0);
        if self.trigger_mode_type == 1 {
            ui.horizontal(|ui| {
                ui.label(format!("Repeat Interval: {} ms", self.repeat_interval_ms));
                ui.add(egui::Slider::new(&mut self.repeat_interval_ms, 50..=1000).step_by(10.0));
            });
        }
        if self.trigger_mode_type == 3 {
            ui.horizontal(|ui| {
                ui.label(format!("Double-Tap Window: {} ms", self.double_window_ms));
                ui.add(egui::Slider::new(&mut self.double_window_ms, 200..=1000).step_by(25.0));
            });
        }

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(format!("Hold Duration Requirement: {} ms", self.hold_duration_ms));
            ui.add(egui::Slider::new(&mut self.hold_duration_ms, 0..=1500).step_by(50.0));
        });

        ui.horizontal(|ui| {
            ui.label(format!("Cooldown Between Triggers: {} ms", self.cooldown_ms));
            ui.add(egui::Slider::new(&mut self.cooldown_ms, 50..=2000).step_by(25.0));
        });

        ui.add_space(8.0);
        ui.separator();
        ui.add_space(6.0);

        // Feedback toggles
        ui.label(egui::RichText::new("Feedback Options:").strong());
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.sound_feedback, "🔊 Audible Beep / Audio Cue on Trigger");
            ui.checkbox(&mut self.visual_feedback, "✨ Visual Toast Overlay on Camera View");
        });

        ui.add_space(8.0);
        ui.separator();
        ui.add_space(6.0);

        // Profile & Application Condition
        ui.label(egui::RichText::new("Context & Profile:").strong());
        ui.horizontal(|ui| {
            ui.label("Assigned Profile:");
            let cur_prof_name = config
                .profiles
                .iter()
                .find(|p| p.id == self.selected_profile_id)
                .map(|p| format!("{} {}", p.icon, p.name))
                .unwrap_or_else(|| "All Profiles (Always Active)".into());

            egui::ComboBox::from_id_salt("studio_profile_picker")
                .selected_text(cur_prof_name)
                .show_ui(ui, |ui| {
                    if ui.selectable_label(self.selected_profile_id.is_empty(), "All Profiles (Always Active)").clicked() {
                        self.selected_profile_id.clear();
                    }
                    for p in &config.profiles {
                        let label = format!("{} {}", p.icon, p.name);
                        if ui.selectable_label(self.selected_profile_id == p.id, label).clicked() {
                            self.selected_profile_id = p.id.clone();
                        }
                    }
                });
        });

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label("Window / App Filter (Optional):");
            ui.add(egui::TextEdit::singleline(&mut self.app_condition).hint_text("e.g. chrome, code, spotify"));
        });
    }

    /// Step 6: Review, Live Testing & Save
    fn render_step_review(
        &mut self,
        ui: &mut Ui,
        config: &mut AppConfig,
        detected_gestures: &[Option<DetectedGesture>],
    ) -> bool {
        let mut saved = false;

        ui.label(egui::RichText::new("Step 6: Review & Live Testing").strong().size(16.0));
        ui.label(
            egui::RichText::new("Verify your configuration and test gesture recognition live before saving:")
                .small()
                .color(Color32::from_gray(150)),
        );
        ui.add_space(8.0);

        // Rule Name edit
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Mapping Name:").strong());
            ui.add(egui::TextEdit::singleline(&mut self.rule_name).desired_width(280.0));
        });
        ui.add_space(8.0);

        // Summary Card
        Frame::NONE
            .fill(Color32::from_rgb(20, 26, 38))
            .stroke(Stroke::new(1.0f32, Color32::from_rgb(45, 65, 95)))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::same(14))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(&self.selected_action_icon).size(26.0));
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new(&self.rule_name).strong().size(16.0).color(Color32::WHITE));
                        let act = self.build_current_action();
                        ui.label(egui::RichText::new(format!("Action: {}", act.display_name())).color(Color32::from_rgb(120, 200, 255)));
                    });
                });

                ui.add_space(8.0);
                ui.separator();
                ui.add_space(8.0);

                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Gesture:").strong());
                    ui.label(
                        egui::RichText::new(format!("{} ({})", self.selected_gesture_name, if self.is_dynamic_gesture { "Dynamic" } else { "Static" }))
                            .color(Color32::from_rgb(80, 240, 140))
                            .strong(),
                    );

                    ui.add_space(16.0);
                    ui.label(egui::RichText::new("Hand:").strong());
                    ui.label(egui::RichText::new(self.selected_hand.display_name()).color(Color32::WHITE));

                    ui.add_space(16.0);
                    ui.label(egui::RichText::new("Profile:").strong());
                    let p_name = if self.selected_profile_id.is_empty() {
                        "All Profiles"
                    } else {
                        &self.selected_profile_id
                    };
                    ui.label(egui::RichText::new(p_name).color(Color32::from_rgb(250, 200, 80)));
                });
            });

        ui.add_space(12.0);

        // Live Recognition Meter
        let live_match = detected_gestures.iter().flatten().find(|g| {
            let g_name = match &g.id {
                gestures::GestureId::Builtin(b) => format!("{:?}", b),
                gestures::GestureId::Custom(c) => c.clone(),
            };
            g_name == self.selected_gesture_name
        });

        Frame::NONE
            .fill(if live_match.is_some() {
                Color32::from_rgb(18, 38, 26)
            } else {
                Color32::from_rgb(24, 26, 32)
            })
            .stroke(Stroke::new(
                1.0f32,
                if live_match.is_some() {
                    Color32::from_rgb(60, 200, 100)
                } else {
                    Color32::from_rgb(45, 50, 65)
                },
            ))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::same(12))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("🧪 Live Gesture Test:").strong().color(Color32::WHITE));
                    if let Some(m) = live_match {
                        ui.label(
                            egui::RichText::new(format!("● DETECTED! Match: {:.0}% (Held {}f)", m.confidence * 100.0, m.hold_frames))
                                .color(Color32::from_rgb(80, 255, 120))
                                .strong(),
                        );
                    } else {
                        ui.label(
                            egui::RichText::new("Hold pose in front of webcam to test live recognition...")
                                .italics()
                                .color(Color32::from_gray(140)),
                        );
                    }
                });
            });

        if let Some((msg, time)) = &self.test_action_message {
            if time.elapsed().as_secs_f32() < 3.0 {
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(format!("✓ {}", msg))
                        .color(Color32::from_rgb(80, 240, 140))
                        .strong(),
                );
            }
        }

        ui.add_space(8.0);
        if ui
            .add(
                egui::Button::new("💾 Save This Mapping")
                    .fill(Color32::from_rgb(30, 140, 70))
                    .corner_radius(CornerRadius::same(6)),
            )
            .clicked()
        {
            saved = self.save_current_mapping(config);
            self.is_open = false;
        }

        saved
    }

    /// Save mapping to configuration.
    fn save_current_mapping(&mut self, config: &mut AppConfig) -> bool {
        let trigger_mode = match self.trigger_mode_type {
            1 => TriggerMode::RepeatWhileHeld {
                interval_ms: self.repeat_interval_ms,
            },
            2 => TriggerMode::OnRelease,
            3 => TriggerMode::DoubleActivation {
                window_ms: self.double_window_ms,
            },
            4 => TriggerMode::ContinuousMotion { sensitivity: 1.0 },
            _ => TriggerMode::OnTrigger,
        };

        let action = self.build_current_action();

        let clean_name = if self.rule_name.trim().is_empty() {
            self.selected_action_name.clone()
        } else {
            self.rule_name.trim().to_string()
        };

        if let Some(edit_id) = &self.editing_rule_id {
            if let Some(rule) = config.action_rules.iter_mut().find(|r| r.id == *edit_id) {
                rule.name = clean_name;
                rule.action = action;
                rule.hand = self.selected_hand;
                rule.palm_orientation = self.selected_palm_orientation;
                rule.gesture_name = self.selected_gesture_name.clone();
                rule.is_dynamic = self.is_dynamic_gesture;
                rule.trigger_mode = trigger_mode;
                rule.hold_duration_ms = self.hold_duration_ms;
                rule.cooldown_ms = self.cooldown_ms;
                rule.min_confidence = self.min_confidence;
                rule.sound_feedback = self.sound_feedback;
                rule.visual_feedback = self.visual_feedback;
                rule.profile_id = self.selected_profile_id.clone();
                rule.app_condition = self.app_condition.clone();
                rule.priority = self.priority;
                return true;
            }
        }

        let mut new_rule = GestureActionRule::new(
            clean_name,
            self.selected_gesture_name.clone(),
            self.selected_hand,
            action,
            trigger_mode,
        );
        new_rule.palm_orientation = self.selected_palm_orientation;
        new_rule.is_dynamic = self.is_dynamic_gesture;
        new_rule.hold_duration_ms = self.hold_duration_ms;
        new_rule.cooldown_ms = self.cooldown_ms;
        new_rule.min_confidence = self.min_confidence;
        new_rule.sound_feedback = self.sound_feedback;
        new_rule.visual_feedback = self.visual_feedback;
        new_rule.profile_id = self.selected_profile_id.clone();
        new_rule.app_condition = self.app_condition.clone();
        new_rule.priority = self.priority;

        config.action_rules.push(new_rule);
        true
    }
}
