use crate::core::*;
use eframe::egui;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};

// ─── Theme colors (matching the Python app exactly) ────────────────────────────
const ACCENT_DARK: egui::Color32 = egui::Color32::from_rgb(78, 181, 79);   // #4eb54f (green)
const ACCENT_AERO: egui::Color32 = egui::Color32::from_rgb(78, 181, 79);   // #4eb54f (green)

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
    accent: egui::Color32,
    /// Green for active/selected states (like "LIVE" badges in Aero refs)
    active_green: egui::Color32,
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
            accent: ACCENT_DARK,
            active_green: egui::Color32::from_rgb(78, 181, 79), // green for selected in dark mode
        }
    }
    fn light() -> Self {
        Self {
            win: egui::Color32::from_rgb(238, 240, 244),       // #eef0f4
            card: egui::Color32::WHITE,
            card2: egui::Color32::from_rgb(244, 245, 248),     // #f4f5f8
            border: egui::Color32::from_rgb(216, 219, 226),    // #d8dbe2
            text: egui::Color32::from_rgb(24, 27, 33),         // #181b21
            muted: egui::Color32::from_rgb(104, 112, 126),     // #68707e
            log: egui::Color32::from_rgb(246, 247, 249),       // #f6f7f9
            accent: ACCENT_AERO,
            active_green: egui::Color32::from_rgb(78, 181, 79),
        }
    }
    /// Windows 7 / Frutiger Aero: vivid sky-blue gradient, glossy glass panels, big bubbles.
    fn win7() -> Self {
        Self {
            win: egui::Color32::from_rgb(135, 206, 235),       // vivid sky blue (#87ceeb)
            card: egui::Color32::from_rgb(240, 252, 255),      // frosted glass white-cyan
            card2: egui::Color32::from_rgb(210, 240, 250),     // light cyan panel tint
            border: egui::Color32::from_rgb(103, 232, 249),    // glowing aqua border (#67e8f9)
            text: egui::Color32::from_rgb(8, 47, 63),          // deep teal-navy
            muted: egui::Color32::from_rgb(56, 120, 148),      // ocean blue-gray
            log: egui::Color32::from_rgb(220, 245, 255),       // pale aqua log bg
            accent: egui::Color32::from_rgb(0, 168, 224),      // vibrant teal-cyan (#00a8e0)
            active_green: egui::Color32::from_rgb(34, 197, 94), // vivid green for selected/LIVE states
        }
    }
    /// Cyberpunk: neon pink/cyan on near-black, glowing edges.
    fn cyberpunk() -> Self {
        Self {
            win: egui::Color32::from_rgb(10, 10, 18),          // deep void black
            card: egui::Color32::from_rgb(18, 18, 30),         // dark panel
            card2: egui::Color32::from_rgb(25, 25, 42),        // slightly lighter
            border: egui::Color32::from_rgb(255, 0, 100),      // neon pink border
            text: egui::Color32::from_rgb(230, 240, 255),      // cool white
            muted: egui::Color32::from_rgb(100, 110, 140),     // dim blue-gray
            log: egui::Color32::from_rgb(8, 8, 16),            // near-black log
            accent: egui::Color32::from_rgb(0, 255, 200),      // neon cyan/teal
            active_green: egui::Color32::from_rgb(255, 0, 100),// hot pink for selected
        }
    }
    /// Synthwave: purple/pink gradient vibes, retro 80s.
    fn synthwave() -> Self {
        Self {
            win: egui::Color32::from_rgb(20, 8, 40),           // deep purple night
            card: egui::Color32::from_rgb(35, 15, 60),         // dark purple panel
            card2: egui::Color32::from_rgb(45, 20, 75),        // lighter purple
            border: egui::Color32::from_rgb(255, 100, 200),    // hot pink border
            text: egui::Color32::from_rgb(255, 220, 250),      // soft pink-white
            muted: egui::Color32::from_rgb(160, 120, 180),     // lavender gray
            log: egui::Color32::from_rgb(15, 5, 32),           // dark purple log
            accent: egui::Color32::from_rgb(255, 50, 150),     // vivid magenta
            active_green: egui::Color32::from_rgb(0, 230, 255),// electric cyan for selected
        }
    }
    /// Forest: earthy greens, warm browns, natural feel.
    fn forest() -> Self {
        Self {
            win: egui::Color32::from_rgb(28, 40, 28),          // deep forest green-black
            card: egui::Color32::from_rgb(38, 52, 38),         // mossy panel
            card2: egui::Color32::from_rgb(48, 64, 48),        // lighter moss
            border: egui::Color32::from_rgb(90, 130, 80),      // leaf green border
            text: egui::Color32::from_rgb(225, 235, 215),      // warm off-white
            muted: egui::Color32::from_rgb(140, 160, 130),     // sage gray
            log: egui::Color32::from_rgb(22, 32, 22),          // dark forest log
            accent: egui::Color32::from_rgb(72, 140, 56),      // muted forest green (readable)
            active_green: egui::Color32::from_rgb(130, 180, 60),// softer lime for selected
        }
    }
    /// Solarized: the classic low-contrast dev palette (Ethan Schoonover).
    fn solarized() -> Self {
        Self {
            win: egui::Color32::from_rgb(0, 43, 54),           // solarized base (#002b36)
            card: egui::Color32::from_rgb(7, 54, 66),          // solarized base02 (#073642)
            card2: egui::Color32::from_rgb(88, 110, 117),      // solarized base1 (#586e75)
            border: egui::Color32::from_rgb(101, 123, 131),    // solarized base01
            text: egui::Color32::from_rgb(147, 161, 161),      // solarized base0 (#93a1a1)
            muted: egui::Color32::from_rgb(131, 148, 150),     // solarized base0 (#839496)
            log: egui::Color32::from_rgb(0, 35, 44),           // slightly darker base
            accent: egui::Color32::from_rgb(38, 139, 210),     // solarized blue (#268bd2)
            active_green: egui::Color32::from_rgb(133, 153, 0),// solarized green (#859900)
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
    UpdateAvailable(String, String), // (latest_version, download_url)
}

/// User-customizable theme colors (replaces fixed Dark/Light presets).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CustomTheme {
    pub win: [u8; 3],
    pub card: [u8; 3],
    pub card2: [u8; 3],
    pub border: [u8; 3],
    pub text: [u8; 3],
    pub muted: [u8; 3],
    pub log: [u8; 3],
    pub accent: [u8; 3],
}

impl CustomTheme {
    fn default_dark() -> Self {
        Self {
            win: [14, 15, 19], card: [22, 24, 29], card2: [29, 32, 39],
            border: [43, 46, 56], text: [237, 239, 243], muted: [143, 149, 163],
            log: [16, 18, 23], accent: [78, 181, 79],
        }
    }
    fn to_palette(&self) -> Palette {
        Palette {
            win: egui::Color32::from_rgb(self.win[0], self.win[1], self.win[2]),
            card: egui::Color32::from_rgb(self.card[0], self.card[1], self.card[2]),
            card2: egui::Color32::from_rgb(self.card2[0], self.card2[1], self.card2[2]),
            border: egui::Color32::from_rgb(self.border[0], self.border[1], self.border[2]),
            text: egui::Color32::from_rgb(self.text[0], self.text[1], self.text[2]),
            muted: egui::Color32::from_rgb(self.muted[0], self.muted[1], self.muted[2]),
            log: egui::Color32::from_rgb(self.log[0], self.log[1], self.log[2]),
            accent: egui::Color32::from_rgb(self.accent[0], self.accent[1], self.accent[2]),
            active_green: egui::Color32::from_rgb(self.accent[0], self.accent[1], self.accent[2]),
        }
    }
}

pub struct App {
    // State
    pub projects: Vec<ProjectEntry>,
    pub current_project: Option<usize>,
    pub custom_theme: CustomTheme,
    pub show_theme_editor: bool,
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

    // Auto-update state
    pub update_version: Option<String>,      // latest version if newer than current
    pub update_url: Option<String>,          // download URL for the setup exe

    // Preset state
    pub preset_name_input: String,           // name for saving a new preset
    pub show_save_preset: bool,              // whether the save preset input is visible
    pub presets: Vec<crate::core::Preset>,   // cached list of saved presets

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

        // Check for updates in background (GitHub releases)
        let sender3 = sender.clone();
        std::thread::spawn(move || {
            check_for_update(&sender3);
        });

        Self {
            projects,
            current_project: None,
            custom_theme: {
                let path = crate::core::app_data_dir().join("theme.json");
                std::fs::read_to_string(&path)
                    .ok()
                    .and_then(|s| serde_json::from_str::<CustomTheme>(&s).ok())
                    .unwrap_or_else(CustomTheme::default_dark)
            },
            show_theme_editor: false,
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
            update_version: None,
            update_url: None,
            preset_name_input: String::new(),
            show_save_preset: false,
            presets: list_presets(),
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
        self.custom_theme.to_palette()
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
            .join("Avatars");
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
                .join("Avatars")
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
                            // Fallback: direct Unity.exe launch (works on most machines;
                            // may show "invalid license" if licensing is Hub-managed)
                            std::process::Command::new(editor)
                                .arg("-projectPath").arg(&dir)
                                .spawn().ok();
                            self.log_lines.push(format!("· Launching Unity directly ({}): {}", self.unity_version, dir.display()));
                        } else {
                            self.log_lines.push(format!("! Neither Unity Hub nor Unity {} found on this machine.", self.unity_version));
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
                GuiMsg::UpdateAvailable(version, url) => {
                    self.log_lines.push(format!("\u{00b7} Update available: v{} \u{2192} v{} (you are on v{})", crate::core::APP_VERSION, version, crate::core::APP_VERSION));
                    self.update_version = Some(version);
                    self.update_url = if url.is_empty() { None } else { Some(url) };
                }
            }
        }
    }

    // ─── Styled widget helpers ──────────────────────────────────────────────

    fn accent_button(ui: &mut egui::Ui, text: &str, p: Palette) -> bool {
        let btn = egui::Button::new(
            egui::RichText::new(text).color(egui::Color32::WHITE).strong()
        )
        .fill(p.accent)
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
                    if Self::accent_button(ui, "+ New", p) {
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
                            if can_create && Self::accent_button(ui, "Create", p) {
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
                            let name_color = if selected { p.active_green } else { p.text };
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

                if Self::card_button(ui, "🔍 Scan", p) {
                    // Re-scan for installed Unity versions
                    self.installed_unity_versions = list_installed_unity_versions();
                    let count = self.installed_unity_versions.len();
                    if count > 0 && !self.installed_unity_versions.contains(&self.unity_version) {
                        self.unity_version = self.installed_unity_versions[0].clone();
                    }
                    let roots = unity_search_roots();
                    let root_list: Vec<String> = roots.iter().map(|r| r.to_string_lossy().into_owned()).collect();
                    self.log_lines.push(format!("\u{00b7} Scan checked {} dir(s): {}", root_list.len(), root_list.join(", ")));
                    self.log_lines.push(format!("\u{00b7} Scan complete: found {} Unity version(s).", count));
                }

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
                    // Update button (only shows when a newer version is available)
                    if let Some(ver) = self.update_version.clone() {
                        let btn_text = format!("\u{21bb} Update \u{2192} v{}", ver);
                        if Self::accent_button(ui, &btn_text, p) {
                            if let Some(ref url) = self.update_url.clone() {
                                self.log_lines.push(format!("\u{00b7} Downloading update v{}...", ver));
                                let sender = self.msg_sender.clone();
                                let url = url.clone();
                                let ver_for_thread = ver.clone();
                                std::thread::spawn(move || {
                                    // Download the setup exe to temp
                                    let tmp_dir = std::env::temp_dir().join("UnityBuilderUpdate");
                                    std::fs::create_dir_all(&tmp_dir).ok();
                                    let dest = tmp_dir.join("VRCProjectBuilderSetup.exe");
                                    match ureq::get(&url)
                                        .set("User-Agent", "UnityBuilder/1.0")
                                        .call()
                                    {
                                        Ok(resp) => {
                                            let mut buf = Vec::new();
                                            if resp.into_reader().read_to_end(&mut buf).is_ok() {
                                                std::fs::write(&dest, &buf).ok();
                                                // Launch the installer
                            
                        std::process::Command::new(&dest)
                                                    .arg("/NORESTART")
                                                    .spawn().ok();
                                                let _ = sender.send(GuiMsg::Log(format!("\u{00b7} Starting installer v{}...", ver_for_thread)));
                                            }
                                        }
                                        Err(e) => {
                                            let _ = sender.send(GuiMsg::Log(format!("! Update download failed: {}", e)));
                                        }
                                    }
                                });
                            }
                        }
                    }

                    // Theme dropdown: Custom (top) + Dark/Light presets
                    egui::ComboBox::from_id_salt("theme_selector")
                        .selected_text("🎨 Theme")
                        .show_ui(ui, |ui| {
                            if ui.selectable_label(self.show_theme_editor, "Custom \u{270f}").clicked() {
                                self.show_theme_editor = true;
                            }
                            ui.separator();
                            if ui.button("Dark (preset)").clicked() {
                                self.custom_theme = CustomTheme::default_dark();
                            }
                            if ui.button("Light (preset)").clicked() {
                                self.custom_theme = CustomTheme {
                                    win: [238, 240, 244], card: [255, 255, 255],
                                    card2: [244, 245, 248], border: [216, 219, 226],
                                    text: [24, 27, 33], muted: [104, 112, 126],
                                    log: [246, 247, 249], accent: [78, 181, 79],
                                };
                            }
                        });

                    if Self::accent_button(ui, "Open in Unity", p) && self.current_project.is_some() {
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
                    egui::Color32::WHITE
                } else {
                    p.text
                })
            )
            .fill(if is_active { p.active_green } else { p.card2 })
            .stroke(egui::Stroke::new(1.0, if is_active { p.active_green } else { p.border }))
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
                    egui::Color32::WHITE
                } else {
                    p.text
                })
            )
            .fill(if is_active { p.active_green } else { p.card2 })
            .stroke(egui::Stroke::new(1.0, if is_active { p.active_green } else { p.border }))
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

                // ── Preset buttons (own full-width row below search) ──
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Presets:").strong().color(p.text));
                    if Self::accent_button(ui, "\u{1f4be} Save Current", p) {
                        self.show_save_preset = !self.show_save_preset;
                        self.preset_name_input.clear();
                    }

                    // Load preset dropdown (in the same row)
                    if !self.presets.is_empty() {
                        let preset_names: Vec<String> = self.presets.iter().map(|pr| pr.name.clone()).collect();
                        egui::ComboBox::from_id_salt("load_preset")
                            .selected_text("\u{1f4cb} Load")
                            .show_ui(ui, |ui| {
                                let mut to_apply: Option<String> = None;
                                let mut to_delete: Option<String> = None;
                                for name in &preset_names {
                                    ui.horizontal(|ui| {
                                        if ui.selectable_label(false, name).clicked() {
                                            to_apply = Some(name.clone());
                                        }
                                        let trash_btn = egui::Button::new(
                                            egui::RichText::new("\u{1f5d1}").color(egui::Color32::from_rgb(229, 83, 75))
                                        ).fill(egui::Color32::TRANSPARENT).stroke(egui::Stroke::NONE);
                                        if ui.add(trash_btn).clicked() {
                                            to_delete = Some(name.clone());
                                        }
                                    });
                                }
                                if let Some(name) = to_apply {
                                    let preset_ids: Option<Vec<String>> = self.presets.iter()
                                        .find(|pr| pr.name == name)
                                        .map(|pr| pr.package_ids.clone());
                                    if let Some(ids) = preset_ids {
                                        for id in &ids {
                                            self.selected_packages.insert(id.clone(), true);
                                        }
                                        let count = ids.len();
                                        self.save_current_project_state();
                                        self.auto_sync_packages();
                                        self.log_lines.push(format!("\u{00b7} Applied preset '{}' ({} packages)", name, count));
                                    }
                                }
                                if let Some(name) = to_delete {
                                    delete_preset(&name);
                                    self.presets = list_presets();
                                    self.log_lines.push(format!("\u{00b7} Deleted preset '{}'", name));
                                }
                            });
                    }
                }); // end Presets row

                // Save preset name input (shown when Save button is toggled)
                if self.show_save_preset {
                    ui.horizontal(|ui| {
                        ui.text_edit_singleline(&mut self.preset_name_input);
                        if !self.preset_name_input.trim().is_empty()
                            && Self::accent_button(ui, "Save Preset", p)
                        {
                            let name = self.preset_name_input.trim().to_string();
                            let ids: Vec<String> = self.selected_packages.iter()
                                .filter(|(_, v)| **v)
                                .map(|(k, _)| k.clone())
                                .collect();
                            save_preset(&name, &ids);
                            self.presets = list_presets();
                            self.show_save_preset = false;
                            self.preset_name_input.clear();
                            self.log_lines.push(format!("\u{00b7} Saved preset '{}' ({} packages)", name, ids.len()));
                        }
                        if Self::card_button(ui, "\u{2715}", p) {
                            self.show_save_preset = false;
                        }
                    });
                }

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
                                                p.accent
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
                    if Self::accent_button(ui, "Add files…", p) {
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
                            .fill(p.accent));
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
                if Self::accent_button(ui, "+  New project", p) {
                    let name = format!("Avatar {}", self.projects.len() + 1);
                    let path = dirs::document_dir()
                        .unwrap_or_default()
                        .join("Avatars");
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

        // Set theme visuals based on selected theme
        let p = self.palette();
        let is_dark_theme = (self.custom_theme.win[0] as u32 + self.custom_theme.win[1] as u32 + self.custom_theme.win[2] as u32) < 384;
        let mut visuals = if is_dark_theme {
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
            v.widgets.active.bg_fill = p.accent;
            v.selection.bg_fill = p.active_green.linear_multiply(0.5);
            v
        } else {
            let mut v = egui::Visuals::light();
            v.panel_fill = p.win;
            v.window_fill = p.win;
            v.faint_bg_color = p.card2;
            v.extreme_bg_color = p.log;
            v.override_text_color = Some(p.text);
            v.widgets.noninteractive.bg_fill = p.card;
            v.widgets.noninteractive.weak_bg_fill = p.card;
            v.widgets.inactive.bg_fill = p.card2;
            v.widgets.inactive.weak_bg_fill = p.card2;
            v.widgets.hovered.bg_fill = egui::Color32::from_rgb(216, 219, 226);
            v.widgets.active.bg_fill = p.accent;
            v.selection.bg_fill = p.active_green.linear_multiply(0.4);
            v
        };
        ctx.set_visuals(visuals);

        // ── Theme Color Editor Modal ──
        if self.show_theme_editor {
            let mut open = true;
            egui::Window::new("\u{1f3a8} Customize Theme")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label(egui::RichText::new("Pick your colors:").strong());
                    ui.add_space(8.0);

                    let fields: [(&str, &mut [u8; 3]); 8] = [
                        ("Background", &mut self.custom_theme.win),
                        ("Panel", &mut self.custom_theme.card),
                        ("Panel Alt", &mut self.custom_theme.card2),
                        ("Border", &mut self.custom_theme.border),
                        ("Text", &mut self.custom_theme.text),
                        ("Muted Text", &mut self.custom_theme.muted),
                        ("Log BG", &mut self.custom_theme.log),
                        ("Accent", &mut self.custom_theme.accent),
                    ];

                    egui::Grid::new("theme_grid").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                        for (label, color) in fields {
                            ui.label(label);
                            let mut c = egui::Color32::from_rgb(color[0], color[1], color[2]);
                            ui.color_edit_button_srgba(&mut c);
                            color[0] = c[0]; color[1] = c[1]; color[2] = c[2];
                            ui.end_row();
                        }
                    });

                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if ui.button("Save Theme").clicked() {
                            let dir = crate::core::app_data_dir();
                            let path = dir.join("theme.json");
                            if let Ok(json) = serde_json::to_string_pretty(&self.custom_theme) {
                                std::fs::write(path, json).ok();
                            }
                            self.log_lines.push("\u{00b7} Theme saved!".to_string());
                            self.show_theme_editor = false;
                        }
                        if ui.button("Reset to Dark").clicked() {
                            self.custom_theme = CustomTheme::default_dark();
                        }
                        if ui.button("Close").clicked() {
                            self.show_theme_editor = false;
                        }
                    });
                });
            if !open {
                self.show_theme_editor = false;
            }
        }

        // ── Frutiger Aero MAX: gradient sky→grass + big glossy bubbles ──
        if false { // disabled — testing without bubbles
            let screen_rect = ctx.screen_rect();
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Background, egui::Id::new("aero_bg")));

            // Gradient: sky blue at top → soft green at bottom (like the refs)
            let steps = 40;
            for i in 0..steps {
                let t = i as f32 / steps as f32;
                let y0 = screen_rect.min.y + t * screen_rect.height();
                let y1 = screen_rect.min.y + (t + 1.0 / steps as f32) * screen_rect.height() + 1.0;
                // Lerp from sky blue (#87ceeb) to soft green (#90ee90)
                let r = (135.0 + t * (144.0 - 135.0)) as u8;
                let g = (206.0 + t * (238.0 - 206.0)) as u8;
                let b = (235.0 + t * (144.0 - 235.0)) as u8;
                let rect = egui::Rect::from_min_max(
                    egui::pos2(screen_rect.min.x, y0),
                    egui::pos2(screen_rect.max.x, y1),
                );
                painter.rect_filled(rect, 0.0, egui::Color32::from_rgb(r, g, b));
            }

            // Big glossy bubbles — MORE and BIGGER
            let bubble_specs: [(f32, f32, f32); 20] = [
                (0.05, 0.10, 90.0), (0.95, 0.08, 70.0), (0.12, 0.65, 110.0),
                (0.88, 0.72, 85.0), (0.50, 0.03, 55.0), (0.03, 0.40, 65.0),
                (0.97, 0.45, 100.0), (0.25, 0.88, 75.0), (0.75, 0.92, 95.0),
                (0.18, 0.25, 50.0), (0.82, 0.30, 68.0), (0.42, 0.55, 58.0),
                (0.60, 0.15, 45.0), (0.35, 0.78, 72.0), (0.65, 0.82, 60.0),
                (0.08, 0.92, 48.0), (0.92, 0.88, 55.0), (0.55, 0.42, 42.0),
                (0.28, 0.48, 63.0), (0.72, 0.55, 78.0),
            ];
            for &(bx, by, radius) in &bubble_specs {
                let center = egui::pos2(
                    screen_rect.min.x + bx * screen_rect.width(),
                    screen_rect.min.y + by * screen_rect.height(),
                );
                // Outer glow ring
                painter.circle_filled(center, radius * 1.15,
                    egui::Color32::from_rgba_unmultiplied(200, 245, 255, 18));
                // Main bubble body (translucent white)
                painter.circle_filled(center, radius,
                    egui::Color32::from_rgba_unmultiplied(255, 255, 255, 45));
                // Inner cyan tint
                painter.circle_filled(center, radius * 0.7,
                    egui::Color32::from_rgba_unmultiplied(180, 240, 255, 30));
                // Glossy highlight (top-left reflection)
                let hl = egui::pos2(center.x - radius * 0.3, center.y - radius * 0.35);
                painter.circle_filled(hl, radius * 0.28,
                    egui::Color32::from_rgba_unmultiplied(255, 255, 255, 70));
            }
        }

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

/// Check GitHub releases for a newer version of the app.
fn check_for_update(sender: &Sender<GuiMsg>) {
    let url = "https://api.github.com/repos/KosxMN/vrc-project-builder/releases/latest";
    let resp = match ureq::get(url)
        .set("User-Agent", "UnityBuilder/1.0")
        .call()
    {
        Ok(r) => r,
        Err(_) => return, // offline or private repo without auth — stay silent
    };
    let body = match resp.into_string() { Ok(b) => b, Err(_) => return };
    let json: serde_json::Value = match serde_json::from_str(&body) { Ok(j) => j, Err(_) => return };

    // Get the tag version (e.g. "v1.0.1" or "1.0.1")
    let tag = match json.get("tag_name").and_then(|t| t.as_str()) {
        Some(t) => t.trim_start_matches('v').to_string(),
        None => return,
    };

    // Compare with current version
    if crate::core::compare_versions(&tag, crate::core::APP_VERSION) != std::cmp::Ordering::Greater {
        return; // already up to date
    }

    // Find the setup exe asset download URL
    let assets = match json.get("assets").and_then(|a| a.as_array()) { Some(a) => a, None => return };
    let download_url = assets.iter()
        .find_map(|asset| {
            let name = asset.get("name").and_then(|n| n.as_str()).unwrap_or("");
            if name.contains("Setup") && name.ends_with(".exe") {
                asset.get("browser_download_url").and_then(|u| u.as_str()).map(String::from)
            } else { None }
        });

    let _ = sender.send(GuiMsg::UpdateAvailable(tag, download_url.unwrap_or_default()));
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