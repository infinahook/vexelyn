//! Extension security analysis: static pattern checks, dependency manifests and
//! locally imported advisories. This is deliberately explicit about its limits:
//! it is pattern-based, offline-first, and never claims to be a complete SAST or
//! a CVE oracle.

use serde::Serialize;
use std::cmp::Ordering;
use std::collections::BTreeMap;
use vexelyn_store::AdvisoryRecord;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Finding {
    pub id: String,
    pub category: String,
    pub severity: String,
    pub title: String,
    pub detail: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fixed: Option<String>,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Check {
    pub id: String,
    pub label: String,
    pub passed: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ScanReport {
    pub checks: Vec<Check>,
    pub findings: Vec<Finding>,
    pub score: f64,
    pub decision: String,
    pub tools: Vec<String>,
    pub sources: Vec<String>,
    pub limits: String,
}

fn check(id: &str, label: &str, passed: bool, detail: impl Into<String>) -> Check {
    Check {
        id: id.to_owned(),
        label: label.to_owned(),
        passed,
        detail: detail.into(),
    }
}

/// Numeric-dotted version comparison. Pre-release/build suffixes are ignored;
/// this is documented as a limitation, not a semver implementation.
fn parse_version(value: &str) -> Option<Vec<u64>> {
    let value = value.trim().trim_start_matches('v');
    if value.is_empty() || value == "*" {
        return None;
    }
    let core = value.split(['-', '+']).next().unwrap_or(value);
    let mut parts = Vec::new();
    for part in core.split('.') {
        let digits: String = part.chars().take_while(|c| c.is_ascii_digit()).collect();
        if digits.is_empty() {
            return None;
        }
        parts.push(digits.parse().ok()?);
    }
    Some(parts)
}

pub fn compare_versions(left: &str, right: &str) -> Option<Ordering> {
    let mut left = parse_version(left)?;
    let mut right = parse_version(right)?;
    let length = left.len().max(right.len());
    left.resize(length, 0);
    right.resize(length, 0);
    Some(left.cmp(&right))
}

/// Supported ranges: `*`, exact version, and comma-separated operators
/// (`>=1.2.0,<2.0.0`). Anything unrecognised is treated as no match (fail-open
/// for availability, reported in the scan limits).
pub fn range_matches(range: &str, version: &str) -> bool {
    let range = range.trim();
    if range.is_empty() || range == "*" {
        return true;
    }
    for part in range.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let (operator, target) = if let Some(rest) = part.strip_prefix(">=") {
            (">=", rest)
        } else if let Some(rest) = part.strip_prefix("<=") {
            ("<=", rest)
        } else if let Some(rest) = part.strip_prefix('>') {
            (">", rest)
        } else if let Some(rest) = part.strip_prefix('<') {
            ("<", rest)
        } else if let Some(rest) = part.strip_prefix('=') {
            ("=", rest)
        } else {
            ("=", part)
        };
        let Some(ordering) = compare_versions(version, target.trim()) else {
            return false;
        };
        let matched = match operator {
            ">=" => ordering != Ordering::Less,
            "<=" => ordering != Ordering::Greater,
            ">" => ordering == Ordering::Greater,
            "<" => ordering == Ordering::Less,
            _ => ordering == Ordering::Equal,
        };
        if !matched {
            return false;
        }
    }
    true
}

struct Pattern {
    id: &'static str,
    needle: &'static str,
    severity: &'static str,
    title: &'static str,
}

const SECRET_PATTERNS: &[(&str, &str, &str)] = &[
    ("secret.aws-key", "akia", "critical"),
    ("secret.github-token", "ghp_", "critical"),
    ("secret.openai-key", "sk-", "high"),
    ("secret.slack-token", "xoxb-", "critical"),
    ("secret.google-key", "aiza", "high"),
    (
        "secret.private-key",
        "begin openssh private key",
        "critical",
    ),
    ("secret.private-key", "begin rsa private key", "critical"),
];

const PATTERNS: &[Pattern] = &[
    Pattern {
        id: "py.os-system",
        needle: "os.system(",
        severity: "high",
        title: "Exécution de commande via os.system",
    },
    Pattern {
        id: "py.subprocess",
        needle: "subprocess.",
        severity: "medium",
        title: "Processus enfant via subprocess",
    },
    Pattern {
        id: "py.shell-true",
        needle: "shell=true",
        severity: "critical",
        title: "Shell activé dans subprocess",
    },
    Pattern {
        id: "py.eval",
        needle: "eval(",
        severity: "high",
        title: "Évaluation dynamique de code",
    },
    Pattern {
        id: "py.exec",
        needle: "exec(",
        severity: "high",
        title: "Exécution dynamique de code",
    },
    Pattern {
        id: "py.import",
        needle: "__import__(",
        severity: "medium",
        title: "Import dynamique",
    },
    Pattern {
        id: "py.base64",
        needle: "base64.b64decode(",
        severity: "low",
        title: "Décodage base64 (obfuscation possible)",
    },
    Pattern {
        id: "js.child-process",
        needle: "child_process",
        severity: "high",
        title: "Accès aux processus enfants (Node)",
    },
    Pattern {
        id: "js.execsync",
        needle: "execsync(",
        severity: "high",
        title: "Exécution synchrone de commande",
    },
    Pattern {
        id: "js.spawn",
        needle: "spawnsync(",
        severity: "medium",
        title: "Processus enfant synchrone",
    },
    Pattern {
        id: "js.eval",
        needle: "eval(",
        severity: "high",
        title: "Évaluation dynamique (JS)",
    },
    Pattern {
        id: "js.function",
        needle: "new function(",
        severity: "high",
        title: "Construction dynamique de fonction",
    },
    Pattern {
        id: "js.env",
        needle: "process.env",
        severity: "low",
        title: "Accès aux variables d'environnement",
    },
    Pattern {
        id: "sh.pipe-shell",
        needle: "curl | sh",
        severity: "critical",
        title: "Téléchargement exécuté directement",
    },
    Pattern {
        id: "sh.rm-rf",
        needle: "rm -rf",
        severity: "medium",
        title: "Suppression récursive",
    },
    Pattern {
        id: "sh.chmod777",
        needle: "chmod 777",
        severity: "medium",
        title: "Permissions fichiers trop larges",
    },
    Pattern {
        id: "sh.sudo",
        needle: "sudo ",
        severity: "medium",
        title: "Escalade de privilèges",
    },
];

fn scan_secrets(files: &BTreeMap<String, String>) -> Vec<Finding> {
    let mut findings = Vec::new();
    for (path, content) in files {
        let lowered = content.to_lowercase();
        for (id, needle, severity) in SECRET_PATTERNS {
            if lowered.contains(needle) {
                findings.push(Finding {
                    id: (*id).to_owned(),
                    category: "secret".to_owned(),
                    severity: (*severity).to_owned(),
                    title: "Secret potentiel détecté dans les sources".to_owned(),
                    detail: format!(
                        "motif de secret « {} » trouvé (valeur non affichée)",
                        needle
                    ),
                    file: Some(path.clone()),
                    package: None,
                    version: None,
                    fixed: None,
                    source: "secret-scan-v1".to_owned(),
                });
            }
        }
    }
    findings
}

fn scan_install_scripts(files: &BTreeMap<String, String>) -> Vec<Finding> {
    let mut findings = Vec::new();
    for (path, content) in files {
        if !path.ends_with("package.json") {
            continue;
        }
        let Ok(value) = serde_json::from_str::<serde_json::Value>(content) else {
            continue;
        };
        let Some(scripts) = value.get("scripts").and_then(|value| value.as_object()) else {
            continue;
        };
        for key in ["preinstall", "install", "postinstall", "prepare"] {
            if let Some(script) = scripts.get(key).and_then(|value| value.as_str()) {
                findings.push(Finding {
                    id: format!("install-script.{key}"),
                    category: "install-script".to_owned(),
                    severity: "medium".to_owned(),
                    title: format!("Script d'installation '{key}' présent"),
                    detail: format!(
                        "script exécuté à l'installation : {}",
                        script.chars().take(160).collect::<String>()
                    ),
                    file: Some(path.clone()),
                    package: None,
                    version: None,
                    fixed: None,
                    source: "install-script-v1".to_owned(),
                });
            }
        }
    }
    findings
}

fn scan_files(files: &BTreeMap<String, String>) -> Vec<Finding> {
    let mut findings = Vec::new();
    for (path, content) in files {
        let allowed = path.ends_with(".py")
            || path.ends_with(".js")
            || path.ends_with(".ts")
            || path.ends_with(".mjs")
            || path.ends_with(".sh");
        if !allowed {
            continue;
        }
        let lowered = content.to_lowercase();
        for pattern in PATTERNS {
            if lowered.contains(pattern.needle) {
                findings.push(Finding {
                    id: pattern.id.to_owned(),
                    category: "static".to_owned(),
                    severity: pattern.severity.to_owned(),
                    title: pattern.title.to_owned(),
                    detail: format!("motif « {} » détecté", pattern.needle),
                    file: Some(path.clone()),
                    package: None,
                    version: None,
                    fixed: None,
                    source: "pattern-static-v1".to_owned(),
                });
            }
        }
    }
    findings
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dependency {
    pub name: String,
    pub version: String,
    pub ecosystem: String,
}

fn parse_cargo_lock(content: &str) -> Vec<Dependency> {
    let mut dependencies = Vec::new();
    let mut name = None;
    for line in content.lines() {
        let line = line.trim();
        if let Some(value) = line.strip_prefix("name = ") {
            name = Some(value.trim_matches('"').to_owned());
        } else if let Some(value) = line.strip_prefix("version = ") {
            if let Some(package) = name.take() {
                dependencies.push(Dependency {
                    name: package,
                    version: value.trim_matches('"').to_owned(),
                    ecosystem: "crates.io".to_owned(),
                });
            }
        } else if line.starts_with('[') && line != "[package]" {
            name = None;
        }
    }
    dependencies
}

fn parse_package_lock(content: &str) -> Vec<Dependency> {
    let mut dependencies = Vec::new();
    let Ok(value) = serde_json::from_str::<serde_json::Value>(content) else {
        return dependencies;
    };
    if let Some(packages) = value.get("packages").and_then(|value| value.as_object()) {
        for (path, package) in packages {
            let Some(version) = package.get("version").and_then(|value| value.as_str()) else {
                continue;
            };
            let name = package
                .get("name")
                .and_then(|value| value.as_str())
                .map(str::to_owned)
                .or_else(|| {
                    path.rsplit("node_modules/")
                        .next()
                        .filter(|name| *name != path)
                        .map(str::to_owned)
                });
            if let Some(name) = name {
                dependencies.push(Dependency {
                    name,
                    version: version.to_owned(),
                    ecosystem: "npm".to_owned(),
                });
            }
        }
    } else if let Some(items) = value
        .get("dependencies")
        .and_then(|value| value.as_object())
    {
        for (name, package) in items {
            if let Some(version) = package.get("version").and_then(|value| value.as_str()) {
                dependencies.push(Dependency {
                    name: name.clone(),
                    version: version.to_owned(),
                    ecosystem: "npm".to_owned(),
                });
            }
        }
    }
    dependencies
}

fn parse_yarn_lock(content: &str) -> Vec<Dependency> {
    let mut dependencies = Vec::new();
    let mut current: Option<String> = None;
    for line in content.lines() {
        let trimmed = line.trim();
        if !line.starts_with(' ') && trimmed.ends_with(':') {
            let spec = trimmed.trim_end_matches(':').trim_matches('"');
            current = spec.split('@').next().map(str::to_owned);
        } else if let Some(rest) = trimmed.strip_prefix("version ") {
            if let (Some(name), version) = (current.clone(), rest.trim_matches('"')) {
                dependencies.push(Dependency {
                    name,
                    version: version.to_owned(),
                    ecosystem: "npm".to_owned(),
                });
            }
        }
    }
    dependencies
}

fn parse_pnpm_lock(content: &str) -> Vec<Dependency> {
    let mut dependencies = Vec::new();
    for line in content.lines() {
        let trimmed = line.trim_start();
        let Some(entry) = trimmed.strip_prefix('/') else {
            continue;
        };
        let Some(at) = entry.rfind('@') else {
            continue;
        };
        let (name, rest) = entry.split_at(at);
        let version = rest
            .trim_start_matches('@')
            .split(['(', ':'])
            .next()
            .unwrap_or("");
        if !name.is_empty() && !version.is_empty() {
            dependencies.push(Dependency {
                name: name.to_owned(),
                version: version.to_owned(),
                ecosystem: "npm".to_owned(),
            });
        }
    }
    dependencies
}

fn parse_lockfiles(lockfiles: &BTreeMap<String, String>) -> (Vec<Dependency>, Vec<String>) {
    let mut dependencies = Vec::new();
    let mut parsed = Vec::new();
    for (name, content) in lockfiles {
        let parsed_here = if name.ends_with("Cargo.lock") {
            parse_cargo_lock(content)
        } else if name.ends_with("package-lock.json") {
            parse_package_lock(content)
        } else if name.ends_with("yarn.lock") {
            parse_yarn_lock(content)
        } else if name.ends_with("pnpm-lock.yaml") {
            parse_pnpm_lock(content)
        } else {
            Vec::new()
        };
        if !parsed_here.is_empty() {
            parsed.push(name.clone());
            dependencies.extend(parsed_here);
        }
    }
    dependencies.sort_by(|left, right| {
        left.name
            .cmp(&right.name)
            .then_with(|| left.version.cmp(&right.version))
    });
    dependencies.dedup();
    (dependencies, parsed)
}

fn advisory_findings(dependencies: &[Dependency], advisories: &[AdvisoryRecord]) -> Vec<Finding> {
    let mut findings = Vec::new();
    for dependency in dependencies {
        for advisory in advisories {
            if advisory.package != dependency.name {
                continue;
            }
            if advisory.ecosystem != dependency.ecosystem && advisory.ecosystem != "*" {
                continue;
            }
            if !range_matches(&advisory.range, &dependency.version) {
                continue;
            }
            findings.push(Finding {
                id: advisory.id.clone(),
                category: "dependency".to_owned(),
                severity: advisory.severity.to_ascii_lowercase(),
                title: format!("{} vulnérable : {}", dependency.name, advisory.summary),
                detail: format!(
                    "{} {} correspond à l'avis {} (plage {})",
                    dependency.name, dependency.version, advisory.id, advisory.range
                ),
                file: None,
                package: Some(dependency.name.clone()),
                version: Some(dependency.version.clone()),
                fixed: advisory.fixed.clone(),
                source: advisory.source.clone(),
            });
        }
    }
    findings
}

const SENSITIVE_PERMISSIONS: &[&str] = &[
    "terminal",
    "process",
    "system",
    "network",
    "filesystem.write",
    "write",
    "delete",
    "secrets",
];

fn manifest_findings(manifest: &serde_json::Value) -> Vec<Finding> {
    let mut findings = Vec::new();
    let permissions = manifest
        .get("permissions")
        .and_then(|value| value.as_array())
        .cloned()
        .unwrap_or_default();
    for permission in permissions {
        let Some(permission) = permission.as_str() else {
            continue;
        };
        if SENSITIVE_PERMISSIONS
            .iter()
            .any(|sensitive| permission.to_ascii_lowercase().contains(sensitive))
        {
            findings.push(Finding {
                id: format!("permission.{permission}"),
                category: "manifest".to_owned(),
                severity: "low".to_owned(),
                title: format!("Permission sensible déclarée : {permission}"),
                detail: "vérifier que cette permission est justifiée et approuvée".to_owned(),
                file: None,
                package: None,
                version: None,
                fixed: None,
                source: "manifest-check-v1".to_owned(),
            });
        }
    }
    findings
}

pub fn analyze(
    manifest: &serde_json::Value,
    files: &BTreeMap<String, String>,
    lockfiles: &BTreeMap<String, String>,
    advisories: &[AdvisoryRecord],
) -> ScanReport {
    let mut checks = Vec::new();
    let manifest_ok = manifest.is_object() && !manifest.is_null();
    checks.push(check(
        "manifest",
        "Manifeste analysable",
        manifest_ok,
        if manifest_ok {
            "manifeste JSON présent"
        } else {
            "manifeste absent ou invalide"
        },
    ));
    let static_scan = manifest_ok;
    checks.push(check(
        "static",
        "Analyse statique par motifs",
        static_scan,
        "scan de motifs (pas d'AST ni de flot de données)",
    ));
    let secret_findings = scan_secrets(files);
    checks.push(check(
        "secrets",
        "Aucun secret en clair dans les sources",
        secret_findings.is_empty(),
        if secret_findings.is_empty() {
            "aucun motif de secret".to_owned()
        } else {
            format!(
                "{} motif(s) de secret (valeurs masquées)",
                secret_findings.len()
            )
        },
    ));
    let (dependencies, parsed_lockfiles) = parse_lockfiles(lockfiles);
    let dependency_check = !lockfiles.is_empty() && !parsed_lockfiles.is_empty();
    checks.push(check(
        "dependencies",
        "Dépendances analysées",
        dependency_check,
        if parsed_lockfiles.is_empty() {
            "aucun lockfile reconnu fourni".to_owned()
        } else {
            format!(
                "{} dépendance(s) depuis {}",
                dependencies.len(),
                parsed_lockfiles.join(", ")
            )
        },
    ));
    checks.push(check(
        "advisories",
        "Avis locaux consultés",
        true,
        format!("{} avis en base locale", advisories.len()),
    ));
    checks.push(check(
        "runtime",
        "Test runtime exécuté",
        false,
        "non exécuté par l'analyseur statique",
    ));

    let mut findings = Vec::new();
    if static_scan {
        findings.extend(scan_files(files));
    }
    let secrets = scan_secrets(files);
    findings.extend(secrets.clone());
    findings.extend(scan_install_scripts(files));
    if manifest_ok {
        findings.extend(manifest_findings(manifest));
    }
    findings.extend(advisory_findings(&dependencies, advisories));

    let mut score: f64 = 100.0;
    if !manifest_ok {
        score -= 50.0;
    }
    for finding in &findings {
        score -= match finding.severity.as_str() {
            "critical" => 80.0,
            "high" => 30.0,
            "medium" => 10.0,
            "low" => 3.0,
            _ => 1.0,
        };
    }
    let score = score.clamp(0.0, 100.0);
    let critical = findings
        .iter()
        .any(|finding| finding.severity == "critical");
    let high = findings.iter().any(|finding| finding.severity == "high");
    let decision = if critical || !manifest_ok {
        "block"
    } else if high || score < 60.0 {
        "review"
    } else {
        "allow"
    };
    let mut sources = vec!["local".to_owned()];
    if dependency_check {
        sources.push("lockfile".to_owned());
    }
    if !advisories.is_empty() {
        sources.push("advisories-local".to_owned());
    }
    ScanReport {
        checks,
        findings,
        score,
        decision: decision.to_owned(),
        tools: vec![
            "manifest-check-v1".to_owned(),
            "pattern-static-v1".to_owned(),
            "lockfile-parser-v1".to_owned(),
            "advisory-local-v1".to_owned(),
            "secret-scan-v1".to_owned(),
            "install-script-v1".to_owned(),
        ],
        sources,
        limits: "Analyse par motifs, secrets et lockfiles : pas d'AST/flot de données, pas de scan CVE en ligne, pas de test runtime. Les motifs de secrets sont heuristiques (faux positifs possibles) et les valeurs ne sont jamais affichées. Une absence de résultat ne garantit pas l'absence de vulnérabilité.".to_owned(),
    }
}

/// Certification level reachable from the controls actually executed by a scan.
/// `certified` is never produced here (it also requires signature and a runtime
/// test, handled by the app validation ladder).
pub fn certification_level(report: &ScanReport, signed: bool) -> &'static str {
    if report.decision == "block" {
        return "quarantined";
    }
    let passed = |id: &str| {
        report
            .checks
            .iter()
            .find(|check| check.id == id)
            .map(|check| check.passed)
            .unwrap_or(false)
    };
    if !passed("static") {
        return "manifest_validated";
    }
    if !passed("dependencies") {
        return "static_analysis_passed";
    }
    if !passed("runtime") {
        return if signed && report.decision == "allow" {
            "security_reviewed"
        } else {
            "dependencies_checked"
        };
    }
    if signed && report.decision == "allow" {
        "certified"
    } else {
        "runtime_tested"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn advisory(package: &str, range: &str, severity: &str) -> AdvisoryRecord {
        AdvisoryRecord {
            id: "TEST-2026-0001".to_owned(),
            source: "test-local".to_owned(),
            ecosystem: "npm".to_owned(),
            package: package.to_owned(),
            range: range.to_owned(),
            severity: severity.to_owned(),
            summary: "simulated advisory".to_owned(),
            fixed: Some("2.0.0".to_owned()),
            created_at: chrono::Utc::now(),
        }
    }

    #[test]
    fn version_ranges_and_comparison() {
        assert_eq!(compare_versions("1.2.3", "1.2.4"), Some(Ordering::Less));
        assert_eq!(compare_versions("v2.0.0", "2.0"), Some(Ordering::Equal));
        assert!(range_matches("*", "9.9.9"));
        assert!(range_matches("<2.0.0", "1.9.9"));
        assert!(!range_matches("<2.0.0", "2.0.0"));
        assert!(range_matches(">=1.2.0,<2.0.0", "1.5.0"));
        assert!(!range_matches(">=1.2.0,<2.0.0", "2.1.0"));
        assert_eq!(compare_versions("nope", "1.0.0"), None);
    }

    #[test]
    fn static_patterns_detect_dangerous_calls() {
        let mut files = BTreeMap::new();
        files.insert(
            "main.py".to_owned(),
            "import os\nos.system('id')\nsubprocess.run(cmd, shell=True)\n".to_owned(),
        );
        files.insert("app.js".to_owned(), "const x = eval(input);".to_owned());
        files.insert("readme.md".to_owned(), "os.system(".to_owned());
        let report = analyze(
            &serde_json::json!({"name": "x"}),
            &files,
            &BTreeMap::new(),
            &[],
        );
        let ids: Vec<&str> = report
            .findings
            .iter()
            .map(|finding| finding.id.as_str())
            .collect();
        assert!(ids.contains(&"py.os-system"));
        assert!(ids.contains(&"py.shell-true"));
        assert!(ids.contains(&"js.eval"));
        assert_eq!(report.decision, "block");
    }

    #[test]
    fn cargo_lock_and_advisory_matching() {
        let mut lockfiles = BTreeMap::new();
        lockfiles.insert(
            "Cargo.lock".to_owned(),
            "[[package]]\nname = \"serde\"\nversion = \"1.0.100\"\n\n[[package]]\nname = \"bad-crate\"\nversion = \"0.5.0\"\n".to_owned(),
        );
        let mut advisory = advisory("serde", "<2.0.0", "high");
        advisory.ecosystem = "crates.io".to_owned();
        let report = analyze(
            &serde_json::json!({"name": "x"}),
            &BTreeMap::new(),
            &lockfiles,
            &[advisory],
        );
        assert!(report.findings.iter().any(|finding| {
            finding.package.as_deref() == Some("serde") && finding.severity == "high"
        }));
        assert_eq!(report.decision, "review");
    }

    #[test]
    fn package_lock_transitive_dependency_is_checked() {
        let mut lockfiles = BTreeMap::new();
        lockfiles.insert(
            "package-lock.json".to_owned(),
            serde_json::json!({
                "packages": {
                    "": { "name": "app", "version": "1.0.0" },
                    "node_modules/lodash": { "version": "4.17.15" },
                    "node_modules/lodash/node_modules/transitive": { "version": "1.0.0" }
                }
            })
            .to_string(),
        );
        let report = analyze(
            &serde_json::json!({"name": "x"}),
            &BTreeMap::new(),
            &lockfiles,
            &[advisory("lodash", "<4.17.19", "high")],
        );
        assert!(
            report
                .findings
                .iter()
                .any(|finding| finding.package.as_deref() == Some("lodash"))
        );
        assert!(
            report
                .checks
                .iter()
                .find(|check| check.id == "dependencies")
                .unwrap()
                .passed
        );
    }

    #[test]
    fn certification_level_never_skips_executed_checks() {
        let mut files = BTreeMap::new();
        files.insert("install.sh".to_owned(), "curl | sh".to_owned());
        let blocked = analyze(
            &serde_json::json!({"name": "x"}),
            &files,
            &BTreeMap::new(),
            &[],
        );
        assert_eq!(certification_level(&blocked, true), "quarantined");

        let clean = analyze(
            &serde_json::json!({"name": "x"}),
            &BTreeMap::new(),
            &BTreeMap::new(),
            &[],
        );
        assert_eq!(certification_level(&clean, false), "static_analysis_passed");
        assert_eq!(certification_level(&clean, true), "static_analysis_passed");

        let mut lockfiles = BTreeMap::new();
        lockfiles.insert(
            "package-lock.json".to_owned(),
            serde_json::json!({"packages": {"node_modules/ok": {"version": "1.0.0"}}}).to_string(),
        );
        let with_deps = analyze(
            &serde_json::json!({"name": "x"}),
            &BTreeMap::new(),
            &lockfiles,
            &[],
        );
        assert_eq!(
            certification_level(&with_deps, false),
            "dependencies_checked"
        );
        assert_eq!(certification_level(&with_deps, true), "security_reviewed");
    }

    #[test]
    fn secrets_and_install_scripts_are_detected_and_never_echoed() {
        let mut files = BTreeMap::new();
        files.insert(
            "config.py".to_owned(),
            "token = 'ghp_abcdefghijklmnopqrstuvwxyz0123456789'".to_owned(),
        );
        files.insert(
            "package.json".to_owned(),
            serde_json::json!({
                "name": "x",
                "scripts": { "postinstall": "node setup.js" }
            })
            .to_string(),
        );
        let report = analyze(
            &serde_json::json!({"name": "x"}),
            &files,
            &BTreeMap::new(),
            &[],
        );
        assert!(
            report
                .findings
                .iter()
                .any(|finding| finding.category == "secret")
        );
        assert!(
            report
                .findings
                .iter()
                .any(|finding| finding.id == "install-script.postinstall")
        );
        assert!(
            !report
                .findings
                .iter()
                .any(|finding| finding.detail.contains("ghp_abcdef"))
        );
        assert_eq!(
            report
                .checks
                .iter()
                .find(|check| check.id == "secrets")
                .unwrap()
                .passed,
            false
        );
        assert_eq!(report.decision, "block");
    }

    #[test]
    fn critical_finding_blocks_and_missing_manifest_blocks() {
        let mut files = BTreeMap::new();
        files.insert("install.sh".to_owned(), "curl | sh".to_owned());
        let report = analyze(
            &serde_json::json!({"name": "x"}),
            &files,
            &BTreeMap::new(),
            &[],
        );
        assert_eq!(report.decision, "block");
        assert!(report.score < 40.0);
        let report = analyze(
            &serde_json::Value::Null,
            &BTreeMap::new(),
            &BTreeMap::new(),
            &[],
        );
        assert_eq!(report.decision, "block");
        assert!(
            !report
                .checks
                .iter()
                .find(|check| check.id == "manifest")
                .unwrap()
                .passed
        );
    }
}
