use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

/// App version — keep in sync with installer/VRCProjectBuilder.iss
pub const APP_VERSION: &str = "1.0.0";
pub const GITHUB_REPO: &str = "KosxMN/project-builder";
pub const VRCHAT_UNITY_VERSION: &str = "2022.3.22f1";

/// Packages that make a project upload-ready. Always installed, always on.
pub const SDK_CORE: &[&str] = &[
    "com.vrchat.base",
    "com.vrchat.avatars",
    "com.vrchat.core.vpm-resolver",
];

/// Friendly display names for known packages.
pub fn friendly_name(id: &str) -> &'static str {
    match id {
        "com.vrchat.base" => "VRChat SDK - Base",
        "com.vrchat.avatars" => "VRChat SDK - Avatars",
        "com.vrchat.worlds" => "VRChat SDK - Worlds",
        "com.vrchat.clientsim" => "VRChat SDK - Client Simulator",
        "com.vrchat.core.vpm-resolver" => "VRChat Package Resolver Tool",
        "com.vrchat.udonsharp" => "UdonSharp",
        "com.anatawa12.avatar-optimizer" => "AAO: Avatar Optimizer",
        "com.github.kurotu.faux-light-volumes" => "Faux Light Volumes",
        "com.github.kurotu.material-replacer" => "Material Replacer",
        "com.poiyomi.toon" => "Poiyomi Toon",
        "com.vrcfury.vrcfury" => "VRCFury",
        "wholesomevr.sps-configurator" => "wholesome© SPS Configurator",
        "jp.lilxyzw.liltoon" => "lilToon",
        "nadena.dev.modular-avatar" => "Modular Avatar",
        "com.llealloo.audiolink" => "AudioLink",
        "dev.vrlabs.av3manager" => "Avatars 3.0 Manager",
        _ => "", // caller falls back to raw id
    }
}

/// Get the app's data directory: %LOCALAPPDATA%/VRCProjectBuilder
pub fn app_data_dir() -> PathBuf {
    let local = std::env::var("LOCALAPPDATA")
        .unwrap_or_else(|_| dirs::data_local_dir().unwrap_or_default().to_string_lossy().into());
    let dir = Path::new(&local).join("VRCProjectBuilder");
    fs::create_dir_all(&dir).ok();
    dir
}

/// App's package cache directory.
pub fn app_cache_dir() -> PathBuf {
    let dir = app_data_dir().join("Cache");
    fs::create_dir_all(&dir).ok();
    dir
}

/// Path to the package cache index file.
pub fn cache_index_path() -> PathBuf {
    app_cache_dir().join("package-cache.json")
}

// ─── Cache entry ────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheEntry {
    #[serde(rename = "Id")]
    pub id: String,
    #[serde(rename = "Version")]
    pub version: String,
    #[serde(rename = "Path")]
    pub path: String,
}

/// A resolved package ready for installation.
#[derive(Debug, Clone)]
pub struct CachedPackage {
    pub id: String,
    pub version: String,
    pub zip_path: PathBuf,
}

impl CachedPackage {
    pub fn label(&self) -> String {
        let name = friendly_name(&self.id);
        if name.is_empty() {
            self.id.clone()
        } else {
            name.to_string()
        }
    }
}

/// Read the package cache index.
pub fn read_cache_index() -> Vec<CacheEntry> {
    let path = cache_index_path();
    fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str::<Vec<CacheEntry>>(&s).ok())
        .unwrap_or_default()
}

/// Write the package cache index.
pub fn write_cache_index(entries: &[CacheEntry]) {
    if let Ok(json) = serde_json::to_string_pretty(entries) {
        fs::write(cache_index_path(), json).ok();
    }
}

/// List cached packages keyed by id (newest version per package).
pub fn list_cached_packages() -> HashMap<String, CachedPackage> {
    let mut result: HashMap<String, CachedPackage> = HashMap::new();
    for entry in read_cache_index() {
        let zip_path = PathBuf::from(&entry.path);
        if !zip_path.is_file() {
            continue;
        }
        let is_newer = result
            .get(&entry.id)
            .map(|cur| crate::core::version::compare_versions(&entry.version, &cur.version)
                == std::cmp::Ordering::Greater)
            .unwrap_or(true);
        if is_newer {
            result.insert(entry.id.clone(), CachedPackage {
                id: entry.id,
                version: entry.version,
                zip_path,
            });
        }
    }
    result
}

// ─── Projects ───────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectEntry {
    pub name: String,
    pub path: String,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub last_opened: String,
    #[serde(default)]
    pub selected_package_ids: Vec<String>,
    #[serde(default)]
    pub version_overrides: HashMap<String, String>,
}

fn projects_path() -> PathBuf {
    app_data_dir().join("projects.json")
}

pub fn list_projects() -> Vec<ProjectEntry> {
    let path = projects_path();
    fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str::<Vec<ProjectEntry>>(&s).ok())
        .unwrap_or_default()
}

pub fn save_projects(projects: &[ProjectEntry]) {
    if let Ok(json) = serde_json::to_string_pretty(projects) {
        fs::write(projects_path(), json).ok();
    }
}

pub fn create_project(name: &str, parent_path: &str) -> ProjectEntry {
    let now = chrono_now();
    let entry = ProjectEntry {
        name: name.to_string(),
        path: parent_path.to_string(),
        created_at: now.clone(),
        last_opened: now,
        selected_package_ids: Vec::new(),
        version_overrides: HashMap::new(),
    };
    let mut projects = list_projects();
    projects.retain(|p| p.name != name);
    projects.push(entry.clone());
    save_projects(&projects);
    entry
}

pub fn delete_project(name: &str) -> bool {
    let mut projects = list_projects();
    let before = projects.len();
    projects.retain(|p| p.name != name);
    if projects.len() < before {
        save_projects(&projects);
        true
    } else {
        false
    }
}

pub fn touch_project(name: &str) {
    let mut projects = list_projects();
    if let Some(p) = projects.iter_mut().find(|p| p.name == name) {
        p.last_opened = chrono_now();
    }
    save_projects(&projects);
}

fn chrono_now() -> String {
    // Local time in ISO-8601 format (matches Python app's format)
    chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string()
}

// ─── Registries config ──────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RegistryConfig {
    #[serde(default)]
    pub custom: Vec<String>,
    #[serde(default)]
    pub disabled: Vec<String>,
}

fn registries_path() -> PathBuf {
    app_data_dir().join("registries.json")
}

pub fn read_registry_config() -> RegistryConfig {
    fs::read_to_string(registries_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn write_registry_config(cfg: &RegistryConfig) {
    if let Ok(json) = serde_json::to_string_pretty(cfg) {
        fs::write(registries_path(), json).ok();
    }
}

/// Default VPM registry URLs.
pub const DEFAULT_REGISTRIES: &[&str] = &[
    "https://packages.vrchat.com/official",
    "https://packages.vrchat.com/curated",
    "https://poiyomi.github.io/vpm/index.json",
    "https://spokeek.github.io/vpm-repository/index.json",
    "https://vcc.vrcfury.com",
    "https://wholesomevr.github.io/vpm/index.json",
    "https://d4rkc0d3r.github.io/vpm-repos/main.json",
    "https://vpm.nadena.dev/index.json",
    "https://vpm.limitex.dev/index.json",
    "https://adjerry91.github.io/VRCFaceTracking-Templates/index.json",
    "https://xnanochip.github.io/VPM-Package-Listing/index.json",
    "https://lastationvrchat.github.io/Lastation-Package-Listing/index.json",
    "https://kurotu.github.io/vpm-repos/index.json",
    "https://lilxyzw.github.io/vpm-repos/vpm.json",
    "https://vpm.anatawa12.com/vpm.json",
];

/// Normalize a URL for comparison: lowercase + strip trailing slash.
fn norm_url(url: &str) -> String {
    url.trim().to_lowercase().trim_end_matches('/').to_string()
}

/// User-added VPM registry URLs (persisted), in add order.
pub fn list_custom_registries() -> Vec<String> {
    read_registry_config().custom
}

/// Default registries the user removed (persisted).
pub fn list_disabled_registries() -> Vec<String> {
    read_registry_config().disabled
}

/// Add a user VPM registry. Returns false if invalid or duplicate.
/// Re-adding a URL that matches a disabled default re-enables it.
pub fn add_registry(url: &str) -> bool {
    let url = url.trim();
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return false;
    }
    let key = norm_url(url);

    // Already a custom registry?
    if list_custom_registries().iter().any(|c| norm_url(c) == key) {
        return false;
    }

    // Is it a default that was disabled? Re-enable it.
    if DEFAULT_REGISTRIES.iter().any(|d| norm_url(d) == key) {
        let mut cfg = read_registry_config();
        if cfg.disabled.iter().any(|d| norm_url(d) == key) {
            cfg.disabled.retain(|d| norm_url(d) != key);
            write_registry_config(&cfg);
            return true;
        }
        return false; // already active as default
    }

    // New custom registry
    let mut cfg = read_registry_config();
    cfg.custom.push(url.to_string());
    write_registry_config(&cfg);
    true
}

/// Remove a registry: custom ones are deleted, defaults are disabled.
/// Returns false if the URL isn't active.
pub fn remove_registry(url: &str) -> bool {
    let key = norm_url(url);
    let mut cfg = read_registry_config();

    // Try removing from custom list
    let before = cfg.custom.len();
    cfg.custom.retain(|c| norm_url(c) != key);
    if cfg.custom.len() < before {
        write_registry_config(&cfg);
        return true;
    }

    // Try disabling a default
    if DEFAULT_REGISTRIES.iter().any(|d| norm_url(d) == key) {
        if cfg.disabled.iter().any(|d| norm_url(d) == key) {
            return false; // already disabled
        }
        cfg.disabled.push(url.to_string());
        write_registry_config(&cfg);
        return true;
    }

    false
}

/// Get all active registry URLs (defaults minus disabled, plus custom).
pub fn active_registries() -> Vec<String> {
    let cfg = read_registry_config();
    let disabled: Vec<String> = cfg.disabled.iter().map(|d| norm_url(d)).collect();
    let mut urls: Vec<String> = DEFAULT_REGISTRIES
        .iter()
        .filter(|u| !disabled.contains(&norm_url(u)))
        .map(|s| s.to_string())
        .collect();
    for c in &cfg.custom {
        if !urls.iter().any(|r| norm_url(r) == norm_url(c)) {
            urls.push(c.clone());
        }
    }
    urls
}

// ─── Unity version discovery ────────────────────────────────────────────────────

/// List installed Unity versions (newest first) by scanning all search roots.
pub fn list_installed_unity_versions() -> Vec<String> {
    let mut versions: Vec<String> = Vec::new();
    for root in unity_search_roots() {
        if let Ok(entries) = fs::read_dir(&root) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() && path.join("Editor").join("Unity.exe").is_file() {
                    if let Some(name) = path.file_name() {
                        versions.push(name.to_string_lossy().into());
                    }
                }
            }
        }
    }

    // Dedupe and sort newest first
    versions.sort_by(|a, b| crate::core::version::compare_versions(b, a));
    versions.dedup();
    versions
}

/// Find the Unity editor exe for a given version.
/// Prefers VCC's settings.json (preferredUnityEditors), then scans search roots.
pub fn find_unity_editor(version: Option<&str>) -> Option<PathBuf> {
    let ver = version.unwrap_or(VRCHAT_UNITY_VERSION);

    // 1) Check VCC settings.json for preferred editors
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let settings_path = Path::new(&local)
            .join("VRChatCreatorCompanion").join("settings.json");
        if settings_path.is_file() {
            if let Ok(contents) = fs::read_to_string(&settings_path) {
                if let Ok(data) = serde_json::from_str::<serde_json::Value>(&contents) {
                    if let Some(editors) = data.get("preferredUnityEditors").and_then(|e| e.as_object()) {
                        let major = ver.split('.').next().unwrap_or("");
                        let mut fallback: Option<PathBuf> = None;
                        for (key, path_val) in editors {
                            let path_str = match path_val.as_str() {
                                Some(s) if !s.is_empty() => s,
                                _ => continue,
                            };
                            let p = Path::new(path_str);
                            if !p.is_file() { continue; }
                            // Exact version match wins immediately
                            if key == ver {
                                return Some(p.to_path_buf());
                            }
                            // Same major prefix as fallback
                            if fallback.is_none() && key.starts_with(&format!("{}.", major)) {
                                fallback = Some(p.to_path_buf());
                            }
                        }
                        if let Some(fb) = fallback {
                            return Some(fb);
                        }
                    }
                }
            }
        }
    }

    // 2) Fall back to scanning search roots (built-in + custom)
    for root in unity_search_roots() {
        let candidate = root.join(ver).join("Editor").join("Unity.exe");
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

// ─── Unity root management (custom folders beyond Hub defaults) ────────────────

fn unity_config_path() -> PathBuf {
    app_data_dir().join("unity.json")
}

fn read_unity_cfg() -> Vec<String> {
    fs::read_to_string(unity_config_path())
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .map(|v| {
            v.get("roots")
                .and_then(|r| r.as_array())
                .map(|arr| arr.iter().filter_map(|x| x.as_str().map(String::from)).collect())
                .unwrap_or_default()
        })
        .unwrap_or_default()
}

fn write_unity_cfg(roots: &[String]) {
    let json = serde_json::json!({ "roots": roots });
    fs::write(unity_config_path(), serde_json::to_string_pretty(&json).unwrap_or_default()).ok();
}

/// User-registered Unity install roots, in add order.
pub fn list_custom_unity_roots() -> Vec<String> {
    read_unity_cfg()
}

/// Register an extra Unity install folder.
/// Accepts either a version folder (containing Editor/Unity.exe → parent is registered)
/// or a root containing version subfolders. Returns false if invalid/duplicate.
pub fn add_unity_root(path: &str) -> bool {
    let p = Path::new(path.trim());
    if !p.is_dir() {
        return false;
    }
    // If it's a version folder, register its parent instead
    let p = if p.join("Editor").join("Unity.exe").is_file() {
        p.parent().unwrap_or(p).to_path_buf()
    } else {
        p.to_path_buf()
    };
    // Validate: must contain at least one version subfolder with Editor/Unity.exe
    let kids = match fs::read_dir(&p) {
        Ok(e) => e.filter_map(|x| x.ok()).filter(|e| e.path().is_dir()).collect::<Vec<_>>(),
        Err(_) => return false,
    };
    if !kids.iter().any(|d| d.path().join("Editor").join("Unity.exe").is_file()) {
        return false;
    }
    let mut roots = read_unity_cfg();
    let key = p.to_string_lossy().to_lowercase();
    if roots.iter().any(|r| r.to_lowercase() == key) {
        return false; // duplicate
    }
    roots.push(p.to_string_lossy().into());
    write_unity_cfg(&roots);
    true
}

/// Remove a user-registered Unity root. False if it wasn't there.
pub fn remove_unity_root(path: &str) -> bool {
    let key = path.trim().to_lowercase();
    let mut roots = read_unity_cfg();
    let before = roots.len();
    roots.retain(|r| r.to_lowercase() != key);
    if roots.len() < before {
        write_unity_cfg(&roots);
        true
    } else {
        false
    }
}

/// Every directory scanned for installed Unity versions (built-in + custom).
pub fn unity_search_roots() -> Vec<PathBuf> {
    let pf = std::env::var("ProgramFiles").unwrap_or_default();
    let pf86 = std::env::var("ProgramFiles(x86)").unwrap_or_default();
    let local = std::env::var("LOCALAPPDATA").unwrap_or_default();

    let mut roots: Vec<PathBuf> = vec![
        // Standard Unity Hub layout
        Path::new(&pf).join("Unity").join("Hub").join("Editor"),
        Path::new(&pf86).join("Unity").join("Hub").join("Editor"),
        Path::new(&local).join("Unity").join("Hub").join("Editor"),
        // Legacy Unity install (without Hub)
        Path::new(&pf).join("Unity").join("Editor"),
        Path::new(&pf86).join("Unity").join("Editor"),
        // Per-user Hub installs
        Path::new(&local).join("Programs").join("Unity").join("Hub").join("Editor"),
    ];
    // Add user-registered custom roots
    for r in read_unity_cfg() {
        roots.push(PathBuf::from(r));
    }
    roots.into_iter().filter(|r| r.is_dir()).collect()
}

// ─── Hidden dependencies ────────────────────────────────────────────────────────

fn hidden_deps_path() -> PathBuf {
    app_data_dir().join("hidden_deps.json")
}

/// Load the set of dependency IDs the user has hidden.
pub fn load_hidden_deps() -> std::collections::HashSet<String> {
    fs::read_to_string(hidden_deps_path())
        .ok()
        .and_then(|s| serde_json::from_str::<Vec<String>>(&s).ok())
        .map(|v| v.into_iter().collect())
        .unwrap_or_default()
}

/// Persist the set of hidden dependency IDs.
pub fn save_hidden_deps(ids: &std::collections::HashSet<String>) {
    let mut sorted: Vec<&String> = ids.iter().collect();
    sorted.sort();
    if let Ok(json) = serde_json::to_string_pretty(&sorted) {
        fs::write(hidden_deps_path(), json).ok();
    }
}

// ─── Detect packages in an existing project folder ──────────────────────────────

/// VPM packages embedded in an existing project folder: id -> version.
/// Reads Packages/vpm-manifest.json first, then scans Packages/*/package.json.
pub fn detect_project_packages(proj_dir: &Path) -> HashMap<String, String> {
    let mut out: HashMap<String, String> = HashMap::new();

    // 1) vpm-manifest.json (authoritative when present)
    let manifest = proj_dir.join("Packages").join("vpm-manifest.json");
    if manifest.is_file() {
        if let Ok(contents) = fs::read_to_string(&manifest) {
            let contents = contents.trim_start_matches('\u{feff}');
            if let Ok(data) = serde_json::from_str::<serde_json::Value>(contents) {
                if let Some(deps) = data.get("dependencies").and_then(|d| d.as_object()) {
                    for (pid, info) in deps {
                        let ver = match info {
                            serde_json::Value::Object(obj) =>
                                obj.get("version").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                            other => other.as_str().unwrap_or("").to_string(),
                        };
                        out.insert(pid.clone(), ver);
                    }
                }
            }
        }
    }

    // 2) Scan Packages/*/package.json for hand-embedded packages
    let pk = proj_dir.join("Packages");
    if pk.is_dir() {
        if let Ok(entries) = fs::read_dir(&pk) {
            for entry in entries.flatten() {
                let d = entry.path();
                if !d.is_dir() { continue; }
                let pj = d.join("package.json");
                if !pj.is_file() { continue; }
                if let Ok(contents) = fs::read_to_string(&pj) {
                    let contents = contents.trim_start_matches('\u{feff}');
                    if let Ok(meta) = serde_json::from_str::<serde_json::Value>(contents) {
                        let fallback_name = d.file_name()
                            .map(|f| f.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        let pid = meta.get("name").and_then(|n| n.as_str())
                            .unwrap_or(&fallback_name)
                            .to_string();
                        let ver = meta.get("version").and_then(|v| v.as_str()).unwrap_or("").to_string();
                        out.entry(pid).or_insert(ver);
                    }
                }
            }
        }
    }

    out
}

// ─── Package presets ────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Preset {
    pub name: String,
    pub package_ids: Vec<String>,
}

fn presets_path() -> PathBuf {
    app_data_dir().join("presets.json")
}

/// Load all saved package presets.
pub fn list_presets() -> Vec<Preset> {
    fs::read_to_string(presets_path())
        .ok()
        .and_then(|s| serde_json::from_str::<Vec<Preset>>(&s).ok())
        .unwrap_or_default()
}

/// Save a new preset (or overwrite one with the same name).
pub fn save_preset(name: &str, package_ids: &[String]) {
    let mut presets = list_presets();
    presets.retain(|p| p.name != name);
    presets.push(Preset {
        name: name.to_string(),
        package_ids: package_ids.to_vec(),
    });
    if let Ok(json) = serde_json::to_string_pretty(&presets) {
        fs::write(presets_path(), json).ok();
    }
}

/// Delete a preset by name. Returns true if it existed.
pub fn delete_preset(name: &str) -> bool {
    let mut presets = list_presets();
    let before = presets.len();
    presets.retain(|p| p.name != name);
    if presets.len() < before {
        if let Ok(json) = serde_json::to_string_pretty(&presets) {
            fs::write(presets_path(), json).ok();
        }
        true
    } else {
        false
    }
}

/// Sanitize a project name for use as a folder name.
pub fn sanitize_name(name: &str) -> String {
    let mut result: String = name.chars().map(|c| match c {
        '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
        c if (c as u32) < 0x20 => '_',
        c => c,
    }).collect();
    // Trim dots and whitespace from edges
    while result.starts_with('.') || result.starts_with(' ') {
        result = result[1..].to_string();
    }
    while result.ends_with('.') || result.ends_with(' ') {
        result.pop();
    }
    if result.is_empty() { "Avatar".to_string() } else { result }
}