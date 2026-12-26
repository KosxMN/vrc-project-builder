use super::data::*;
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

/// In-process cache of repo indexes (url -> packages map).
static mut INDEX_CACHE: Option<HashMap<String, Value>> = None;
static mut FAILED_REGISTRIES: Vec<String> = Vec::new();

fn index_cache() -> &'static mut HashMap<String, Value> {
    unsafe {
        if INDEX_CACHE.is_none() {
            INDEX_CACHE = Some(HashMap::new());
        }
        INDEX_CACHE.as_mut().unwrap()
    }
}

fn failed_list() -> &'static mut Vec<String> {
    unsafe { &mut FAILED_REGISTRIES }
}

/// Fetch a VPM repo index and return its `packages` mapping.
pub fn get_repo_index(url: &str) -> Value {
    let mut cache = index_cache();
    if let Some(cached) = cache.get(url) {
        return cached.clone();
    }

    let result = fetch_repo_index(url);
    let value = match result {
        Ok(v) => v,
        Err(_) => {
            failed_list().push(url.to_string());
            Value::Object(serde_json::Map::new()) // empty on failure
        }
    };
    cache.insert(url.to_string(), value.clone());
    value
}

fn fetch_repo_index(url: &str) -> Result<Value, Box<dyn std::error::Error>> {
    let body = ureq::get(url)
        .set("User-Agent", "VRCProjectBuilder/1.0")
        .call()?
        .into_string()?;
    // Strip BOM if present
    let body = body.trim_start_matches('\u{feff}');
    let parsed: Value = serde_json::from_str(body)?;
    Ok(parsed)
}

/// Get the packages map from a repo index.
pub fn get_packages(url: &str) -> HashMap<String, Value> {
    let idx = get_repo_index(url);
    if let Some(pkgs) = idx.get("packages").and_then(|p| p.as_object()) {
        pkgs.iter().map(|(k, v)| (k.clone(), v.clone())).collect()
    } else {
        HashMap::new()
    }
}

/// Registry URLs whose index fetch failed this session.
pub fn failed_registries() -> Vec<String> {
    let mut list = failed_list().clone();
    list.sort();
    list
}

/// Clear the in-process registry index cache.
pub fn clear_index_cache() {
    unsafe {
        if let Some(cache) = INDEX_CACHE.as_mut() {
            cache.clear();
        }
        FAILED_REGISTRIES.clear();
    }
}

/// Determine the source tag for a registry URL.
pub fn registry_source(url: &str) -> &'static str {
    if url.contains("packages.vrchat.com/official") {
        "Official"
    } else if url.contains("packages.vrchat.com/curated") {
        "Curated"
    } else {
        "Community"
    }
}

/// List all package IDs known across all active registries.
pub fn list_all_online_package_ids() -> Vec<String> {
    let mut ids: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for reg in active_registries() {
        let pkgs = get_packages(&reg);
        for id in pkgs.keys() {
            ids.insert(id.clone());
        }
    }
    ids.into_iter().collect()
}

/// Get display name for a package (registry name field → friendly list → raw id).
pub fn package_display_name(pkg_id: &str) -> String {
    // Try registry index name field first
    for reg in active_registries() {
        let pkgs = get_packages(&reg);
        if let Some(entry) = pkgs.get(pkg_id) {
            if let Some(name) = entry.get("name").and_then(|n| n.as_str()) {
                if !name.is_empty() {
                    return name.to_string();
                }
            }
        }
    }
    // Fall back to friendly names
    let fn_ = friendly_name(pkg_id);
    if !fn_.is_empty() {
        return fn_.to_string();
    }
    pkg_id.to_string()
}

/// List every known version of a package: local cache + all registries.
pub fn list_package_versions(pkg_id: &str) -> Vec<VersionInfo> {
    let mut out: Vec<VersionInfo> = Vec::new();
    let mut seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();

    // From local cache
    for entry in read_cache_index() {
        if entry.id == pkg_id && !seen.contains(&entry.version) {
            seen.insert(entry.version.clone());
            out.push(VersionInfo {
                version: entry.version,
                source: "Cache".to_string(),
                unity: String::new(),
            });
        }
    }

    // From registries
    for reg in active_registries() {
        let pkgs = get_packages(&reg);
        if let Some(entry) = pkgs.get(pkg_id) {
            let src = registry_source(&reg).to_string();
            if let Some(versions) = entry.get("versions").and_then(|v| v.as_object()) {
                for (ver, meta) in versions {
                    if seen.contains(ver) {
                        continue;
                    }
                    seen.insert(ver.clone());
                    let unity = meta.get("unity")
                        .and_then(|u| u.as_str())
                        .unwrap_or("")
                        .to_string();
                    out.push(VersionInfo {
                        version: ver.clone(),
                        source: src.clone(),
                        unity,
                    });
                }
            }
        }
    }

    // Sort newest first
    out.sort_by(|a, b| crate::core::version::compare_versions(&b.version, &a.version));
    out
}

#[derive(Debug, Clone)]
pub struct VersionInfo {
    pub version: String,
    pub source: String,
    pub unity: String,
}

/// Download a VPM package from online registries. Returns the cached path.
pub fn fetch_online_package(
    pkg_id: &str,
    version_range: &str,
) -> Result<CachedPackage, String> {
    let label = package_display_name(pkg_id);

    for reg in active_registries() {
        let pkgs = get_packages(&reg);
        let entry = match pkgs.get(pkg_id) {
            Some(e) => e,
            None => continue,
        };

        let versions = match entry.get("versions").and_then(|v| v.as_object()) {
            Some(v) => v,
            None => continue,
        };

        // Pick the best version matching the range and Unity target
        let chosen = pick_best_version(versions, version_range);
        let chosen_ver = match chosen {
            Some(v) => v,
            None => continue,
        };

        // Get download URL
        let ver_meta = versions.get(&chosen_ver).unwrap_or(&Value::Null);
        let dl_url = match ver_meta.get("url").and_then(|u| u.as_str()) {
            Some(u) => u.to_string(),
            None => continue,
        };

        // Check if already cached
        let zip_path = app_cache_dir().join(format!("{}-{}.zip", pkg_id, chosen_ver));
        if !zip_path.is_file() {
            // Download it
            match ureq::get(&dl_url)
                .set("User-Agent", "VRCProjectBuilder/1.0")
                .call()
            {
                Ok(resp) => {
                    let mut buf = Vec::new();
                    match resp.into_reader().read_to_end(&mut buf) {
                        Ok(_) => {}
                        Err(e) => {
                            eprintln!("  !! download failed for {}: {}", label, e);
                            continue;
                        }
                    }
                    // Verify it's a zip (starts with PK)
                    if buf.len() < 4 || &buf[..2] != b"PK" {
                        eprintln!("  !! {} {}: not a zip archive", label, chosen_ver);
                        continue;
                    }
                    if fs::write(&zip_path, &buf).is_err() {
                        continue;
                    }
                }
                Err(e) => {
                    eprintln!("  !! download failed for {}: {}", label, e);
                    continue;
                }
            }

            // Register in cache index
            let mut entries = read_cache_index();
            entries.push(CacheEntry {
                id: pkg_id.to_string(),
                version: chosen_ver.clone(),
                path: zip_path.to_string_lossy().into(),
            });
            write_cache_index(&entries);
        }

        return Ok(CachedPackage {
            id: pkg_id.to_string(),
            version: chosen_ver,
            zip_path,
        });
    }

    Err(format!("{} not found in the online VPM registries", label))
}

/// Pick the best version from a versions map satisfying a range.
fn pick_best_version(versions: &serde_json::Map<String, Value>, range: &str) -> Option<String> {
    let target_unity = unity_major(VRCHAT_UNITY_VERSION);
    let mut candidates: Vec<(String, bool)> = Vec::new(); // (version, matches_unity)

    for (ver, meta) in versions {
        if !crate::core::version::range_satisfies(ver, range) {
            continue;
        }
        let unity_match = meta.get("unity")
            .and_then(|u| u.as_str())
            .map(|u| unity_major(u) == target_unity)
            .unwrap_or(false);
        candidates.push((ver.clone(), unity_match));
    }

    if candidates.is_empty() {
        return None;
    }

    // Prefer versions matching the target Unity major, then highest version
    let preferred: Vec<&String> = candidates.iter()
        .filter(|(_, m)| *m)
        .map(|(v, _)| v)
        .collect();

    let pool = if !preferred.is_empty() { preferred } else {
        candidates.iter().map(|(v, _)| v).collect()
    };

    // Find the highest version in the pool
    let mut best: Option<&String> = None;
    for v in &pool {
        if best.is_none() || crate::core::version::compare_versions(v, best.unwrap()) == std::cmp::Ordering::Greater {
            best = Some(v);
        }
    }

    best.cloned()
}

/// Normalize a Unity version to its major (e.g. "2022.3.22f1" -> "2022.3").
pub fn unity_major(v: &str) -> String {
    let parts: Vec<&str> = v.split('.').collect();
    if parts.len() >= 2 {
        format!("{}.{}", parts[0], parts[1])
    } else if !parts.is_empty() {
        parts[0].to_string()
    } else {
        String::new()
    }
}

use std::io::Read;