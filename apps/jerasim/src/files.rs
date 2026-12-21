//! Where projects live. On Android this is the app's own folder on shared storage
//! (Android/data/io.github.helionacon.jerasim/files/JeraSim): no storage permission is needed,
//! and it is reachable from a PC over USB or from a file manager. Files copied straight into
//! that folder from a computer are listed too, whatever their name.

use std::fs;
use std::path::{Path, PathBuf};

pub const EXT: &str = jerasim_engine::FILE_EXTENSION;

#[derive(Clone, Debug)]
pub struct Store {
    pub root: PathBuf,
}

/// A file name from what the user typed: no path separators or characters a file system refuses.
pub fn clean_name(name: &str) -> String {
    let s: String = name.trim().chars().map(|c| if c.is_alphanumeric() || " _-().".contains(c) { c } else { '_' }).collect();
    let s = s.trim_matches(|c| c == '.' || c == ' ').to_string();
    if s.is_empty() { "sin_titulo".into() } else { s }
}

impl Store {
    pub fn new(root: PathBuf) -> Self {
        fs::create_dir_all(&root).ok();
        Self { root }
    }

    /// The `JeraSim` folder inside the app's own storage.
    pub fn app_folder(base: &Path) -> Self {
        Self::new(base.join("JeraSim"))
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.root.join(format!("{}.{EXT}", clean_name(name)))
    }

    /// Project names (without the extension), newest first.
    pub fn list(&self) -> Vec<String> {
        let suffix = format!(".{EXT}");
        let mut items: Vec<(std::time::SystemTime, String)> = Vec::new();
        let Ok(rd) = fs::read_dir(&self.root) else { return Vec::new() };
        for e in rd.filter_map(Result::ok) {
            let name = e.file_name().to_string_lossy().to_string();
            if let Some(stem) = name.strip_suffix(&suffix).filter(|_| e.path().is_file()) {
                let time = e.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
                items.push((time, stem.to_string()));
            }
        }
        items.sort_by_key(|item| std::cmp::Reverse(item.0));
        items.into_iter().map(|(_, n)| n).collect()
    }

    /// The file as it is named on disk (a name from a computer may have accents or symbols).
    fn existing(&self, name: &str) -> PathBuf {
        if !name.contains(['/', '\\']) && !name.contains("..") {
            let exact = self.root.join(format!("{name}.{EXT}"));
            if exact.is_file() {
                return exact;
            }
        }
        self.path(name)
    }

    pub fn read(&self, name: &str) -> Result<String, String> {
        let p = self.existing(name);
        let bytes = fs::read(&p).map_err(|e| format!("no se pudo leer {}: {e}", self.display(&p)))?;
        Ok(jerasim_engine::decode_text(&bytes))
    }

    /// Writes a file that is not a project (a picture, a table) beside the projects.
    pub fn write_raw(&self, file: &str, bytes: &[u8]) -> Result<PathBuf, String> {
        let p = self.root.join(file);
        fs::create_dir_all(&self.root).map_err(|e| format!("no se pudo crear la carpeta: {e}"))?;
        fs::write(&p, bytes).map_err(|e| format!("no se pudo guardar {}: {e}", self.display(&p)))?;
        Ok(p)
    }

    /// Writes through a temporary file, so a save cut short never leaves half a project.
    pub fn write(&self, name: &str, text: &str) -> Result<PathBuf, String> {
        let p = self.path(name);
        fs::create_dir_all(&self.root).map_err(|e| format!("no se pudo crear la carpeta: {e}"))?;
        let tmp = p.with_extension("tmp");
        fs::write(&tmp, text).map_err(|e| format!("no se pudo guardar {}: {e}", self.display(&p)))?;
        fs::rename(&tmp, &p).map_err(|e| format!("no se pudo guardar {}: {e}", self.display(&p)))?;
        Ok(p)
    }

    pub fn delete(&self, name: &str) -> Result<(), String> {
        fs::remove_file(self.existing(name)).map_err(|e| e.to_string())
    }

    pub fn display(&self, p: &Path) -> String {
        p.strip_prefix(&self.root).map(|r| format!("JeraSim/{}", r.display())).unwrap_or_else(|_| p.display().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_lists_reads_and_keeps_names_inside_the_folder() {
        let base = std::env::temp_dir().join(format!("jerasim-files-{}", std::process::id()));
        let store = Store::app_folder(&base);
        store.write("mi práctica 3", "{}").unwrap();
        // Copied from a computer, with a symbol the app would not write itself.
        fs::write(store.root.join("examen+2.jsim"), b"\xEF\xBB\xBF{}\r\n").unwrap();
        fs::write(base.join("fuera.jsim"), "secreto").unwrap();
        let mut names = store.list();
        names.sort();
        assert_eq!(names, vec!["examen+2", "mi práctica 3"]);
        assert_eq!(store.read("mi práctica 3").unwrap(), "{}");
        assert!(store.read("examen+2").unwrap().ends_with("{}\n"));
        assert!(store.read("../fuera").is_err());
        assert!(!clean_name("../../etc/passwd").contains('/'));
        assert_eq!(clean_name("  "), "sin_titulo");
        store.delete("examen+2").unwrap();
        assert_eq!(store.list().len(), 1);
        fs::remove_dir_all(&base).ok();
    }
}
