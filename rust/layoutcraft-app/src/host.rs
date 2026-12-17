//! The services the app takes from the machine it runs on, in one place so that the browser build (`docs/71-browser-host.md`) has an
//! equivalent for each and the rest of the app does not ask "which platform?".
//!
//! Stage 2 of that plan. What is here: the wall clock and dropped files. What the other services do in the browser, and why they need no
//! code here yet:
//! - Settings and recent files (`settings.rs`): `settings::file` answers `None` when there is no folder (no `APPDATA`, no `HOME`, no program
//!   path, as in the browser); the app then remembers nothing between runs and says so. Stage 3 stores them in the browser instead.
//! - File dialogs (`main.rs`, `file_dialog`): placeholders that choose nothing until stage 3.
//! - Clipboard and theme: `egui` and `eframe` provide both in the browser.
//! - The title bar: the browser draws the page, so there is no window to draw a title bar or window buttons for (`titlebar::own_title_bar`).
use std::path::PathBuf;
use std::time::SystemTime;

/// The wall clock. `SystemTime::now()` panics in the browser; there the time comes from the page's `Date`.
pub(crate) fn now() -> SystemTime {
    #[cfg(not(target_arch = "wasm32"))]
    {
        SystemTime::now()
    }
    #[cfg(target_arch = "wasm32")]
    {
        SystemTime::UNIX_EPOCH + std::time::Duration::from_millis(js_sys::Date::now().max(0.0) as u64)
    }
}

/// The files dropped on the window in this frame. On the desktop they are paths to read. In the browser a path is only a name: the
/// contents are read in the background (the browser reads files asynchronously) and come back through [`finished_reads`], so this list is
/// empty there.
pub(crate) fn dropped_paths(ctx: &eframe::egui::Context) -> Vec<PathBuf> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        ctx.input(|input| input.raw.dropped_files.iter().map(|file| file.path().to_path_buf()).collect())
    }
    #[cfg(target_arch = "wasm32")]
    {
        let dropped = ctx.input(|input| input.raw.dropped_files.clone());
        for file in dropped {
            let ctx = ctx.clone();
            wasm_bindgen_futures::spawn_local(async move {
                let name = file.path().to_path_buf();
                let bytes = file.bytes_async().await;
                READY.with(|ready| ready.borrow_mut().push((name, bytes)));
                ctx.request_repaint();
            });
        }
        Vec::new()
    }
}

#[cfg(target_arch = "wasm32")]
thread_local! {
    static READY: std::cell::RefCell<Vec<(PathBuf, Result<Vec<u8>, String>)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Dropped files whose contents have been read since the last call: the name and the bytes, or why they could not be read. Always empty on
/// the desktop, where the drop gives paths.
pub(crate) fn finished_reads() -> Vec<(PathBuf, Result<Vec<u8>, String>)> {
    #[cfg(target_arch = "wasm32")]
    {
        READY.with(|ready| std::mem::take(&mut *ready.borrow_mut()))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_clock_is_after_the_year_2020_and_does_not_go_backwards() {
        let first = super::now();
        let second = super::now();
        assert!(second >= first);
        let seconds = first.duration_since(std::time::UNIX_EPOCH).expect("after 1970").as_secs();
        assert!(seconds > 1_577_836_800, "the clock reads {seconds} s");
    }
}
