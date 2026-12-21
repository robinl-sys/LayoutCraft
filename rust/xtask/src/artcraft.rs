//! `cargo xtask artcraft [--online] [--repo <artcraft checkout>] [--check]`: keeps the practices LayoutCraft follows from
//! ArtCraft (docs/75-artcraft-practices.md) in view. `rust/artcraft.json` records the upstream repository, the reviewed commit
//! and date, and the upstream paths whose practice we watch. Without `--repo` or `--online` the command only checks that the
//! record is well formed (offline). With a local clone (`--repo`, or `ARTCRAFT_DIR`) it uses git to list the upstream commits
//! since the reviewed commit and which tracked paths changed. `--online` fetches a blobless clone into
//! `rust/target/artcraft-upstream` instead of needing a clone of your own. `--check` fails (exit 1) when a tracked path changed
//! or no longer exists; a weekly CI run uses `--online --check` as the reminder.
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use serde::{Deserialize, Serialize};

use crate::Outcome;

const MANIFEST: &str = "rust/artcraft.json";
const REPO_ENV: &str = "ARTCRAFT_DIR";
const UPSTREAM_CACHE: &str = "rust/target/artcraft-upstream";
const USAGE: &str = "usage: cargo xtask artcraft [--online] [--repo <artcraft checkout>] [--check]";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct Manifest {
    repository: String,
    reviewed: String,
    #[serde(rename = "reviewedDate")]
    reviewed_date: String,
    paths: Vec<Tracked>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct Tracked {
    path: String,
    what: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Change {
    path: String,
    what: String,
    commits: usize,
    latest: String,
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Options {
    online: bool,
    repo: Option<String>,
    check: bool,
}

fn parse_args(rest: &[&str]) -> Result<Options, String> {
    let mut options = Options::default();
    let mut i = 0;
    while i < rest.len() {
        match rest[i] {
            "--online" => options.online = true,
            "--check" => options.check = true,
            "--repo" => {
                i += 1;
                let path = rest.get(i).filter(|p| !p.is_empty()).ok_or_else(|| format!("--repo needs the path of an ArtCraft checkout\n\n{USAGE}"))?;
                options.repo = Some((*path).to_string());
            }
            other => return Err(format!("unknown argument `{other}`\n\n{USAGE}")),
        }
        i += 1;
    }
    Ok(options)
}

fn manifest_path(root: &Path) -> PathBuf {
    root.join(MANIFEST)
}

fn load_manifest(root: &Path) -> Result<Manifest, String> {
    let path = manifest_path(root);
    let text = fs::read_to_string(&path).map_err(|e| format!("could not read {}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{} is not valid JSON: {e}", path.display()))
}

fn is_commit_hash(text: &str) -> bool {
    text.len() == 40 && text.bytes().all(|b| b.is_ascii_hexdigit())
}

fn is_date(text: &str) -> bool {
    text.len() == 10 && text.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() })
}

/// A path relative to the upstream repository root, with `/` separators and no `.` or `..` part.
fn is_relative_path(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && !path.contains('\\')
        && path.split('/').all(|part| !part.is_empty() && part != "." && part != "..")
}

/// What is wrong with the record, without looking at the upstream repository (offline).
fn validate_manifest(manifest: &Manifest) -> Vec<String> {
    let mut findings = Vec::new();
    if manifest.repository.trim().is_empty() {
        findings.push("the manifest has no repository URL".to_string());
    }
    if !is_commit_hash(&manifest.reviewed) {
        findings.push(format!("the reviewed commit `{}` is not a full git commit hash", manifest.reviewed));
    }
    if !is_date(&manifest.reviewed_date) {
        findings.push(format!("the reviewed date `{}` is not a YYYY-MM-DD date", manifest.reviewed_date));
    }
    if manifest.paths.is_empty() {
        findings.push("the manifest lists no tracked paths".to_string());
    }
    let mut seen = BTreeSet::new();
    for tracked in &manifest.paths {
        if !is_relative_path(&tracked.path) {
            findings.push(format!("tracked path `{}` is not a relative path inside the upstream repository", tracked.path));
        }
        if !seen.insert(tracked.path.as_str()) {
            findings.push(format!("{} is listed twice in the manifest", tracked.path));
        }
        if tracked.what.trim().is_empty() {
            findings.push(format!("{}: the manifest does not say what is watched there", tracked.path));
        }
    }
    findings
}

fn git(repo: &Path, args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .output()
        .map_err(|e| format!("could not run git: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("git {} failed: {}", args.join(" "), stderr.trim()));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn short(commit: &str) -> &str {
    commit.get(..7).unwrap_or(commit)
}

/// A local ArtCraft clone: `--repo`, or `ARTCRAFT_DIR`, or (with `--online`) a blobless clone cached in `rust/target`.
fn open_repo(root: &Path, manifest: &Manifest, options: &Options) -> Result<Option<(PathBuf, String)>, String> {
    let chosen = options.repo.clone().or_else(|| std::env::var(REPO_ENV).ok().filter(|value| !value.trim().is_empty()));
    if let Some(path) = chosen {
        let path = PathBuf::from(path);
        if !path.is_dir() {
            return Err(format!("the ArtCraft checkout {} does not exist (or set {REPO_ENV} or use --online)", path.display()));
        }
        let head = git(&path, &["rev-parse", "HEAD"]).map_err(|e| format!("{} is not a git checkout of ArtCraft: {e}", path.display()))?;
        return Ok(Some((path, head)));
    }
    if !options.online {
        return Ok(None);
    }
    let cache = root.join(UPSTREAM_CACHE);
    if cache.join(".git").is_dir() {
        git(&cache, &["fetch", "--quiet", "--filter=blob:none", "origin"])?;
    } else {
        if let Some(parent) = cache.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("could not create {}: {e}", parent.display()))?;
        }
        let cache_text = cache.to_string_lossy().into_owned();
        let cloned = Command::new("git")
            .args(["clone", "--quiet", "--filter=blob:none", "--no-checkout", "--", &manifest.repository, &cache_text])
            .status()
            .map_err(|e| format!("could not run git: {e}"))?;
        if !cloned.success() {
            return Err(format!("could not clone {} (no network? use --repo <artcraft checkout>)", manifest.repository));
        }
    }
    let head = git(&cache, &["rev-parse", "origin/main"]).or_else(|_| git(&cache, &["rev-parse", "HEAD"]))?;
    Ok(Some((cache, head)))
}

fn has_commit(repo: &Path, commit: &str) -> bool {
    git(repo, &["cat-file", "-e", &format!("{commit}^{{commit}}")]).is_ok()
}

fn path_exists(repo: &Path, rev: &str, path: &str) -> bool {
    git(repo, &["cat-file", "-e", &format!("{rev}:{path}")]).is_ok()
}

fn count_commits(repo: &Path, from: &str, to: &str, path: &str) -> Result<usize, String> {
    let count = git(repo, &["rev-list", "--count", &format!("{from}..{to}"), "--", path])?;
    count.parse::<usize>().map_err(|_| format!("git gave an unexpected commit count `{count}`"))
}

fn latest_commit(repo: &Path, from: &str, to: &str, path: &str) -> String {
    git(repo, &["log", "-1", "--format=%cs %s", &format!("{from}..{to}"), "--", path]).unwrap_or_default()
}

fn tracked_changes(repo: &Path, manifest: &Manifest, from: &str, to: &str) -> Result<Vec<Change>, String> {
    let mut changes = Vec::new();
    for tracked in &manifest.paths {
        let commits = count_commits(repo, from, to, &tracked.path)?;
        if commits > 0 {
            changes.push(Change { path: tracked.path.clone(), what: tracked.what.clone(), commits, latest: latest_commit(repo, from, to, &tracked.path) });
        }
    }
    Ok(changes)
}

pub fn run(root: &Path, rest: &[&str]) -> Outcome {
    let options = parse_args(rest).map_err(|e| e.to_string())?;
    let manifest = load_manifest(root)?;
    let manifest_findings = validate_manifest(&manifest);
    for finding in &manifest_findings {
        eprintln!("FAIL {finding}");
    }
    println!("artcraft manifest: {MANIFEST}");
    println!("upstream: {} (reviewed {} on {})", manifest.repository, short(&manifest.reviewed), manifest.reviewed_date);
    println!("tracked practice paths ({}):", manifest.paths.len());
    for tracked in &manifest.paths {
        println!("  {}  ({})", tracked.path, tracked.what);
    }
    let mut outdated: Vec<String> = Vec::new();
    match open_repo(root, &manifest, &options) {
        Ok(None) => {
            if !options.check {
                println!("upstream not checked: pass --online, --repo <checkout> or set {REPO_ENV} to compare with the ArtCraft repository");
            }
        }
        Ok(Some((repo, head))) => {
            if !has_commit(&repo, &manifest.reviewed) {
                return Err(format!("the checkout {} does not have the reviewed commit {} (fetch it or use --online)", repo.display(), manifest.reviewed));
            }
            let date = git(&repo, &["show", "-s", "--format=%cs", &head]).unwrap_or_default();
            println!("upstream HEAD: {} ({})", short(&head), date);
            if head == manifest.reviewed {
                println!("upstream is at the reviewed commit: nothing new since {}.", manifest.reviewed_date);
            } else {
                let ahead = count_commits(&repo, &manifest.reviewed, &head, ".")?;
                println!("upstream moved: {ahead} commit(s) since the reviewed commit {}:", short(&manifest.reviewed));
                let log = git(&repo, &["log", "--oneline", "--no-decorate", "-12", &format!("{}..{head}", manifest.reviewed)])?;
                for line in log.lines().filter(|line| !line.trim().is_empty()) {
                    println!("  {line}");
                }
                if ahead > 12 {
                    println!("  ... and {} more (git -C <checkout> log {}..HEAD)", ahead - 12, short(&manifest.reviewed));
                }
                let missing: BTreeSet<&str> = manifest.paths.iter().filter(|tracked| !path_exists(&repo, &head, &tracked.path)).map(|tracked| tracked.path.as_str()).collect();
                for tracked in &manifest.paths {
                    if missing.contains(tracked.path.as_str()) {
                        println!("tracked path gone at upstream HEAD: {} ({})", tracked.path, tracked.what);
                        outdated.push(format!("tracked path `{}` no longer exists at upstream HEAD (rename or remove it in {MANIFEST})", tracked.path));
                    }
                }
                let changes: Vec<Change> = tracked_changes(&repo, &manifest, &manifest.reviewed, &head)?.into_iter().filter(|change| !missing.contains(change.path.as_str())).collect();
                if changes.is_empty() {
                    println!("no tracked practice path changed since the review.");
                } else {
                    println!("tracked practice paths changed since the review ({} of {}):", changes.len(), manifest.paths.len());
                    for change in &changes {
                        println!("  {}: {} commit(s) - latest: {} ({})", change.path, change.commits, change.latest, change.what);
                        outdated.push(format!("tracked path `{}` changed since the review ({} commit(s); latest: {})", change.path, change.commits, change.latest));
                    }
                }
                if outdated.is_empty() {
                    println!("upstream moved, but none of the tracked practice paths changed; update `reviewed` in {MANIFEST} when convenient.");
                } else {
                    println!("to update: read the changed paths (git -C <checkout> log / diff), adopt what fits in LayoutCraft and docs/75-artcraft-practices.md, set reviewed and reviewedDate in {MANIFEST}, then run `cargo xtask artcraft --online --check` and `cargo xtask provenance`.");
                }
            }
        }
        Err(error) => return Err(error),
    }
    if options.check {
        for finding in &outdated {
            eprintln!("OUT OF DATE {finding}");
        }
    }
    if !manifest_findings.is_empty() || (options.check && !outdated.is_empty()) {
        Ok(ExitCode::FAILURE)
    } else {
        Ok(ExitCode::SUCCESS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Manifest {
        Manifest {
            repository: "https://github.com/storytold/artcraft".to_string(),
            reviewed: "0fa1ff705541b2f0b7b0e321cee18609b40ddaf7".to_string(),
            reviewed_date: "2026-12-21".to_string(),
            paths: vec![Tracked { path: "AGENTS.md".to_string(), what: "agent rules".to_string() }],
        }
    }

    #[test]
    fn the_repository_manifest_is_well_formed_and_tracks_the_practice_files() {
        let root = crate::repo_root();
        let manifest = load_manifest(&root).expect("rust/artcraft.json");
        let findings = validate_manifest(&manifest);
        assert!(findings.is_empty(), "{}", findings.join("\n"));
        assert_eq!(manifest.repository, "https://github.com/storytold/artcraft");
        for expected in ["AGENTS.md", "CLAUDE.md", ".github/workflows", ".github/dependabot.yml", "ROADMAP.md"] {
            assert!(manifest.paths.iter().any(|tracked| tracked.path == expected), "the manifest should track {expected}");
        }
    }

    #[test]
    fn a_manifest_with_a_bad_repository_hash_date_or_path_is_reported() {
        assert!(validate_manifest(&sample()).is_empty());
        let mut bad = sample();
        bad.repository = String::new();
        bad.reviewed = "0fa1ff7".to_string();
        bad.reviewed_date = "21-12-2026".to_string();
        bad.paths = vec![
            Tracked { path: "../outside".to_string(), what: "bad".to_string() },
            Tracked { path: "/absolute".to_string(), what: "bad".to_string() },
            Tracked { path: "AGENTS.md".to_string(), what: String::new() },
            Tracked { path: "AGENTS.md".to_string(), what: "again".to_string() },
        ];
        let findings = validate_manifest(&bad);
        assert!(findings.iter().any(|finding| finding.contains("no repository URL")), "{findings:?}");
        assert!(findings.iter().any(|finding| finding.contains("full git commit hash")), "{findings:?}");
        assert!(findings.iter().any(|finding| finding.contains("YYYY-MM-DD")), "{findings:?}");
        assert_eq!(findings.iter().filter(|finding| finding.contains("relative path")).count(), 2, "{findings:?}");
        assert!(findings.iter().any(|finding| finding.contains("listed twice")), "{findings:?}");
        assert!(findings.iter().any(|finding| finding.contains("does not say what is watched")), "{findings:?}");
    }

    #[test]
    fn the_options_are_parsed_and_unknown_ones_refused() {
        assert_eq!(parse_args(&[]).ok(), Some(Options::default()));
        assert_eq!(parse_args(&["--online", "--check"]).ok(), Some(Options { online: true, repo: None, check: true }));
        assert_eq!(parse_args(&["--repo", "/tmp/artcraft"]).ok(), Some(Options { online: false, repo: Some("/tmp/artcraft".to_string()), check: false }));
        assert!(parse_args(&["--repo"]).is_err());
        assert!(parse_args(&["--nope"]).is_err());
    }
}
