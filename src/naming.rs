use super::*;
use std::path::PathBuf;

pub static LAST: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);
fn number(v: &Value) -> Option<u64> {
    v.as_u64()
        .or_else(|| v.as_str()?.parse().ok())
        .filter(|n| *n > 0)
}

fn quality(info: &Value) -> Option<String> {
    let streams = info["streams"].as_array()?;
    if let Some(video) = streams
        .iter()
        .find(|s| s["codec_type"] == "video" && s["disposition"]["attached_pic"] != 1)
    {
        return number(&video["height"]).map(|h| format!("{h}p"));
    }
    let audio = streams.iter().find(|s| s["codec_type"] == "audio")?;
    let rate = number(&audio["bit_rate"]).or_else(|| number(&info["format"]["bit_rate"]))?;
    Some(format!("{}kbps", rate.saturating_add(500) / 1000))
}

pub fn destination(source: &Path, base: &Path) -> PathBuf {
    let probe = tool("ffprobe")
        .args([
            "-v",
            "error",
            "-protocol_whitelist",
            "file",
            "-show_entries",
            "stream=codec_type,height,bit_rate:stream_disposition=attached_pic:format=bit_rate",
            "-of",
            "json",
            "-i",
        ])
        .arg(source)
        .stdin(Stdio::null())
        .output();
    let label = probe
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| serde_json::from_slice(&o.stdout).ok())
        .and_then(|v| quality(&v));
    match (label, base.file_stem(), base.extension()) {
        (Some(label), Some(stem), Some(ext)) => base.with_file_name(format!(
            "{} - {label}.{}",
            stem.to_string_lossy(),
            ext.to_string_lossy()
        )),
        _ => {
            eprintln!("  Quality unavailable. Keeping the original title.");
            base.to_owned()
        }
    }
}

pub fn native(stage: Stage, base: &Path) -> Result<()> {
    let dest = destination(&stage.0, base);
    if dest.exists() {
        gui::message(&format!("Already saved • {}", dest.display()));
        println!("  {}  {}", out(GREEN, "Already saved"), dest.display());
        return Ok(());
    }
    stage.publish(&dest)?;
    *LAST.lock().unwrap() = dest.file_name().map(PathBuf::from);
    Ok(())
}

#[derive(Clone, Copy)]
pub enum Output {
    Keep,
    Video(u32),
    Mp3 {
        kbps: u32,
        tags: bool,
        normalize: bool,
    },
}

fn mp3(
    src: &Path,
    work: &Path,
    rate: u32,
    tags: bool,
    normalize: bool,
    title: &str,
    artist: &str,
) -> Result<Stage> {
    let (stage, file) = Stage::new(work, "mp3")?;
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
    .arg(src);
    let cover = src.with_extension("jpg");
    if tags && cover.is_file() {
        cmd.args(["-protocol_whitelist", "file", "-i"])
            .arg(&cover)
            .args([
                "-map",
                "1:v:0",
                "-c:v",
                "mjpeg",
                "-disposition:v:0",
                "attached_pic",
            ]);
    }
    cmd.args([
        "-map",
        "0:a:0",
        "-c:a",
        "libmp3lame",
        "-ar",
        "44100",
        "-id3v2_version",
        "3",
    ]);
    if tags {
        cmd.arg("-metadata")
            .arg(format!("title={title}"))
            .arg("-metadata")
            .arg(format!("artist={artist}"));
    }
    if normalize {
        // Loudness is undefined for complete silence. Never pass nonfinite samples to LAME.
        let layout = if matches!(rate, 64 | 96) {
            "aformat=channel_layouts=mono,"
        } else {
            ""
        };
        cmd.arg("-af").arg(format!("{layout}loudnorm=I=-16:TP=-1.5:LRA=11,aeval='if(isnan(val(ch))+isinf(val(ch)),0,val(ch))':c=same"));
    }
    if matches!(rate, 64 | 96) {
        cmd.args(["-ac", "1"]);
    }
    if rate == 0 {
        cmd.args(["-q:a", "0"]);
    } else {
        cmd.arg("-b:a").arg(format!("{rate}k"));
    }
    cmd.arg(&stage.0);
    live::child(&mut cmd, false)?;
    live::check()?;
    Ok(stage)
}

// yt-dlp reports one completed item at a time. Keep captions beside that item.
pub fn finish(work: &Path, json: &str, output: Output, title_only: bool) -> io::Result<()> {
    let (input, title, artist): (PathBuf, String, String) = serde_json::from_str(json)?;
    let src = input.canonicalize()?;
    let dir = src.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let root = work.canonicalize()?;
    if dir.parent() != Some(&root)
        || !dir
            .file_name()
            .unwrap()
            .to_string_lossy()
            .chars()
            .all(|c| c.is_ascii_digit())
        || !src.is_file()
    {
        return Err(io::Error::other("Unexpected download path"));
    }
    let mut base = work.parent().unwrap().join(src.file_name().unwrap());
    gui::phase("Preparing the final file…");
    let converted = match output {
        Output::Video(h) => compat::prepare(&src, work, h),
        Output::Mp3 {
            kbps,
            tags,
            normalize,
        } => mp3(&src, work, kbps, tags, normalize, &title, &artist).map(Some),
        Output::Keep => Ok(None),
    }
    .map_err(|e| io::Error::other(e.to_string()))?;
    let media = converted.as_ref().map_or(src.as_path(), |s| s.0.as_path());
    if matches!(output, Output::Mp3 { .. }) {
        base.set_extension("mp3");
    } else if converted.is_some() {
        base.set_extension("mp4");
    }
    let dest = if title_only {
        base
    } else if let Output::Mp3 {
        kbps: kbps @ (64 | 96),
        ..
    } = output
    {
        base.with_file_name(format!(
            "{} - Mono {kbps}kbps.mp3",
            src.file_stem().unwrap().to_string_lossy()
        ))
    } else {
        destination(media, &base)
    };
    if dest.exists() {
        gui::message(&format!("Already saved • {}", dest.display()));
        println!("  {}  {}", out(GREEN, "Already saved"), dest.display());
        return Ok(());
    }
    save(media, &dest)?;
    *LAST.lock().unwrap() = dest.file_name().map(PathBuf::from);
    gui::message(&format!("Saved • {}", dest.display()));
    println!("  {}  {}", out(GREEN, "SAVED"), dest.display());
    let old = src.file_stem().unwrap().to_string_lossy();
    let new = dest.file_stem().unwrap().to_string_lossy();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() || entry.path() == src {
            continue;
        }
        let file = entry.file_name();
        let name = file.to_string_lossy();
        if matches!(output, Output::Mp3 { .. }) {
            continue;
        }
        if let Some(rest) = name
            .strip_prefix(old.as_ref())
            .filter(|s| s.starts_with('.'))
        {
            let target = dest.with_file_name(format!("{new}{rest}"));
            if !target.exists() {
                save(&entry.path(), &target)?
            }
        }
    }
    Ok(())
}

fn save(src: &Path, dest: &Path) -> io::Result<()> {
    // No replacement, including on portable volumes without hard links.
    match fs::hard_link(src, dest) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Err(e),
        Err(_) => {
            let mut input = fs::File::open(src)?;
            let mut output = fs::File::create_new(dest)?;
            let result = io::copy(&mut input, &mut output).and_then(|_| output.sync_all());
            if result.is_err() {
                drop(output);
                let _ = fs::remove_file(dest);
            }
            result
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn quality_labels() {
        let audio = json!({"codec_type":"audio","bit_rate":"319999"});
        let cover = json!({"codec_type":"video","height":600,"disposition":{"attached_pic":1}});
        assert_eq!(
            quality(&json!({"streams":[cover,audio]})).as_deref(),
            Some("320kbps")
        );
        assert_eq!(
            quality(&json!({"streams":[audio,{"codec_type":"video","height":720}]})).as_deref(),
            Some("720p")
        );
        assert_eq!(
            quality(&json!({"streams":[{"codec_type":"audio"}],"format":{"bit_rate":"192400"}}))
                .as_deref(),
            Some("192kbps")
        );
        assert_eq!(quality(&json!({"streams":[]})), None);
    }
}
