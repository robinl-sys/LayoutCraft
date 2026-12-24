//! File > Print: the drawing goes to a printer as the PDF that File > Export makes (the engine makes it; this module only hands it to the
//! system).
//!
//! Linux and macOS: the CUPS commands, `lpstat` for the printers and `lp` to queue the PDF. Both run with `LC_ALL=C`, so their output can be
//! read whatever the user's language. Windows: there is no print path here yet. The PDF opens in the system's viewer, to be printed from
//! there, and the dialog says so.
use std::path::PathBuf;

use super::i18n;
use eframe::egui;

/// The Print Preview: the page shown, its picture and the key (page, scale) it was drawn at.
pub(super) struct Preview {
    pub page: usize,
    pub texture: Option<egui::TextureHandle>,
    key: Option<(usize, u64)>,
}

impl Default for Preview {
    fn default() -> Self {
        Self { page: 0, texture: None, key: None }
    }
}

/// Draw the header and footer marks over the preview picture `rect`, where the printed PDF puts them: Helvetica 9 pt, grey,
/// 24 pt from the page's left, top and right edges (header baseline 24 pt below the top, footer baseline 15 pt above the bottom).
/// `page` is counted from 1; `page_w` is the page's width in inches.
fn draw_preview_marks(ui: &egui::Ui, rect: egui::Rect, page_w: f64, page: usize, pages: usize, title: &str, marks: &layoutcraft_engine::pdf::PageMarks) {
    if marks.is_empty() {
        return;
    }
    let k = (rect.width() as f64 / (page_w * 72.0)) as f32;
    let edge = 24.0 * k;
    let font = egui::FontId::proportional(9.0 * k);
    let colour = egui::Color32::from_gray(77);
    let painter = ui.painter_at(rect);
    for (parts, baseline) in [
        (&marks.header, rect.top() + 24.0 * k),
        (&marks.footer, rect.bottom() - 15.0 * k),
    ] {
        for (place, part) in parts.iter().enumerate() {
            let text = marks.expand(part, title, page, pages);
            if text.trim().is_empty() {
                continue;
            }
            let (x, anchor) = match place {
                0 => (rect.left() + edge, egui::Align2::LEFT_BOTTOM),
                1 => (rect.center().x, egui::Align2::CENTER_BOTTOM),
                _ => (rect.right() - edge, egui::Align2::RIGHT_BOTTOM),
            };
            painter.text(egui::pos2(x, baseline), anchor, text, font.clone(), colour);
        }
    }
}

/// A PDF beside the other temporary files, under a name no other run uses.
fn temp_pdf() -> PathBuf {
    use std::sync::atomic::{AtomicU32, Ordering};
    static NEXT: AtomicU32 = AtomicU32::new(0);
    std::env::temp_dir().join(format!("LayoutCraft-print-{}-{}.pdf", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)))
}

#[cfg(not(windows))]
pub(crate) use cups::{printers, send, Printers};
#[cfg(windows)]
pub(crate) use spooler::{printers, Printers};

#[cfg(not(windows))]
mod cups {
    use std::ffi::OsString;
    use std::path::Path;
    use std::process::Command;

    /// The printers the print queue knows, and its default.
    #[derive(Debug, Clone, Default, PartialEq)]
    pub(crate) struct Printers {
        pub names: Vec<String>,
        pub default: Option<String>,
        /// Why the list is empty, when it could not be read.
        pub problem: Option<String>,
    }

    fn command(program: &str) -> Command {
        let mut command = Command::new(program);
        command.env("LC_ALL", "C").env("LANG", "C");
        command
    }

    /// Ask `lpstat` for the printers.
    pub(crate) fn printers() -> Printers {
        if cfg!(target_arch = "wasm32") {
            return Printers { problem: Some(crate::i18n::tr("print.printing_is_not_available_in_the")), ..Default::default() };
        }
        let names = match command("lpstat").arg("-e").output() {
            Ok(out) if out.status.success() => parse_names(&String::from_utf8_lossy(&out.stdout)),
            Ok(out) => {
                let why = String::from_utf8_lossy(&out.stderr).trim().to_string();
                return Printers { problem: Some(if why.is_empty() { crate::i18n::tr("print.the_print_queue_lists_no_printers") } else { why }), ..Default::default() };
            }
            Err(error) => return Printers { problem: Some(crate::i18n::trf("print.lpstat_cups_could_not_run", &[("error", &error.to_string())])), ..Default::default() },
        };
        let default = command("lpstat").arg("-d").output().ok().and_then(|out| parse_default(&String::from_utf8_lossy(&out.stdout)));
        let problem = names.is_empty().then(|| crate::i18n::tr("print.the_print_queue_lists_no_printers"));
        Printers { names, default, problem }
    }

    /// `lpstat -e`: one printer name per line.
    pub(super) fn parse_names(out: &str) -> Vec<String> {
        out.lines().map(str::trim).filter(|line| !line.is_empty()).map(str::to_string).collect()
    }

    /// `lpstat -d` in the C locale: "system default destination: NAME", or "no system default destination".
    pub(super) fn parse_default(out: &str) -> Option<String> {
        out.lines().find_map(|line| line.trim().strip_prefix("system default destination:")).map(str::trim).filter(|name| !name.is_empty()).map(str::to_string)
    }

    /// The arguments of `lp`: the printer (else the default), the copies, the job title, then the file.
    pub(super) fn lp_args(printer: Option<&str>, copies: u32, title: &str, file: &Path) -> Vec<OsString> {
        let mut args: Vec<OsString> = Vec::new();
        if let Some(printer) = printer {
            args.extend(["-d".into(), printer.into()]);
        }
        args.extend(["-n".into(), copies.clamp(1, 99).to_string().into(), "-t".into(), title.into(), "--".into(), file.as_os_str().to_owned()]);
        args
    }

    /// Queue `pdf` on `printer` (the default when `None`); what `lp` answered ("request id is ...") on success. `lp` has handed the file
    /// to the print queue when it returns, so the temporary copy is removed then.
    pub(crate) fn send(pdf: &[u8], printer: Option<&str>, copies: u32, title: &str) -> Result<String, String> {
        let file = super::temp_pdf();
        std::fs::write(&file, pdf).map_err(|error| crate::i18n::trf("print.could_not_write", &[("file", &file.display().to_string()), ("error", &error.to_string())]))?;
        let result = command("lp").args(lp_args(printer, copies, title, &file)).output();
        let _ = std::fs::remove_file(&file);
        match result {
            Ok(out) if out.status.success() => Ok(String::from_utf8_lossy(&out.stdout).trim().to_string()),
            Ok(out) => {
                let why = String::from_utf8_lossy(&out.stderr).trim().to_string();
                Err(if why.is_empty() { crate::i18n::trf("print.lp_ended_with", &[("status", &out.status.to_string())]) } else { why })
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Err(crate::i18n::tr("print.the_print_command_lp_cups_is")),
            Err(error) => Err(crate::i18n::trf("print.lp_could_not_run", &[("error", &error.to_string())])),
        }
    }
}

/// Windows: the pages go to the printer through the print spooler. Each page is drawn as a picture at up to 300 dpi and sent with GDI
/// (`StartDoc`, `StartPage`, `StretchDIBits`), so any printer with a driver prints it, whether or not it reads PDF. The header and footer are
/// drawn as text with the printer's own fonts. The job is built on the calling thread: a long drawing holds the window for a moment.
#[cfg(windows)]
pub(crate) mod spooler {
    use std::ptr::{null, null_mut};

    use layoutcraft_engine::pdf::PageMarks;
    use layoutcraft_engine::Engine;
    use windows_sys::Win32::Graphics::Gdi::{
        CreateDCW, CreateFontW, DeleteDC, DeleteObject, GetDeviceCaps, GetTextExtentPoint32W, SelectObject, SetBkMode, SetStretchBltMode, SetTextColor, StretchDIBits, TextOutW, BITMAPINFO,
        BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HALFTONE, HORZRES, LOGPIXELSX, LOGPIXELSY, PHYSICALHEIGHT, PHYSICALOFFSETX, PHYSICALOFFSETY, PHYSICALWIDTH, SRCCOPY, TRANSPARENT, VERTRES,
    };
    use windows_sys::Win32::Foundation::SIZE;
    use windows_sys::Win32::Graphics::Printing::{EnumPrintersW, GetDefaultPrinterW, PRINTER_ENUM_CONNECTIONS, PRINTER_ENUM_LOCAL, PRINTER_INFO_4W};
    use windows_sys::Win32::Storage::Xps::{AbortDoc, EndDoc, EndPage, StartDocW, StartPage, DOCINFOW};

    /// The most dots per inch a page is drawn at: a page at 600 dpi would be a 100 MB picture.
    const MAX_DPI: f64 = 300.0;

    /// The printers Windows lists, and its default.
    #[derive(Debug, Clone, Default, PartialEq)]
    pub(crate) struct Printers {
        pub names: Vec<String>,
        pub default: Option<String>,
        /// Why the list is empty, when it could not be read.
        pub problem: Option<String>,
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// The text of a zero-terminated UTF-16 string at `at`.
    unsafe fn from_wide(at: *const u16) -> String {
        if at.is_null() {
            return String::new();
        }
        let mut length = 0;
        while *at.add(length) != 0 {
            length += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(at, length))
    }

    fn default_printer() -> Option<String> {
        let mut length = 0u32;
        // SAFETY: the first call only asks how long the name is
        unsafe { GetDefaultPrinterW(null_mut(), &mut length) };
        if length == 0 {
            return None;
        }
        let mut buffer = vec![0u16; length as usize];
        // SAFETY: the buffer holds `length` UTF-16 units, as the call asked
        let ok = unsafe { GetDefaultPrinterW(buffer.as_mut_ptr(), &mut length) };
        (ok != 0).then(|| String::from_utf16_lossy(&buffer[..buffer.iter().position(|unit| *unit == 0).unwrap_or(buffer.len())])).filter(|name| !name.is_empty())
    }

    /// Ask the spooler for the printers (read only: nothing is printed).
    pub(crate) fn printers() -> Printers {
        let flags = PRINTER_ENUM_LOCAL | PRINTER_ENUM_CONNECTIONS;
        let (mut needed, mut returned) = (0u32, 0u32);
        // SAFETY: the first call only asks for the size of the list
        unsafe { EnumPrintersW(flags, null(), 4, null_mut(), 0, &mut needed, &mut returned) };
        if needed == 0 {
            return Printers { default: default_printer(), problem: Some(crate::i18n::tr("print.windows_lists_no_printers")), ..Default::default() };
        }
        // 8-byte units: the list is an array of structures with pointers
        let mut buffer = vec![0u64; (needed as usize).div_ceil(8)];
        // SAFETY: the buffer is at least `needed` bytes
        let ok = unsafe { EnumPrintersW(flags, null(), 4, buffer.as_mut_ptr().cast(), needed, &mut needed, &mut returned) };
        if ok == 0 {
            return Printers { default: default_printer(), problem: Some(crate::i18n::tr("print.windows_could_not_list_the_printers")), ..Default::default() };
        }
        let list = buffer.as_ptr().cast::<PRINTER_INFO_4W>();
        // SAFETY: `returned` structures were written at the start of the buffer, and their names point into it
        let mut names: Vec<String> = (0..returned as usize).map(|at| unsafe { from_wide((*list.add(at)).pPrinterName) }).filter(|name| !name.is_empty()).collect();
        names.sort_by_key(|name| name.to_lowercase());
        let problem = names.is_empty().then(|| crate::i18n::tr("print.windows_lists_no_printers"));
        Printers { names, default: default_printer(), problem }
    }

    /// Where a page of `inches` goes on a printable area of `area` dots: its own size when it fits, else scaled down to fit, centred.
    /// `(x, y, width, height)` in dots from the area's corner, and whether it had to be scaled.
    pub(super) fn fit_page(inches: (f64, f64), dpi: (f64, f64), area: (f64, f64)) -> ((i32, i32, i32, i32), bool) {
        let (width, height) = (inches.0 * dpi.0, inches.1 * dpi.1);
        let factor = (area.0 / width).min(area.1 / height).min(1.0);
        let (w, h) = ((width * factor).round(), (height * factor).round());
        ((((area.0 - w) / 2.0).round() as i32, ((area.1 - h) / 2.0).round() as i32, w as i32, h as i32), factor < 0.999)
    }

    /// RGBA rows as the 32 bit rows (blue, green, red, unused) that a device independent bitmap has.
    pub(super) fn bgra_from_rgba(rgba: &[u8]) -> Vec<u8> {
        rgba.chunks_exact(4).flat_map(|pixel| [pixel[2], pixel[1], pixel[0], 0]).collect()
    }

    /// Where the text of a mark starts across the printable width: left, centre or right, with `margin` at the sides.
    pub(super) fn mark_x(place: usize, text_width: f64, area_width: f64, margin: f64) -> i32 {
        let x = match place {
            0 => margin,
            1 => (area_width - text_width) / 2.0,
            _ => area_width - margin - text_width,
        };
        x.max(0.0).round() as i32
    }

    struct Device(windows_sys::Win32::Graphics::Gdi::HDC);

    impl Drop for Device {
        fn drop(&mut self) {
            // SAFETY: the device context was made by CreateDCW and is deleted once
            unsafe { DeleteDC(self.0) };
        }
    }

    /// Print every page of the drawing `copies` times as one job named `title` on `printer` (the default one when `None`). The answer says
    /// how many pages went to which printer.
    pub(crate) fn print(engine: &Engine, printer: Option<&str>, copies: u32, title: &str, marks: &PageMarks) -> Result<String, String> {
        let name = printer.map(str::to_string).or_else(default_printer).ok_or_else(|| crate::i18n::tr("print.there_is_no_printer_to_print"))?;
        let count = engine.page_count().ok_or_else(|| crate::i18n::tr("app.no_document"))?;
        let copies = copies.clamp(1, 99);
        let driver = wide("WINSPOOL");
        let device = wide(&name);
        // SAFETY: both names are zero-terminated and outlive the call
        let hdc = unsafe { CreateDCW(driver.as_ptr(), device.as_ptr(), null(), null()) };
        if hdc.is_null() {
            return Err(crate::i18n::trf("print.windows_could_not_open_the_printer", &[("name", &name.to_string())]));
        }
        let device = Device(hdc);
        // SAFETY: plain queries of the device
        let (dpi, area, paper, offset) = unsafe {
            (
                (f64::from(GetDeviceCaps(hdc, LOGPIXELSX as i32)), f64::from(GetDeviceCaps(hdc, LOGPIXELSY as i32))),
                (f64::from(GetDeviceCaps(hdc, HORZRES as i32)), f64::from(GetDeviceCaps(hdc, VERTRES as i32))),
                (f64::from(GetDeviceCaps(hdc, PHYSICALWIDTH as i32)), f64::from(GetDeviceCaps(hdc, PHYSICALHEIGHT as i32))),
                (f64::from(GetDeviceCaps(hdc, PHYSICALOFFSETX as i32)), f64::from(GetDeviceCaps(hdc, PHYSICALOFFSETY as i32))),
            )
        };
        if dpi.0 < 1.0 || dpi.1 < 1.0 || area.0 < 1.0 || area.1 < 1.0 {
            return Err(crate::i18n::trf("print.the_printer_gave_no_usable_page", &[("name", &name.to_string())]));
        }
        let job = wide(title);
        let info = DOCINFOW { cbSize: std::mem::size_of::<DOCINFOW>() as i32, lpszDocName: job.as_ptr(), lpszOutput: null(), lpszDatatype: null(), fwType: 0 };
        // SAFETY: `info` and the name it points to live until the call returns
        if unsafe { StartDocW(hdc, &info) } <= 0 {
            return Err(crate::i18n::trf("print.the_printer_did_not_accept_the", &[("name", &name.to_string())]));
        }
        let outcome = (|| -> Result<bool, String> {
            let mut scaled = false;
            let raster = (dpi.0.min(MAX_DPI) / 96.0).max(0.5);
            for _ in 0..copies {
                for page in 0..count {
                    let (width, height, rgba) = engine.print_page_rgba(page, raster)?;
                    let pixels = bgra_from_rgba(&rgba);
                    let inches = (f64::from(width) / raster / 96.0, f64::from(height) / raster / 96.0);
                    let (place, shrunk) = fit_page(inches, dpi, area);
                    scaled |= shrunk;
                    // SAFETY: the page is started and ended here; the bitmap rows and header outlive the call
                    unsafe {
                        if StartPage(hdc) <= 0 {
                            return Err(crate::i18n::tr("print.the_printer_stopped_the_job"));
                        }
                        let mut header: BITMAPINFO = std::mem::zeroed();
                        header.bmiHeader = BITMAPINFOHEADER {
                            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                            biWidth: width as i32,
                            biHeight: -(height as i32),
                            biPlanes: 1,
                            biBitCount: 32,
                            biCompression: BI_RGB,
                            ..std::mem::zeroed()
                        };
                        SetStretchBltMode(hdc, HALFTONE);
                        StretchDIBits(hdc, place.0, place.1, place.2, place.3, 0, 0, width as i32, height as i32, pixels.as_ptr().cast(), &header, DIB_RGB_COLORS, SRCCOPY);
                        draw_marks(hdc, marks, title, page + 1, count, dpi, area, paper, offset);
                        if EndPage(hdc) <= 0 {
                            return Err(crate::i18n::tr("print.the_printer_stopped_the_job"));
                        }
                    }
                }
            }
            Ok(scaled)
        })();
        match outcome {
            Ok(scaled) => {
                // SAFETY: the job was started above
                unsafe { EndDoc(hdc) };
                drop(device);
                let each = if copies > 1 { format!(" x {copies}") } else { String::new() };
                Ok(crate::i18n::trf("print.sent_page_s_to_2", &[("count", &count.to_string()), ("each", &each.to_string()), ("name", &name.to_string()), ("else", &(if scaled { "; pages larger than the paper were scaled down to fit" } else { "" }).to_string())]))
            }
            Err(error) => {
                // SAFETY: the job was started above
                unsafe { AbortDoc(hdc) };
                Err(error)
            }
        }
    }

    /// The header and the footer of one page, as text in the printer's own font (Arial, 9 pt, dark grey) inside the printable area.
    #[allow(clippy::too_many_arguments)]
    unsafe fn draw_marks(hdc: windows_sys::Win32::Graphics::Gdi::HDC, marks: &PageMarks, title: &str, number: usize, pages: usize, dpi: (f64, f64), area: (f64, f64), paper: (f64, f64), offset: (f64, f64)) {
        if marks.is_empty() {
            return;
        }
        let height = (9.0 * dpi.1 / 72.0).round() as i32;
        let face = wide("Arial");
        let font = CreateFontW(-height, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 0, 0x20, face.as_ptr());
        let before = SelectObject(hdc, font);
        SetTextColor(hdc, 0x004d_4d4d);
        SetBkMode(hdc, TRANSPARENT as i32);
        let margin = (24.0 * dpi.0 / 72.0 - offset.0).max(0.0);
        // the header's top edge 15 pt below the top of the paper; the footer's bottom edge 15 pt above its bottom
        let top = (15.0 * dpi.1 / 72.0 - offset.1).max(0.0);
        let bottom = (paper.1 - offset.1 - 15.0 * dpi.1 / 72.0 - f64::from(height)).min(area.1 - f64::from(height)).max(0.0);
        for (parts, y) in [(&marks.header, top), (&marks.footer, bottom)] {
            for (place, part) in parts.iter().enumerate() {
                let text = marks.expand(part, title, number, pages);
                if text.trim().is_empty() {
                    continue;
                }
                let units: Vec<u16> = text.encode_utf16().collect();
                let mut size = SIZE { cx: 0, cy: 0 };
                GetTextExtentPoint32W(hdc, units.as_ptr(), units.len() as i32, &mut size);
                let x = mark_x(place, f64::from(size.cx), area.0.min(paper.0 - offset.0), margin);
                TextOutW(hdc, x, y.round() as i32, units.as_ptr(), units.len() as i32);
            }
        }
        SelectObject(hdc, before);
        DeleteObject(font);
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_page_that_fits_keeps_its_size_and_a_larger_one_is_scaled_down_and_centred() {
            // 8.5 x 11 in at 300 dpi on a 2400 x 3300 dot area: it fits as it is
            let ((x, y, w, h), scaled) = fit_page((8.0, 10.0), (300.0, 300.0), (2550.0, 3300.0));
            assert_eq!((w, h, scaled), (2400, 3000, false));
            assert_eq!((x, y), (75, 150), "centred");
            // a 17 in wide page on the same area is made smaller, in proportion, and still inside
            let ((x, _, w, h), scaled) = fit_page((17.0, 11.0), (300.0, 300.0), (2550.0, 3300.0));
            assert!(scaled && w <= 2550 && h <= 3300 && x >= 0);
            assert!((f64::from(w) / f64::from(h) - 17.0 / 11.0).abs() < 0.01, "the shape is kept");
        }

        #[test]
        fn rows_are_turned_into_blue_green_red() {
            assert_eq!(bgra_from_rgba(&[1, 2, 3, 255, 10, 20, 30, 255]), [3, 2, 1, 0, 30, 20, 10, 0]);
        }

        #[test]
        fn marks_start_left_centre_and_right_inside_the_width() {
            let across: Vec<i32> = (0..3).map(|place| mark_x(place, 100.0, 1000.0, 50.0)).collect();
            assert_eq!(across, [50, 450, 850]);
            assert_eq!(mark_x(2, 2000.0, 1000.0, 50.0), 0, "never left of the printable area");
        }

        /// Read only: asking Windows for the printers prints nothing. Whatever the machine has, the answer is a list or a reason.
        #[test]
        fn the_printer_list_is_a_list_or_a_reason() {
            let found = printers();
            assert!(!found.names.is_empty() || found.problem.is_some(), "{found:?}");
        }
    }
}

/// Windows: write the PDF and open it in the system's PDF viewer; the file it opened.
#[cfg(windows)]
pub(crate) fn open_in_viewer(pdf: &[u8]) -> Result<PathBuf, String> {
    let file = temp_pdf();
    std::fs::write(&file, pdf).map_err(|error| crate::i18n::trf("print.could_not_write", &[("file", &file.display().to_string()), ("error", &error.to_string())]))?;
    // Explorer opens a file with the program registered for its type. The file stays: the viewer reads it after this returns.
    std::process::Command::new("explorer").arg(&file).spawn().map_err(|error| crate::i18n::trf("print.could_not_open", &[("file", &file.display().to_string()), ("error", &error.to_string())]))?;
    Ok(file)
}

/// The job title the print queue shows: the drawing's file name.
#[cfg(not(windows))]
fn job_title(app: &super::LayoutCraftApp) -> String {
    app.loaded_path.as_ref().and_then(|path| path.file_name()).map_or_else(|| "drawing".to_string(), |name| name.to_string_lossy().into_owned())
}

impl super::LayoutCraftApp {
    /// The header and footer of Print with today's date for `{date}`.
    pub(super) fn dated_marks(&self) -> layoutcraft_engine::pdf::PageMarks {
        let mut marks = self.print_marks.clone();
        marks.date = today();
        marks
    }
}

/// Today's date as YYYY-MM-DD (UTC), for the `{date}` of a header or footer.
fn today() -> String {
    let seconds = crate::host::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64);
    layoutcraft_engine::comment_date(seconds).chars().take(10).collect()
}

/// The note on pages the PDF had to carry as pictures (the export's own words), or nothing.
fn picture_pages(export: &layoutcraft_engine::pdf::PdfExport) -> String {
    if export.fallbacks.is_empty() {
        String::new()
    } else {
        crate::i18n::trf("print.page_s_as_pictures", &[("fallbacks", &export.fallbacks.len().to_string()), ("join", &export.fallbacks.join("; ").to_string())])
    }
}

impl super::LayoutCraftApp {
    /// File > Print (Ctrl+P): read the printers and show the dialog.
    pub(super) fn open_print(&mut self) {
        if self.engine.export().is_none() {
            self.status = i18n::tr("print.open_first");
            return;
        }
        self.print_printers = printers();
        self.print_open = true;
    }

    /// File > Print Preview: show the pages as they print.
    pub(super) fn open_print_preview(&mut self) {
        if self.engine.export().is_none() {
            self.status = i18n::tr("print.open_first_preview");
            return;
        }
        self.print_preview = Some(Preview { page: self.page_index, ..Default::default() });
        self.print_preview_open = true;
    }

    /// The Print Preview window: one page as it prints, with the pages before and after.
    pub(super) fn print_preview_window(&mut self, ctx: &egui::Context) {
        if !self.print_preview_open {
            return;
        }
        let count = self.page_names().len().max(1);
        let mut open = true;
        let chosen = self.print_preview.as_ref().map_or(self.page_index, |preview| preview.page);
        let mut next = None;
        let title = self.engine.document().and_then(|document| document.pages.first()).map_or_else(|| crate::i18n::tr("print.drawing_2"), |page| page.name.clone());
        let mut marks = self.print_marks.clone();
        marks.date = today();
        egui::Window::new(i18n::tr("print.preview_title")).open(&mut open).collapsible(false).resizable(true).default_width(680.0).show(ctx, |ui| {
            let size: serde_json::Value = self
                .engine
                .page_size_json(chosen)
                .ok()
                .and_then(|text| serde_json::from_str(&text).ok())
                .unwrap_or_default();
            let width = size["w"].as_f64().unwrap_or(8.5);
            let scale = (640.0 / (width * 96.0)).clamp(0.05, 4.0);
            self.update_print_preview(ctx, chosen, scale);
            egui::ScrollArea::both().max_height(560.0).show(ui, |ui| {
                if let Some(texture) = self.print_preview.as_ref().and_then(|preview| preview.texture.as_ref()) {
                    let texture_size = texture.resolution_vec2();
                    let response = ui.add(egui::Image::new(egui::load::SizedTexture::new(texture.id(), texture_size)).fit_to_exact_size(texture_size));
                    draw_preview_marks(ui, response.rect, width, chosen + 1, count, &title, &marks);
                } else {
                    ui.label(i18n::tr("print.drawing"));
                }
            });
            ui.horizontal(|ui| {
                if ui.add_enabled(chosen > 0, egui::Button::new(i18n::tr("print.previous"))).clicked() {
                    next = Some(chosen - 1);
                }
                ui.label(i18n::trf("print.page_of", &[("page", &(chosen + 1).to_string()), ("count", &count.to_string())]));
                if ui.add_enabled(chosen + 1 < count, egui::Button::new(i18n::tr("print.next"))).clicked() {
                    next = Some(chosen + 1);
                }
            });
            ui.label(egui::RichText::new(i18n::tr("print.preview_note")).small().weak());
        });
        if let Some(page) = next {
            if let Some(preview) = self.print_preview.as_mut() {
                preview.page = page;
            }
        }
        self.print_preview_open = open && !ctx.input(|input| input.key_pressed(egui::Key::Escape));
    }

    /// Draw the page for the preview when it or the scale changed.
    fn update_print_preview(&mut self, ctx: &egui::Context, page: usize, scale: f64) {
        let key = (page, scale.to_bits());
        if self.print_preview.as_ref().and_then(|preview| preview.key) == Some(key) {
            return;
        }
        match self.engine.print_page_rgba(page, scale) {
            Ok((width, height, rgba)) => {
                let image = egui::ColorImage::from_rgba_unmultiplied([width as usize, height as usize], &rgba);
                let texture = ctx.load_texture(format!("print-preview-{page}"), image, egui::TextureOptions::LINEAR);
                if let Some(preview) = self.print_preview.as_mut() {
                    preview.page = page;
                    preview.texture = Some(texture);
                    preview.key = Some(key);
                }
            }
            Err(error) => self.status = i18n::trf("print.preview_failed", &[("error", &error.to_string())]),
        }
    }

    /// The Print pane of the File page (T3-11: shown in place of the New view, not a separate window that can overflow a short
    /// screen). Returns true when the page should close back to the drawing (printed, opened as a PDF, or the preview opened).
    pub(super) fn print_pane(&mut self, ui: &mut egui::Ui) -> bool {
        if !self.print_open {
            return false;
        }
        let (mut go, mut cancel, mut preview, mut viewer) = (false, false, false, false);
        ui.heading(i18n::tr("print.title"));
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_max_width(760.0);
            {
                #[cfg(not(windows))]
                ui.label(i18n::tr("print.queue_note"));
                #[cfg(windows)]
                ui.label(i18n::tr("print.spooler_note"));
                egui::Grid::new("print-grid").num_columns(2).show(ui, |ui| {
                    let label = ui.label(i18n::tr("print.printer"));
                    let default = match &self.print_printers.default {
                        Some(name) => i18n::trf("print.default_named", &[("name", name.as_str())]),
                        None => i18n::tr("print.default"),
                    };
                    let shown = self.print_choice.clone().unwrap_or_else(|| default.clone());
                    egui::ComboBox::from_id_salt("print-printer")
                        .selected_text(shown)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.print_choice, None, default);
                            for name in &self.print_printers.names {
                                ui.selectable_value(&mut self.print_choice, Some(name.clone()), name);
                            }
                        })
                        .response
                        .labelled_by(label.id);
                    ui.end_row();
                    let label = ui.label(i18n::tr("print.copies"));
                    ui.add(egui::DragValue::new(&mut self.print_copies).range(1..=99)).labelled_by(label.id);
                    ui.end_row();
                });
                if let Some(problem) = &self.print_printers.problem {
                    ui.label(i18n::trf("print.no_printers", &[("problem", &problem.to_string())]));
                }
            }
            ui.separator();
            ui.label(i18n::tr("print.marks_note"));
            egui::Grid::new("print-marks").num_columns(4).show(ui, |ui| {
                ui.label("");
                for heading in ["print.left", "print.centre", "print.right"] {
                    ui.label(i18n::tr(heading));
                }
                ui.end_row();
                for (row, parts) in [("print.header", &mut self.print_marks.header), ("print.footer", &mut self.print_marks.footer)] {
                    let row = i18n::tr(row);
                    ui.label(&row);
                    for (place, part) in parts.iter_mut().enumerate() {
                        let name = format!("{row}, {}", i18n::tr(["print.at_left", "print.at_centre", "print.at_right"][place]));
                        let field = ui.add(egui::TextEdit::singleline(part).desired_width(110.0));
                        ui.ctx().accesskit_node_builder(field.id, |node| node.set_label(name));
                    }
                    ui.end_row();
                }
            });
            ui.horizontal(|ui| {
                go = ui.button(i18n::tr("print.print")).clicked();
                #[cfg(windows)]
                {
                    viewer = ui.button(i18n::tr("print.as_pdf")).on_hover_text(i18n::tr("print.as_pdf_hover")).clicked();
                }
                preview = ui.button(i18n::tr("print.preview")).clicked();
                cancel = ui.button(i18n::tr("common.cancel")).clicked();
            });
        });
        if go {
            self.print_now();
            self.print_open = false;
            return true;
        }
        #[cfg(windows)]
        if viewer {
            self.print_in_viewer();
            self.print_open = false;
            return true;
        }
        let _ = viewer;
        if preview {
            self.print_open = false;
            self.open_print_preview();
            return true;
        }
        if cancel {
            self.print_open = false;
        }
        false
    }

    /// Windows: print through the spooler. Nothing is exported as a PDF on this route.
    #[cfg(windows)]
    fn print_now(&mut self) {
        let mut marks = self.print_marks.clone();
        marks.date = today();
        let title = self.engine.document().and_then(|document| document.pages.first()).map_or_else(|| crate::i18n::tr("print.drawing_2"), |page| page.name.clone());
        let printer = self.print_choice.clone();
        self.status = match spooler::print(&self.engine, printer.as_deref(), self.print_copies, &title, &marks) {
            Ok(answer) => answer,
            Err(error) => crate::i18n::trf("print.could_not_print", &[("error", &error.to_string())]),
        };
    }

    #[cfg(not(windows))]
    fn print_now(&mut self) {
        let mut marks = self.print_marks.clone();
        marks.date = today();
        let export = match self.engine.export_pdf_marked(2.0, "#ffffff", None, &std::collections::HashMap::new(), &marks) {
            Ok(export) => export,
            Err(error) => {
                self.status = crate::i18n::trf("print.could_not_print", &[("error", &error.to_string())]);
                return;
            }
        };
        #[cfg(not(windows))]
        {
            let printer = self.print_choice.clone();
            self.status = match send(&export.bytes, printer.as_deref(), self.print_copies, &job_title(self)) {
                Ok(answer) => {
                    let to = printer.unwrap_or_else(|| crate::i18n::tr("print.the_default_printer"));
                    let answer = if answer.is_empty() { String::new() } else { format!(": {answer}") };
                    crate::i18n::trf("print.sent_page_s_to", &[("pages", &export.pages.to_string()), ("to", &to.to_string()), ("answer", &answer.to_string()), ("export", &picture_pages(&export).to_string())])
                }
                Err(error) => crate::i18n::trf("print.could_not_print", &[("error", &error.to_string())]),
            };
        }
    }

    /// Windows: the pages as a PDF (with the header and footer) opened in the PDF viewer, to print from there.
    #[cfg(windows)]
    fn print_in_viewer(&mut self) {
        let mut marks = self.print_marks.clone();
        marks.date = today();
        let export = match self.engine.export_pdf_marked(2.0, "#ffffff", None, &std::collections::HashMap::new(), &marks) {
            Ok(export) => export,
            Err(error) => {
                self.status = crate::i18n::trf("print.could_not_make_the_pdf", &[("error", &error.to_string())]);
                return;
            }
        };
        self.status = match open_in_viewer(&export.bytes) {
            Ok(file) => crate::i18n::trf("print.opened_the_drawing_as_a_pdf", &[("file", &file.display().to_string()), ("export", &picture_pages(&export).to_string())]),
            Err(error) => crate::i18n::trf("print.could_not_open_the_pdf", &[("error", &error.to_string())]),
        };
    }
}

#[cfg(all(test, not(windows)))]
mod tests {
    use super::cups::{lp_args, parse_default, parse_names, send};
    use std::path::Path;

    #[test]
    fn the_printer_list_and_default_are_read_from_lpstat() {
        assert_eq!(parse_names("Office_Laser\nPDF\n\n"), ["Office_Laser", "PDF"]);
        assert_eq!(parse_default("system default destination: Office_Laser\n").as_deref(), Some("Office_Laser"));
        assert_eq!(parse_default("no system default destination\n"), None);
    }

    #[test]
    fn lp_gets_the_printer_the_copies_and_the_file_last() {
        let args = lp_args(Some("Office_Laser"), 2, "plan.vsdx", Path::new("/tmp/a.pdf"));
        let args: Vec<_> = args.iter().map(|a| a.to_string_lossy().into_owned()).collect();
        assert_eq!(args, ["-d", "Office_Laser", "-n", "2", "-t", "plan.vsdx", "--", "/tmp/a.pdf"]);
        // the default printer: no -d; a file name that starts with "-" is still a file (after "--")
        let args = lp_args(None, 1, "x", Path::new("-odd.pdf"));
        assert!(!args.iter().any(|a| a == "-d"));
        assert_eq!(args.last().unwrap(), "-odd.pdf");
        assert_eq!(args[args.len() - 2], "--");
    }

    /// A printer that does not exist: `lp` refuses the job (or is not installed) and the user is told; no paper is used.
    #[test]
    fn a_job_that_cannot_be_queued_is_an_error() {
        let result = send(b"%PDF-1.4\n%%EOF\n", Some("layoutcraft-test-no-such-printer"), 1, "test");
        assert!(result.as_ref().is_err_and(|why| !why.is_empty()), "{result:?}");
    }
}
