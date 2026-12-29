mod compat;
mod diagnostics;
mod developer;
mod folder;
mod gui;
mod input;
mod jobs;
mod live;
mod menu;
mod naming;
mod notify;
mod queue;
mod session;
mod setup;
mod ui;
mod updates;
use ui::*;
mod transfer;
use serde_json::Value;
use std::{
    env, fs,
    io::{self, Write},
    path::Path,
    process::{Command, Stdio},
};
use transfer::{fetch, Stage};
use url::Url;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const HELP: &str = "ReelFetch-terminal   /   media downloader

  ReelFetch-terminal [--private]             interactive terminal
  ReelFetch-terminal MODE URL [FOLDER]       one job
  Press P for portable folder details. Ctrl+C cancels a download.\n  ReelFetch-terminal doctor                  check tools\n  D in the menu saves the default folder. FOLDER overrides it for one job.

  best, 2160, 1440, 1080, 720, 480 or a custom height\n  mp3 (best), mp3-320, mp3-192, mp3-128, mp3-96 (PA mono), mp3-64 (speech mono), flac, wav, m4a, opus, info
  formats   inspect available streams   list  download playlist";
fn web(link: &str) -> Result<Url> {
    let u = Url::parse(link)?;
    if !matches!(u.scheme(), "http" | "https")
        || !u.username().is_empty()
        || u.password().is_some()
        || link.chars().any(char::is_control)
    {
        return Err("Use an HTTP(S) URL without embedded credentials".into());
    }
    Ok(u)
}
fn clean(s: &str) -> String {
    let name: String = s
        .chars()
        .take(100)
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*%".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let name = name.trim_matches([' ', '.']);
    let stem = name.split('.').next().unwrap_or("").trim().to_uppercase();
    if name.is_empty() {
        return "media".into();
    }
    if matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || stem.starts_with("COM")
        || stem.starts_with("LPT")
    {
        format!("_{name}")
    } else {
        name.into()
    }
}
fn tool(name: &str) -> Command {
    setup::command(name)
}
fn extractor() -> Command {
    let mut cmd = tool("yt-dlp");
    cmd.args([
        "--encoding",
        "utf-8",
        "--ignore-config",
        "--no-cache-dir",
        "--no-playlist",
        "--no-warnings",
        "--retries",
        "3",
        "--fragment-retries",
        "3",
        "--extractor-retries",
        "3",
        "--retry-sleep",
        "http:exp=1:8",
        "--retry-sleep",
        "fragment:exp=1:8",
        "--retry-sleep",
        "extractor:exp=1:8",
    ]);
    cmd
}
fn inspect(link: &str) -> Result<Value> {
    eprintln!("  {}", status(CYAN, "Reading available formats..."));
    let data = live::child(extractor().args(["-J", "--", link]), true)?;
    Ok(serde_json::from_slice(&data)?)
}
fn native(dir: &Path, info: &Value, cap: u64, audio: bool) -> Result<()> {
    if info["is_live"] == true {
        return Err("Live source".into());
    }
    let formats = info["formats"].as_array().ok_or("No stream list")?;
    // Upstream orders formats by preference. Preserve its codec and language ordering.
    let stream = formats
        .iter()
        .rev()
        .find(|f| {
            let height = f["height"].as_f64().unwrap_or(0.);
            let sound = f["acodec"] != "none";
            if audio {
                sound && f["vcodec"] == "none"
            } else {
                f["vcodec"] != "none" && (cap == 0 || (height > 0. && height <= cap as f64))
            }
        })
        .or_else(|| {
            if audio {
                formats.iter().rev().find(|f| f["acodec"] != "none")
            } else {
                None
            }
        })
        .ok_or("No matching stream")?;
    let separate = !audio && stream["acodec"] == "none";
    let ext = if audio {
        "mp3"
    } else if separate {
        "mkv"
    } else {
        stream["ext"]
            .as_str()
            .filter(|x| matches!(*x, "mp4" | "webm" | "mov" | "mkv" | "flv" | "avi" | "3gp"))
            .ok_or("Unknown container")?
    };
    let title = clean(info["title"].as_str().unwrap_or("video"));
    let name = format!("{title}.{ext}");
    let path = dir.join(&name);
    let download = |f: &Value| -> Result<Stage> {
        if !matches!(f["protocol"].as_str(), Some("http" | "https"))
            || f["fragments"].is_array()
            || f["has_drm"] == true
        {
            return Err("Requires specialist downloader".into());
        }
        fetch(
            dir,
            f["url"].as_str().ok_or("Missing URL")?,
            &f["http_headers"],
        )
    };
    println!("  {name}");
    let first = download(stream)?;
    if !audio && !separate {
        return naming::native(first, &path);
    }
    let second = if separate {
        Some(download(
            formats
                .iter()
                .rev()
                .find(|f| f["vcodec"] == "none" && f["acodec"] != "none")
                .ok_or("Missing audio")?,
        )?)
    } else {
        None
    };
    let (output, file) = Stage::new(dir, ext)?;
    drop(file);
    let mut cmd = tool("ffmpeg");
    cmd.args([
        "-nostdin",
        "-v",
        "error",
        "-y",
        "-protocol_whitelist",
        "file",
        "-i",
    ])
    .arg(&first.0);
    if let Some(sound) = second.as_ref() {
        cmd.args(["-protocol_whitelist", "file", "-i"])
            .arg(&sound.0)
            .args(["-map", "0:v:0", "-map", "1:a:0", "-c", "copy"]);
    } else {
        cmd.args(["-vn", "-c:a", "libmp3lame", "-q:a", "0"]);
    }
    eprintln!("  Processing media...");
    live::child(cmd.arg(&output.0), false)?;
    naming::native(output, &path)
}
fn legacy(mode: &str, link: &str, folder: &Path) -> Result<()> {
    let url = web(link)?;
    let cap = match mode {
        "1080" => 1080,
        "720" => 720,
        "best" | "mp3" | "list" | "formats" => 0,
        _ => return Err("Unknown mode. Run ReelFetch-terminal --help".into()),
    };
    let mut cmd = extractor();
    if mode == "formats" {
        cmd.arg("-F");
    } else {
        fs::create_dir_all(folder)?;
        let dir = fs::canonicalize(folder)?;
        let raw = url
            .path_segments()
            .and_then(|mut s| s.next_back())
            .unwrap_or("media");
        let file = clean(raw);
        let ext = Path::new(&file)
            .extension()
            .and_then(|v| v.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let media = matches!(
            ext.as_str(),
            "mp4"
                | "m4v"
                | "webm"
                | "mov"
                | "mkv"
                | "avi"
                | "mp3"
                | "ogg"
                | "opus"
                | "m4a"
                | "aac"
                | "flac"
                | "wav"
                | "ts"
                | "mpeg"
                | "mpg"
                | "3gp"
                | "flv"
        );
        if media && mode == "mp3" {
            let stem = Path::new(raw)
                .file_stem()
                .and_then(|v| v.to_str())
                .unwrap_or("media");
            let info = serde_json::json!({"title":stem,"formats":[{"url":link,"protocol":url.scheme(),"vcodec":"none","acodec":"unknown"}]});
            return native(&dir, &info, 0, true);
        }
        if mode == "list" {
            cmd.arg("--yes-playlist");
        } else {
            let info = inspect(link)?;
            match native(&dir, &info, cap, mode == "mp3") {
                Ok(()) => return Ok(()),
                Err(e) if live::cancelled() => return Err(e),
                Err(e) => eprintln!("  {} ({e})", status(YELLOW, "Switching to yt-dlp")),
            }
        }
        cmd.args(["--no-overwrites", "--windows-filenames"]);
        if cap > 0 {
            cmd.arg("-f")
                .arg(format!("bv*[height<={cap}]+ba/b[height<={cap}]"));
        }
        if mode == "mp3" {
            cmd.args(["-x", "--audio-format", "mp3", "--audio-quality", "0"]);
        }
    }
    if mode == "formats" {
        live::child(cmd.args(["--", link]), false)?;
        Ok(())
    } else {
        live::website(
            &mut cmd,
            &std::path::absolute(folder)?,
            link,
            naming::Output::Keep,
            "",
        )
    }
}
fn prompt(label: &str) -> Result<String> {
    print!("  {} ", out(ORANGE, &format!("{label} >")));
    io::stdout().flush()?;
    let mut input = String::new();
    if io::stdin().read_line(&mut input)? == 0 {
        return Ok("q".into());
    }
    Ok(input.trim().to_owned())
}
fn run(mode: &str, link: &str, folder: &Path) -> Result<()> {
    let mut state = jobs::State::read()?;
    let result = jobs::execute(mode, link, folder, &state);
    if !matches!(mode, "info" | "formats") {
        notify::finish(result.is_err())
    }
    result?;
    if !matches!(mode, "formats" | "info") {
        state.record(mode, link, folder);
        if let Err(e) = state.save() {
            eprintln!("History unavailable: {e}")
        }
    }
    Ok(())
}
fn main() {
    if let Err(e) = app() {
        eprintln!("  {}  {e}", status(RED, "ERROR"));
        std::process::exit(1)
    }
}
fn app() -> Result<()> {
    let mut args: Vec<_> = env::args().skip(1).collect();
    if args.first().is_some_and(|x| x == "--private") {
        session::set(true);
        args.remove(0);
    }
    if !gui::enabled() && args == ["--dev-test"] {
        setup::prepare()?;
        println!("{}", developer::report());
        return Ok(());
    }
    let _lock = match session::start(){
        Ok(file)=>file,
        #[cfg(windows)]
        Err(_) if gui::enabled() && notify::RestoreEvent::request()=>return Ok(()),
        Err(e)=>return Err(e)
    };
    if gui::enabled() {
        return gui::start();
    }
    live::install()?;

    #[cfg(windows)]
    if args.is_empty() || args.len() >= 2 {
        notify::console();
    }
    match &args[..] {
        [] => menu::menu(),
        [a] if a == "doctor" => diagnostics::check().report(),
        [a] if a == "--help" || a == "-h" => {
            println!("{HELP}");
            Ok(())
        }
        [mode, link] => run(mode, link, &folder::current()),
        [mode, link, dir] => run(mode, link, Path::new(dir)),
        _ => Err(HELP.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validates_links() {
        for bad in [
            "--help",
            "file:///tmp/local",
            "https://user:pass@example.org",
            "https://example.org/\n",
        ] {
            assert!(web(bad).is_err())
        }
        assert!(web("https://example.org/a?a=1&b=2").is_ok());
    }
    #[test]
    fn portable_names() {
        assert_eq!(clean(".."), "media");
        assert_eq!(clean("CON.mp4"), "_CON.mp4");
        assert_eq!(clean("夏/天:一"), "夏_天_一");
    }
    #[test]
    fn interrupted_transfer() {
        use std::io::Read;
        use std::net::TcpListener;
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let link = format!("http://{}/test.mp4", server.local_addr().unwrap());
        let handle = std::thread::spawn(move || {
            let (mut socket, _) = server.accept().unwrap();
            let mut data = [0; 4096];
            let _ = socket.read(&mut data).unwrap();
            socket
                .write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Type: video/mp4\r\nContent-Length: 1000\r\nConnection: close\r\n\r\nshort",
                )
                .unwrap();
        });
        let dir = env::temp_dir().join(format!("reel-test-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        assert!(fetch(&dir, &link, &Value::Null).is_err());
        handle.join().unwrap();
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
        fs::remove_dir(dir).unwrap()
    }
    #[test]
    fn no_overwrite() {
        let dir = env::temp_dir();
        let (original, mut f) = Stage::new(&dir, "test").unwrap();
        f.write_all(b"original").unwrap();
        drop(f);
        let (other, mut f) = Stage::new(&dir, "test").unwrap();
        f.write_all(b"new").unwrap();
        drop(f);
        assert!(other.publish(&original.0).is_err());
        assert_eq!(fs::read(&original.0).unwrap(), b"original");
    }
}
