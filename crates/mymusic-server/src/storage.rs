use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone)]
pub struct LocalStorage {
    base_path: PathBuf,
}

impl LocalStorage {
    pub fn new(base_path: PathBuf) -> std::io::Result<Self> {
        fs::create_dir_all(&base_path)?;
        let canonical = fs::canonicalize(&base_path).unwrap_or(base_path);
        Ok(Self {
            base_path: canonical,
        })
    }

    pub fn resolve_path(&self, key: &str) -> Result<PathBuf, String> {
        let trimmed = key.trim_start_matches(['/', '\\']);
        let rel = Path::new(trimmed);
        for comp in rel.components() {
            match comp {
                Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                    return Err("Invalid storage key path".to_string());
                }
                _ => {}
            }
        }
        Ok(self.base_path.join(rel))
    }

    pub fn upload(&self, key: &str, data: &[u8]) -> Result<(), String> {
        let path = self.resolve_path(key)?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Failed creating storage dir: {e}"))?;
        }
        fs::write(&path, data).map_err(|e| format!("Failed writing storage file: {e}"))
    }

    pub fn exists(&self, key: &str) -> bool {
        self.resolve_path(key).map(|p| p.is_file()).unwrap_or(false)
    }

    pub fn delete(&self, key: &str) -> Result<(), String> {
        let path = self.resolve_path(key)?;
        if path.is_file() {
            fs::remove_file(&path).map_err(|e| format!("Failed deleting storage file: {e}"))?;
        }
        Ok(())
    }

    pub fn file_size(&self, key: &str) -> Result<u64, String> {
        let path = self.resolve_path(key)?;
        let meta = fs::metadata(&path).map_err(|e| format!("Storage file not found: {e}"))?;
        Ok(meta.len())
    }

    pub fn mime_for(&self, key: &str) -> String {
        mime_guess::from_path(key)
            .first_raw()
            .unwrap_or("application/octet-stream")
            .to_string()
    }

    pub fn read_slice(&self, key: &str, start: u64, length: u64) -> Result<Vec<u8>, String> {
        let path = self.resolve_path(key)?;
        let mut file = fs::File::open(&path).map_err(|e| format!("Failed opening file: {e}"))?;
        file.seek(SeekFrom::Start(start))
            .map_err(|e| format!("Seek failed: {e}"))?;
        let mut buf = vec![0u8; length as usize];
        file.read_exact(&mut buf)
            .map_err(|e| format!("Read slice failed: {e}"))?;
        Ok(buf)
    }
}
