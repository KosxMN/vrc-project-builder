use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

/// Info about an extracted .unitypackage.
#[derive(Debug, Default)]
pub struct UnityPackageInfo {
    pub asset_count: usize,
    pub folders: usize,
    pub skipped: usize,
}

/// Extract a .unitypackage (tar.gz) into the project root.
/// Each GUID group contains: asset, asset.meta, pathname files.
/// The `pathname` file specifies the project-relative destination.
pub fn extract_unitypackage(path: &Path, dest_root: &Path) -> Result<UnityPackageInfo, String> {
    if !path.is_file() {
        return Err(format!("File not found: {}", path.display()));
    }

    let file = fs::File::open(path).map_err(|e| format!("Cannot open {}: {}", path.display(), e))?;
    let decoder = flate2::read::GzDecoder::new(file);
    let mut archive = tar::Archive::new(decoder);

    let dest_root = dest_root.to_path_buf();
    let root_resolved = fs::canonicalize(&dest_root)
        .unwrap_or_else(|_| dest_root.clone());

    let mut info = UnityPackageInfo::default();

    // Single-pass reader: group files by their top-level directory (GUID),
    // flush each group when the next one starts.
    let mut cur_top: Option<String> = None;
    let mut cur_files: HashMap<String, Vec<u8>> = HashMap::new();

    for entry in archive.entries().map_err(|e| format!("Tar error: {}", e))? {
        let mut entry = match entry {
            Ok(e) => e,
            Err(_) => continue,
        };

        if !entry.header().entry_type().is_file() {
            continue;
        }

        let name = match entry.path() {
            Ok(p) => p.to_string_lossy().replace('\\', "/"),
            Err(_) => continue,
        };

        // Normalize: strip leading ./ and /
        let name = name.trim_start_matches("./").trim_start_matches('/').to_string();
        if name.is_empty() {
            continue;
        }

        let parts: Vec<&str> = name.split('/').collect();
        if parts.len() < 2 {
            continue;
        }
        let top = parts[0].to_string();
        let leaf = parts.last().unwrap_or(&"").to_string();

        // Only care about asset, asset.meta, pathname files
        if leaf != "asset" && leaf != "asset.meta" && leaf != "pathname" {
            continue;
        }

        // If we've moved to a new GUID group, flush the previous one
        if let Some(ref cur) = cur_top {
            if *cur != top {
                flush_group(&mut cur_files, &dest_root, &root_resolved, &mut info);
                cur_files.clear();
            }
        }
        cur_top = Some(top);

        // Read file contents into memory
        let mut buf = Vec::new();
        if entry.read_to_end(&mut buf).is_err() {
            continue;
        }
        cur_files.insert(leaf, buf);
    }

    // Flush the last group
    flush_group(&mut cur_files, &dest_root, &root_resolved, &mut info);

    Ok(info)
}

fn flush_group(
    files: &HashMap<String, Vec<u8>>,
    dest_root: &Path,
    root_resolved: &Path,
    info: &mut UnityPackageInfo,
) {
    if files.is_empty() {
        return;
    }

    // Get the pathname (destination within the project)
    let raw_pathname = match files.get("pathname") {
        Some(bytes) => String::from_utf8_lossy(bytes).to_string(),
        None => {
            info.skipped += 1;
            return;
        }
    };

    let dest_rel = raw_pathname.trim().replace('\\', "/").trim_end_matches('/').to_string();
    if dest_rel.is_empty() {
        info.skipped += 1;
        return;
    }

    // Path-traversal guard: reject paths that escape the project root.
    // Simple check: ".." prefix means trying to go above the root.
    // (canonicalize comparison is unreliable on Windows due to \\?\ prefix mismatch)
    if dest_rel.starts_with("..") || dest_rel.starts_with('/') {
        info.skipped += 1;
        return;
    }

    if let Some(asset_bytes) = files.get("asset") {
        // File entry: write content + its .meta
        let target = dest_root.join(&dest_rel);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).ok();
        }
        if fs::write(&target, asset_bytes).is_ok() {
            // Write .meta alongside if present
            if let Some(meta_bytes) = files.get("asset.meta") {
                let meta_path = PathBuf::from(format!("{}.meta", target.to_string_lossy()));
                fs::write(meta_path, meta_bytes).ok();
            }
            info.asset_count += 1;
        } else {
            info.skipped += 1;
        }
    } else if let Some(meta_bytes) = files.get("asset.meta") {
        // Folder entry: just write the folder's .meta
        let meta_target = PathBuf::from(format!("{}.meta", dest_rel));
        let full_path = dest_root.join(&meta_target);
        if let Some(parent) = full_path.parent() {
            fs::create_dir_all(parent).ok();
        }
        fs::write(full_path, meta_bytes).ok();
        info.folders += 1;
    } else {
        info.skipped += 1;
    }
}

/// Scan a directory tree for .asmdef files and collect assembly names.
pub fn scan_asmdefs(root: &Path) -> HashSet<String> {
    let mut names = HashSet::new();
    scan_asmdefs_recursive(root, &mut names);
    names
}

fn scan_asmdefs_recursive(dir: &Path, names: &mut HashSet<String>) {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            if path.extension().map(|e| e == "asmdef").unwrap_or(false) {
                // Try to read the name from the JSON
                if let Ok(contents) = fs::read_to_string(&path) {
                    if let Ok(json) = serde_json::from_str::<serde_json::Value>(&contents) {
                        if let Some(name) = json.get("name").and_then(|n| n.as_str()) {
                            names.insert(name.to_string());
                            continue;
                        }
                    }
                }
                // Fall back to filename stem
                if let Some(stem) = path.file_stem() {
                    names.insert(stem.to_string_lossy().into());
                }
            }
        } else if path.is_dir() {
            scan_asmdefs_recursive(&path, names);
        }
    }
}

/// Get assembly names provided by a VPM package zip.
pub fn asmdef_names_from_zip(zip_path: &Path) -> HashSet<String> {
    let mut names = HashSet::new();
    let file = match fs::File::open(zip_path) {
        Ok(f) => f,
        Err(_) => return names,
    };
    let mut archive = match zip::ZipArchive::new(file) {
        Ok(a) => a,
        Err(_) => return names,
    };

    for i in 0..archive.len() {
        let mut entry = match archive.by_index(i) {
            Ok(e) => e,
            Err(_) => continue,
        };
        if !entry.name().ends_with(".asmdef") {
            continue;
        }
        let mut contents = String::new();
        if entry.read_to_string(&mut contents).is_ok() {
            if let Ok(json) = serde_json::from_str::<serde_json::Value>(&contents) {
                if let Some(name) = json.get("name").and_then(|n| n.as_str()) {
                    names.insert(name.to_string());
                    continue;
                }
            }
        }
        // Fall back to filename stem
        let fname = entry.name().rsplit('/').next().unwrap_or("");
        if let Some(stem) = fname.strip_suffix(".asmdef") {
            names.insert(stem.to_string());
        }
    }

    names
}

use std::collections::HashSet;
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_real_unitypackage() {
        let path = Path::new(r"C:\Users\PC\Downloads\4ae258e3be_vrmodels_store_gigglesbykat.unitypackage");
        if !path.is_file() {
            eprintln!("SKIP: test file not found");
            return;
        }
        let dest = std::env::temp_dir().join("pb_test_extract");
        fs::create_dir_all(&dest).ok();
        // Clean previous run
        for e in fs::read_dir(&dest).into_iter().flatten().flatten() {
            fs::remove_dir_all(e.path()).or_else(|_| fs::remove_file(e.path())).ok();
        }
        let info = extract_unitypackage(path, &dest).expect("extraction failed");
        println!("Extracted: {} assets, {} folders, {} skipped", info.asset_count, info.folders, info.skipped);
        assert!(info.asset_count > 0, "Should have extracted at least 1 asset");
        
        // Verify files exist under Assets/
        let assets_dir = dest.join("Assets");
        assert!(assets_dir.is_dir(), "Assets/ folder should exist after extraction");
        let count = fs::read_dir(&assets_dir).map(|d| d.count()).unwrap_or(0);
        println!("Files in Assets/: {}", count);
        assert!(count > 0, "Assets/ should contain files");
    }
}
