use super::*;
use std::path::PathBuf;
pub fn home() -> PathBuf {
    env::current_exe()
        .expect("Executable path")
        .parent()
        .unwrap()
        .to_owned()
}
pub fn prepare() -> Result<()> {
    for sub in ["tools", "data/tmp", "data/cache", "Downloads"] {
        fs::create_dir_all(home().join(sub))
            .map_err(|e| format!("ReelFetch needs a writable folder ({sub}): {e}"))?;
    }
    Ok(())
}
pub fn command(name: &str) -> Command {
    let base = home();
    let data = base.join("data");
    let bins = base.join("tools");
    let mut dirs = vec![bins, base];
    dirs.extend(env::split_paths(&env::var_os("PATH").unwrap_or_default()));
    let file = format!("{}{}", name, env::consts::EXE_SUFFIX);
    let exe = env::var_os(name.replace('-', "_").to_uppercase())
        .or_else(|| {
            dirs.iter()
                .map(|d| d.join(&file))
                .find(|p| p.is_file())
                .map(|p| p.into_os_string())
        })
        .unwrap_or_else(|| name.into());
    let mut c = Command::new(exe);
    #[cfg(windows)]
    if gui::enabled() {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x08000000);
    }
    for key in ["TEMP", "TMP", "TMPDIR"] {
        c.env(key, data.join("tmp"));
    }
    c.env("DENO_DIR", data.join("cache/deno"))
        .env("DENO_NO_UPDATE_CHECK", "1")
        .env("XDG_CACHE_HOME", data.join("cache"))
        .env("PYTHONDONTWRITEBYTECODE", "1");
    if let Ok(path) = env::join_paths(dirs) {
        c.env("PATH", path);
    }
    c
}
#[cfg(windows)]
fn missing() -> Vec<&'static str> {
    ["yt-dlp", "ffmpeg", "ffprobe", "deno"]
        .into_iter()
        .filter(|n| !home().join("tools").join(format!("{n}.exe")).is_file())
        .collect()
}
mod packages {
    use super::*;
    use sha2::{Digest, Sha256};
    use std::io::Read;
    use std::io::Seek;
    pub fn verify(file: &mut fs::File, expected: &str) -> Result<()> {
        file.rewind()?;
        let mut hash = Sha256::new();
        io::copy(file, &mut hash)?;
        if format!("sha256:{:x}", hash.finalize()) != expected {
            return Err("Checksum mismatch".into());
        }
        file.rewind()?;
        Ok(())
    }
    pub fn extract(file: fs::File, dir: &Path, names: &[&str]) -> Result<Vec<Stage>> {
        let mut archive = zip::ZipArchive::new(file)?;
        let mut output = vec![];
        for name in names {
            let entry = archive
                .file_names()
                .find(|s| s.rsplit('/').next() == Some(*name))
                .ok_or("Tool missing from archive")?
                .to_string();
            let mut src = archive.by_name(&entry)?;
            if src.size() > 512 * 1024 * 1024 {
                return Err("Unexpected tool size".into());
            }
            let (stage, mut dst) = Stage::new(dir, "tmp")?;
            io::copy(&mut src, &mut dst)?;
            dst.sync_all()?;
            output.push(stage);
        }
        Ok(output)
    }
    // Read the solid archive once, writing only the two selected tools to fresh files.
    fn essentials(file: fs::File, dir: &Path) -> Result<Vec<Stage>> {
        let mut archive = sevenz_rust2::ArchiveReader::new(
            io::Cursor::new({
                let mut bytes = Vec::new();
                std::io::Read::read_to_end(&mut { file }, &mut bytes)?;
                bytes
            }),
            sevenz_rust2::Password::empty(),
        )?;
        let (ffmpeg, mut video) = Stage::new(dir, "tmp")?;
        let (ffprobe, mut probe) = Stage::new(dir, "tmp")?;
        let mut seen = [false; 2];
        archive.for_each_entries(|entry, stream| {
            let path = entry.name().replace('\\', "/");
            let (index, out) = if path.ends_with("/bin/ffmpeg.exe") {
                (0, &mut video)
            } else if path.ends_with("/bin/ffprobe.exe") {
                (1, &mut probe)
            } else {
                io::copy(stream, &mut io::sink())?;
                return Ok(true);
            };
            if seen[index] || entry.size() == 0 || entry.size() > 512 * 1024 * 1024 {
                return Err(io::Error::other("Invalid Essentials archive entry").into());
            }
            if io::copy(stream, out)? != entry.size() {
                return Err(io::Error::other("Incomplete Essentials archive entry").into());
            }
            seen[index] = true;
            Ok(true)
        })?;
        if !seen.iter().all(|v| *v) {
            return Err("Missing ffmpeg.exe or ffprobe.exe".into());
        }
        video.sync_all()?;
        probe.sync_all()?;
        Ok(vec![ffmpeg, ffprobe])
    }
    fn receive(response: ureq::Response, file: &mut fs::File) -> Result<()> {
        let size = response
            .header("Content-Length")
            .and_then(|v| v.parse::<f64>().ok());
        let mut stream = response.into_reader();
        let mut buffer = [0u8; 65536];
        let mut count = 0u64;
        let start = std::time::Instant::now();
        let mut last = None;
        loop {
            live::check()?;
            let n = stream.read(&mut buffer)?;
            if n == 0 {
                break;
            }
            count += n as u64;
            if count > 512 * 1024 * 1024 {
                return Err("Unexpected package size".into());
            }
            file.write_all(&buffer[..n])?;
            if last.is_none_or(|t: std::time::Instant| t.elapsed().as_millis() > 250) {
                live::bar(
                    count as f64,
                    size,
                    Some(count as f64 / start.elapsed().as_secs_f64()),
                    None,
                    false,
                );
                last = Some(std::time::Instant::now());
            }
        }
        live::check()?;
        live::bar(
            count as f64,
            size,
            Some(count as f64 / start.elapsed().as_secs_f64()),
            Some(0.),
            true,
        );
        Ok(())
    }
    const ESSENTIALS: &str = "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.7z";
    fn checksum_text(raw: &str) -> Result<String> {
        let hex = raw
            .trim()
            .trim_start_matches('\u{feff}')
            .split_whitespace()
            .next()
            .ok_or("Missing Essentials checksum")?;
        if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("Invalid FFmpeg Essentials SHA-256".into());
        }
        Ok(format!("sha256:{}", hex.to_ascii_lowercase()))
    }
    #[test]
    fn essentials_digest() {
        assert!(ESSENTIALS.ends_with("ffmpeg-release-essentials.7z"));
        let hex = "AB".repeat(32);
        assert_eq!(
            checksum_text(&format!("{hex}  ffmpeg.zip\r\n")).unwrap(),
            format!("sha256:{}", hex.to_lowercase())
        );
        assert!(checksum_text("<html>Unavailable</html>").is_err());
        assert!(checksum_text(&"Z".repeat(64)).is_err());
    }
    #[test]
    #[ignore = "needs an official Essentials 7z and its .sha256 file"]
    fn official_essentials() -> Result<()> {
        let path = env::var("REEL_TEST_7Z")?;
        let digest = checksum_text(&fs::read_to_string(format!("{path}.sha256"))?)?;
        let mut f = fs::File::open(path)?;
        verify(&mut f, &digest)?;
        let files = essentials(f, &env::temp_dir())?;
        assert_eq!(files.len(), 2);
        for file in files {
            let mut magic = [0; 2];
            std::io::Read::read_exact(&mut fs::File::open(file.0.as_path())?, &mut magic)?;
            assert_eq!(&magic, b"MZ");
        }
        Ok(())
    }
    pub fn install(repo: &str, asset: &str, names: &[&str]) -> Result<()> {
        let dir = home().join("tools");
        fs::create_dir_all(&dir)?;
        let client = ureq::AgentBuilder::new()
            .user_agent(concat!("ReelFetch/", env!("CARGO_PKG_VERSION")))
            .timeout_connect(std::time::Duration::from_secs(20))
            .timeout_read(std::time::Duration::from_secs(90))
            .build();
        let stamp = dir.join(format!("{}.sha256", names[0]));
        let (url, digest) = if asset == "ffmpeg-release-essentials.7z" {
            // An older installation may already contain this release from the ZIP.
            if let Ok(old) = fs::read_to_string(&stamp) {
                if names.iter().all(|n| dir.join(n).is_file())
                    && !dir.join("essentials.7z.sha256").is_file()
                {
                    let endpoint = ESSENTIALS.replace(".7z", ".zip.sha256");
                    if let Ok(reply) = client.get(&endpoint).call() {
                        let mut text = String::new();
                        if reply
                            .into_reader()
                            .take(4096)
                            .read_to_string(&mut text)
                            .is_ok()
                            && checksum_text(&text).ok().as_deref() == Some(old.as_str())
                        {
                            println!("  Current  {repo}");
                            return Ok(());
                        }
                    }
                }
            }
            let mut raw = String::new();
            client
                .get(&format!("{ESSENTIALS}.sha256"))
                .call()?
                .into_reader()
                .take(4096)
                .read_to_string(&mut raw)?;
            (ESSENTIALS.to_owned(), checksum_text(&raw)?)
        } else {
            let data: Value = serde_json::from_reader(
                client
                    .get(&format!(
                        "https://api.github.com/repos/{repo}/releases/latest"
                    ))
                    .call()?
                    .into_reader()
                    .take(8_000_000),
            )?;
            let item = data["assets"]
                .as_array()
                .and_then(|a| a.iter().find(|v| v["name"] == asset))
                .ok_or("Release asset missing")?;
            let digest = item["digest"]
                .as_str()
                .filter(|d| d.starts_with("sha256:") && d.len() == 71)
                .ok_or("Missing SHA-256")?;
            let url = item["browser_download_url"]
                .as_str()
                .filter(|s| s.starts_with(&format!("https://github.com/{repo}/releases/download/")))
                .ok_or("Unexpected asset URL")?;
            (url.to_owned(), digest.to_owned())
        };
        if fs::read_to_string(&stamp).as_deref().ok() == Some(digest.as_str())
            && names.iter().all(|n| dir.join(n).is_file())
        {
            println!("  Current  {repo}");
            return Ok(());
        }
        println!("  Downloading {asset} ...");
        let (temp, mut f) = Stage::new(&dir, "download")?;
        receive(client.get(&url).call()?, &mut f)?;
        f.sync_all()?;
        drop(f);
        let mut file = fs::File::open(&temp.0)?;
        verify(&mut file, &digest)?;
        let mut stages = if asset.ends_with(".tar.xz") {
            let mut results = Vec::new();
            for name in names {
                let (stage, dst) = Stage::new(&dir, "tmp")?;
                let entry = format!("{}/bin/{name}", asset.trim_end_matches(".tar.xz"));
                let mut process = Command::new("tar")
                    .arg("-xJOf")
                    .arg(&temp.0)
                    .arg(entry)
                    .stdout(dst)
                    .stdin(Stdio::null())
                    .spawn()?;
                while process.try_wait()?.is_none() {
                    if live::cancelled() {
                        let _ = process.kill();
                        let _ = process.wait();
                        live::check()?;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(80));
                }
                if !process.wait()?.success() || stage.0.metadata()?.len() == 0 {
                    return Err("Cannot extract FFmpeg. Check tar and xz.".into());
                }
                results.push(stage);
            }
            results
        } else if asset.ends_with(".7z") {
            println!("  Verified. Unpacking FFmpeg Essentials...");
            essentials(file, &dir)?
        } else if asset.ends_with(".zip") {
            extract(file, &dir, names)?
        } else {
            drop(file);
            vec![temp]
        };
        live::check()?;
        #[cfg(unix)]
        for stage in &stages {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&stage.0, fs::Permissions::from_mode(0o755))?;
        }
        if stages.len() != names.len() {
            return Err("Incomplete tool archive".into());
        }
        let mut targets: Vec<_> = names.iter().map(|n| dir.join(n)).collect();
        let mut stamps = vec![stamp];
        if asset.ends_with(".7z") {
            stamps.push(dir.join("essentials.7z.sha256"));
        }
        for path in stamps {
            let (stage, mut out) = Stage::new(&dir, "tmp")?;
            out.write_all(digest.as_bytes())?;
            out.sync_all()?;
            stages.push(stage);
            targets.push(path);
        }
        replace_set(&stages, &targets)?;
        println!("  Verified and installed {repo}");
        Ok(())
    }
    // Keep each tool and its version stamps together on ordinary install errors.
    fn replace_set(stages: &[Stage], targets: &[PathBuf]) -> Result<()> {
        if targets.len() != stages.len() {
            return Err("Incomplete update".into());
        }
        let mut moved = Vec::new();
        let result = (|| -> Result<()> {
            for (stage, dest) in stages.iter().zip(targets) {
                live::check()?;
                let old = match fs::symlink_metadata(dest) {
                    Ok(meta) if meta.is_file() => {
                        let backup = stage.0.with_extension("tmp.backup");
                        if backup.try_exists()? {
                            return Err("Previous update backup exists".into());
                        }
                        fs::rename(dest, &backup)?;
                        Some(backup)
                    }
                    Ok(_) => {
                        return Err(format!("Expected a regular file at {}", dest.display()).into())
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
                    Err(e) => return Err(e.into()),
                };
                moved.push((dest, old));
                fs::rename(&stage.0, dest)?;
            }
            Ok(())
        })();
        if let Err(err) = result {
            let mut failures = Vec::new();
            for (dest, old) in moved.into_iter().rev() {
                let restore = match &old {
                    Some(path) => fs::rename(path, dest),
                    None if !dest.exists() => continue,
                    None => fs::remove_file(dest),
                };
                if let Err(e) = restore {
                    failures.push(format!("{} (backup {:?}): {e}", dest.display(), old));
                }
            }
            if failures.is_empty() {
                return Err(err);
            }
            return Err(format!("{err}. Recovery needed: {}", failures.join(", ")).into());
        }
        for (_, path) in moved {
            if let Some(path) = path {
                if let Err(e) = fs::remove_file(&path) {
                    eprintln!("Old backup retained at {}: {e}", path.display());
                }
            }
        }
        Ok(())
    }

    #[test]
    fn failed_pair_restores_original_and_removes_new_files() {
        let dir = env::temp_dir().join(format!("rf-rollback-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let targets = [dir.join("existing"), dir.join("new"), dir.join("blocked")];
        fs::write(&targets[0], b"original").unwrap();
        fs::create_dir(&targets[2]).unwrap();
        let stages: Vec<_> = (0..3).map(|_| Stage::new(&dir, "tmp").unwrap().0).collect();
        assert!(replace_set(&stages, &targets).is_err());
        assert_eq!(fs::read(&targets[0]).unwrap(), b"original");
        assert!(!targets[1].exists());
        drop(stages);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn checksum() {
        let (tmp, mut f) = Stage::new(&env::temp_dir(), "test").unwrap();
        f.write_all(b"abc").unwrap();
        drop(f);
        let mut f = fs::File::open(&tmp.0).unwrap();
        assert!(verify(&mut f, "wrong").is_err());
        verify(
            &mut f,
            "sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        )
        .unwrap();
    }
    #[test]
    fn zip_selection() {
        let (tmp, f) = Stage::new(&env::temp_dir(), "test").unwrap();
        let mut w = zip::ZipWriter::new(f);
        w.start_file("bin/tool.exe", zip::write::SimpleFileOptions::default())
            .unwrap();
        w.write_all(b"demo").unwrap();
        drop(w.finish().unwrap());
        let out = extract(
            fs::File::open(&tmp.0).unwrap(),
            &env::temp_dir(),
            &["tool.exe"],
        )
        .unwrap();
        assert_eq!(fs::read(&out[0].0).unwrap(), b"demo");
    }
}
#[cfg(windows)]
pub fn update(all: bool) -> Result<()> {
    let need = missing();
    if !all && need.is_empty() {
        return Ok(());
    }
    if !all {
        println!("  Missing  {}", need.join(", "));
    }
    println!(
        "  Managed tools are saved in {} and take priority over older copies.",
        home().join("tools").display()
    );
    if !gui::enabled()
        && !prompt(if all {
            "Install or update all tools from GitHub and gyan.dev? [y/N]"
        } else {
            "Download missing tools now? [y/N] Choose N to put them in tools manually"
        })?
        .eq_ignore_ascii_case("y")
    {
        return Ok(());
    }
    updates::reset();
    for (repo, asset, names) in [
        ("yt-dlp/yt-dlp", "yt-dlp.exe", &["yt-dlp.exe"][..]),
        (
            "denoland/deno",
            "deno-x86_64-pc-windows-msvc.zip",
            &["deno.exe"][..],
        ),
        (
            "Gyan FFmpeg Essentials",
            "ffmpeg-release-essentials.7z",
            &["ffmpeg.exe", "ffprobe.exe"][..],
        ),
    ] {
        if all
            || names
                .iter()
                .any(|n| need.contains(&n.trim_end_matches(".exe")))
        {
            if live::cancelled() {
                break;
            }
            if let Err(e) = packages::install(repo, asset, names) {
                if gui::enabled() {
                    return Err(e);
                }
                eprintln!("  {repo}  {e}")
            }
        }
    }
    updates::check(false);
    Ok(())
}
#[cfg(not(windows))]
pub fn update(all: bool) -> Result<()> {
    if !all {
        return Ok(());
    }
    if !cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        return Err("Automatic tool installation requires x86-64 Linux.".into());
    }
    println!(
        "  Portable tools folder  {}",
        home().join("tools").display()
    );
    if !prompt("Install or update local yt-dlp, Deno and BtbN FFmpeg from GitHub? [y/N]")?
        .eq_ignore_ascii_case("y")
    {
        return Ok(());
    }
    for (repo, asset, names) in [
        ("yt-dlp/yt-dlp", "yt-dlp_linux", &["yt-dlp"][..]),
        (
            "denoland/deno",
            "deno-x86_64-unknown-linux-gnu.zip",
            &["deno"][..],
        ),
        (
            "FFmpeg-Builds/FFmpeg-Builds",
            "ffmpeg-master-latest-linux64-gpl.tar.xz",
            &["ffmpeg", "ffprobe"][..],
        ),
    ] {
        live::check()?;
        if let Err(e) = packages::install(repo, asset, names) {
            eprintln!("  {repo}  {e}");
        }
    }
    Ok(())
}

#[cfg(windows)]
pub fn first_run() -> Result<bool> {
    let path = home().join("data/setup-seen");
    if path.exists() {
        return Ok(false);
    }
    fs::write(path, b"1")?;
    Ok(!missing().is_empty())
}
