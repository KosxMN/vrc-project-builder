use super::data::*;
use super::registry::*;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;

/// Resolve user-selected package IDs: local cache first, then online.
/// Returns (resolved packages, ids that could not be resolved).
pub fn resolve_selection(
    selected_ids: &[String],
    version_overrides: &HashMap<String, String>,
) -> (Vec<CachedPackage>, Vec<String>) {
    let cached = list_cached_packages();
    let mut out: Vec<CachedPackage> = Vec::new();
    let mut failed: Vec<String> = Vec::new();

    for pid in selected_ids {
        // Check for version override
        if let Some(want) = version_overrides.get(pid) {
            let want = want.trim().trim_start_matches('v');
            // Try exact match from cache first
            let entries = read_cache_index();
            let local = entries.iter().find(|e| e.id == *pid && e.version == want);
            if let Some(entry) = local {
                let path = PathBuf::from(&entry.path);
                if path.is_file() {
                    out.push(CachedPackage {
                        id: pid.clone(),
                        version: entry.version.clone(),
                        zip_path: path,
                    });
                    continue;
                }
            }
            // Try online fetch with EXACT version (== prefix ensures exact match)
            let exact_range = format!("=={}", want);
            match fetch_online_package(pid, &exact_range) {
                Ok(pkg) => out.push(pkg),
                Err(_) => failed.push(pid.clone()),
            }
            continue;
        }

        // No override: use cached if available
        if let Some(pkg) = cached.get(pid) {
            out.push(pkg.clone());
            continue;
        }

        // Fetch from online
        match fetch_online_package(pid, ">=0.0.0") {
            Ok(pkg) => out.push(pkg),
            Err(_) => failed.push(pid.clone()),
        }
    }

    (out, failed)
}

/// Expand packages with their VPM dependencies (BFS).
/// Skips com.unity.* modules (Unity resolves those itself).
pub fn resolve_dependencies(
    selected: &[CachedPackage],
) -> (Vec<CachedPackage>, Vec<String>) {
    let all_cached = list_all_cached_by_id();
    let mut to_install: Vec<CachedPackage> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut unmet: Vec<String> = Vec::new();
    let mut queue: VecDeque<CachedPackage> = VecDeque::from(selected.to_vec());

    while let Some(pkg) = queue.pop_front() {
        if seen.contains(&pkg.id) {
            continue;
        }
        seen.insert(pkg.id.clone());

        // Read dependencies from the package zip (before moving pkg)
        let deps = read_pkg_deps(&pkg.zip_path);
        to_install.push(pkg);
        for (dep_id, dep_range) in deps {
            if seen.contains(&dep_id) || dep_id.starts_with("com.unity.") {
                continue;
            }

            // Try to find a satisfying version in cache
            let mut best: Option<CachedPackage> = None;
            if let Some(cached_versions) = all_cached.get(&dep_id) {
                for c in cached_versions {
                    if crate::core::version::range_satisfies(&c.version, &dep_range) {
                        if best.is_none() || crate::core::version::compare_versions(
                            &c.version, &best.as_ref().unwrap().version
                        ) == std::cmp::Ordering::Greater {
                            best = Some(c.clone());
                        }
                    }
                }
            }

            if let Some(b) = best {
                queue.push_back(b);
                continue;
            }

            // Try online
            match fetch_online_package(&dep_id, &dep_range) {
                Ok(fetched) => queue.push_back(fetched),
                Err(_) => {
                    let desc = format!("{} {}", dep_id, dep_range);
                    if !unmet.contains(&desc) {
                        unmet.push(desc);
                    }
                }
            }
        }
    }

    (to_install, unmet)
}

/// Get all cached versions of every package, keyed by id.
fn list_all_cached_by_id() -> HashMap<String, Vec<CachedPackage>> {
    let mut result: HashMap<String, Vec<CachedPackage>> = HashMap::new();
    for entry in read_cache_index() {
        let zip_path = PathBuf::from(&entry.path);
        if !zip_path.is_file() {
            continue;
        }
        result.entry(entry.id.clone()).or_default().push(CachedPackage {
            id: entry.id,
            version: entry.version,
            zip_path,
        });
    }
    result
}

/// Read declared dependencies from a VPM package zip's package.json.
fn read_pkg_deps(zip_path: &PathBuf) -> Vec<(String, String)> {
    let file = match std::fs::File::open(zip_path) {
        Ok(f) => f,
        Err(_) => return Vec::new(),
    };
    let mut archive = match zip::ZipArchive::new(file) {
        Ok(a) => a,
        Err(_) => return Vec::new(),
    };

    // Find package.json in the archive
    for i in 0..archive.len() {
        let mut entry = match archive.by_index(i) {
            Ok(e) => e,
            Err(_) => continue,
        };
        let name = entry.name().to_string();
        if name != "package.json" && !name.ends_with("/package.json") {
            continue;
        }

        let mut contents = String::new();
        if entry.read_to_string(&mut contents).is_err() {
            continue;
        }

        if let Ok(json) = serde_json::from_str::<serde_json::Value>(&contents) {
            let mut deps: Vec<(String, String)> = Vec::new();
            // "dependencies" field
            if let Some(d) = json.get("dependencies").and_then(|d| d.as_object()) {
                for (k, v) in d {
                    if let Some(ver) = v.as_str() {
                        deps.push((k.clone(), ver.to_string()));
                    }
                }
            }
            // "vpmDependencies" field
            if let Some(d) = json.get("vpmDependencies").and_then(|d| d.as_object()) {
                for (k, v) in d {
                    if let Some(ver) = v.as_str() {
                        deps.push((k.clone(), ver.to_string()));
                    }
                }
            }
            return deps;
        }
    }

    Vec::new()
}

use std::io::Read;