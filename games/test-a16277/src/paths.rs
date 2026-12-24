use std::path::PathBuf;

pub(super) fn config_path() -> Result<PathBuf, String> {
    overridden("RINNE_CONFIG", "rinne.ron")
}

pub(super) fn input_path() -> Result<PathBuf, String> {
    overridden("RINNE_INPUT", "input.ron")
}

pub(super) fn tuning_path() -> Result<PathBuf, String> {
    overridden("RINNE_TUNING", "tuning.ron")
}

fn overridden(var: &str, file: &str) -> Result<PathBuf, String> {
    if let Ok(path) = std::env::var(var)
        && !path.is_empty()
    {
        return Ok(PathBuf::from(path));
    }
    beside_exe(file)
}

fn beside_exe(file: &str) -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|err| err.to_string())?;
    match exe.parent() {
        Some(dir) => Ok(dir.join(file)),
        None => Err(format!("no parent directory for {}", exe.display())),
    }
}
