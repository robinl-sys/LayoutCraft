//! `cargo xtask craft-libs [--online] [--repo <craft-libs checkout>] [--check]`: keeps the vendored craft-libs (and the review in
//! docs/51-craft-libs.md) up to date during development. `rust/craft-libs.json` records the upstream repository, the reviewed
//! commit and which commit each vendored crate was copied from. Without `--repo` or `--online` the command only checks that the
//! manifest, the vendored folders, their `Cargo.toml` headers and their `PROVENANCE.md` files agree (offline). With a local clone
//! (`--repo`, or `CRAFT_LIBS_DIR`) it uses git to list upstream commits since the reviewed commit, the vendored crates whose
//! upstream folder changed since they were copied, and the crates added to craft-libs since the review. `--online` fetches a
//! blobless clone into `rust/target/craft-libs-upstream` instead of needing a clone of your own. `--check` fails (exit 1) when
//! there is something to review; a weekly CI run uses `--online --check` as the reminder.
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use serde::{Deserialize, Serialize};

use crate::Outcome;

const MANIFEST: &str = "rust/craft-libs.json";
const REPO_ENV: &str = "CRAFT_LIBS_DIR";
const UPSTREAM_CACHE: &str = "rust/target/craft-libs-upstream";
const USAGE: &str = "usage: cargo xtask craft-libs [--online] [--repo <craft-libs checkout>] [--check]";

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Manifest {
    repository: String,
    reviewed: String,
    #[serde(rename = "reviewedDate")]
    reviewed_date: String,
    crates: Vec<Vendored>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Vendored {
    name: String,
    /// Path below `rust/`.
    path: String,
    /// Path of the crate in craft-libs, for example `crates/atomic`.
    upstream: String,
    commit: String,
    date: String,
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
                let path = rest.get(i).filter(|p| !p.is_empty()).ok_or_else(|| format!("--repo needs the path of a craft-libs checkout\n\n{USAGE}"))?;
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

/// What is wrong with the manifest or the vendored copies, without looking at the upstream repository (offline).
fn validate_manifest(root: &Path, manifest: &Manifest) -> Vec<String> {
    let rust = root.join("rust");
    let mut findings = Vec::new();
    if manifest.repository.trim().is_empty() {
        findings.push("the manifest has no repository URL".to_string());
    }
    if !is_commit_hash(&manifest.reviewed) {
        findings.push(format!("the reviewed commit `{}` is not a full git commit hash", manifest.reviewed));
    }
    if manifest.crates.is_empty() {
        findings.push("the manifest lists no vendored crates".to_string());
    }
    let mut names = BTreeSet::new();
    let mut paths = BTreeSet::new();
    for crate_ in &manifest.crates {
        if !names.insert(crate_.name.as_str()) {
            findings.push(format!("{} is listed twice in the manifest", crate_.name));
        }
        if !paths.insert(crate_.path.as_str()) {
            findings.push(format!("{} is listed twice in the manifest", crate_.path));
        }
        if !is_commit_hash(&crate_.commit) {
            findings.push(format!("{}: commit `{}` is not a full git commit hash", crate_.name, crate_.commit));
        }
        let folder = rust.join(&crate_.path);
        if !folder.is_dir() {
            findings.push(format!("{}: the vendored folder {} does not exist", crate_.name, crate_.path));
            continue;
        }
        let provenance = fs::read_to_string(folder.join("PROVENANCE.md")).unwrap_or_default();
        if !provenance.contains(&crate_.commit) {
            findings.push(format!("{}: PROVENANCE.md does not name the commit {}", crate_.name, crate_.commit));
        }
        let manifest_header = fs::read_to_string(folder.join("Cargo.toml")).unwrap_or_default();
        if !manifest_header.contains(&crate_.commit) {
            findings.push(format!("{}: Cargo.toml does not name the commit {} (its header comment should)", crate_.name, crate_.commit));
        }
    }
    if let Ok(entries) = fs::read_dir(rust.join("vendor")) {
        let mut unlisted: Vec<String> = entries
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
            .filter_map(|entry| entry.file_name().into_string().ok())
            .filter(|name| name.starts_with("craft-") && name != "craft-libs")
            .filter(|name| !manifest.crates.iter().any(|crate_| crate_.path == format!("vendor/{name}")))
            .collect();
        unlisted.sort();
        for name in unlisted {
            findings.push(format!("vendor/{name} is a vendored craft crate that is not listed in {MANIFEST}"));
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

/// A local craft-libs clone: `--repo`, or `CRAFT_LIBS_DIR`, or (with `--online`) a blobless clone cached in `rust/target`.
fn open_repo(root: &Path, manifest: &Manifest, options: &Options) -> Result<Option<(PathBuf, String)>, String> {
    let chosen = options.repo.clone().or_else(|| std::env::var(REPO_ENV).ok().filter(|value| !value.trim().is_empty()));
    if let Some(path) = chosen {
        let path = PathBuf::from(path);
        if !path.is_dir() {
            return Err(format!("the craft-libs checkout {} does not exist (or set {REPO_ENV} or use --online)", path.display()));
        }
        let head = git(&path, &["rev-parse", "HEAD"]).map_err(|e| format!("{} is not a git checkout of craft-libs: {e}", path.display()))?;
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
            return Err(format!("could not clone {} (no network? use --repo <craft-libs checkout>)", manifest.repository));
        }
    }
    let head = git(&cache, &["rev-parse", "origin/main"]).or_else(|_| git(&cache, &["rev-parse", "HEAD"]))?;
    Ok(Some((cache, head)))
}

fn has_commit(repo: &Path, commit: &str) -> bool {
    git(repo, &["cat-file", "-e", &format!("{commit}^{{commit}}")]).is_ok()
}

fn count_commits(repo: &Path, from: &str, to: &str, path: &str) -> Result<usize, String> {
    let count = git(repo, &["rev-list", "--count", &format!("{from}..{to}"), "--", path])?;
    count.parse::<usize>().map_err(|_| format!("git gave an unexpected commit count `{count}`"))
}

fn latest_commit(repo: &Path, from: &str, to: &str, path: &str) -> String {
    git(repo, &["log", "-1", "--format=%cs %s", &format!("{from}..{to}"), "--", path]).unwrap_or_default()
}

fn crate_dirs(repo: &Path, rev: &str) -> Result<BTreeSet<String>, String> {
    let text = git(repo, &["ls-tree", "-d", "--name-only", rev, "crates/"])?;
    Ok(text.lines().filter_map(|line| line.strip_prefix("crates/")).filter(|name| !name.is_empty()).map(str::to_string).collect())
}

pub fn run(root: &Path, rest: &[&str]) -> Outcome {
    let options = parse_args(rest).map_err(|e| e.to_string())?;
    let manifest = load_manifest(root)?;
    let mut findings = validate_manifest(root, &manifest);
    for finding in &findings {
        eprintln!("FAIL {finding}");
    }
    println!("craft-libs manifest: {MANIFEST}");
    println!("upstream: {} (reviewed {} on {})", manifest.repository, short(&manifest.reviewed), manifest.reviewed_date);
    let pinned_older = manifest.crates.iter().filter(|crate_| crate_.commit != manifest.reviewed).count();
    println!("vendored crates ({}):{}", manifest.crates.len(), if pinned_older > 0 { format!(" {pinned_older} pinned before the reviewed commit") } else { String::new() });
    for crate_ in &manifest.crates {
        println!("  {:<16} {}  ({}, {})  {}", crate_.name, short(&crate_.commit), crate_.date, crate_.upstream, if crate_.commit == manifest.reviewed { "at the reviewed commit" } else { "older than the review" });
    }
    let mut upstream_outdated = false;
    match open_repo(root, &manifest, &options) {
        Ok(None) => {
            if !options.check {
                println!("upstream not checked: pass --online, --repo <checkout> or set {REPO_ENV} to compare with the craft-libs repository");
            }
        }
        Ok(Some((repo, head))) => {
            if !has_commit(&repo, &manifest.reviewed) {
                findings.push(format!("the checkout {} does not have the reviewed commit {} (fetch it or use --online)", repo.display(), manifest.reviewed));
            } else {
                let date = git(&repo, &["show", "-s", "--format=%cs", &head]).unwrap_or_default();
                println!("upstream HEAD: {} ({})", short(&head), date);
                if head == manifest.reviewed {
                    println!("upstream is at the reviewed commit: nothing new since {}.", manifest.reviewed_date);
                } else {
                    upstream_outdated = true;
                    let ahead = count_commits(&repo, &manifest.reviewed, &head, ".")?;
                    println!("upstream moved: {ahead} commit(s) since the reviewed commit {}:", short(&manifest.reviewed));
                    let log = git(&repo, &["log", "--oneline", "--no-decorate", "-12", &format!("{}..{head}", manifest.reviewed)])?;
                    for line in log.lines().filter(|line| !line.trim().is_empty()) {
                        println!("  {line}");
                    }
                    if ahead > 12 {
                        println!("  ... and {} more (git -C <checkout> log {}..HEAD)", ahead - 12, short(&manifest.reviewed));
                    }
                    let before = crate_dirs(&repo, &manifest.reviewed)?;
                    let after = crate_dirs(&repo, &head)?;
                    let added: Vec<&String> = after.difference(&before).collect();
                    let removed: Vec<&String> = before.difference(&after).collect();
                    if !added.is_empty() {
                        println!("new craft-libs crates since the review ({}): {}", added.len(), added.iter().map(|name| format!("craft-{name}")).collect::<Vec<_>>().join(", "));
                    }
                    if !removed.is_empty() {
                        println!("crates gone since the review: {}", removed.iter().map(|name| format!("craft-{name}")).collect::<Vec<_>>().join(", "));
                    }
                }
                // Only changes after the reviewed commit need a new review. A crate pinned before the reviewed commit was
                // already compared with upstream up to that review; say how far behind it is, without asking for a review again.
                let mut crate_updates = Vec::new();
                let mut behind = Vec::new();
                for crate_ in &manifest.crates {
                    let after_review = count_commits(&repo, &manifest.reviewed, &head, &crate_.upstream)?;
                    if after_review > 0 {
                        crate_updates.push(format!(
                            "{}: {after_review} upstream commit(s) in {} since the review {} - latest: {}",
                            crate_.name,
                            crate_.upstream,
                            short(&manifest.reviewed),
                            latest_commit(&repo, &manifest.reviewed, &head, &crate_.upstream)
                        ));
                    } else if crate_.commit != manifest.reviewed {
                        let missed = count_commits(&repo, &crate_.commit, &manifest.reviewed, &crate_.upstream)?;
                        if missed > 0 {
                            behind.push(format!(
                                "{}: pinned at {} ({}), {missed} upstream commit(s) in {} up to the reviewed commit {}",
                                crate_.name,
                                short(&crate_.commit),
                                crate_.date,
                                crate_.upstream,
                                short(&manifest.reviewed)
                            ));
                        }
                    }
                }
                if !behind.is_empty() {
                    println!("vendored crates pinned before the reviewed commit ({}):", behind.len());
                    for line in &behind {
                        println!("  {line}");
                    }
                }
                if crate_updates.is_empty() {
                    println!("every vendored crate has its upstream folder as reviewed.");
                } else {
                    println!("vendored crates with upstream changes since the review ({}):", crate_updates.len());
                    for line in &crate_updates {
                        println!("  {line}");
                    }
                }
                if upstream_outdated || !crate_updates.is_empty() {
                    println!("to update: read the changes, copy the crate's source into rust/vendor/<crate>, update PROVENANCE.md, Cargo.toml and rust/craft-libs.json, then run `cargo xtask notices` and this check; record the review in docs/51-craft-libs.md.");
                }
                if options.check {
                    if upstream_outdated {
                        findings.push(format!("upstream craft-libs is at {}, not the reviewed {} (run cargo xtask craft-libs --online)", short(&head), short(&manifest.reviewed)));
                    }
                    for line in &crate_updates {
                        findings.push(format!("vendored crate has upstream changes: {}", line.split(" - latest:").next().unwrap_or(line)));
                    }
                }
            }
        }
        Err(error) => return Err(error),
    }
    if findings.is_empty() {
        Ok(ExitCode::SUCCESS)
    } else if options.check || !validate_manifest(root, &manifest).is_empty() {
        for finding in findings.iter().skip(validate_manifest(root, &manifest).len()) {
            eprintln!("OUT OF DATE {finding}");
        }
        Ok(ExitCode::FAILURE)
    } else {
        Ok(ExitCode::SUCCESS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::TempDir;

    fn sample(commit: &str) -> Manifest {
        Manifest {
            repository: "https://github.com/storytold/craft-libs".to_string(),
            reviewed: commit.to_string(),
            reviewed_date: "2026-12-21".to_string(),
            crates: vec![Vendored {
                name: "craft-atomic".to_string(),
                path: "vendor/craft-atomic".to_string(),
                upstream: "crates/atomic".to_string(),
                commit: commit.to_string(),
                date: "2026-12-21".to_string(),
            }],
        }
    }

    #[test]
    fn the_repository_manifest_agrees_with_every_vendored_crate() {
        let root = crate::repo_root();
        let manifest = load_manifest(&root).expect("rust/craft-libs.json");
        let findings = validate_manifest(&root, &manifest);
        assert!(findings.is_empty(), "{}", findings.join("\n"));
    }

    #[test]
    fn a_vendored_crate_whose_provenance_or_manifest_header_drifted_is_reported() {
        let commit = "f3256fdffe03129819bd9356f5beb941d574d2d8";
        let dir = TempDir::new();
        dir.write("rust/vendor/craft-atomic/Cargo.toml", format!("# at commit {commit}\n[package]\nname = \"craft-atomic\"\n").as_bytes());
        dir.write("rust/vendor/craft-atomic/PROVENANCE.md", format!("- Source: commit `{commit}`\n").as_bytes());
        let manifest = sample(commit);
        assert!(validate_manifest(dir.path(), &manifest).is_empty());
        dir.write("rust/vendor/craft-atomic/PROVENANCE.md", b"- Source: commit `something else`\n");
        let findings = validate_manifest(dir.path(), &manifest);
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert!(findings[0].contains("PROVENANCE.md does not name the commit"), "{findings:?}");
        dir.write("rust/vendor/craft-atomic/PROVENANCE.md", format!("- Source: commit `{commit}`\n").as_bytes());
        dir.write("rust/vendor/craft-extra/src/lib.rs", b"");
        let findings = validate_manifest(dir.path(), &manifest);
        assert!(findings.iter().any(|finding| finding.contains("vendor/craft-extra")), "{findings:?}");
    }

    #[test]
    fn the_options_are_parsed_and_unknown_ones_refused() {
        assert_eq!(parse_args(&[]).ok(), Some(Options::default()));
        assert_eq!(parse_args(&["--online", "--check"]).ok(), Some(Options { online: true, repo: None, check: true }));
        assert_eq!(parse_args(&["--repo", "/tmp/craft-libs"]).ok(), Some(Options { online: false, repo: Some("/tmp/craft-libs".to_string()), check: false }));
        assert!(parse_args(&["--repo"]).is_err());
        assert!(parse_args(&["--nope"]).is_err());
    }
}
