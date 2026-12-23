//! Times the everyday steps on generated drawings of 100, 500 and 2000 shapes with glued connectors: build, save, open, draw the page (SVG and
//! PNG at 0.5x, 1x and 2x), move a selection, undo. Prints a Markdown table (median of the runs) and, on Windows, the peak memory of the
//! process. `--pictures` measures generated picture-heavy drawings instead: a grid of embedded SVG pictures (each an SVG of 60 plain
//! shapes, drawn by this generator), timed for build, save, open, SVG and PNG at 0.5x, 1x and 2x, and peak memory.
//!
//! usage: cargo run --release -p layoutcraft-engine --example large_drawing_bench -- [--runs N] [--commands] [--pictures] [--json] [--write DIR] [sizes...]
//! `--json` prints one JSON object instead of the Markdown table: the platform, the flags, and for each size every run's sample (ms) and the
//! median, for keeping raw measurement data beside a write-up (docs/75-artcraft-practices.md, docs/07-known-gaps.md).
//! The drawing is built inside one page batch (`begin_batch`/`end_batch`, one undo step); `--commands` builds it one
//! command at a time instead. `--write DIR` writes the generated drawings as `.vsdx` files (our own writer) into DIR
//! and exits without timing, so the same public fixtures can be used with other programs or measurements.
//!
//! The drawings are made here (a grid of boxes with a label each, a connector from every box to the next; or the generated SVG pictures), so no
//! third-party file is used. Timing code lives in this example, not in the library (AGENTS.md rule 9).
use std::path::PathBuf;
use std::time::Instant;

use layoutcraft_engine::{Engine, EndTarget};
use serde_json::{json, Value};

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(|a, b| a.partial_cmp(b).unwrap());
    values[values.len() / 2]
}

fn build(count: usize, commands: bool) -> Engine {
    let mut engine = Engine::new();
    engine.new_blank(60.0, 60.0, false, "Page-1").unwrap();
    if !commands {
        engine.begin_batch(0).unwrap();
    }
    let columns = (count as f64).sqrt().ceil() as usize;
    let mut ids = Vec::with_capacity(count);
    for n in 0..count {
        let (column, row) = ((n % columns) as f64, (n / columns) as f64);
        let (x, y) = (1.0 + column * 1.2, 1.0 + row * 1.0);
        let id = engine.draw(0, 0, x, y, x + 0.8, y + 0.5).unwrap();
        engine.edit(0, 8, &format!("{id}\nBox {n}"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        ids.push(id);
    }
    for pair in ids.windows(2) {
        engine.add_connector_between(0, &EndTarget::Glue(pair[0].clone(), None), &EndTarget::Glue(pair[1].clone(), None)).unwrap();
    }
    if !commands {
        engine.end_batch().unwrap();
    }
    engine
}

/// An SVG picture of 60 plain shapes (rectangles, circles and triangles) in a 64 x 48 px box, generated here.
fn picture_svg() -> Vec<u8> {
    let mut svg = String::from(r#"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="48" viewBox="0 0 64 48">"#);
    for n in 0..60u32 {
        let (col, row) = (n % 10, n / 10);
        let (x, y) = (2.0 + col as f64 * 6.0, 2.0 + row as f64 * 7.0);
        match n % 3 {
            0 => svg.push_str(&format!(r##"<rect x="{x}" y="{y}" width="4.5" height="5" fill="#4472c4" stroke="#1f3864"/>"##)),
            1 => svg.push_str(&format!(r##"<circle cx="{}" cy="{}" r="2.3" fill="#ed7d31" stroke="#833c0b"/>"##, x + 2.25, y + 2.5)),
            _ => svg.push_str(&format!(r##"<polygon points="{x},{} {},{} {},{}" fill="#70ad47" stroke="#2f5818"/>"##, y + 5.0, x + 2.25, y, x + 4.5, y + 5.0)),
        }
    }
    svg.push_str("</svg>");
    svg.into_bytes()
}

/// A grid of `count` embedded SVG pictures (one undo step each, as drops are).
fn build_pictures(count: usize, picture: &[u8]) -> Engine {
    let mut engine = Engine::new();
    engine.new_blank(60.0, 60.0, false, "Page-1").unwrap();
    let columns = (count as f64).sqrt().ceil() as usize;
    for n in 0..count {
        let (column, row) = ((n % columns) as f64, (n / columns) as f64);
        engine.place_picture(0, picture, 1.0 + column * 1.0, 1.0 + row * 0.8).unwrap();
    }
    engine
}

#[cfg(windows)]
fn peak_memory_mb() -> f64 {
    #[repr(C)]
    struct Counters {
        size: u32,
        page_faults: u32,
        peak_working_set: usize,
        rest: [usize; 7],
    }
    extern "system" {
        fn GetCurrentProcess() -> isize;
        fn K32GetProcessMemoryInfo(process: isize, counters: *mut Counters, size: u32) -> i32;
    }
    let mut counters = Counters { size: std::mem::size_of::<Counters>() as u32, page_faults: 0, peak_working_set: 0, rest: [0; 7] };
    // SAFETY: the structure has the layout of PROCESS_MEMORY_COUNTERS (cb, PageFaultCount, then seven size_t fields) and `size` says so.
    unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, counters.size) };
    counters.peak_working_set as f64 / 1_048_576.0
}

#[cfg(not(windows))]
fn peak_memory_mb() -> f64 {
    f64::NAN
}

fn main() {
    let mut runs = 3usize;
    let mut sizes = Vec::new();
    let mut commands = false;
    let mut pictures = false;
    let mut json_out = false;
    let mut write_dir: Option<PathBuf> = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--runs" {
            runs = args.next().and_then(|n| n.parse().ok()).unwrap_or(3);
        } else if arg == "--commands" {
            commands = true;
        } else if arg == "--pictures" {
            pictures = true;
        } else if arg == "--json" {
            json_out = true;
        } else if arg == "--write" {
            write_dir = args.next().map(PathBuf::from);
        } else if let Ok(n) = arg.parse::<usize>() {
            sizes.push(n);
        }
    }
    if sizes.is_empty() {
        sizes = if pictures { vec![100, 300] } else { vec![100, 500, 2000] };
    }
    if let Some(dir) = &write_dir {
        std::fs::create_dir_all(dir).unwrap();
        if pictures {
            let picture = picture_svg();
            for &count in &sizes {
                let engine = build_pictures(count, &picture);
                let bytes = engine.export().unwrap();
                let path = dir.join(format!("pictures-{count}.vsdx"));
                std::fs::write(&path, &bytes).unwrap();
                println!("{} ({} bytes)", path.display(), bytes.len());
            }
            return;
        }
        for &count in &sizes {
            let engine = build(count, false);
            let bytes = engine.export().unwrap();
            let path = dir.join(format!("large-{count}.vsdx"));
            std::fs::write(&path, &bytes).unwrap();
            println!("{} ({} bytes)", path.display(), bytes.len());
        }
        return;
    }
    if pictures {
        if !json_out {
            println!("| pictures | build s | save ms | open ms | svg ms | png 0.5x ms | png 1x ms | png 2x ms | peak MB |");
            println!("|---:|---:|---:|---:|---:|---:|---:|---:|---:|");
        }
        let mut results: Vec<Value> = Vec::new();
        let picture = picture_svg();
        for count in sizes {
            let start = Instant::now();
            let engine = build_pictures(count, &picture);
            let build_s = start.elapsed().as_secs_f64();
            let (mut save, mut open, mut svg, mut half, mut one, mut two) = (vec![], vec![], vec![], vec![], vec![], vec![]);
            let time = |f: &mut dyn FnMut()| {
                let start = Instant::now();
                f();
                start.elapsed().as_secs_f64() * 1000.0
            };
            for _ in 0..runs {
                let mut bytes = Vec::new();
                save.push(time(&mut || bytes = engine.export().unwrap().to_vec()));
                open.push(time(&mut || {
                    let mut other = Engine::new();
                    other.open(bytes.clone()).unwrap();
                }));
                svg.push(time(&mut || {
                    engine.svg(0, false).unwrap().unwrap();
                }));
                half.push(time(&mut || {
                    engine.png(0, 0.5).unwrap().unwrap();
                }));
                one.push(time(&mut || {
                    engine.png(0, 1.0).unwrap().unwrap();
                }));
                two.push(time(&mut || {
                    engine.png(0, 2.0).unwrap().unwrap();
                }));
            }
            let peak = peak_memory_mb();
            let record = json!({
                "kind": "pictures",
                "count": count,
                "build_s": build_s,
                "samples_ms": {"save": save, "open": open, "svg": svg, "png_half": half, "png_one": one, "png_two": two},
                "medians_ms": {"save": median(save.clone()), "open": median(open.clone()), "svg": median(svg.clone()), "png_half": median(half.clone()), "png_one": median(one.clone()), "png_two": median(two.clone())},
                "peak_mb": peak,
            });
            if json_out {
                results.push(record);
            } else {
                println!(
                    "| {count} | {build_s:.1} | {:.0} | {:.0} | {:.0} | {:.0} | {:.0} | {:.0} | {:.0} |",
                    median(save), median(open), median(svg), median(half), median(one), median(two), peak
                );
            }
        }
        if json_out {
            println!("{}", raw_json(true, commands, runs, results));
        }
        return;
    }
    if !json_out {
        println!("| shapes | build s | save ms | open ms | svg ms | png 0.5x ms | png 1x ms | png 2x ms | move 10 ms | undo ms | peak MB |");
        println!("|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|");
    }
    let mut results: Vec<Value> = Vec::new();
    for count in sizes {
        let start = Instant::now();
        let mut engine = build(count, commands);
        let build_s = start.elapsed().as_secs_f64();
        let (mut save, mut open, mut svg, mut half, mut one, mut two, mut moved, mut undo) = (vec![], vec![], vec![], vec![], vec![], vec![], vec![], vec![]);
        let time = |f: &mut dyn FnMut()| {
            let start = Instant::now();
            f();
            start.elapsed().as_secs_f64() * 1000.0
        };
        for _ in 0..runs {
            let mut bytes = Vec::new();
            save.push(time(&mut || bytes = engine.export().unwrap().to_vec()));
            open.push(time(&mut || {
                let mut other = Engine::new();
                other.open(bytes.clone()).unwrap();
            }));
            svg.push(time(&mut || {
                engine.svg(0, false).unwrap().unwrap();
            }));
            half.push(time(&mut || {
                engine.png(0, 0.5).unwrap().unwrap();
            }));
            one.push(time(&mut || {
                engine.png(0, 1.0).unwrap().unwrap();
            }));
            two.push(time(&mut || {
                engine.png(0, 2.0).unwrap().unwrap();
            }));
            let ids: Vec<String> = (1..=10).map(|n| n.to_string()).collect();
            moved.push(time(&mut || engine.edit(0, 5, &ids.join("\n"), 0.1, 0.0, 0.0, 0.0, 0).unwrap()));
            undo.push(time(&mut || {
                engine.undo().unwrap();
            }));
        }
        let peak = peak_memory_mb();
        let record = json!({
            "kind": "shapes",
            "count": count,
            "build_s": build_s,
            "samples_ms": {"save": save, "open": open, "svg": svg, "png_half": half, "png_one": one, "png_two": two, "move_10": moved, "undo": undo},
            "medians_ms": {"save": median(save.clone()), "open": median(open.clone()), "svg": median(svg.clone()), "png_half": median(half.clone()), "png_one": median(one.clone()), "png_two": median(two.clone()), "move_10": median(moved.clone()), "undo": median(undo.clone())},
            "peak_mb": peak,
        });
        if json_out {
            results.push(record);
        } else {
            println!(
                "| {count} | {build_s:.1} | {:.0} | {:.0} | {:.0} | {:.0} | {:.0} | {:.0} | {:.0} | {:.0} | {:.0} |",
                median(save), median(open), median(svg), median(half), median(one), median(two), median(moved), median(undo), peak
            );
        }
    }
    if json_out {
        println!("{}", raw_json(false, commands, runs, results));
    }
}

/// The raw measurement document printed by `--json`: the platform, the flags and every recorded size's samples and medians.
fn raw_json(pictures: bool, commands: bool, runs: usize, results: Vec<Value>) -> String {
    let document = json!({
        "bench": "large_drawing_bench",
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "pictures": pictures,
        "commands": commands,
        "runs": runs,
        "results": results,
    });
    serde_json::to_string_pretty(&document).unwrap_or_else(|_| "{}".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_raw_json_keeps_every_sample_and_the_median_of_each_step() {
        let samples = vec![1.0, 3.0, 2.0];
        let results = vec![json!({
            "kind": "shapes",
            "count": 10,
            "samples_ms": {"save": samples.clone()},
            "medians_ms": {"save": median(samples.clone())},
        })];
        let parsed: Value = serde_json::from_str(&raw_json(false, false, 3, results)).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(parsed["bench"], "large_drawing_bench");
        assert_eq!(parsed["os"], std::env::consts::OS);
        assert_eq!(parsed["pictures"], json!(false));
        assert_eq!(parsed["runs"], json!(3));
        assert_eq!(parsed["results"][0]["samples_ms"]["save"].as_array().map(Vec::len), Some(3));
        assert_eq!(parsed["results"][0]["medians_ms"]["save"], json!(2.0));
        let pictures = vec![json!({"kind": "pictures", "count": 100, "samples_ms": {"png_one": [4.0, 5.0, 6.0]}, "medians_ms": {"png_one": 5.0}})];
        let parsed: Value = serde_json::from_str(&raw_json(true, true, 3, pictures)).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((parsed["pictures"].clone(), parsed["commands"].clone()), (json!(true), json!(true)));
        assert_eq!(parsed["results"][0]["medians_ms"]["png_one"], json!(5.0));
    }
}
