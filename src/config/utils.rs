use {
    crate::error::{Result, SemtexError},
    std::{fs::create_dir_all, path::PathBuf},
    directories::BaseDirs,
};

fn get_path() -> Result<PathBuf> {
    BaseDirs::new()
        .map(|base_dirs| base_dirs.config_dir().join("semtex"))
        .ok_or(SemtexError::NoPath)
}

pub fn get_folder() -> Result<PathBuf> {
    let path = get_path()?;
    if !path.exists() {
        create_dir_all(&path)?;
        return Ok(path);
    }
    Ok(path)
}
