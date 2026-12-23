/// Semver-aware version sorting key.
/// Correctly orders prereleases per semver §11: a release ranks ABOVE its own
/// prereleases (3.8.0 > 3.8.0-beta.1), and among prereleases, numeric
/// identifiers sort before alphanumeric ones with numeric parts compared as
/// integers (alpha < beta < rc.1 < release).

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VersionPart {
    Numeric(u64),
    Alpha(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionKey {
    base: Vec<VersionPart>,
    /// None = release (sorts highest); Some(parts) = prerelease (sorts lowest)
    prerelease: Option<Vec<VersionPart>>,
}

impl Ord for VersionKey {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        use std::cmp::Ordering;
        // Compare base parts
        let len = self.base.len().max(other.base.len());
        for i in 0..len {
            let a = self.base.get(i).unwrap_or(&VersionPart::Numeric(0));
            let b = other.base.get(i).unwrap_or(&VersionPart::Numeric(0));
            let ord = match (a, b) {
                (VersionPart::Numeric(x), VersionPart::Numeric(y)) => x.cmp(y),
                (VersionPart::Alpha(x), VersionPart::Alpha(y)) => x.cmp(y),
                (VersionPart::Numeric(_), VersionPart::Alpha(_)) => Ordering::Less,
                (VersionPart::Alpha(_), VersionPart::Numeric(_)) => Ordering::Greater,
            };
            if ord != Ordering::Equal {
                return ord;
            }
        }
        // Prerelease: release (None) > any prerelease (Some)
        match (&self.prerelease, &other.prerelease) {
            (None, None) => Ordering::Equal,
            (None, Some(_)) => Ordering::Greater,  // release wins
            (Some(_), None) => Ordering::Less,     // prerelease loses
            (Some(a), Some(b)) => {
                let len = a.len().max(b.len());
                for i in 0..len {
                    let pa = a.get(i).unwrap_or(&VersionPart::Numeric(0));
                    let pb = b.get(i).unwrap_or(&VersionPart::Numeric(0));
                    let ord = match (pa, pb) {
                        (VersionPart::Numeric(x), VersionPart::Numeric(y)) => x.cmp(y),
                        (VersionPart::Alpha(x), VersionPart::Alpha(y)) => x.cmp(y),
                        (VersionPart::Numeric(_), VersionPart::Alpha(_)) => Ordering::Less,
                        (VersionPart::Alpha(_), VersionPart::Numeric(_)) => Ordering::Greater,
                    };
                    if ord != Ordering::Equal {
                        return ord;
                    }
                }
                // Shorter prerelease list < longer (3.8.0-beta < 3.8.0-beta.1)
                a.len().cmp(&b.len())
            }
        }
    }
}

impl PartialOrd for VersionKey {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

fn parse_part(s: &str) -> VersionPart {
    if let Ok(n) = s.parse::<u64>() {
        VersionPart::Numeric(n)
    } else {
        VersionPart::Alpha(s.to_string())
    }
}

/// Parse a version string into a sortable key.
pub fn version_key(version: &str) -> VersionKey {
    // Strip build metadata (+...) — irrelevant to precedence.
    let core = version.split('+').next().unwrap_or("");

    // Split base from prerelease at the first '-' that follows a dotted-numeric prefix.
    let (base_str, pre_str) = if let Some(idx) = core.find('-') {
        let before = &core[..idx];
        // Check if what's before the dash looks like a numeric version (e.g. "3.8.0")
        let is_numeric_version = !before.is_empty()
            && before.chars().all(|c| c.is_ascii_digit() || c == '.');
        if is_numeric_version {
            (before, Some(&core[idx + 1..]))
        } else {
            (core, None)
        }
    } else {
        (core, None)
    };

    let base: Vec<VersionPart> = base_str.split('.').map(parse_part).collect();

    let prerelease = pre_str.map(|s| s.split('.').map(parse_part).collect());

    VersionKey { base, prerelease }
}

/// Compare two version strings. Returns Ordering.
pub fn compare_versions(a: &str, b: &str) -> std::cmp::Ordering {
    version_key(a).cmp(&version_key(b))
}

/// Check if a version satisfies a range string (>=, ^, ~, exact, wildcard).
pub fn range_satisfies(version: &str, range: &str) -> bool {
    let rng = range.trim();
    if rng.is_empty() || rng == "*" || rng == "any" {
        return true;
    }

    // Determine operator and minimum version
    let (op, low) = if let Some(rest) = rng.strip_prefix(">=") {
        (">=", rest.trim())
    } else if let Some(rest) = rng.strip_prefix("<=") {
        ("<=", rest.trim())
    } else if let Some(rest) = rng.strip_prefix("==") {
        ("==", rest.trim())
    } else if let Some(rest) = rng.strip_prefix('^') {
        ("^", rest.trim())
    } else if let Some(rest) = rng.strip_prefix('~') {
        ("~", rest.trim())
    } else if let Some(rest) = rng.strip_prefix('>') {
        (">", rest.trim())
    } else if let Some(rest) = rng.strip_prefix('<') {
        ("<", rest.trim())
    } else {
        (">=", rng) // bare version means >=
    };

    let low = low.trim_start_matches('v');

    // Wildcard check: if any part is *, match by prefix
    if low.contains('*') || low.contains('x') || low.contains('X') {
        let vparts: Vec<&str> = version.split('.').collect();
        let lparts: Vec<&str> = low.split('.').collect();
        for (i, lp) in lparts.iter().enumerate() {
            if *lp == "*" || *lp == "x" || *lp == "X" {
                continue;
            }
            match vparts.get(i) {
                Some(vp) => {
                    let a: u64 = lp.parse().unwrap_or(0);
                    let b: u64 = vp.parse().unwrap_or(0);
                    if a != b {
                        return false;
                    }
                }
                None => return false,
            }
        }
        return true;
    }

    let ord = compare_versions(version, low);

    match op {
        ">=" => ord != std::cmp::Ordering::Less,
        ">" => ord == std::cmp::Ordering::Greater,
        "<=" => ord != std::cmp::Ordering::Greater,
        "<" => ord == std::cmp::Ordering::Less,
        "==" => ord == std::cmp::Ordering::Equal,
        "^" => {
            // Caret: same major version and >= low
            let vmajor = version.split('.').next().unwrap_or("0");
            let lmajor = low.split('.').next().unwrap_or("0");
            if vmajor != lmajor {
                return false;
            }
            ord != std::cmp::Ordering::Less
        }
        "~" => {
            // Tilde: same major.minor and >= low
            let vparts: Vec<&str> = version.split('.').collect();
            let lparts: Vec<&str> = low.split('.').collect();
            if lparts.len() >= 2 && vparts.len() >= 2 {
                if vparts[0] != lparts[0] || vparts[1] != lparts[1] {
                    return false;
                }
            }
            ord != std::cmp::Ordering::Less
        }
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cmp::Ordering;

    #[test]
    fn test_numeric_ordering() {
        assert_eq!(compare_versions("3.4.2", "3.10.7"), Ordering::Less);
        assert_eq!(compare_versions("2.9.9", "3.0.0"), Ordering::Less);
    }

    #[test]
    fn test_prerelease_ordering() {
        // Release > its own prereleases
        assert_eq!(compare_versions("3.8.0-beta.1", "3.8.0"), Ordering::Less);
        assert_eq!(compare_versions("3.8.0-rc.1", "3.8.0"), Ordering::Less);
        // Among prereleases: alpha < beta < rc
        assert_eq!(compare_versions("3.8.0-alpha", "3.8.0-beta"), Ordering::Less);
        assert_eq!(compare_versions("3.8.0-beta", "3.8.0-rc.1"), Ordering::Less);
        // Shorter < longer
        assert_eq!(compare_versions("3.8.0-beta", "3.8.0-beta.1"), Ordering::Less);
    }

    #[test]
    fn test_build_metadata_ignored() {
        assert_eq!(compare_versions("1.0.0+build5", "1.0.0"), Ordering::Equal);
    }

    #[test]
    fn test_range_satisfies() {
        assert!(range_satisfies("3.8.0", ">=3.7.0"));
        assert!(!range_satisfies("3.6.0", ">=3.7.0"));
        assert!(range_satisfies("3.8.0", "*"));
        assert!(range_satisfies("1.2.3", "^1.0.0"));
        assert!(!range_satisfies("2.0.0", "^1.0.0"));
    }
}