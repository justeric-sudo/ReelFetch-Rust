// On-demand local diagnostics. Only fixed labels and build constants enter the report.
use super::*;

fn storage(dir: &Path) -> Result<()> {
    let (probe, mut file) = Stage::new(dir, "tmp")?;
    file.write_all(b"ReelFetch probe")?;
    file.sync_all()?;
    drop(file);
    if fs::read(&probe.0)? != b"ReelFetch probe" {
        return Err("Readback failed".into());
    }
    // Stage owns only our create-new file and removes it on drop.
    let path = probe.0.clone();
    drop(probe);
    if path.try_exists()? {
        return Err("Cleanup failed".into());
    }
    Ok(())
}

fn parse<T: serde::de::DeserializeOwned>(path: &Path) -> &'static str {
    if session::private() {
        return "SKIP (private)";
    }
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => "SKIP (no file)",
        Ok(m) if m.is_file() && m.len() <= 8 * 1024 * 1024 => match fs::read(path) {
            Ok(bytes) if serde_json::from_slice::<T>(&bytes).is_ok() => "PASS",
            _ => "FAIL",
        },
        Ok(_) => "SKIP (large or non-regular file)",
        Err(_) => "FAIL",
    }
}

pub fn report() -> String {
    let root = setup::home();
    let data = root.join("data");
    let mut lines = vec![
        format!(
            "{} {} | {} {}",
            env!("CARGO_BIN_NAME"),
            env!("CARGO_PKG_VERSION"),
            env::consts::OS,
            env::consts::ARCH
        ),
        format!(
            "Portable data write/read/delete: {}",
            if storage(&data).is_ok() {
                "PASS"
            } else {
                "FAIL"
            }
        ),
        format!(
            "Settings parse: {}",
            parse::<jobs::State>(&data.join("jobs.json"))
        ),
        format!(
            "Queue parse: {}",
            parse::<Vec<queue::Item>>(&data.join("queue.json"))
        ),
        format!(
            "Save location parse: {}",
            parse::<std::path::PathBuf>(&data.join("download-folder.json"))
        ),
        "Portable tools (file presence only)".into(),
    ];
    for name in ["yt-dlp", "deno", "ffmpeg", "ffprobe"] {
        let path = root
            .join("tools")
            .join(format!("{name}{}", env::consts::EXE_SUFFIX));
        let state = match fs::symlink_metadata(path) {
            Ok(m) if m.is_file() && m.len() > 0 => "FOUND",
            Err(e) if e.kind() == io::ErrorKind::NotFound => "MISSING",
            _ => "CHECK FILE",
        };
        lines.push(format!("  {name}: {state}"));
    }
    lines.join("\n")
}
