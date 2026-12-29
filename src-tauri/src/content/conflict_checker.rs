use crate::db::Database;
use crate::models::{
    GameProfile, InstalledContent, ModLoaderType, ModPreflightIssue, ModPreflightReport,
};
use crate::paths::LauncherPaths;
use crate::runtime::java_manager::required_java_major;
use regex::Regex;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{Cursor, Read};
use zip::ZipArchive;

#[derive(Debug, Clone)]
struct ParsedModInfo {
    id: String,
    name: String,
    version: String,
    file_name: String,
    installed_item_id: Option<String>,
    provides: Vec<String>,
    depends: Vec<(String, String)>,
    breaks: Vec<(String, String)>,
    is_fabric_or_quilt: bool,
    is_forge_or_neoforge: bool,
}

/// Scans all enabled `.jar` files in `<profile>/mods/` (including nested JiJ JARs)
/// to detect mod conflicts (`breaks`), missing mandatory dependencies (`depends`),
/// and modloader mismatches BEFORE Minecraft launches!
pub fn scan_profile_mod_conflicts(
    db: &Database,
    paths: &LauncherPaths,
    profile: &GameProfile,
) -> anyhow::Result<ModPreflightReport> {
    let mods_dir = paths.profile_dir(&profile.slug).join("mods");
    if !mods_dir.is_dir() {
        return Ok(ModPreflightReport {
            scanned_jars: 0,
            error_count: 0,
            warning_count: 0,
            issues: vec![],
        });
    }

    let db_items: Vec<InstalledContent> = db.list_installed_content(&profile.id).unwrap_or_default();
    let item_id_by_file: HashMap<String, String> = db_items
        .into_iter()
        .map(|it| (it.file_name.to_lowercase(), it.id))
        .collect();

    let mut top_mods: Vec<ParsedModInfo> = Vec::new();
    // Map of mod_id -> list of (version, display_name, file_name)
    let mut present_versions: HashMap<String, Vec<(String, String, String)>> = HashMap::new();
    let mut scanned_jars = 0usize;

    // Seed built-in virtual mods provided by the launcher/runtime
    register_virtual_mod(
        &mut present_versions,
        "minecraft",
        &profile.game_version,
        "Minecraft",
    );
    register_virtual_mod(
        &mut present_versions,
        "java",
        &required_java_major(&profile.game_version).to_string(),
        "Java",
    );
    register_virtual_mod(&mut present_versions, "mixinextras", "0.5.0", "MixinExtras");
    let loader_ver = profile
        .loader_version
        .clone()
        .unwrap_or_else(|| "99.0.0".to_string());
    match profile.loader {
        ModLoaderType::Fabric => {
            register_virtual_mod(&mut present_versions, "fabricloader", &loader_ver, "Fabric Loader");
            register_virtual_mod(&mut present_versions, "fabric-loader", &loader_ver, "Fabric Loader");
        }
        ModLoaderType::Quilt => {
            register_virtual_mod(&mut present_versions, "quilt_loader", &loader_ver, "Quilt Loader");
            register_virtual_mod(&mut present_versions, "fabricloader", "0.16.0", "Fabric Loader");
            register_virtual_mod(&mut present_versions, "fabric-loader", "0.16.0", "Fabric Loader");
        }
        ModLoaderType::Neoforge => {
            register_virtual_mod(&mut present_versions, "neoforge", &loader_ver, "NeoForge");
            register_virtual_mod(&mut present_versions, "fml", &loader_ver, "FML");
        }
        ModLoaderType::Forge => {
            register_virtual_mod(&mut present_versions, "forge", &loader_ver, "Forge");
            register_virtual_mod(&mut present_versions, "fml", &loader_ver, "FML");
        }
        ModLoaderType::Vanilla => {}
    }

    for entry in fs::read_dir(&mods_dir)?.flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        let fname = entry.file_name().to_string_lossy().to_string();
        if !fname.to_lowercase().ends_with(".jar") {
            continue;
        }
        scanned_jars += 1;
        let item_id = item_id_by_file.get(&fname.to_lowercase()).cloned();

        if let Ok(bytes) = fs::read(&p) {
            let extracted = parse_jar_bytes(&bytes, &fname, item_id, 0);
            for m in &extracted {
                register_present(&mut present_versions, &m.id, &m.version, &m.name, &m.file_name);
                for prov in &m.provides {
                    register_present(&mut present_versions, prov, &m.version, &m.name, &m.file_name);
                }
            }
            if let Some(primary) = extracted.into_iter().next() {
                top_mods.push(primary);
            }
        }
    }

    // Virtual aliases between fabric-api / fabric / quilted_fabric_api
    if present_versions.contains_key("fabric-api") || present_versions.contains_key("quilted_fabric_api") {
        register_virtual_mod(&mut present_versions, "fabric", "0.100.0", "Fabric API");
        register_virtual_mod(&mut present_versions, "fabric-api", "0.100.0", "Fabric API");
    }
    if present_versions.contains_key("fabric") {
        register_virtual_mod(&mut present_versions, "fabric-api", "0.100.0", "Fabric API");
    }
    if present_versions.contains_key("cloth-config") || present_versions.contains_key("cloth-config2") {
        register_virtual_mod(&mut present_versions, "cloth-config", "15.0.0", "Cloth Config");
        register_virtual_mod(&mut present_versions, "cloth-config2", "15.0.0", "Cloth Config");
    }

    let mut issues: Vec<ModPreflightIssue> = Vec::new();
    let mut seen_issue_keys: HashSet<String> = HashSet::new();

    for m in &top_mods {
        // 1. Check Modloader Mismatch
        match profile.loader {
            ModLoaderType::Fabric | ModLoaderType::Quilt => {
                if m.is_forge_or_neoforge && !m.is_fabric_or_quilt {
                    let key = format!("loader:{}", m.file_name);
                    if seen_issue_keys.insert(key) {
                        issues.push(ModPreflightIssue {
                            severity: "warning".to_string(),
                            kind: "loader_mismatch".to_string(),
                            mod_name: m.name.clone(),
                            mod_id: m.id.clone(),
                            file_name: m.file_name.clone(),
                            installed_item_id: m.installed_item_id.clone(),
                            target_mod_id: profile.loader.as_str().to_string(),
                            detail: format!(
                                "'{}' appears to be a Forge/NeoForge mod inside a {} installation.",
                                m.name,
                                profile.loader.as_str()
                            ),
                            suggested_query: None,
                        });
                    }
                }
            }
            ModLoaderType::Neoforge | ModLoaderType::Forge => {
                if m.is_fabric_or_quilt && !m.is_forge_or_neoforge {
                    let key = format!("loader:{}", m.file_name);
                    if seen_issue_keys.insert(key) {
                        issues.push(ModPreflightIssue {
                            severity: "warning".to_string(),
                            kind: "loader_mismatch".to_string(),
                            mod_name: m.name.clone(),
                            mod_id: m.id.clone(),
                            file_name: m.file_name.clone(),
                            installed_item_id: m.installed_item_id.clone(),
                            target_mod_id: profile.loader.as_str().to_string(),
                            detail: format!(
                                "'{}' appears to be a Fabric/Quilt mod inside a {} installation.",
                                m.name,
                                profile.loader.as_str()
                            ),
                            suggested_query: None,
                        });
                    }
                }
            }
            ModLoaderType::Vanilla => {}
        }

        // 2. Check Missing Mandatory Dependencies
        for (dep_id, _constraint) in &m.depends {
            let dep_low = dep_id.to_lowercase();
            if is_ignored_builtin_dep(&dep_low) {
                continue;
            }
            // If `fabric-api` is installed, skip individual `fabric-*` submodule checks
            if dep_low.starts_with("fabric-")
                && (present_versions.contains_key("fabric-api")
                    || present_versions.contains_key("quilted_fabric_api"))
            {
                continue;
            }
            if !present_versions.contains_key(&dep_low) {
                let key = format!("dep:{}:{}", m.id, dep_low);
                if seen_issue_keys.insert(key) {
                    let friendly = friendly_mod_search_name(&dep_low);
                    issues.push(ModPreflightIssue {
                        severity: "error".to_string(),
                        kind: "missing_dependency".to_string(),
                        mod_name: m.name.clone(),
                        mod_id: m.id.clone(),
                        file_name: m.file_name.clone(),
                        installed_item_id: m.installed_item_id.clone(),
                        target_mod_id: dep_id.clone(),
                        detail: format!(
                            "'{}' requires mod '{}' ({}), which is not installed.",
                            m.name, friendly, dep_id
                        ),
                        suggested_query: Some(friendly),
                    });
                }
            }
        }

        // 3. Check Hard Conflicts (`breaks` / `incompatible`)
        for (brk_id, constraint) in &m.breaks {
            let brk_low = brk_id.to_lowercase();
            if brk_low == "minecraft" || brk_low == "java" || brk_low == m.id.to_lowercase() {
                continue;
            }
            if let Some(installed_targets) = present_versions.get(&brk_low) {
                for (inst_ver, inst_name, _inst_file) in installed_targets {
                    if version_matches_constraint(inst_ver, constraint) {
                        let key = format!("brk:{}:{}", m.id, brk_low);
                        if seen_issue_keys.insert(key) {
                            issues.push(ModPreflightIssue {
                                severity: "error".to_string(),
                                kind: "conflict".to_string(),
                                mod_name: m.name.clone(),
                                mod_id: m.id.clone(),
                                file_name: m.file_name.clone(),
                                installed_item_id: m.installed_item_id.clone(),
                                target_mod_id: brk_id.clone(),
                                detail: format!(
                                    "'{}' ({}) is incompatible with '{}' ({}) [rule: {}].",
                                    m.name, m.version, inst_name, inst_ver, constraint
                                ),
                                suggested_query: None,
                            });
                        }
                    }
                }
            }
        }
    }

    // Sort errors first, then warnings
    issues.sort_by(|a, b| {
        let rank = |s: &str| if s == "error" { 0 } else { 1 };
        rank(&a.severity)
            .cmp(&rank(&b.severity))
            .then_with(|| a.mod_name.cmp(&b.mod_name))
    });

    let error_count = issues.iter().filter(|i| i.severity == "error").count();
    let warning_count = issues.iter().filter(|i| i.severity == "warning").count();

    Ok(ModPreflightReport {
        scanned_jars,
        error_count,
        warning_count,
        issues,
    })
}

fn register_virtual_mod(
    map: &mut HashMap<String, Vec<(String, String, String)>>,
    id: &str,
    ver: &str,
    name: &str,
) {
    map.entry(id.to_lowercase())
        .or_default()
        .push((ver.to_string(), name.to_string(), "builtin".to_string()));
}

fn register_present(
    map: &mut HashMap<String, Vec<(String, String, String)>>,
    id: &str,
    ver: &str,
    name: &str,
    file_name: &str,
) {
    let low = id.trim().to_lowercase();
    if low.is_empty() {
        return;
    }
    map.entry(low)
        .or_default()
        .push((ver.to_string(), name.to_string(), file_name.to_string()));
}

fn parse_jar_bytes(
    bytes: &[u8],
    file_name: &str,
    installed_item_id: Option<String>,
    depth: u8,
) -> Vec<ParsedModInfo> {
    let Ok(mut zip) = ZipArchive::new(Cursor::new(bytes)) else {
        return vec![];
    };

    let mut out: Vec<ParsedModInfo> = Vec::new();
    let mut nested_jar_paths: Vec<String> = Vec::new();
    let mut has_fabric = false;
    let mut has_forge = false;

    // Inspect Fabric `fabric.mod.json`
    if let Ok(mut f) = zip.by_name("fabric.mod.json") {
        let mut raw = String::new();
        if f.read_to_string(&mut raw).is_ok() {
            if let Ok(v) = serde_json::from_str::<Value>(&raw) {
                has_fabric = true;
                let id = v
                    .get("id")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let name = v
                    .get("name")
                    .and_then(|x| x.as_str())
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or(if id.is_empty() { file_name } else { &id })
                    .to_string();
                let version = v
                    .get("version")
                    .and_then(|x| x.as_str())
                    .unwrap_or("0.0.0")
                    .to_string();

                let mut provides = Vec::new();
                if let Some(arr) = v.get("provides").and_then(|x| x.as_array()) {
                    for p in arr {
                        if let Some(s) = p.as_str() {
                            provides.push(s.to_string());
                        }
                    }
                }

                let mut depends = Vec::new();
                if depth == 0 {
                    if let Some(obj) = v.get("depends").and_then(|x| x.as_object()) {
                        for (k, val) in obj {
                            depends.push((k.clone(), constraint_value_to_string(val)));
                        }
                    }
                }

                let mut breaks = Vec::new();
                if depth == 0 {
                    if let Some(obj) = v.get("breaks").and_then(|x| x.as_object()) {
                        for (k, val) in obj {
                            breaks.push((k.clone(), constraint_value_to_string(val)));
                        }
                    }
                }

                if depth == 0 {
                    if let Some(jars) = v.get("jars").and_then(|x| x.as_array()) {
                        for j in jars {
                            if let Some(jp) = j.get("file").and_then(|x| x.as_str()) {
                                nested_jar_paths.push(jp.to_string());
                            }
                        }
                    }
                }

                if !id.is_empty() {
                    out.push(ParsedModInfo {
                        id,
                        name,
                        version,
                        file_name: file_name.to_string(),
                        installed_item_id: installed_item_id.clone(),
                        provides,
                        depends,
                        breaks,
                        is_fabric_or_quilt: true,
                        is_forge_or_neoforge: false,
                    });
                }
            }
        }
    }

    // Inspect Quilt `quilt.mod.json`
    if !has_fabric {
        if let Ok(mut f) = zip.by_name("quilt.mod.json") {
            let mut raw = String::new();
            if f.read_to_string(&mut raw).is_ok() {
                if let Ok(v) = serde_json::from_str::<Value>(&raw) {
                    has_fabric = true;
                    let id = v
                        .pointer("/quilt_loader/id")
                        .and_then(|x| x.as_str())
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    let name = v
                        .pointer("/quilt_loader/metadata/name")
                        .and_then(|x| x.as_str())
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or(if id.is_empty() { file_name } else { &id })
                        .to_string();
                    let version = v
                        .pointer("/quilt_loader/version")
                        .and_then(|x| x.as_str())
                        .unwrap_or("0.0.0")
                        .to_string();
                    if !id.is_empty() {
                        out.push(ParsedModInfo {
                            id,
                            name,
                            version,
                            file_name: file_name.to_string(),
                            installed_item_id: installed_item_id.clone(),
                            provides: vec![],
                            depends: vec![],
                            breaks: vec![],
                            is_fabric_or_quilt: true,
                            is_forge_or_neoforge: false,
                        });
                    }
                }
            }
        }
    }

    // Inspect NeoForge / Forge TOML (`META-INF/neoforge.mods.toml` or `META-INF/mods.toml`)
    for toml_path in ["META-INF/neoforge.mods.toml", "META-INF/mods.toml"] {
        if let Ok(mut f) = zip.by_name(toml_path) {
            let mut raw = String::new();
            if f.read_to_string(&mut raw).is_ok() {
                has_forge = true;
                if let Some(mut parsed) =
                    parse_forge_mods_toml(&raw, file_name, installed_item_id.clone(), depth)
                {
                    if let Some(existing) = out.first_mut() {
                        existing.is_forge_or_neoforge = true;
                    } else {
                        parsed.is_fabric_or_quilt = has_fabric;
                        out.push(parsed);
                    }
                }
                break;
            }
        }
    }

    if let Some(first) = out.first_mut() {
        first.is_fabric_or_quilt = first.is_fabric_or_quilt || has_fabric;
        first.is_forge_or_neoforge = first.is_forge_or_neoforge || has_forge;
    }

    // Scan nested JiJ JARs (1 level deep) so bundled libraries never trigger false missing-dependency alerts!
    if depth == 0 {
        if nested_jar_paths.is_empty() {
            for idx in 0..zip.len() {
                if let Ok(f) = zip.by_index(idx) {
                    let n = f.name().to_string();
                    if (n.starts_with("META-INF/jars/") || n.starts_with("META-INF/jarjar/"))
                        && n.ends_with(".jar")
                    {
                        nested_jar_paths.push(n);
                    }
                }
            }
        }
        for jp in nested_jar_paths {
            if let Ok(mut jf) = zip.by_name(&jp) {
                let mut jbytes = Vec::new();
                if jf.read_to_end(&mut jbytes).is_ok() {
                    let nested = parse_jar_bytes(&jbytes, file_name, None, 1);
                    out.extend(nested);
                }
            }
        }
    }

    out
}

fn parse_forge_mods_toml(
    raw: &str,
    file_name: &str,
    installed_item_id: Option<String>,
    depth: u8,
) -> Option<ParsedModInfo> {
    let re_mod_id = Regex::new(r#"(?m)^\s*modId\s*=\s*"([^"]+)""#).ok()?;
    let re_display = Regex::new(r#"(?m)^\s*displayName\s*=\s*"([^"]+)""#).ok()?;
    let re_ver = Regex::new(r#"(?m)^\s*version\s*=\s*"([^"]+)""#).ok()?;

    // Split sections cleanly around `[[dependencies`
    let main_part = raw.split("[[dependencies").next().unwrap_or(raw);
    let mod_id = re_mod_id.captures(main_part)?.get(1)?.as_str().trim().to_string();
    let display_name = re_display
        .captures(main_part)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| mod_id.clone());
    let version = re_ver
        .captures(main_part)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().trim().to_string())
        .unwrap_or_else(|| "0.0.0".to_string());

    let mut depends = Vec::new();
    let mut breaks = Vec::new();

    if depth == 0 {
        for section in raw.split("[[dependencies").skip(1) {
            let dep_id = re_mod_id
                .captures(section)
                .and_then(|c| c.get(1))
                .map(|m| m.as_str().trim().to_string());
            let Some(dep_id) = dep_id else {
                continue;
            };
            let is_incompatible = section.contains("type=\"incompatible\"")
                || section.contains("type = \"incompatible\"");
            let is_required = section.contains("mandatory=true")
                || section.contains("mandatory = true")
                || section.contains("type=\"required\"")
                || section.contains("type = \"required\"");

            if is_incompatible {
                breaks.push((dep_id, "*".to_string()));
            } else if is_required {
                depends.push((dep_id, "*".to_string()));
            }
        }
    }

    Some(ParsedModInfo {
        id: mod_id,
        name: display_name,
        version,
        file_name: file_name.to_string(),
        installed_item_id,
        provides: vec![],
        depends,
        breaks,
        is_fabric_or_quilt: false,
        is_forge_or_neoforge: true,
    })
}

fn constraint_value_to_string(val: &Value) -> String {
    if let Some(s) = val.as_str() {
        return s.to_string();
    }
    if let Some(arr) = val.as_array() {
        return arr
            .iter()
            .filter_map(|x| x.as_str())
            .collect::<Vec<_>>()
            .join(" || ");
    }
    "*".to_string()
}

fn is_ignored_builtin_dep(dep_low: &str) -> bool {
    matches!(
        dep_low,
        "minecraft"
            | "java"
            | "fabricloader"
            | "fabric-loader"
            | "quilt_loader"
            | "neoforge"
            | "forge"
            | "fml"
            | "mixinextras"
            | "fabric-resource-loader-v0"
    )
}

fn friendly_mod_search_name(dep_id: &str) -> String {
    match dep_id {
        "fabric" | "fabric-api" | "fabricapi" => "Fabric API".to_string(),
        "cloth-config" | "cloth-config2" => "Cloth Config".to_string(),
        "yet_another_config_lib_v3" | "yacl" => "YetAnotherConfigLib".to_string(),
        "architectury" => "Architectury API".to_string(),
        "geckolib" | "geckolib3" | "geckolib4" => "GeckoLib".to_string(),
        "puzzleslib" => "Puzzles Lib".to_string(),
        "forgeconfigapiport" => "Forge Config API Port".to_string(),
        "balm" => "Balm".to_string(),
        "owo" | "owo-lib" => "oωo (owo-lib)".to_string(),
        "collective" => "Collective".to_string(),
        "curios" => "Curios API".to_string(),
        "trinkets" => "Trinkets".to_string(),
        "kotlinforforge" => "Kotlin for Forge".to_string(),
        "fabric-language-kotlin" => "Fabric Language Kotlin".to_string(),
        other => other.replace(['_', '-'], " "),
    }
}

/// Evaluates Fabric/SemVer version constraints (supports `*`, `<`, `<=`, `>`, `>=`, `=`,
/// space-separated AND clauses, and `||` OR clauses) — e.g. `"<4.0.0-"` vs `"3.4.1+mc26.2"`.
pub fn version_matches_constraint(version: &str, constraint: &str) -> bool {
    let c = constraint.trim();
    if c.is_empty() || c == "*" || c == "any" {
        return true;
    }

    let v_tuple = extract_numeric_version_tuple(version);
    for or_clause in c.split("||") {
        let mut all_ok = true;
        for token in or_clause.split_whitespace() {
            let t = token.trim();
            if t.is_empty() || t == "*" {
                continue;
            }
            let (op, num_str) = if let Some(rest) = t.strip_prefix(">=") {
                (">=", rest)
            } else if let Some(rest) = t.strip_prefix("<=") {
                ("<=", rest)
            } else if let Some(rest) = t.strip_prefix('>') {
                (">", rest)
            } else if let Some(rest) = t.strip_prefix('<') {
                ("<", rest)
            } else if let Some(rest) = t.strip_prefix('=') {
                ("=", rest)
            } else {
                ("=", t)
            };

            let target = extract_numeric_version_tuple(num_str);
            let ok = match op {
                ">=" => v_tuple >= target,
                "<=" => v_tuple <= target,
                ">" => v_tuple > target,
                "<" => v_tuple < target,
                _ => v_tuple == target,
            };
            if !ok {
                all_ok = false;
                break;
            }
        }
        if all_ok {
            return true;
        }
    }
    false
}

fn extract_numeric_version_tuple(raw: &str) -> (u32, u32, u32) {
    let cleaned = raw
        .trim()
        .trim_start_matches(['v', 'V', '^', '~'])
        .split(['+', '-'])
        .next()
        .unwrap_or("0");
    let mut parts = cleaned
        .split('.')
        .map(|p| {
            p.chars()
                .take_while(|c| c.is_ascii_digit())
                .collect::<String>()
                .parse::<u32>()
                .unwrap_or(0)
        });
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_version_constraint_journeymap_breaks_controlify() {
        assert!(version_matches_constraint("3.4.1+mc26.2", "<4.0.0-"));
        assert!(!version_matches_constraint("4.0.0+mc26.2", "<4.0.0-"));
        assert!(version_matches_constraint("1.21.4", ">=1.21.0 <1.22.0"));
        assert!(!version_matches_constraint("1.20.4", ">=1.21.0 <1.22.0"));
        assert!(version_matches_constraint("0.9.1", "*"));
    }
}
