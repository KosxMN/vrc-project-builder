use crate::core::*;
use eframe::egui;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};

// ─── Theme colors (matching the Python app exactly) ────────────────────────────
const ACCENT: egui::Color32 = egui::Color32::from_rgb(78, 181, 79);     // #4eb54f

/// Theme-aware color palette.
#[derive(Clone, Copy)]
struct Palette {
    win: egui::Color32,
    card: egui::Color32,
    card2: egui::Color32,
    border: egui::Color32,
    text: egui::Color32,
    muted: egui::Color32,
    log: egui::Color32,
}

impl Palette {
    fn dark() -> Self {
        Self {
            win: egui::Color32::from_rgb(14, 15, 19),
            card: egui::Color32::from_rgb(22, 24, 29),
            card2: egui::Color32::from_rgb(29, 32, 39),
            border: egui::Color32::from_rgb(43, 46, 56),
            text: egui::Color32::from_rgb(237, 239, 243),
            muted: egui::Color32::from_rgb(143, 149, 163),
            log: egui::Color32::from_rgb(16, 18, 23),
        }
    }
    fn light() -> Self {
        Self {
            win: egui::Color32::from_rgb(238, 240, 244),
            card: egui::Color32::WHITE,
            card2: egui::Color32::from_rgb(244, 245, 248),
            border: egui::Color32::from_rgb(216, 219, 226),
            text: egui::Color32::from_rgb(24, 27, 33),
            muted: egui::Color32::from_rgb(104, 112, 126),
            log: egui::Color32::from_rgb(246, 247, 249),
        }
    }
}

/// Messages from background threads to the GUI.
enum GuiMsg {
    Log(String),
    Progress(f32, String),
    BuildDone(BuildResult),
    BuildError(String),
    OnlineLoaded(Vec<String>),
}

pub struct App {
    // State
    pub projects: Vec<ProjectEntry>,
    pub current_project: Option<usize>,
    pub dark_mode: bool,
    pub active_tab: Tab,
    pub unity_version: String,
    pub installed_unity_versions: Vec<String>,

    // Packages tab state
    pub package_search: String,
    pub all_package_ids: Vec<String>,
    pub selected_packages: HashMap<String, bool>,
    pub version_overrides: HashMap<String, String>,
    pub available_versions: HashMap<String, Vec<VersionInfo>>,

    // Unity packages tab state
    pub unitypackage_files: Vec<PathBuf>,

    // New project dialog state
    pub show_new_dialog: bool,
    pub new_project_name: String,

    // If true, launch Unity after build completes (set by "Open in Unity" button)
    pub open_unity_after_build: bool,

    // Confirmation dialogs
    pub confirm_delete_idx: Option<usize>,   // project index pending deletion
    pub confirm_overwrite_name: Option<String>, // project name pending overwrite

    // Log / build state
    pub log_lines: Vec<String>,
    pub building: bool,
    pub progress: f32,
    pub phase_label: String,

    // Communication
    msg_sender: Sender<GuiMsg>,
    msg_receiver: Receiver<GuiMsg>,

    // Cached display data (avoid re-fetching every frame)
    cached_display_names: HashMap<String, String>,
}

#[derive(PartialEq, Clone, Copy)]
pub enum Tab {
    Packages,
    UnityPackages,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        // Set window icon from embedded PNG
        let icon_bytes = include_bytes!("../../icon.png");
        if let Ok(img) = image::load_from_memory(icon_bytes) {
            let rgba = img.to_rgba8();
            let (w, h) = rgba.dimensions();
            let icon_data = egui::IconData {
                rgba: rgba.into_raw(),
                width: w,
                height: h,
            };
            cc.egui_ctx.send_viewport_cmd(egui::ViewportCommand::Icon(Some(
                std::sync::Arc::new(icon_data)
            )));
        }
        let (sender, receiver) = mpsc::channel();

        let projects = list_projects();
        let installed_unity_versions = list_installed_unity_versions();
        let unity_version = installed_unity_versions
            .first()
            .cloned()
            .unwrap_or_else(|| VRCHAT_UNITY_VERSION.to_string());

        // Load online package IDs in background
        let sender2 = sender.clone();
        std::thread::spawn(move || {
            let ids = list_all_online_package_ids();
            let _ = sender2.send(GuiMsg::OnlineLoaded(ids));
        });

        Self {
            projects,
            current_project: None,
            dark_mode: true,
            active_tab: Tab::Packages,
            unity_version,
            installed_unity_versions,
            package_search: String::new(),
            all_package_ids: Vec::new(),
            selected_packages: HashMap::new(),
            version_overrides: HashMap::new(),
            available_versions: HashMap::new(),
            unitypackage_files: Vec::new(),
            show_new_dialog: false,
            new_project_name: String::new(),
            open_unity_after_build: false,
            confirm_delete_idx: None,
            confirm_overwrite_name: None,
            log_lines: Vec::new(),
            building: false,
            progress: 0.0,
            phase_label: String::new(),
            msg_sender: sender,
            msg_receiver: receiver,
            cached_display_names: HashMap::new(),
        }
    }

    fn palette(&self) -> Palette {
        if self.dark_mode { Palette::dark() } else { Palette::light() }
    }

    fn display_name(&mut self, pkg_id: &str) -> String {
        if let Some(name) = self.cached_display_names.get(pkg_id) {
            return name.clone();
        }
        let name = package_display_name(pkg_id);
        self.cached_display_names.insert(pkg_id.to_string(), name.clone());
        name
    }

    fn current_project_entry(&self) -> Option<&ProjectEntry> {
        self.current_project.and_then(|i| self.projects.get(i))
    }

    /// Save the current in-memory package selections back to the project entry AND disk.
    fn save_current_project_state(&mut self) {
        if let Some(idx) = self.current_project {
            if let Some(proj) = self.projects.get_mut(idx) {
                proj.selected_package_ids = self.selected_packages
                    .iter()
                    .filter(|(_, v)| **v)
                    .map(|(k, _)| k.clone())
                    .collect();
                // Remove "Auto (best)" entries — they mean "no override"
                proj.version_overrides.retain(|_, v| v != "Auto (best)");
                proj.version_overrides = self.version_overrides
                    .iter()
                    .filter(|(_, v)| *v != "Auto (best)")
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
            }
        }
        // Persist to disk so selections survive app restart
        save_projects(&self.projects);
    }

    /// Load a project's saved state into the working memory.
    fn load_project_state(&mut self) {
        // Clone first to avoid borrow conflict (self.projects vs self.selected_packages)
        let (pkg_ids, overrides) = match self.current_project_entry() {
            Some(proj) => (proj.selected_package_ids.clone(), proj.version_overrides.clone()),
            None => (Vec::new(), HashMap::new()),
        };
        self.selected_packages.clear();
        for id in &pkg_ids {
            self.selected_packages.insert(id.clone(), true);
        }
        self.version_overrides = overrides;
    }

    /// Select a project by index: save old state, load new.
    fn select_project(&mut self, idx: usize) {
        if self.current_project == Some(idx) {
            return;
        }
        self.save_current_project_state();
        self.current_project = Some(idx);
        touch_project(&self.projects[idx].name.clone());
        self.load_project_state();
    }

    /// Create a new project entry (shared by direct create + overwrite confirm).
    fn do_create_project(&mut self, name: &str, _p: Palette) {
        let path = dirs::document_dir()
            .unwrap_or_default()
            .join("Prepared Avatars");
        std::fs::create_dir_all(&path).ok();
        // Remove any existing entry with same name from memory
        self.projects.retain(|pr| pr.name != name);
        let entry = create_project(name, &path.to_string_lossy());
        self.projects.push(entry);
        self.current_project = Some(self.projects.len() - 1);
        save_projects(&self.projects);
        // Fresh project: clear all selections
        self.selected_packages.clear();
        self.version_overrides.clear();
        self.unitypackage_files.clear();
        self.show_new_dialog = false;
    }

    /// Auto-sync: if the project folder already exists on disk, re-embed
    /// selected packages into it without a full rebuild.
    fn auto_sync_packages(&mut self) {
        let proj = match self.current_project_entry() {
            Some(p) => p,
            None => return,
        };
        let proj_dir = PathBuf::from(&proj.path).join(sanitize_name(&proj.name));
        if !proj_dir.is_dir() {
            return; // No built project yet — nothing to sync
        }

        let selected_ids: Vec<String> = self.selected_packages
            .iter()
            .filter(|(_, v)| **v)
            .map(|(k, _)| k.clone())
            .collect();
        let overrides = self.version_overrides.clone();
        let sender = self.msg_sender.clone();

        // Always include SDK core
        let mut all_ids = selected_ids;
        for sdk in SDK_CORE {
            if !all_ids.contains(&sdk.to_string()) {
                all_ids.push(sdk.to_string());
            }
        }

        std::thread::spawn(move || {
            let send_log = |msg: &str| { let _ = sender.send(GuiMsg::Log(msg.to_string())); };
            send_log(&format!("· Auto-syncing {} packages into project…", all_ids.len()));

            let (resolved, failed) = resolve_selection(&all_ids, &overrides);
            for id in &failed {
                send_log(&format!("  !! could not fetch {}", package_display_name(id)));
            }

            // Remove old package folders that are no longer selected
            let packages_dir = proj_dir.join("Packages");
            if let Ok(entries) = std::fs::read_dir(&packages_dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_dir() {
                        let dir_name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                        // Keep SDK core + selected packages; remove others
                        if !all_ids.contains(&dir_name) && !dir_name.starts_with("com.unity.") {
                            std::fs::remove_dir_all(&path).ok();
                            send_log(&format!("  - removed {}", dir_name));
                        }
                    }
                }
            }

            // Embed resolved packages
            let mut installed = Vec::new();
            for pkg in &resolved {
                let target = packages_dir.join(&pkg.id);
                if target.is_dir() { continue; } // already there
                match crate::core::install_vpm_package(pkg, &packages_dir) {
                    Ok(_) => installed.push(format!("{} {}", pkg.id, pkg.version)),
                    Err(e) => send_log(&format!("  !! failed to install {}: {}", pkg.id, e)),
                }
            }

            // Update vpm-manifest.json
            let mut deps_map = serde_json::Map::new();
            for pkg in &resolved {
                let mut ver_obj = serde_json::Map::new();
                ver_obj.insert("version".to_string(), serde_json::Value::String(pkg.version.clone()));
                deps_map.insert(pkg.id.clone(), serde_json::Value::Object(ver_obj));
            }
            let manifest = serde_json::json!({ "dependencies": deps_map });
            std::fs::write(
                packages_dir.join("vpm-manifest.json"),
                serde_json::to_string_pretty(&manifest).unwrap_or_default(),
            ).ok();

            send_log(&format!("✓ Auto-sync done: {} packages installed/updated", installed.len()));
        });
    }

    /// Verify all selected packages exist in the project's Packages/ folder.
    /// Any missing ones are resolved + extracted synchronously (fast, cached zips).
    fn verify_and_sync_packages(&mut self, proj_dir: &Path) {
        let packages_dir = proj_dir.join("Packages");
        if !packages_dir.is_dir() { return; }

        // Collect what's already on disk
        let mut existing: std::collections::HashSet<String> = std::collections::HashSet::new();
        if let Ok(entries) = std::fs::read_dir(&packages_dir) {
            for entry in entries.flatten() {
                if entry.path().is_dir() {
                    if let Some(name) = entry.path().file_name() {
                        existing.insert(name.to_string_lossy().into_owned());
                    }
                }
            }
        }

        // What should be there: selected + SDK core
        let mut needed: Vec<String> = self.selected_packages.iter()
            .filter(|(_, v)| **v)
            .map(|(k, _)| k.clone())
            .collect();
        for sdk in SDK_CORE {
            if !needed.contains(&sdk.to_string()) {
                needed.push(sdk.to_string());
            }
        }

        // Find missing packages
        let missing: Vec<String> = needed.iter()
            .filter(|id| !existing.contains(*id))
            .cloned()
            .collect();

        if missing.is_empty() {
            return; // Everything is already synced — nothing to do
        }

        self.log_lines.push(format!("· Verifying packages: {} missing, syncing…", missing.len()));

        // Resolve and extract missing packages synchronously (cached = fast)
        let overrides = self.version_overrides.clone();
        let (resolved, failed) = resolve_selection(&missing, &overrides);
        for id in &failed {
            self.log_lines.push(format!("  !! could not fetch {}", package_display_name(id)));
        }

        let mut added = 0;
        for pkg in &resolved {
            match crate::core::install_vpm_package(pkg, &packages_dir) {
                Ok(_) => {
                    added += 1;
                    self.log_lines.push(format!("  + installed {} {}", pkg.id, pkg.version));
                }
                Err(e) => {
                    self.log_lines.push(format!("  !! failed {}: {}", pkg.id, e));
                }
            }
        }

        // Update vpm-manifest.json to reflect current state
        let mut deps_map = serde_json::Map::new();
        for id in &needed {
            if existing.contains(id) || resolved.iter().any(|p| &p.id == id) {
                let ver = resolved.iter()
                    .find(|p| &p.id == id)
                    .map(|p| p.version.clone())
                    .unwrap_or_default();
                let mut obj = serde_json::Map::new();
                obj.insert("version".to_string(), serde_json::Value::String(ver));
                deps_map.insert(id.clone(), serde_json::Value::Object(obj));
            }
        }
        let manifest = serde_json::json!({ "dependencies": deps_map });
        std::fs::write(
            packages_dir.join("vpm-manifest.json"),
            serde_json::to_string_pretty(&manifest).unwrap_or_default(),
        ).ok();

        if added > 0 {
            self.log_lines.push(format!("✓ Sync complete: {} package(s) added.", added));
        }
    }

    fn project_output_dir(&self) -> PathBuf {
        if let Some(proj) = self.current_project_entry() {
            PathBuf::from(&proj.path).join(sanitize_name(&proj.name))
        } else {
            dirs::document_dir()
                .unwrap_or_default()
                .join("Prepared Avatars")
                .join("Untitled")
        }
    }

    fn start_build(&mut self) {
        if self.building {
            return;
        }

        let proj = match self.current_project_entry() {
            Some(p) => p,
            None => {
                self.log_lines.push("! Select a project first.".into());
                return;
            }
        };

        // .unitypackage files are optional — building without them creates
        // a base empty project with just the SDK packages (like Unity Hub's New Project).

        let output_base = PathBuf::from(&proj.path);
        let project_name = proj.name.clone();
        let up_files = self.unitypackage_files.clone();
        let selected_ids: Vec<String> = self.selected_packages
            .iter()
            .filter(|(_, v)| **v)
            .map(|(k, _)| k.clone())
            .collect();
        let overrides = self.version_overrides.clone();
        let unity_ver = self.unity_version.clone();

        // Add SDK core packages to selection
        let mut all_ids = selected_ids;
        for sdk in SDK_CORE {
            if !all_ids.contains(&sdk.to_string()) {
                all_ids.push(sdk.to_string());
            }
        }

        let sender = self.msg_sender.clone();
        self.building = true;
        self.progress = 0.0;
        self.phase_label = "Starting…".into();
        self.log_lines.clear();

        std::thread::spawn(move || {
            let send_log = |msg: &str| { let _ = sender.send(GuiMsg::Log(msg.to_string())); };
            let send_prog = |frac: f32, label: &str| {
                let _ = sender.send(GuiMsg::Progress(frac, label.to_string()));
            };

            send_prog(0.0, "Resolving packages");
            send_log(&format!("Resolving {} packages…", all_ids.len()));

            let (resolved, failed) = resolve_selection(&all_ids, &overrides);
            for id in &failed {
                send_log(&format!("  !! could not fetch {}", package_display_name(id)));
            }

            send_prog(0.45, "Assembling project");
            send_log("Building project…");

            let template_dir = get_template_dir();
            match build_project(
                &output_base,
                &project_name,
                &up_files,
                &resolved,
                &template_dir,
                true,
                Some(&unity_ver),
            ) {
                Ok(result) => {
                    send_prog(1.0, "Done");
                    let _ = sender.send(GuiMsg::BuildDone(result));
                }
                Err(e) => {
                    let _ = sender.send(GuiMsg::BuildError(e));
                }
            }
        });
    }

    fn poll_messages(&mut self) {
        while let Ok(msg) = self.msg_receiver.try_recv() {
            match msg {
                GuiMsg::Log(line) => self.log_lines.push(line),
                GuiMsg::Progress(frac, label) => {
                    self.progress = frac;
                    self.phase_label = label;
                }
                GuiMsg::BuildDone(result) => {
                    self.building = false;
                    self.progress = 1.0;
                    self.log_lines.push(format!(
                        "✓ Build complete: {} ({} assets, {} packages)",
                        result.project_dir.display(),
                        result.assets_written,
                        result.packages_installed.len()
                    ));
                    for w in &result.warnings {
                        self.log_lines.push(format!("  ⚠ {}", w));
                    }
                    self.unitypackage_files.clear();

                    // If "Open in Unity" triggered this build, launch Unity now
                    if self.open_unity_after_build {
                        self.open_unity_after_build = false;
                        let dir = result.project_dir.clone();
                        let hub_paths = [
                            std::env::var("ProgramFiles").unwrap_or_default() + r"\Unity Hub\Unity Hub.exe",
                            std::env::var("LOCALAPPDATA").unwrap_or_default() + r"\Programs\Unity Hub\Unity Hub.exe",
                        ];
                        let hub = hub_paths.iter().map(std::path::Path::new)
                            .find(|p| p.is_file());
                        if let Some(hub_exe) = hub {
                            std::process::Command::new(hub_exe)
                                .arg("-r").arg(&self.unity_version)
                                .arg("--projectPath").arg(&dir)
                                .spawn().ok();
                            self.log_lines.push(format!("· Launching via Unity Hub ({}): {}", self.unity_version, dir.display()));
                        } else if let Some(editor) = find_unity_editor(Some(&self.unity_version)) {
                            std::process::Command::new(editor)
                                .arg("-projectPath").arg(&dir)
                                .spawn().ok();
                            self.log_lines.push(format!("· Launching Unity directly: {}", dir.display()));
                        } else {
                            self.log_lines.push(format!("! Unity {} not found on this machine.", self.unity_version));
                        }
                    }
                }
                GuiMsg::BuildError(e) => {
                    self.building = false;
                    self.log_lines.push(format!("✗ Build failed: {}", e));
                }
                GuiMsg::OnlineLoaded(ids) => {
                    self.all_package_ids = ids;
                }
            }
        }
    }

    // ─── Styled widget helpers ──────────────────────────────────────────────

    fn accent_button(ui: &mut egui::Ui, text: &str) -> bool {
        let btn = egui::Button::new(
            egui::RichText::new(text).color(egui::Color32::from_rgb(11, 18, 11)).strong()
        )
        .fill(ACCENT)
        .stroke(egui::Stroke::NONE)
        .corner_radius(8.0)
        .min_size(egui::vec2(0.0, 30.0));
        ui.add(btn).clicked()
    }

    fn card_button(ui: &mut egui::Ui, text: &str, p: Palette) -> bool {
        let btn = egui::Button::new(
            egui::RichText::new(text).color(p.text)
        )
        .fill(p.card2)
        .stroke(egui::Stroke::new(1.0, p.border))
        .corner_radius(8.0)
        .min_size(egui::vec2(0.0, 30.0));
        ui.add(btn).clicked()
    }

    // ─── Panels ─────────────────────────────────────────────────────────────

    fn render_sidebar(&mut self, ui: &mut egui::Ui) {
        let p = self.palette();
        let frame = egui::Frame::default()
            .fill(p.card)
            .stroke(egui::Stroke::new(1.0, p.border))
            .corner_radius(12.0)
            .inner_margin(12.0);
        frame.show(ui, |ui| {
            ui.vertical(|ui| {
                ui.label(egui::RichText::new("Projects").size(15.0).strong().color(p.text));
                ui.add_space(8.0);

                // + New / + Add… buttons side by side
                ui.horizontal(|ui| {
                    if Self::accent_button(ui, "+ New") {
                        self.show_new_dialog = true;
                        self.new_project_name.clear();
                    }
                    ui.add_space(6.0);
                    if Self::card_button(ui, "+ Add…", p) {
                        // Open folder picker to add an existing project
                        if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                            let name = folder.file_name()
                                .map(|f| f.to_string_lossy().into_owned())
                                .unwrap_or_else(|| "Project".to_string());
                            let parent = folder.parent()
                                .map(|p| p.to_string_lossy().into_owned())
                                .unwrap_or_default();
                            // Avoid duplicates
                            if !self.projects.iter().any(|pr| pr.name == name) {
                                let entry = create_project(&name, &parent);
                                self.projects.push(entry);
                                self.current_project = Some(self.projects.len() - 1);
                                save_projects(&self.projects);
                                // Load the added project's saved state (or start fresh)
                                self.load_project_state();
                            }
                        }
                    }
                });

                // New project name dialog (inline)
                if self.show_new_dialog {
                    ui.add_space(6.0);
                    let frame = egui::Frame::default()
                        .fill(p.card2)
                        .stroke(egui::Stroke::new(1.0, p.border))
                        .corner_radius(8.0)
                        .inner_margin(egui::Margin::same(10));
                    frame.show(ui, |ui| {
                        ui.label(egui::RichText::new("Project name:").color(p.text).strong());
                        ui.add_space(4.0);
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut self.new_project_name)
                                .hint_text("Enter a name…")
                        );
                        // Focus the input when dialog opens
                        if resp.gained_focus() || (self.new_project_name.is_empty() && resp.hovered()) {
                            resp.request_focus();
                        }
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            let can_create = !self.new_project_name.trim().is_empty();
                            if can_create && Self::accent_button(ui, "Create") {
                                let name = self.new_project_name.trim().to_string();
                                // Check for duplicate name
                                let exists = self.projects.iter().any(|pr| pr.name == name);
                                if exists {
                                    self.confirm_overwrite_name = Some(name);
                                } else {
                                    self.do_create_project(&name, p);
                                }
                            }
                            if Self::card_button(ui, "Cancel", p) {
                                self.show_new_dialog = false;
                            }
                        });

                        // Overwrite confirmation for duplicate names
                        if let Some(ref ow_name) = self.confirm_overwrite_name.clone() {
                            ui.add_space(4.0);
                            ui.label(egui::RichText::new(format!("'{}' already exists. Overwrite?", ow_name))
                                .color(p.text));
                            ui.horizontal(|ui| {
                                let danger_btn = egui::Button::new(
                                    egui::RichText::new("Overwrite").strong().color(egui::Color32::WHITE)
                                ).fill(egui::Color32::from_rgb(198, 47, 47))
                                 .stroke(egui::Stroke::NONE).corner_radius(6.0);
                                if ui.add(danger_btn).clicked() {
                                    let name = ow_name.clone();
                                    // Delete old folder on disk
                                    if let Some(old) = self.projects.iter().find(|pr| pr.name == name) {
                                        let old_dir = PathBuf::from(&old.path).join(sanitize_name(&name));
                                        std::fs::remove_dir_all(&old_dir).ok();
                                    }
                                    self.do_create_project(&name, p);
                                    self.confirm_overwrite_name = None;
                                }
                                if Self::card_button(ui, "Cancel", p) {
                                    self.confirm_overwrite_name = None;
                                }
                            });
                        }
                    });
                }

                ui.add_space(8.0);
                ui.separator();
                ui.add_space(4.0);

                // Project list (scrollable)
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let mut to_delete: Option<usize> = None;
                    let mut to_select: Option<usize> = None;
                    // Sort by most recently used (newest on top), keep original indices
                    let mut confirmed_delete: Option<usize> = None;
                    let mut indexed: Vec<(usize, &ProjectEntry)> = self.projects.iter().enumerate().collect();
                    indexed.sort_by(|a, b| b.1.last_opened.cmp(&a.1.last_opened));

                    for (orig_idx, proj) in &indexed {
                        let i = *orig_idx;
                        let selected = self.current_project == Some(i);

                        // Skip projects with empty/whitespace-only names
                        if proj.name.trim().is_empty() {
                            continue;
                        }

                        // Render the row and capture the label's exact rect for highlighting
                        let mut label_rect = egui::Rect::ZERO;
                        ui.horizontal(|ui| {
                            let name_color = if selected { ACCENT } else { p.text };
                            let date_str = format_date(&proj.last_opened);
                            let display_name: String = proj.name.chars().take(20).collect();
                            let display_date: String = date_str.chars().take(18).collect();

                            // Clickable label for selection (hitbox = text bounds)
                            let label = egui::Label::new(
                                egui::RichText::new(format!("{}\n{}", display_name, display_date))
                                    .color(name_color)
                                    .strong()
                            ).sense(egui::Sense::click());
                            let label_resp = ui.add(label);
                            if selected {
                                label_rect = label_resp.rect;
                            }
                            if label_resp.clicked() {
                                to_select = Some(i);
                            }

                            // Red X delete button on the right
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let del_btn = egui::Button::new(
                                    egui::RichText::new("X").size(13.0).strong()
                                        .color(egui::Color32::from_rgb(229, 83, 75))
                                ).fill(egui::Color32::TRANSPARENT).stroke(egui::Stroke::NONE);
                                if ui.add(del_btn).clicked() {
                                    to_delete = Some(i);
                                }
                            });
                        });

                        // Selection indicator: green text only (no background rect — matches Python app)
                        let _ = label_rect; // suppress unused warning
                        ui.add_space(4.0);

                        // Inline delete confirmation dropdown right below this row
                        if self.confirm_delete_idx == Some(i) {
                            let proj_name = proj.name.clone();
                            let proj_path = proj.path.clone();
                            let frame = egui::Frame::default()
                                .fill(p.card2)
                                .stroke(egui::Stroke::new(1.0, p.border))
                                .corner_radius(8.0)
                                .inner_margin(egui::Margin::same(8));
                            frame.show(ui, |ui| {
                                ui.label(egui::RichText::new(format!("Delete '{}'?", proj_name)).color(p.text).strong());
                                ui.label(egui::RichText::new("Removes project + folder on disk.")
                                    .size(10.0).color(p.muted));
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    let danger_btn = egui::Button::new(
                                        egui::RichText::new("Yes, delete").strong().color(egui::Color32::WHITE)
                                    ).fill(egui::Color32::from_rgb(198, 47, 47))
                                     .stroke(egui::Stroke::NONE).corner_radius(6.0);
                                    if ui.add(danger_btn).clicked() {
                                        // Delete folder on disk
                                        let proj_dir = PathBuf::from(&proj_path)
                                            .join(sanitize_name(&proj_name));
                                        std::fs::remove_dir_all(&proj_dir).ok();
                                        delete_project(&proj_name);
                                        // Mark for removal after loop (avoids borrow conflict)
                                        confirmed_delete = Some(i);
                                    }
                                    if Self::card_button(ui, "Cancel", p) {
                                        self.confirm_delete_idx = None;
                                    }
                                });
                            });
                        }
                    }

                    if let Some(idx) = to_select {
                        self.select_project(idx);
                    }

                    if let Some(idx) = to_delete {
                        // Show confirmation dropdown inline below that row
                        self.confirm_delete_idx = Some(idx);
                    }

                    // Apply confirmed deletion after loop (avoids borrow conflict)
                    if let Some(del_idx) = confirmed_delete {
                        self.projects.remove(del_idx);
                        save_projects(&self.projects);
                        if self.current_project == Some(del_idx) {
                            self.current_project = None;
                            self.selected_packages.clear();
                            self.version_overrides.clear();
                        } else if let Some(cp) = self.current_project.as_mut() {
                            if *cp > del_idx { *cp -= 1; }
                        }
                        self.confirm_delete_idx = None;
                    }


                });
            });
        });
    }

    fn render_top_bar(&mut self, ui: &mut egui::Ui) {
        let p = self.palette();
        let frame = egui::Frame::default()
            .fill(p.card)
            .stroke(egui::Stroke::new(1.0, p.border))
            .corner_radius(12.0)
            .inner_margin(8.0);
        frame.show(ui, |ui| {
            ui.horizontal(|ui| {
                // Unity version dropdown
                egui::ComboBox::from_id_salt("unity_version")
                    .selected_text(&self.unity_version)
                    .show_ui(ui, |ui| {
                        for v in &self.installed_unity_versions.clone() {
                            ui.selectable_value(&mut self.unity_version, v.clone(), v);
                        }
                    });

                if Self::card_button(ui, "Unity folders", p) {
                    // Open folder picker to register a Unity install root
                    if let Some(folder) = rfd::FileDialog::new()
                        .pick_folder()
                    {
                        let path_str = folder.to_string_lossy().to_string();
                        if add_unity_root(&path_str) {
                            self.installed_unity_versions = list_installed_unity_versions();
                            self.log_lines.push(format!("· Registered Unity folder: {}", path_str));
                        } else {
                            self.log_lines.push(format!("! Could not register {}: no valid Unity versions found inside.", path_str));
                        }
                    }
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // "Build project" removed — "Open in Unity" already builds + opens.

                    let theme_label = if self.dark_mode { "☀ Light" } else { "🌙 Dark" };
                    if Self::card_button(ui, theme_label, p) {
                        self.dark_mode = !self.dark_mode;
                        // Theme change takes effect on next frame via update()
                    }

                    if Self::accent_button(ui, "Open in Unity") && self.current_project.is_some() {
                        // Trigger a full build, then open Unity when done
                        self.open_unity_after_build = true;
                        self.start_build();
                    }

                    if Self::card_button(ui, "Open folder", p) && self.current_project.is_some() {
                        let dir = self.project_output_dir();
                        if !dir.exists() {
                            std::fs::create_dir_all(&dir).ok();
                        }
                        open::that(&dir).ok();
                    }
                });
            });
        });
    }

    fn render_tabs(&mut self, ui: &mut egui::Ui) {
        let p = self.palette();
        ui.horizontal(|ui| {
            let tab_w = (ui.available_width() - 8.0) / 2.0;

            // Packages tab
            let (label, is_active) = ("Packages", self.active_tab == Tab::Packages);
            let btn = egui::Button::new(
                egui::RichText::new(label).strong().color(if is_active {
                    egui::Color32::from_rgb(11, 18, 11)
                } else {
                    p.text
                })
            )
            .fill(if is_active { ACCENT } else { p.card2 })
            .stroke(egui::Stroke::new(1.0, if is_active { ACCENT } else { p.border }))
            .corner_radius(8.0)
            .min_size(egui::vec2(tab_w, 34.0));
            if ui.add(btn).clicked() {
                self.active_tab = Tab::Packages;
            }

            ui.add_space(8.0);

            // Unity Packages tab
            let (label, is_active) = ("Unity Packages", self.active_tab == Tab::UnityPackages);
            let btn = egui::Button::new(
                egui::RichText::new(label).strong().color(if is_active {
                    egui::Color32::from_rgb(11, 18, 11)
                } else {
                    p.text
                })
            )
            .fill(if is_active { ACCENT } else { p.card2 })
            .stroke(egui::Stroke::new(1.0, if is_active { ACCENT } else { p.border }))
            .corner_radius(8.0)
            .min_size(egui::vec2(tab_w, 34.0));
            if ui.add(btn).clicked() {
                self.active_tab = Tab::UnityPackages;
            }
        });
    }

    fn render_packages_tab(&mut self, ui: &mut egui::Ui) {
        let p = self.palette();
        let frame = egui::Frame::default()
            .fill(p.card)
            .stroke(egui::Stroke::new(1.0, p.border))
            .corner_radius(12.0)
            .inner_margin(12.0);
        frame.show(ui, |ui| {
            ui.vertical(|ui| {
                // Search + buttons row
                ui.horizontal(|ui| {
                    let search_w = (ui.available_width() - 200.0).max(100.0);
                    ui.add_sized(
                        [search_w, 30.0],
                        egui::TextEdit::singleline(&mut self.package_search)
                            .hint_text("Search packages…"),
                    );

                    ui.add_space(8.0);
                    if Self::card_button(ui, "Registries", p) {}
                    ui.add_space(6.0);
                    if Self::card_button(ui, "Refresh", p) {
                        clear_index_cache();
                        let sender = self.msg_sender.clone();
                        std::thread::spawn(move || {
                            let ids = list_all_online_package_ids();
                            let _ = sender.send(GuiMsg::OnlineLoaded(ids));
                        });
                    }
                });

                ui.add_space(8.0);

                // Package list
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let search_lower = self.package_search.to_lowercase();
                    let mut shown: Vec<String> = SDK_CORE.iter().map(|s| s.to_string()).collect();
                    for id in &self.all_package_ids.clone() {
                        if !search_lower.is_empty() && !id.to_lowercase().contains(&search_lower) {
                            continue;
                        }
                        if !shown.contains(id) {
                            shown.push(id.clone());
                        }
                    }

                    // Sort: selected packages first, then the rest.
                    // SDK core always counts as selected (they're locked on).
                    let sel = &self.selected_packages;
                    shown.sort_by(|a, b| {
                        let a_sel = SDK_CORE.contains(&a.as_str()) || *sel.get(a).unwrap_or(&false);
                        let b_sel = SDK_CORE.contains(&b.as_str()) || *sel.get(b).unwrap_or(&false);
                        b_sel.cmp(&a_sel) // true (selected) sorts before false
                    });

                    for pkg_id in &shown {
                        let display = self.display_name(pkg_id);
                        let is_selected = *self.selected_packages.get(pkg_id).unwrap_or(&false);

                        let frame = egui::Frame::default()
                            .fill(p.card2)
                            .corner_radius(8.0)
                            .inner_margin(egui::Margin::symmetric(10, 6));
                        frame.show(ui, |ui| {
                            ui.horizontal(|ui| {
                                // Toggle: SDK core packages are locked on (grayed out, can't remove)
                                let is_sdk_core = SDK_CORE.contains(&pkg_id.as_str());
                                if is_sdk_core {
                                    ui.label(egui::RichText::new("−").size(14.0).strong()
                                        .color(p.muted)); // grayed out, non-interactive
                                } else {
                                    let toggle_text = if is_selected { "−" } else { "+" };
                                    let btn = egui::Button::new(
                                        egui::RichText::new(toggle_text).size(14.0).strong()
                                            .color(if is_selected {
                                                egui::Color32::from_rgb(229, 83, 75)
                                            } else {
                                                ACCENT
                                            })
                                    )
                                    .fill(egui::Color32::TRANSPARENT)
                                    .stroke(egui::Stroke::NONE);
                                    if ui.add(btn).clicked() {
                                        self.selected_packages.insert(pkg_id.clone(), !is_selected);
                                        self.save_current_project_state();
                                        // Auto-sync: re-embed packages into existing project folder
                                        self.auto_sync_packages();
                                    }
                                }

                                // Package name
                                ui.label(egui::RichText::new(&display).color(p.text));

                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    // Source tag (simplified: check if it's an official package)
                                    let src = if pkg_id.starts_with("com.vrchat.") {
                                        "Official"
                                    } else {
                                        "Community"
                                    };
                                    ui.label(egui::RichText::new(src).size(10.0).color(p.muted));

                                    // Version dropdown (simplified)
                                    let current_ver = self.version_overrides.get(pkg_id).cloned()
                                        .unwrap_or_else(|| "Auto (best)".to_string());
                                    egui::ComboBox::from_id_salt(format!("ver_{}", pkg_id))
                                        .selected_text(&current_ver)
                                        .show_ui(ui, |ui| {
                                            let mut new_ver = current_ver.clone();
                                            if ui.selectable_label(new_ver == "Auto (best)", "Auto (best)").clicked() {
                                                new_ver = "Auto (best)".to_string();
                                            }
                                            if !self.available_versions.contains_key(pkg_id) {
                                                let versions = list_package_versions(pkg_id);
                                                self.available_versions.insert(pkg_id.clone(), versions);
                                            }
                                            if let Some(versions) = self.available_versions.get(pkg_id).cloned() {
                                                for v in versions.iter().take(15) {
                                                    if ui.selectable_label(new_ver == v.version, &v.version).clicked() {
                                                        new_ver = v.version.clone();
                                                    }
                                                }
                                            }
                                            // Only store non-Auto overrides; remove entry for "Auto (best)"
                                            if new_ver == "Auto (best)" {
                                                self.version_overrides.remove(pkg_id);
                                            } else {
                                                self.version_overrides.insert(pkg_id.clone(), new_ver);
                                            }
                                        });
                                });
                            });
                        });
                        ui.add_space(3.0);
                    }
                });
            });
        });
    }

    fn render_unity_packages_tab(&mut self, ui: &mut egui::Ui) {
        let p = self.palette();
        let frame = egui::Frame::default()
            .fill(p.card)
            .stroke(egui::Stroke::new(1.0, p.border))
            .corner_radius(12.0)
            .inner_margin(12.0);
        frame.show(ui, |ui| {
            ui.vertical(|ui| {
                // Buttons row
                ui.horizontal(|ui| {
                    if Self::accent_button(ui, "Add files…") {
                        if let Some(paths) = rfd::FileDialog::new()
                            .add_filter("Unity Package", &["unitypackage"])
                            .pick_files()
                        {
                            for p in paths {
                                if !self.unitypackage_files.contains(&p) {
                                    self.unitypackage_files.push(p);
                                }
                            }
                        }
                    }
                    ui.add_space(8.0);
                    if Self::card_button(ui, "Clear", p) {
                        self.unitypackage_files.clear();
                    }

                    let total_size: u64 = self.unitypackage_files.iter()
                        .filter_map(|p| std::fs::metadata(p).ok().map(|m| m.len()))
                        .sum();
                    ui.label(egui::RichText::new(format!(
                        "{} file(s) · {:.1} MB",
                        self.unitypackage_files.len(),
                        total_size as f64 / 1_048_576.0
                    )).color(p.muted));
                });

                ui.add_space(8.0);

                if self.unitypackage_files.is_empty() {
                    ui.label(egui::RichText::new(
                        "No .unitypackage files yet — add one above."
                    ).color(p.muted));
                } else {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        let mut to_remove: Option<usize> = None;
                        for (i, path) in self.unitypackage_files.iter().enumerate() {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(
                                    path.file_name().unwrap_or_default().to_string_lossy().as_ref()
                                ).color(p.text));
                                if let Ok(meta) = std::fs::metadata(path) {
                                    ui.label(egui::RichText::new(format!(
                                        "({:.1} MB)", meta.len() as f64 / 1_048_576.0
                                    )).color(p.muted));
                                }
                                if ui.small_button("✕").clicked() {
                                    to_remove = Some(i);
                                }
                            });
                        }
                        if let Some(idx) = to_remove {
                            self.unitypackage_files.remove(idx);
                        }
                    });
                }
            });
        });
    }

    fn render_log_panel(&mut self, ui: &mut egui::Ui) {
        let p = self.palette();
        let frame = egui::Frame::default()
            .fill(p.card)
            .stroke(egui::Stroke::new(1.0, p.border))
            .corner_radius(12.0)
            .inner_margin(10.0);
        frame.show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Log").strong().color(p.text));
                if self.building && !self.phase_label.is_empty() {
                    ui.spinner();
                    ui.label(egui::RichText::new(&self.phase_label).color(p.muted));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.building || self.progress > 0.0 {
                        ui.add(egui::ProgressBar::new(self.progress)
                            .desired_width(120.0)
                            .fill(ACCENT));
                    }
                });
            });

            ui.add_space(6.0);

            // Log text area
            let log_text = self.log_lines.join("\n");
            egui::ScrollArea::vertical()
                .stick_to_bottom(true)
                .max_height(120.0)
                .show(ui, |ui| {
                    ui.add(egui::Label::new(
                        egui::RichText::new(&log_text).monospace().size(11.0).color(p.muted)
                    ).wrap());
                });
        });
    }

    fn render_welcome(&mut self, ui: &mut egui::Ui) {
        let p = self.palette();
        let frame = egui::Frame::default()
            .fill(p.card)
            .stroke(egui::Stroke::new(1.0, p.border))
            .corner_radius(12.0)
            .inner_margin(32.0);
        frame.show(ui, |ui| {
            ui.vertical(|ui| {
                ui.add_space(40.0);
                ui.label(egui::RichText::new("Project Builder")
                    .size(28.0).strong().color(p.text));
                ui.add_space(8.0);
                ui.label(egui::RichText::new("VRChat avatar  →  upload-ready Unity project")
                    .color(p.muted));
                ui.add_space(16.0);
                ui.label(egui::RichText::new(
                    "Create a project in the sidebar to begin.\n\
                     Add .unitypackage files and pick packages,\n\
                     then build an upload-ready project."
                ).color(p.muted));
                ui.add_space(20.0);
                if Self::accent_button(ui, "+  New project") {
                    let name = format!("Avatar {}", self.projects.len() + 1);
                    let path = dirs::document_dir()
                        .unwrap_or_default()
                        .join("Prepared Avatars");
                    std::fs::create_dir_all(&path).ok();
                    let entry = create_project(&name, &path.to_string_lossy());
                    self.projects.push(entry);
                    self.current_project = Some(self.projects.len() - 1);
                }
            });
        });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Poll background thread messages
        self.poll_messages();

        // Set theme (dark or light)
        let p = self.palette();
        let mut visuals = if self.dark_mode {
            let mut v = egui::Visuals::dark();
            v.panel_fill = p.win;
            v.window_fill = p.win;
            v.faint_bg_color = p.card2;
            v.extreme_bg_color = p.log;
            v.override_text_color = Some(p.text);
            v.widgets.noninteractive.bg_fill = p.card;
            v.widgets.noninteractive.weak_bg_fill = p.card;
            v.widgets.inactive.bg_fill = p.card2;
            v.widgets.inactive.weak_bg_fill = p.card2;
            v.widgets.hovered.bg_fill = p.border;
            v.widgets.active.bg_fill = ACCENT;
            v.selection.bg_fill = ACCENT.linear_multiply(0.5);
            v
        } else {
            let mut v = egui::Visuals::light();
            v.panel_fill = egui::Color32::from_rgb(238, 240, 244);   // #eef0f4
            v.window_fill = egui::Color32::from_rgb(238, 240, 244);
            v.faint_bg_color = egui::Color32::from_rgb(244, 245, 248); // #f4f5f8
            v.extreme_bg_color = egui::Color32::from_rgb(246, 247, 249); // #f6f7f9
            v.override_text_color = Some(egui::Color32::from_rgb(24, 27, 33)); // #181b21
            v.widgets.noninteractive.bg_fill = egui::Color32::WHITE;
            v.widgets.noninteractive.weak_bg_fill = egui::Color32::WHITE;
            v.widgets.inactive.bg_fill = egui::Color32::from_rgb(244, 245, 248);
            v.widgets.inactive.weak_bg_fill = egui::Color32::from_rgb(244, 245, 248);
            v.widgets.hovered.bg_fill = egui::Color32::from_rgb(216, 219, 226); // #d8dbe2
            v.widgets.active.bg_fill = ACCENT;
            v.selection.bg_fill = ACCENT.linear_multiply(0.4);
            v
        };
        ctx.set_visuals(visuals);

        // Top panel
        egui::TopBottomPanel::top("top_bar").show(ctx, |ui| {
            ui.add_space(8.0);
            self.render_top_bar(ui);
            ui.add_space(4.0);
            self.render_tabs(ui);
            ui.add_space(8.0);
        });

        // Bottom panel (log)
        egui::TopBottomPanel::bottom("log_panel").show(ctx, |ui| {
            ui.add_space(4.0);
            self.render_log_panel(ui);
            ui.add_space(8.0);
        });

        // Left sidebar
        egui::SidePanel::left("sidebar")
            .default_width(260.0)
            .resizable(true)
            .show(ctx, |ui| {
                ui.add_space(8.0);
                self.render_sidebar(ui);
                ui.add_space(8.0);
            });

        // Central panel
        egui::CentralPanel::default().show(ctx, |ui| {
            match self.active_tab {
                Tab::Packages => self.render_packages_tab(ui),
                Tab::UnityPackages => self.render_unity_packages_tab(ui),
            }
        });
    }
}

// ─── Helpers ────────────────────────────────────────────────────────────────────

/// Format a unix timestamp or ISO string into "Dec 23, 11:27 AM" style.
fn format_date(raw: &str) -> String {
    use chrono::{DateTime, Local, TimeZone, Utc};

    // 1) Try ISO-8601 format (what both Python and Rust apps now store)
    if let Ok(dt) = DateTime::parse_from_rfc3339(raw) {
        return dt.with_timezone(&Local).format("%b %d, %I:%M %p").to_string();
    }
    // Try without timezone suffix (our new format: "2026-12-23T15:34:00")
    if let Ok(dt) = chrono::NaiveDateTime::parse_from_str(raw, "%Y-%m-%dT%H:%M:%S") {
        return dt.format("%b %d, %I:%M %p").to_string();
    }

    // 2) Try unix seconds (legacy Rust format)
    if let Ok(secs) = raw.parse::<i64>() {
        if let Some(dt) = Utc.timestamp_opt(secs, 0).single() {
            return dt.with_timezone(&Local).format("%b %d, %I:%M %p").to_string();
        }
    }

    // 3) Fallback: truncate whatever we got
    raw.chars().take(16).collect()
}

/// Locate the template directory (bundled next to the exe or in dev).
fn get_template_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        let candidate = exe.parent().unwrap_or(std::path::Path::new(".")).join("template");
        if candidate.is_dir() {
            return candidate;
        }
    }
    PathBuf::from("template")
}