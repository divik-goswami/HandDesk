//! Personal Website & Custom URL Library manager.

use crate::config::{AppConfig, SavedWebsite};
use egui::{Color32, CornerRadius, Frame, Margin, Stroke};

pub struct WebsiteLibraryUi {
    pub is_open: bool,
    pub search_query: String,
    pub selected_category: String,
    pub editing_website: Option<SavedWebsite>,
    pub is_creating_new: bool,

    // Form fields for new/edit
    pub form_name: String,
    pub form_url: String,
    pub form_icon: String,
    pub form_category: String,
    pub form_description: String,
    pub form_browser: String,
    pub form_new_window: bool,
    pub form_private_mode: bool,
    pub form_error: Option<String>,
}

impl WebsiteLibraryUi {
    pub fn new() -> Self {
        Self {
            is_open: false,
            search_query: String::new(),
            selected_category: "All".into(),
            editing_website: None,
            is_creating_new: false,
            form_name: String::new(),
            form_url: "https://".into(),
            form_icon: "🔗".into(),
            form_category: "General".into(),
            form_description: String::new(),
            form_browser: "Default".into(),
            form_new_window: false,
            form_private_mode: false,
            form_error: None,
        }
    }

    pub fn open_create_modal(&mut self) {
        self.is_creating_new = true;
        self.editing_website = None;
        self.form_name = String::new();
        self.form_url = "https://".into();
        self.form_icon = "🔗".into();
        self.form_category = "General".into();
        self.form_description = String::new();
        self.form_browser = "Default".into();
        self.form_new_window = false;
        self.form_private_mode = false;
        self.form_error = None;
    }

    pub fn open_edit_modal(&mut self, site: &SavedWebsite) {
        self.is_creating_new = false;
        self.editing_website = Some(site.clone());
        self.form_name = site.name.clone();
        self.form_url = site.url.clone();
        self.form_icon = site.icon.clone();
        self.form_category = site.category.clone();
        self.form_description = site.description.clone();
        self.form_browser = site.browser.clone();
        self.form_new_window = site.new_window;
        self.form_private_mode = site.private_mode;
        self.form_error = None;
    }

    pub fn render_modal(&mut self, ctx: &egui::Context, config: &mut AppConfig) -> bool {
        if !self.is_open {
            return false;
        }

        let mut changed = false;
        let mut is_open = self.is_open;

        egui::Window::new("🔗 Saved Website & URL Library")
            .collapsible(false)
            .resizable(true)
            .min_width(720.0)
            .min_height(500.0)
            .default_size([780.0, 560.0])
            .open(&mut is_open)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Personal Web Shortcuts").heading());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new("➕ Add New Website")
                                    .fill(Color32::from_rgb(40, 110, 220))
                                    .corner_radius(CornerRadius::same(6)),
                            )
                            .clicked()
                        {
                            self.open_create_modal();
                        }
                    });
                });

                ui.label(
                    egui::RichText::new("Manage personal web links and shortcuts assignable to gestures.")
                        .small()
                        .color(Color32::from_gray(160)),
                );
                ui.add_space(8.0);

                // Add / Edit Form Panel if active
                if self.is_creating_new || self.editing_website.is_some() {
                    Frame::NONE
                        .fill(Color32::from_rgb(28, 34, 46))
                        .stroke(Stroke::new(1.0f32, Color32::from_rgb(50, 80, 130)))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(12))
                        .show(ui, |ui| {
                            let title = if self.is_creating_new {
                                "➕ Add New Website Shortcut"
                            } else {
                                "✏ Edit Website Shortcut"
                            };
                            ui.label(egui::RichText::new(title).strong().color(Color32::WHITE));
                            ui.add_space(6.0);

                            ui.horizontal(|ui| {
                                ui.label("Icon:");
                                egui::ComboBox::from_id_salt("form_icon_picker")
                                    .selected_text(&self.form_icon)
                                    .show_ui(ui, |ui| {
                                        for ic in &["🔗", "▶", "🎵", "🤖", "📧", "💻", "🔍", "🎬", "🌐", "🛒", "💬", "📰", "📈", "🕹"] {
                                            if ui.selectable_label(self.form_icon == *ic, *ic).clicked() {
                                                self.form_icon = ic.to_string();
                                            }
                                        }
                                    });

                                ui.label("Name:");
                                ui.add(egui::TextEdit::singleline(&mut self.form_name).hint_text("e.g. YouTube, Spotify"));

                                ui.label("Category:");
                                egui::ComboBox::from_id_salt("form_cat_picker")
                                    .selected_text(&self.form_category)
                                    .show_ui(ui, |ui| {
                                        for cat in &["General", "Entertainment", "Productivity", "Development", "AI", "Social", "News", "Shopping"] {
                                            if ui.selectable_label(self.form_category == *cat, *cat).clicked() {
                                                self.form_category = cat.to_string();
                                            }
                                        }
                                    });
                            });

                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.label("Website URL:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.form_url)
                                        .desired_width(ui.available_width() - 120.0)
                                        .hint_text("https://example.com"),
                                );

                                if ui.button("🧪 Test Link").clicked() {
                                    actions::launch_url_in_browser(
                                        &self.form_url,
                                        &self.form_browser,
                                        self.form_new_window,
                                        self.form_private_mode,
                                    );
                                }
                            });

                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.label("Browser:");
                                egui::ComboBox::from_id_salt("form_browser_picker")
                                    .selected_text(&self.form_browser)
                                    .show_ui(ui, |ui| {
                                        for b in &["Default", "Chrome", "Edge", "Firefox", "Brave"] {
                                            if ui.selectable_label(self.form_browser == *b, *b).clicked() {
                                                self.form_browser = b.to_string();
                                            }
                                        }
                                    });

                                ui.checkbox(&mut self.form_new_window, "New Window");
                                ui.checkbox(&mut self.form_private_mode, "Private / Incognito");
                            });

                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.label("Description:");
                                ui.add(egui::TextEdit::singleline(&mut self.form_description).hint_text("Optional notes"));
                            });

                            if let Some(err) = &self.form_error {
                                ui.add_space(4.0);
                                ui.label(egui::RichText::new(format!("⚠ {}", err)).color(Color32::from_rgb(255, 100, 100)).small());
                            }

                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                if ui.add(egui::Button::new("💾 Save Website").fill(Color32::from_rgb(30, 140, 70))).clicked() {
                                    let clean_name = self.form_name.trim();
                                    let clean_url = self.form_url.trim();

                                    if clean_name.is_empty() {
                                        self.form_error = Some("Website name cannot be empty.".into());
                                    } else if clean_url.is_empty() || clean_url == "https://" {
                                        self.form_error = Some("Please enter a valid website URL.".into());
                                    } else {
                                        let normalized_url = if clean_url.starts_with("http://") || clean_url.starts_with("https://") {
                                            clean_url.to_string()
                                        } else {
                                            format!("https://{}", clean_url)
                                        };

                                        if let Some(editing) = &self.editing_website {
                                            if let Some(site) = config.saved_websites.iter_mut().find(|s| s.id == editing.id) {
                                                site.name = clean_name.to_string();
                                                site.display_name = clean_name.to_string();
                                                site.url = normalized_url;
                                                site.icon = self.form_icon.clone();
                                                site.category = self.form_category.clone();
                                                site.description = self.form_description.clone();
                                                site.browser = self.form_browser.clone();
                                                site.new_window = self.form_new_window;
                                                site.private_mode = self.form_private_mode;
                                                changed = true;
                                            }
                                        } else {
                                            let id = format!("site_{}", std::time::Instant::now().elapsed().as_nanos());
                                            config.saved_websites.push(SavedWebsite {
                                                id,
                                                name: clean_name.to_string(),
                                                display_name: clean_name.to_string(),
                                                url: normalized_url,
                                                icon: self.form_icon.clone(),
                                                description: self.form_description.clone(),
                                                category: self.form_category.clone(),
                                                browser: self.form_browser.clone(),
                                                new_window: self.form_new_window,
                                                private_mode: self.form_private_mode,
                                            });
                                            changed = true;
                                        }

                                        self.is_creating_new = false;
                                        self.editing_website = None;
                                        self.form_error = None;
                                    }
                                }

                                if ui.button("Cancel").clicked() {
                                    self.is_creating_new = false;
                                    self.editing_website = None;
                                    self.form_error = None;
                                }
                            });
                        });
                    ui.add_space(8.0);
                }

                // Filter & Search Bar
                ui.horizontal(|ui| {
                    ui.label("Search:");
                    ui.add(egui::TextEdit::singleline(&mut self.search_query).hint_text("Search websites..."));

                    ui.label("Category:");
                    let cats = ["All", "General", "Entertainment", "Productivity", "Development", "AI", "Social"];
                    for c in cats {
                        let is_sel = self.selected_category == c;
                        if ui.selectable_label(is_sel, c).clicked() {
                            self.selected_category = c.to_string();
                        }
                    }
                });

                ui.add_space(6.0);
                ui.separator();
                ui.add_space(4.0);

                // Website Cards Grid / List
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let mut to_delete: Option<String> = None;
                    let mut to_duplicate: Option<SavedWebsite> = None;
                    let mut to_edit: Option<SavedWebsite> = None;

                    let q = self.search_query.to_lowercase();

                    for site in &config.saved_websites {
                        if self.selected_category != "All" && site.category != self.selected_category {
                            continue;
                        }
                        if !q.is_empty()
                            && !site.name.to_lowercase().contains(&q)
                            && !site.url.to_lowercase().contains(&q)
                            && !site.description.to_lowercase().contains(&q)
                        {
                            continue;
                        }

                        Frame::NONE
                            .fill(Color32::from_rgb(22, 26, 34))
                            .stroke(Stroke::new(1.0f32, Color32::from_rgb(38, 44, 58)))
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(Margin::same(10))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new(&site.icon).size(18.0));
                                    ui.vertical(|ui| {
                                        ui.horizontal(|ui| {
                                            ui.label(egui::RichText::new(&site.name).strong().color(Color32::WHITE));
                                            ui.label(
                                                egui::RichText::new(format!("[{}]", site.category))
                                                    .small()
                                                    .color(Color32::from_rgb(120, 180, 240)),
                                            );
                                        });
                                        ui.label(
                                            egui::RichText::new(&site.url)
                                                .small()
                                                .color(Color32::from_gray(160)),
                                        );
                                        if !site.description.is_empty() {
                                            ui.label(
                                                egui::RichText::new(&site.description)
                                                    .small()
                                                    .italics()
                                                    .color(Color32::from_gray(130)),
                                            );
                                        }
                                    });

                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if ui.button("🗑").on_hover_text("Delete website").clicked() {
                                            to_delete = Some(site.id.clone());
                                        }
                                        if ui.button("📋").on_hover_text("Duplicate website").clicked() {
                                            to_duplicate = Some(site.clone());
                                        }
                                        if ui.button("✏ Edit").clicked() {
                                            to_edit = Some(site.clone());
                                        }
                                        if ui
                                            .add(
                                                egui::Button::new("🚀 Open")
                                                    .fill(Color32::from_rgb(35, 75, 125))
                                                    .corner_radius(CornerRadius::same(4)),
                                            )
                                            .on_hover_text("Test open website in browser")
                                            .clicked()
                                        {
                                            actions::launch_url_in_browser(
                                                &site.url,
                                                &site.browser,
                                                site.new_window,
                                                site.private_mode,
                                            );
                                        }
                                    });
                                });
                            });

                        ui.add_space(4.0);
                    }

                    if let Some(del_id) = to_delete {
                        config.saved_websites.retain(|s| s.id != del_id);
                        changed = true;
                    }
                    if let Some(dup) = to_duplicate {
                        let mut copy = dup;
                        copy.id = format!("site_{}", std::time::Instant::now().elapsed().as_nanos());
                        copy.name = format!("{} (Copy)", copy.name);
                        copy.display_name = copy.name.clone();
                        config.saved_websites.push(copy);
                        changed = true;
                    }
                    if let Some(ed) = to_edit {
                        self.open_edit_modal(&ed);
                    }
                });
            });

        self.is_open = is_open;
        changed
    }
}
