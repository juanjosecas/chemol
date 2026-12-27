//! File writes that never leave a half-written document behind.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;

/// Write `data` to a temporary file next to `path`, then rename it into place.
/// If anything fails, the previous file is left untouched.
pub fn write_atomic(path: &Path, data: &[u8]) -> io::Result<()> {
    // Follow symlinks so that the link itself is not replaced
    let target = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let name = target
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "The path has no file name."))?;
    let tmp = target.with_file_name(format!(
        ".{}.{}.tmp",
        name.to_string_lossy(),
        std::process::id()
    ));

    let result = (|| {
        let mut file = File::create(&tmp)?;
        file.write_all(data)?;
        if let Ok(meta) = fs::metadata(&target) {
            file.set_permissions(meta.permissions())?;
        }
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp, &target)
    })();
    if result.is_err() {
        // Best effort: the original error is the one worth reporting
        let _ = fs::remove_file(&tmp);
    }
    result
}
