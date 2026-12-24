//! Batch documentation publish on the command line (docs/86-bpmn-model-docs.md, BP-60/BP-80 slice):
//! `layoutcraft-app --publish-doc <file>... --out <folder> [--format ...] [--style ...] [--title ...]`.
//! This is a desktop host entry point like `--mcp`; the document bytes come from
//! `Engine::bpmn_model_documentation_export`. Each input is published to `<out>/<stem>.<ext>` (all pages, all elements) and
//! `<out>/publish.log` records every file and the summary. One failing input does not stop the others. No window is opened.

use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};

use layoutcraft_engine::bpmn_model_docs::{BpmnModelDocFormat, BpmnModelDocOptions, BpmnModelDocStyle, MODEL_DOC_STYLES};
use layoutcraft_engine::Engine;

pub(crate) const PUBLISH_DOC_FLAG: &str = "--publish-doc";

pub(crate) const USAGE: &str = "Publish model-wide BPMN documentation for one or more files without a window.

Usage: layoutcraft-app --publish-doc <file>... --out <folder> [--format html|pdf|docx|csv|xlsx] [--style default|classic | --style-file <json>] [--title <text>]

Inputs are .bpmn, .bpm (read-only), .xpdl (read-only) or .vsdx or .layoutcraft.json files. Each is published to
<folder>/<name>.<ext> with all pages and all elements in the chosen format (default html),
built-in style (default default) or user style JSON file (--style-file, see docs/86) and
optional title (default the drawing's name). Give --style or --style-file, not both.
<folder>/publish.log records every file and the summary; one failing file does not stop the
others. Exit codes: 0 all published, 1 one or more files failed, 2 usage or output folder error.
";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PublishRequest {
    pub inputs: Vec<PathBuf>,
    pub out: PathBuf,
    pub format: BpmnModelDocFormat,
    pub style: String,
    pub style_file: Option<PathBuf>,
    pub title: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Parsed {
    Run(PublishRequest),
    Help,
}

pub(crate) struct PublishSummary {
    pub published: usize,
    pub failed: usize,
}

fn option_value(args: &[String], index: &mut usize, inline: Option<&str>, flag: &str) -> Result<String, String> {
    if let Some(value) = inline {
        return Ok(value.to_string());
    }
    *index += 1;
    args.get(*index).cloned().ok_or_else(|| format!("{flag} needs a value"))
}

/// Reads the arguments of `layoutcraft-app --publish-doc ...` (the first string is the program name).
pub(crate) fn parse_args(args: &[String]) -> Result<Parsed, String> {
    let mut seen = false;
    let mut inputs: Vec<PathBuf> = Vec::new();
    let mut out: Option<PathBuf> = None;
    let mut format_name = "html".to_string();
    let mut style = "default".to_string();
    let mut style_given = false;
    let mut style_file: Option<PathBuf> = None;
    let mut title: Option<String> = None;
    let mut index = 1usize;
    while index < args.len() {
        let arg = &args[index];
        if arg == PUBLISH_DOC_FLAG {
            seen = true;
            index += 1;
            continue;
        }
        if arg == "--help" || arg == "-h" {
            return Ok(Parsed::Help);
        }
        let (flag, inline) = match arg.split_once('=') {
            Some((flag, value)) if flag.starts_with("--") => (flag, Some(value)),
            _ => (arg.as_str(), None),
        };
        match flag {
            "--out" => {
                let value = option_value(args, &mut index, inline, "--out")?;
                if value.trim().is_empty() {
                    return Err("--out needs a folder".to_string());
                }
                out = Some(PathBuf::from(value));
            }
            "--format" => format_name = option_value(args, &mut index, inline, "--format")?,
            "--style" => {
                style = option_value(args, &mut index, inline, "--style")?;
                style_given = true;
            }
            "--style-file" => {
                let value = option_value(args, &mut index, inline, "--style-file")?;
                if value.trim().is_empty() {
                    return Err("--style-file needs a file path".to_string());
                }
                style_file = Some(PathBuf::from(value));
            }
            "--title" => title = Some(option_value(args, &mut index, inline, "--title")?),
            _ if flag.starts_with("--") => return Err(format!("unknown option \"{arg}\"")),
            _ => {
                if arg.is_empty() {
                    return Err("an input file path is empty".to_string());
                }
                inputs.push(PathBuf::from(arg));
            }
        }
        index += 1;
    }
    if !seen {
        return Err(format!("{PUBLISH_DOC_FLAG} is required"));
    }
    if inputs.is_empty() {
        return Err("give at least one input file after --publish-doc".to_string());
    }
    let Some(out) = out else {
        return Err("--out <folder> is required".to_string());
    };
    let format = BpmnModelDocFormat::parse(&format_name)?;
    if style_given && style_file.is_some() {
        return Err("give --style or --style-file, not both".to_string());
    }
    let style = style.trim().to_string();
    if style_file.is_none() && !MODEL_DOC_STYLES.contains(&style.as_str()) {
        return Err(format!("unknown documentation style \"{style}\" (use default or classic)"));
    }
    let title = title.map(|value| value.trim().to_string()).filter(|value| !value.is_empty());
    Ok(Parsed::Run(PublishRequest { inputs, out, format, style, style_file, title }))
}

fn stem_of(input: &Path) -> String {
    let file_name = input.file_name().map(|name| name.to_string_lossy().to_string()).unwrap_or_default();
    let lower = file_name.to_ascii_lowercase();
    let raw = if lower.ends_with(".layoutcraft.json") {
        &file_name[..file_name.len() - ".layoutcraft.json".len()]
    } else {
        input.file_stem().and_then(|stem| stem.to_str()).unwrap_or("")
    };
    let stem = raw.trim().trim_end_matches('.').trim();
    if stem.is_empty() || stem.starts_with('.') {
        "documentation".to_string()
    } else {
        stem.to_string()
    }
}

fn publish_one(input: &Path, request: &PublishRequest, custom_style: Option<&BpmnModelDocStyle>, outputs: &mut HashSet<PathBuf>) -> Result<(PathBuf, usize), String> {
    let metadata = std::fs::metadata(input).map_err(|error| format!("could not read the file: {error}"))?;
    if !metadata.is_file() {
        return Err("not a file".to_string());
    }
    let bytes = std::fs::read(input).map_err(|error| format!("could not read the file: {error}"))?;
    let file_name = input.file_name().map(|name| name.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    let stem = stem_of(input);
    let mut engine = Engine::new();
    if file_name.ends_with(".layoutcraft.json") {
        engine.open_model_json(&bytes)?;
    } else {
        match input.extension().and_then(|ext| ext.to_str()).map(str::to_ascii_lowercase).as_deref() {
            Some("bpmn") | Some("bpm") => {
                let folder = input.parent().filter(|folder| !folder.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
                let mut load = |location: &str| std::fs::read(folder.join(location)).map_err(|error| error.to_string());
                engine.import_bpmn_linked(&bytes, &stem, &mut load)?;
            }
            Some("xpdl") => {
                engine.import_xpdl(&bytes, &stem)?;
            }
            Some("vsdx") => engine.open(bytes)?,
            _ => return Err("give a .bpmn, .bpm, .xpdl, .vsdx or .layoutcraft.json file".to_string()),
        }
    }
    let options = BpmnModelDocOptions { pages: None, title: request.title.clone(), style: request.style.clone(), custom_style: custom_style.cloned(), elements: Vec::new() };
    let made = engine.bpmn_model_documentation_export(request.format, &options)?;
    let output = request.out.join(format!("{stem}.{}", made.extension));
    if !outputs.insert(output.clone()) {
        return Err(format!("the output {} is already used by another input in this run", output.display()));
    }
    craft_atomic::atomic_write(&output, &made.bytes).map_err(|error| format!("could not write {}: {error}", output.display()))?;
    Ok((output, made.pages))
}

/// Publishes every input, writes `<out>/publish.log` and returns the counts. A missing output folder is created.
pub(crate) fn run(request: &PublishRequest) -> Result<PublishSummary, String> {
    let custom_style = match &request.style_file {
        Some(path) => {
            let text = std::fs::read_to_string(path).map_err(|error| format!("could not read the style file {}: {error}", path.display()))?;
            Some(BpmnModelDocStyle::parse_json(&text)?)
        }
        None => None,
    };
    std::fs::create_dir_all(&request.out).map_err(|error| format!("could not create the output folder {}: {error}", request.out.display()))?;
    let mut log = String::new();
    let (mut published, mut failed) = (0usize, 0usize);
    let mut outputs: HashSet<PathBuf> = HashSet::new();
    for input in &request.inputs {
        match publish_one(input, request, custom_style.as_ref(), &mut outputs) {
            Ok((output, pages)) => {
                published += 1;
                log.push_str(&format!("OK\t{}\t->\t{}\t{} page(s)\t{}\n", input.display(), output.display(), pages, request.format.name()));
            }
            Err(error) => {
                failed += 1;
                log.push_str(&format!("ERROR\t{}\t{}\n", input.display(), error));
            }
        }
    }
    log.push_str(&format!("Summary: {published} published, {failed} failed\n"));
    let log_path = request.out.join("publish.log");
    craft_atomic::atomic_write(&log_path, log.as_bytes()).map_err(|error| format!("could not write the log {}: {error}", log_path.display()))?;
    Ok(PublishSummary { published, failed })
}

/// Runs the command line mode and returns the process exit code: 0 all published, 1 some failed, 2 usage or output folder error.
pub(crate) fn run_from_args(args: &[String]) -> i32 {
    match parse_args(args) {
        Ok(Parsed::Help) => {
            let _ = write!(std::io::stdout(), "{USAGE}");
            0
        }
        Err(error) => {
            let _ = writeln!(std::io::stderr(), "{error}\n\n{USAGE}");
            2
        }
        Ok(Parsed::Run(request)) => match run(&request) {
            Ok(summary) => {
                let _ = writeln!(
                    std::io::stdout(),
                    "Published {} file(s), {} failed. Log: {}",
                    summary.published,
                    summary.failed,
                    request.out.join("publish.log").display()
                );
                if summary.failed == 0 { 0 } else { 1 }
            }
            Err(error) => {
                let _ = writeln!(std::io::stderr(), "{error}");
                2
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        std::iter::once("layoutcraft-app".to_string()).chain(list.iter().map(|value| value.to_string())).collect()
    }

    #[test]
    fn parse_reads_inputs_formats_styles_and_title() {
        let parsed = parse_args(&args(&["--publish-doc", "one.bpmn", "two.vsdx", "--out=docs", "--format", "PDF", "--style=classic", "--title", "My Report"])).unwrap();
        let Parsed::Run(request) = parsed else { panic!("expected a run") };
        assert_eq!(request.inputs, [PathBuf::from("one.bpmn"), PathBuf::from("two.vsdx")]);
        assert_eq!(request.out, PathBuf::from("docs"));
        assert_eq!(request.format, BpmnModelDocFormat::Pdf);
        assert_eq!(request.style, "classic");
        assert_eq!(request.title.as_deref(), Some("My Report"));
        let defaults = parse_args(&args(&["--publish-doc", "one.bpmn", "--out", "docs"])).unwrap();
        let Parsed::Run(request) = defaults else { panic!("expected a run") };
        assert_eq!(request.format, BpmnModelDocFormat::Html);
        assert_eq!(request.style, "default");
        assert!(request.style_file.is_none());
        assert!(request.title.is_none());
        let with_file = parse_args(&args(&["--publish-doc", "one.bpmn", "--out", "docs", "--style-file", "brand.json"])).unwrap();
        let Parsed::Run(request) = with_file else { panic!("expected a run") };
        assert_eq!(request.style_file, Some(PathBuf::from("brand.json")));
        assert!(matches!(parse_args(&args(&["--publish-doc", "--help"])).unwrap(), Parsed::Help));
    }

    #[test]
    fn parse_refuses_missing_values_bad_formats_and_unknown_options() {
        assert!(parse_args(&args(&["--publish-doc", "one.bpmn"])).unwrap_err().contains("--out"));
        assert!(parse_args(&args(&["--publish-doc", "--out", "docs"])).unwrap_err().contains("at least one input"));
        assert!(parse_args(&args(&["--publish-doc", "one.bpmn", "--out"])).unwrap_err().contains("needs a value"));
        assert!(parse_args(&args(&["--publish-doc", "one.bpmn", "--out", "docs", "--format", "doc"])).unwrap_err().contains("unknown documentation format"));
        assert!(parse_args(&args(&["--publish-doc", "one.bpmn", "--out", "docs", "--style", "neon"])).unwrap_err().contains("unknown documentation style"));
        assert!(parse_args(&args(&["--publish-doc", "one.bpmn", "--out", "docs", "--wat"])).unwrap_err().contains("unknown option"));
        assert!(parse_args(&args(&["--publish-doc", "one.bpmn", "--out", "docs", "--style", "classic", "--style-file", "brand.json"])).unwrap_err().contains("not both"));
        assert!(parse_args(&args(&["--publish-doc", "one.bpmn", "--out", "docs", "--style-file"])).unwrap_err().contains("needs a value"));
        assert!(parse_args(&args(&["--publish-doc", "one.bpmn", "--out", "docs", "--style-file", " "])).unwrap_err().contains("file path"));
        assert!(parse_args(&args(&["one.bpmn", "--out", "docs"])).unwrap_err().contains("--publish-doc"));
    }

    #[test]
    fn output_stems_strip_layoutcraft_json_and_guard_empty_names() {
        assert_eq!(stem_of(Path::new("a/plan.layoutcraft.json")), "plan");
        assert_eq!(stem_of(Path::new("a/order.bpmn")), "order");
        assert_eq!(stem_of(Path::new("a/.bpmn")), "documentation");
    }
}
