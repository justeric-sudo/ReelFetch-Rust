use crate::{ui::*, Result, Stage};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

pub fn settings() -> Result<PathBuf> {
    Ok(crate::setup::home().join("data/download-folder.json"))
}

pub fn default_dir() -> PathBuf {
    crate::setup::home().join("Downloads")
}

pub fn reset() -> Result<()> {
    if crate::session::private() {
        *crate::session::FOLDER.lock().unwrap() = Some(default_dir());
        return Ok(());
    }
    match fs::remove_file(settings()?) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

fn read(file: &Path) -> Result<PathBuf> {
    match fs::read(file) {
        Ok(bytes) => {
            let folder: PathBuf = serde_json::from_slice(&bytes)?;
            if !folder.is_absolute()
                && folder.components().all(|c| {
                    matches!(
                        c,
                        std::path::Component::Normal(_) | std::path::Component::CurDir
                    )
                })
            {
                return Ok(crate::setup::home().join(folder));
            }
            if !folder.is_absolute() {
                return Err("Saved path is not absolute".into());
            }
            if !folder.is_dir() {
                eprintln!("  Previous external folder unavailable. Using portable Downloads.");
                return Ok(default_dir());
            }
            Ok(folder)
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(default_dir()),
        Err(e) => Err(e.into()),
    }
}

pub fn current() -> PathBuf {
    if let Some(p) = crate::session::FOLDER.lock().unwrap().clone() {
        return p;
    }
    settings().and_then(|f| read(&f)).unwrap_or_else(|e| {
        eprintln!(
            "  {} {e}. Using Downloads.",
            status(YELLOW, "Cannot read folder settings.")
        );
        default_dir()
    })
}

fn save(file: &Path, folder: &Path) -> Result<()> {
    let dir = file.parent().ok_or("Missing settings directory")?;
    fs::create_dir_all(dir)?;
    let (temp, mut handle) = Stage::new(dir, "tmp")?;
    let stored = folder.strip_prefix(crate::setup::home()).unwrap_or(folder);
    handle.write_all(&serde_json::to_vec(stored)?)?;
    handle.sync_all()?;
    drop(handle);
    fs::rename(&temp.0, file)?;
    Ok(())
}

#[cfg(windows)]
fn choose(current: &Path) -> Result<Option<PathBuf>> {
    let mut dialog = rfd::FileDialog::new().set_title("ReelFetch - Choose download folder");
    let start = std::path::absolute(current)?;
    if let Some(folder) = start.ancestors().find(|p| p.is_dir()) {
        dialog = dialog.set_directory(folder);
    }
    Ok(dialog.pick_folder())
}

#[cfg(not(windows))]
fn choose(_: &Path) -> Result<Option<PathBuf>> {
    let input = crate::prompt("Folder [Enter to cancel]")?;
    let path = input.trim_matches('"');
    Ok(if path.is_empty() || path == "q" {
        None
    } else {
        Some(path.into())
    })
}

pub fn change(current: &mut PathBuf) -> Result<()> {
    let Some(selected) = choose(current)? else {
        return Ok(());
    };
    let folder = crate::setup::home().join(selected);
    if !folder.starts_with(crate::setup::home()) {
        println!("  External folder selected. Move files inside ReelFetch to carry them with you.");
    }
    fs::create_dir_all(&folder)?;
    if crate::session::private() {
        *crate::session::FOLDER.lock().unwrap() = Some(folder.clone());
        *current = folder;
        return Ok(());
    }
    match settings().and_then(|file| save(&file, &folder)) {
        Ok(()) => println!("  {}  {}", out(GREEN, "Folder saved"), folder.display()),
        Err(e) => eprintln!(
            "  {}  {e}",
            status(
                YELLOW,
                "Folder changed for this session only. Cannot save preference."
            )
        ),
    }
    *current = folder;
    Ok(())
}
