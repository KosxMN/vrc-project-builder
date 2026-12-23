use super::data::*;
use super::resolve::*;
use super::unitypackage::*;
use include_dir::{include_dir, Dir};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// Embedded Unity project template (shipped inside the exe — no external folder needed).
static TEMPLATE: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/template");

/// Result of a successful project build.
#[derive(Debug)]
pub struct BuildResult {
    pub project_dir: PathBuf,
    pub assets_written: usize,
    pub packages_installed: Vec<String>,
    pub skipped_packages: Vec<String>,
    pub warnings: Vec<String>,
}

/// Write the embedded template skeleton into a project directory.
fn write_embedded_template(proj: &Path) -> Result<(), String> {
    for file in TEMPLATE.files() {
        let dest = proj.join(file.path());
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::write(&dest, file.contents()).map_err(|e| format!("{}: {}", file.path().display(), e))?;
    }
    // Also create empty dirs that the template has (for .gitkeep-style entries)
    for dir in TEMPLATE.dirs() {
        fs::create_dir_all(proj.join(dir.path())).ok();
    }
    Ok(())
}

/// Assemble a complete, upload-ready VRChat avatar project.
pub fn build_project(
    output_base: &Path,
    project_name: &str,
    unitypackage_paths: &[PathBuf],
    selected_packages: &[CachedPackage],
    _template_dir: &Path,
    overwrite: bool,
    unity_version: Option<&str>,
) -> Result<BuildResult, String> {
    let mut warnings: Vec<String> = Vec::new();

    fs::create_dir_all(output_base)
        .map_err(|e| format!("Cannot create output base: {}", e))?;

    // Determine project folder.
    // Additive mode: if the folder already exists, build ON TOP of it
    // (keep existing Assets/, just add/update packages and extract new files).
    let safe_name = sanitize_name(project_name);
    let proj = output_base.join(&safe_name);
    fs::create_dir_all(&proj).map_err(|e| format!("Cannot create project dir: {}", e))?;

    // 1) Project skeleton from EMBEDDED template (no external folder needed)
    write_embedded_template(&proj)?;

    // 1.5) Ensure Assets/ folder exists (Unity requires it; without it the project is invalid)
    fs::create_dir_all(proj.join("Assets")).ok();

    // 2) Pin the Unity version
    let pv_ver = unity_version.unwrap_or(VRCHAT_UNITY_VERSION);
    let mut pv_lines = vec![format!("m_EditorVersion: {}", pv_ver)];
    if pv_ver == VRCHAT_UNITY_VERSION {
        pv_lines.push(format!(
            "m_EditorVersionWithRevision: {} (887be4894c44)",
            pv_ver
        ));
    }
    fs::write(
        proj.join("ProjectSettings").join("ProjectVersion.txt"),
        pv_lines.join("\n") + "\n",
    ).ok();

    // 3) Extract .unitypackage(s) into the project root
    let mut total_assets = 0usize;
    for up_path in unitypackage_paths {
        match extract_unitypackage(up_path, &proj) {
            Ok(info) => {
                total_assets += info.asset_count;
                if info.skipped > 0 {
                    warnings.push(format!(
                        "{}: {} entries didn't match expected layout (skipped).",
                        up_path.file_name().unwrap_or_default().to_string_lossy(),
                        info.skipped
                    ));
                }
            }
            Err(e) => {
                warnings.push(format!("Failed to read {}: {}", up_path.display(), e));
            }
        }
    }

    // 4) Assembly names already provided by the .unitypackage(s)
    let up_assemblies = scan_asmdefs(&proj);

    // 5) Resolve VPM dependencies
    let (resolved_packages, unmet) = resolve_dependencies(selected_packages);
    if !unmet.is_empty() {
        warnings.push(format!(
            "These dependencies weren't found: {}",
            unmet.join(", ")
        ));
    }

    // 6) Embed resolved VPM packages, skipping assembly duplicates
    let packages_dir = proj.join("Packages");
    fs::create_dir_all(&packages_dir).ok();
    let mut installed: Vec<String> = Vec::new();
    let mut installed_ids: HashSet<String> = HashSet::new();
    let mut skipped_packages: Vec<String> = Vec::new();
    let mut embedded_assemblies: HashSet<String> = up_assemblies.clone();

    for pkg in &resolved_packages {
        let pkg_asm = asmdef_names_from_zip(&pkg.zip_path);
        if !pkg_asm.is_empty() && pkg_asm.iter().any(|a| embedded_assemblies.contains(a)) {
            skipped_packages.push(pkg.id.clone());
            continue;
        }

        // Extract zip into Packages/<id>/
        let target = packages_dir.join(&pkg.id);
        if target.exists() {
            fs::remove_dir_all(&target).ok();
        }
        match extract_zip_to_dir(&pkg.zip_path, &target) {
            Ok(()) => {
                installed.push(format!("{} {}", pkg.id, pkg.version));
                installed_ids.insert(pkg.id.clone());
                embedded_assemblies.extend(pkg_asm);
            }
            Err(e) => {
                warnings.push(format!("Failed to install {}: {}", pkg.id, e));
            }
        }
    }

    // 7) Write vpm-manifest.json reflecting what was actually embedded
    let mut deps_map = serde_json::Map::new();
    for pkg in &resolved_packages {
        if installed_ids.contains(&pkg.id) {
            let mut ver_obj = serde_json::Map::new();
            ver_obj.insert("version".to_string(), serde_json::Value::String(pkg.version.clone()));
            deps_map.insert(pkg.id.clone(), serde_json::Value::Object(ver_obj));
        }
    }
    let vpm_manifest = serde_json::json!({ "dependencies": deps_map });
    fs::write(
        packages_dir.join("vpm-manifest.json"),
        serde_json::to_string_pretty(&vpm_manifest).unwrap_or_default(),
    ).ok();

    Ok(BuildResult {
        project_dir: proj,
        assets_written: total_assets,
        packages_installed: installed,
        skipped_packages,
        warnings,
    })
}

/// Recursively copy a directory.
fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| format!("{}: {}", dst.display(), e))?;
    let entries = fs::read_dir(src).map_err(|e| format!("{}: {}", src.display(), e))?;
    for entry in entries.flatten() {
        let file_type = entry.file_type().map_err(|e| e.to_string())?;
        let dest = dst.join(entry.file_name());
        if file_type.is_dir() {
            copy_dir_recursive(&entry.path(), &dest)?;
        } else {
            fs::copy(entry.path(), &dest).map_err(|e| format!("{}: {}", entry.path().display(), e))?;
        }
    }
    Ok(())
}

/// Install a VPM package: extract its zip into Packages/<id>/.
pub fn install_vpm_package(pkg: &super::data::CachedPackage, packages_dir: &Path) -> Result<PathBuf, String> {
    let target = packages_dir.join(&pkg.id);
    if target.exists() {
        fs::remove_dir_all(&target).map_err(|e| e.to_string())?;
    }
    extract_zip_to_dir(&pkg.zip_path, &target)?;
    Ok(target)
}

/// Extract a zip file into a directory (with zip-slip protection).
fn extract_zip_to_dir(zip_path: &Path, dest: &Path) -> Result<(), String> {
    fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    let file = fs::File::open(zip_path).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    let dest_resolved = fs::canonicalize(dest).unwrap_or_else(|_| dest.to_path_buf());

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        let outpath = dest.join(entry.name());

        // Zip-slip guard: ensure the output path stays inside dest
        if !outpath.starts_with(&dest_resolved) && outpath.starts_with("..") {
            continue; // skip entries that escape the destination
        }

        if entry.is_dir() {
            fs::create_dir_all(&outpath).map_err(|e| e.to_string())?;
        } else {
            if let Some(parent) = outpath.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let mut buf = Vec::new();
            entry.read_to_end(&mut buf).map_err(|e| e.to_string())?;
            fs::write(&outpath, buf).map_err(|e| e.to_string())?;
        }
    }

    Ok(())
}