use super::*;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub history: Vec<String>,
    pub rate: u32,
    pub subs: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub original: bool,
    pub native: bool,
    pub auto_update: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub tags: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub normalize: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub quiet: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_checks: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub embed: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub naming: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub appearance: Option<Value>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub saved: Vec<(String, PathBuf)>,
}
impl State {
    fn path() -> Result<PathBuf> {
        Ok(folder::settings()?.with_file_name("jobs.json"))
    }
    pub fn read() -> Result<Self> {
        if session::private() {
            if let Some(b) = session::STATE.lock().unwrap().as_ref() {
                return Ok(serde_json::from_slice(b)?);
            }
            let mut s: Self = match fs::read(Self::path()?) {
                Ok(b) => serde_json::from_slice(&b)?,
                Err(_) => Self::default(),
            };
            s.history.clear();
            s.saved.clear();
            return Ok(s);
        }
        match fs::read(Self::path()?) {
            Ok(v) => {
                let data: Value = serde_json::from_slice(&v)?;
                let state: Self = serde_json::from_value(data.clone())?;
                if ["queue", "errors", "error", "failed"]
                    .iter()
                    .any(|key| data.get(key).is_some())
                {
                    state.save()?;
                }
                Ok(state)
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.into()),
        }
    }
    pub fn save(&self) -> Result<()> {
        if session::private() {
            *session::STATE.lock().unwrap() = Some(serde_json::to_vec(self)?);
            return Ok(());
        }
        let path = Self::path()?;
        let dir = path.parent().unwrap();
        fs::create_dir_all(dir)?;
        let (tmp, mut f) = Stage::new(dir, "tmp")?;
        serde_json::to_writer_pretty(&mut f, self)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp.0, path)?;
        Ok(())
    }
    pub fn clear_history(&mut self) -> Result<()> {
        if !prompt("Clear all history? Downloaded files will stay. [y/N]")?
            .eq_ignore_ascii_case("y")
        {
            return Ok(());
        }
        let old = std::mem::take(&mut self.history);
        let index = std::mem::take(&mut self.saved);
        if let Err(e) = self.save() {
            self.history = old;
            self.saved = index;
            return Err(e);
        }
        println!("  History cleared.");
        Ok(())
    }
    pub fn reset(&mut self, folder: &mut PathBuf) -> Result<()> {
        if !prompt("Reset all settings and save location? History and files will stay. [y/N]")?
            .eq_ignore_ascii_case("y")
        {
            return Ok(());
        }
        let fresh = Self {
            history: self.history.clone(),
            saved: self.saved.clone(),
            ..Self::default()
        };
        fresh.save()?;
        if let Err(e) = folder::reset() {
            self.save()?;
            return Err(e);
        }
        *self = fresh;
        *folder = folder::default_dir();
        println!("  Default settings restored.");
        Ok(())
    }
    pub fn options(&mut self, folder: &mut PathBuf) -> Result<()> {
        println!("  [1] Limit   {} KiB/s (0 = unlimited)\n  [2] Subtitles   {}\n  [3] Prefer native streams   {}\n  [4] Clear history",self.rate,if self.subs.is_empty(){"off"}else{&self.subs},self.native);
        #[cfg(windows)]
        println!("  [5] Quiet mode (disable taskbar flash)   {}", self.quiet);
        println!(
            "  [6] Video mode   {}",
            if self.original {
                "Original quality"
            } else {
                "Compatibility"
            }
        );
        println!("  [7] Reset all settings and save location");
        println!("  [8] Metadata and artwork {}   [9] MP3 normalization {}\n  [10] Embed subtitles {}  [11] Naming {}",self.tags,self.normalize,self.embed,if self.naming.is_empty(){"quality"}else{&self.naming});
        #[cfg(windows)]
        println!(
            "  [12] Weekly tool checks   {}",
            if self.no_checks { "off" } else { "on" }
        );
        match prompt("Setting [Enter to return]")?.as_str() {
            "1" => self.rate = prompt("KiB/s [0 = unlimited]")?.parse()?,
            "2" => {
                let s = prompt("Languages e.g. en,ms,zh-Hans [Enter = off]")?;
                if !s.is_empty()
                    && !s.split(',').all(|l| {
                        !l.is_empty()
                            && l.starts_with(|c: char| c.is_ascii_alphabetic())
                            && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
                    })
                {
                    return Err("Invalid language code".into());
                }
                self.subs = s
            }
            "6" => match crate::input::read(
                "Video mode  [1] Compatibility MP4   [2] Original quality   [Esc] Back",
            )?
            .as_str()
            {
                "1" => self.original = false,
                "2" => self.original = true,
                _ => return Ok(()),
            },
            "3" => self.native = !self.native,
            #[cfg(windows)]
            "5" => self.quiet = !self.quiet,
            #[cfg(windows)]
            "12" => {
                self.no_checks = !self.no_checks;
                self.save()?;
                updates::reset();
                updates::check(false);
                return Ok(());
            }
            "8" => self.tags = !self.tags,
            "9" => self.normalize = !self.normalize,
            "10" => self.embed = !self.embed,
            "11" => {
                self.naming =
                    match prompt("1 Title + quality, 2 Artist + title + quality, 3 Title only")?
                        .as_str()
                    {
                        "2" => "artist",
                        "3" => "title",
                        _ => "",
                    }
                    .into()
            }
            "4" => return self.clear_history(),
            "7" => return self.reset(folder),
            _ => return Ok(()),
        }
        self.save()
    }
    pub fn process(
        &mut self,
        dir: &Path,
        mode: &str,
        links: Vec<String>,
        shutdown: bool,
    ) -> Result<()> {
        let count = links.len();
        let mut failed = 0;
        for (i, link) in links.into_iter().enumerate() {
            println!(
                "\n  {}  {}/{}   {}   {}",
                out(CYAN, "QUEUE"),
                i + 1,
                count,
                mode,
                host(&link)
            );
            live::check()?;
            match execute(mode, &link, dir, self) {
                Err(e) if live::cancelled() => return Err(e),
                Ok(()) => {
                    self.record(mode, &link, dir);
                }
                Err(e) => {
                    failed += 1;
                    eprintln!("  {}  {e}", status(RED, "FAILED"))
                }
            }
            self.save()?;
        }
        notify::finish(failed > 0);
        if failed > 0 {
            println!("  {failed} failed. Enter the URLs again to retry.")
        } else if shutdown && count > 0 {
            #[cfg(windows)]
            {
                println!("  Shutdown in 60 seconds. Press Ctrl+C to cancel.");
                live::wait(std::time::Duration::from_secs(60))?;
                if !Command::new("shutdown.exe")
                    .args(["/s", "/t", "0"])
                    .status()?
                    .success()
                {
                    return Err("Shutdown failed".into());
                }
            }
        }
        Ok(())
    }
    pub fn record(&mut self, mode: &str, link: &str, dir: &Path) {
        if session::private() {
            return;
        }
        if matches!(mode, "formats" | "info") {
            return;
        }
        if mode != "list" {
            if let Some(path) = naming::LAST.lock().unwrap().take() {
                let key = key(mode, link, self.original);
                self.saved.retain(|(k, _)| k != &key);
                self.saved.insert(0, (key, path));
                self.saved.truncate(500);
            }
        }
        let t = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        self.history.insert(
            0,
            format!(
                "{}  {mode:10}  {}  {}",
                age_stamp(t),
                source(link),
                dir.strip_prefix(setup::home()).unwrap_or(dir).display()
            ),
        );
        self.history.truncate(100);
    }
}
fn age_stamp(t: u64) -> String {
    let days = t / 86400;
    let mut year = 1970;
    let mut left = days;
    let leap = |y: u64| y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    loop {
        let n = if leap(year) { 366 } else { 365 };
        if left < n {
            break;
        }
        left -= n;
        year += 1
    }
    let mut month = 1;
    for n in [
        31,
        if leap(year) { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ] {
        if left < n {
            break;
        }
        left -= n;
        month += 1
    }
    format!(
        "{year}-{month:02}-{:02} UTC {:02}:{:02}",
        left + 1,
        t / 3600 % 24,
        t / 60 % 60
    )
}
pub fn source(link: &str) -> String {
    if let Ok(url) = web(link) {
        let id = url
            .query_pairs()
            .find(|(k, _)| k == "v")
            .map(|(_, v)| v.to_string())
            .unwrap_or_else(|| {
                url.path_segments()
                    .and_then(|mut p| p.next_back())
                    .unwrap_or("")
                    .to_string()
            });
        format!(
            "{} / {}",
            host(link),
            clean(&id).chars().take(48).collect::<String>()
        )
    } else {
        String::new()
    }
}
pub fn host(s: &str) -> String {
    web(s)
        .ok()
        .and_then(|v| v.host_str().map(str::to_owned))
        .unwrap_or_default()
}
fn details(info: &Value) {
    gui::message(&format!(
        "{}\n{} • {} seconds\n{}",
        info["title"], info["resolution"], info["duration"], info["uploader"]
    ));
    let bytes = info["filesize"]
        .as_f64()
        .or_else(|| info["filesize_approx"].as_f64());
    let dur = info["duration"].as_f64().map(|s| s as u64);
    println!(
        "  {}  {}  {}  {}",
        out(CYAN, "MEDIA"),
        clean(info["title"].as_str().unwrap_or("Unknown")),
        dur.map(|t| format!("{}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60))
            .unwrap_or_default(),
        bytes
            .map(|b| format!("~{:.1} MiB", b / 1048576.))
            .unwrap_or_else(|| "Size unknown".into())
    );
}
fn key(mode: &str, link: &str, original: bool) -> String {
    use sha2::{Digest, Sha256};
    format!(
        "{:x}",
        Sha256::digest(format!(
            "{mode}|{}|{link}",
            original
                && !matches!(mode, "flac" | "opus" | "wav" | "m4a")
                && !mode.starts_with("mp3")
        ))
    )
}
pub fn existing(mode: &str, link: &str, folder: &Path, state: &State) -> Option<PathBuf> {
    let id = key(mode, link, state.original);
    state
        .saved
        .iter()
        .find(|(k, _)| k == &id)
        .map(|(_, p)| folder.join(p))
        .filter(|p| p.is_file() && p.parent() == Some(folder))
}
pub fn execute(mode: &str, link: &str, folder: &Path, state: &State) -> Result<()> {
    live::check()?;
    eprintln!("  Ctrl+C cancels the current job and remaining batch.");
    let url = web(link)?;
    if mode == "info" {
        details(&inspect(link)?);
        return Ok(());
    }
    if mode == "formats" {
        return legacy(mode, link, folder);
    }
    *naming::LAST.lock().unwrap() = None;
    if let Some(p) = existing(mode, link, folder, state) {
        let msg = format!("Already saved • {}", p.display());
        println!("{msg}");
        gui::message(&msg);
        return Ok(());
    }
    let cap = mode.parse::<u32>().ok().filter(|n| (1..=16384).contains(n));
    let audio = match mode {
        "mp3" | "mp3-320" | "mp3-192" | "mp3-128" | "mp3-96" | "mp3-64" => Some("mp3"),
        "opus" | "flac" | "m4a" | "wav" => Some(mode),
        _ => None,
    };
    if cap.is_none() && audio.is_none() && !matches!(mode, "best" | "list") {
        return Err("Unknown mode. Run ReelFetch-terminal --help".into());
    }
    let media = matches!(
        url.path()
            .rsplit('.')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str(),
        "mp4"
            | "m4v"
            | "mov"
            | "webm"
            | "mkv"
            | "mp3"
            | "wav"
            | "aac"
            | "m4a"
            | "flac"
            | "ogg"
            | "opus"
    );
    if !state.tags
        && !state.normalize
        && state.naming.is_empty()
        && state.rate == 0
        && state.subs.is_empty()
        && ((media && mode == "mp3")
            || (state.native
                && (state.original || mode == "mp3")
                && matches!(mode, "best" | "1080" | "720" | "mp3")))
    {
        return legacy(mode, link, folder);
    }
    fs::create_dir_all(folder)?;
    let folder = std::path::absolute(folder)?;
    let mut cmd = extractor();
    cmd.args([ "--no-overwrites", "--windows-filenames",
        "--progress", "--progress-delta","0.3"])
        .args(["--print","before_dl:  MEDIA  %(title)s  |  %(duration_string)s  |  %(resolution)s  |  ~%(filesize,filesize_approx)B"])
        ;
    if mode == "list" {
        cmd.arg("--yes-playlist");
    }
    let compatibility = (audio.is_none() && !state.original).then_some(cap.unwrap_or(1080));
    if let Some(h) = compatibility {
        cmd.arg("-f")
            .arg(format!("bv[height<=?{h}]+ba/b[height<=?{h}]/bv+ba/b/bv/ba"))
            .arg("-S")
            .arg(format!("res:{h},fps:30,vcodec:h264,acodec:aac,ext:mp4"));
    } else if let Some(h) = cap {
        cmd.arg("-f")
            .arg(format!("bv*[height<={h}]+ba/b[height<={h}]"));
    }
    let mp3 = audio == Some("mp3")
        && (matches!(mode, "mp3-96" | "mp3-64") || state.normalize || state.tags);
    if state.tags {
        if mp3 {
            cmd.args(["--write-thumbnail", "--convert-thumbnails", "jpg"]);
        } else {
            cmd.arg("--embed-metadata");
            if matches!(audio, Some("flac" | "m4a" | "opus")) {
                cmd.arg("--embed-thumbnail");
            }
        }
    }
    if mp3 {
        // Take the original stream. Encode once, including when the source is MP3.
        cmd.args(["-f", "ba/b"]);
    } else if let Some(format) = audio {
        cmd.args([
            "-f",
            "ba/b",
            "-x",
            "--audio-format",
            format,
            "--audio-quality",
            match mode {
                "mp3-320" => "320K",
                "mp3-192" => "192K",
                "mp3-128" => "128K",
                _ => "0",
            },
        ]);
    } else if !state.subs.is_empty() {
        if state.embed {
            cmd.arg("--embed-subs");
        }
        cmd.args([
            "--write-subs",
            "--write-auto-subs",
            "--sub-langs",
            &state.subs,
        ]);
    }
    if state.rate > 0 {
        cmd.arg("--limit-rate").arg(format!("{}K", state.rate));
    }
    let output = match (mode, compatibility) {
        _ if mp3 => naming::Output::Mp3 {
            kbps: mode
                .strip_prefix("mp3-")
                .and_then(|s| s.parse().ok())
                .unwrap_or(0),
            tags: state.tags,
            normalize: state.normalize,
        },
        (_, Some(h)) => naming::Output::Video(h),
        _ => naming::Output::Keep,
    };
    live::website(&mut cmd, &folder, link, output, &state.naming)
}
