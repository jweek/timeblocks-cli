//! Replaces the text of a file in one step: a reader sees the old text or the new.

use std::path::Path;

pub struct Replace;

impl Replace {
    pub fn write(path: &str, text: &str) -> Result<(), String> {
        let failed = |e: std::io::Error| format!("cannot write {path}: {e}");
        // a link stays a link: the file it points to is replaced
        let target = std::fs::canonicalize(path).map_err(failed)?;
        let mut name = target.file_name().unwrap_or_default().to_os_string();
        name.push(format!(".{}.tmp", std::process::id()));
        let temporary = target.with_file_name(name);
        let written = Self::replace(&temporary, &target, text);
        if written.is_err() {
            let _ = std::fs::remove_file(&temporary);
        }
        written.map_err(failed)
    }

    fn replace(temporary: &Path, target: &Path, text: &str) -> std::io::Result<()> {
        use std::io::Write;
        let permissions = std::fs::metadata(target)?.permissions();
        if permissions.readonly() {
            return Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "it is read only"));
        }
        let mut file = std::fs::File::create(temporary)?;
        file.write_all(text.as_bytes())?;
        file.set_permissions(permissions)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(temporary, target)
    }
}
