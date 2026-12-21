//! The Android UI in a desktop window, sized like a device:
//! `cargo run -p jerasim --bin jerasim-preview -- --device a54` (or `tab`, or nothing).

#[cfg(any(target_os = "android", target_arch = "wasm32"))]
fn main() {}

#[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
fn main() -> eframe::Result<()> {
    env_logger::init();
    let args: Vec<String> = std::env::args().collect();
    let device = args.iter().position(|a| a == "--device").and_then(|i| args.get(i + 1)).map(String::as_str);
    // Galaxy A54: 1080×2340 px at 2.625 → about 411×891 dp. Tab S9 FE landscape: 1280×800 dp.
    let size = match device {
        Some("a54") => [411.0, 891.0],
        Some("tab") => [1280.0, 800.0],
        _ => [1200.0, 780.0],
    };
    let data = std::env::var_os("JERASIM_DATA")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".local/share/jerasim")))
        .unwrap_or_else(|| std::path::PathBuf::from("jerasim-data"));
    let options =
        eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size(size).with_title("JeraSim"), ..Default::default() };
    eframe::run_native(jerasim::APP_ID, options, Box::new(move |cc| Ok(Box::new(jerasim::App::new(cc, Box::new(Downloads), data)))))
}

/// On the desktop, a local folder stands in for the phone's Download/JeraSim so saving a copy
/// and bringing files in can be tried out. Set JERASIM_DOWNLOADS to choose it.
#[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
struct Downloads;

#[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
fn downloads_dir() -> std::path::PathBuf {
    std::env::var_os("JERASIM_DOWNLOADS")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("jerasim-descargas").join("JeraSim"))
}

#[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
impl jerasim::Platform for Downloads {
    fn has_downloads(&self) -> bool {
        true
    }
    fn export_to_downloads(&self, name: &str, bytes: &[u8]) -> Result<String, String> {
        let dir = downloads_dir();
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let p = dir.join(name);
        std::fs::write(&p, bytes).map_err(|e| e.to_string())?;
        Ok(p.display().to_string())
    }
    fn list_downloads(&self) -> Vec<String> {
        let Ok(rd) = std::fs::read_dir(downloads_dir()) else { return Vec::new() };
        rd.filter_map(Result::ok).filter(|e| e.path().is_file()).map(|e| e.file_name().to_string_lossy().to_string()).collect()
    }
    fn read_download(&self, name: &str) -> Result<Vec<u8>, String> {
        std::fs::read(downloads_dir().join(name)).map_err(|e| e.to_string())
    }
}
