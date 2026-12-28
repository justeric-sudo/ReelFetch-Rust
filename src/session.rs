use super::*;
use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Mutex, OnceLock,
};
static PRIVATE: AtomicBool = AtomicBool::new(false);
pub static STATE: Mutex<Option<Vec<u8>>> = Mutex::new(None);
pub static QUEUE: Mutex<Vec<queue::Item>> = Mutex::new(Vec::new());
pub static FOLDER: Mutex<Option<PathBuf>> = Mutex::new(None);
pub fn private() -> bool {
    PRIVATE.load(Ordering::SeqCst)
}
pub fn set(on: bool) {
    PRIVATE.store(on, Ordering::SeqCst);
    *STATE.lock().unwrap() = None;
    QUEUE.lock().unwrap().clear();
    *FOLDER.lock().unwrap() = None;
    updates::reset();
}
static TOKEN: OnceLock<String> = OnceLock::new();
pub fn token() -> &'static str {
    TOKEN.get().map(String::as_str).unwrap_or("test")
}
pub fn start() -> Result<fs::File> {
    setup::prepare()?;
    let dir = setup::home().join("data");
    let file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join("session.lock"))?;
    file.try_lock().map_err(|_|"This portable folder is already in use or cannot be locked. Close the other ReelFetch window first.")?;
    let path = dir.join("scratch-id");
    let id = match fs::read_to_string(&path) {
        Ok(s) if s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit()) => s,
        _ => {
            let mut bytes = [0u8; 16];
            getrandom::getrandom(&mut bytes).map_err(|_| "No randomness")?;
            let id = bytes.iter().map(|v| format!("{v:02x}")).collect::<String>();
            fs::write(path, &id)?;
            id
        }
    };
    let _ = TOKEN.set(id);
    for root in [
        dir,
        setup::home().join("tools"),
        folder::default_dir(),
        folder::current(),
    ] {
        clean(&root, token());
    }
    Ok(file)
}
fn clean(root: &Path, id: &str) {
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for e in entries.flatten() {
        let Ok(ty) = e.file_type() else { continue };
        let name = e.file_name();
        let name = name.to_string_lossy();
        let digits = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit());
        let pair = |s: &str| {
            s.split_once('-')
                .is_some_and(|(a, b)| digits(a) && digits(b))
        };
        if ty.is_dir() && name.strip_prefix(&format!(".rry-{id}-")).is_some_and(pair) {
            let marker = e.path().join(".reelfetch-work");
            if marker
                .symlink_metadata()
                .is_ok_and(|m| m.is_file() && m.len() == 32)
                && fs::read_to_string(marker).ok().as_deref() == Some(id)
            {
                let _ = fs::remove_dir_all(e.path());
            }
        } else if ty.is_file()
            && name
                .strip_prefix(&format!(".reel-{id}-"))
                .and_then(|n| n.split_once('.'))
                .is_some_and(|(stem, ext)| {
                    pair(stem)
                        && matches!(
                            ext,
                            "tmp"
                                | "download"
                                | "part"
                                | "mp3"
                                | "mp4"
                                | "mkv"
                                | "webm"
                                | "mov"
                                | "avi"
                                | "flv"
                        )
                })
        {
            let _ = fs::remove_file(e.path());
        }
    }
}
