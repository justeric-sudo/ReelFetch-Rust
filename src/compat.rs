use super::*;

fn rate(value: &Value) -> Option<f64> {
    let (n, d) = value.as_str()?.split_once('/')?;
    let fps = n.parse::<f64>().ok()? / d.parse::<f64>().ok()?;
    (fps.is_finite() && fps > 0.).then_some(fps)
}

pub fn prepare(src: &Path, work: &Path, cap: u32) -> Result<Option<Stage>> {
    let probe = live::child(
        tool("ffprobe")
            .args([
                "-v",
                "error",
                "-protocol_whitelist",
                "file",
                "-show_streams",
                "-of",
                "json",
                "-i",
            ])
            .arg(src),
        true,
    )?;
    let info: Value = serde_json::from_slice(&probe)?;
    let streams = info["streams"]
        .as_array()
        .ok_or("Missing stream metadata")?;
    let Some(video) = streams
        .iter()
        .find(|s| s["codec_type"] == "video" && s["disposition"]["attached_pic"] != 1)
    else {
        return Ok(None);
    };
    let audio = streams.iter().find(|s| s["codec_type"] == "audio");
    let copy_audio = audio.is_none_or(|a| {
        a["codec_name"] == "aac"
            && a["profile"] == "LC"
            && a["channels"].as_u64().is_some_and(|ch| ch <= 2)
    });
    let high_fps = rate(&video["avg_frame_rate"])
        .or_else(|| rate(&video["r_frame_rate"]))
        .is_some_and(|f| f > 30.);
    let resize = video["height"].as_u64().ok_or("Missing video height")? > u64::from(cap);
    let copy_video =
        video["codec_name"] == "h264" && video["pix_fmt"] == "yuv420p" && !resize && !high_fps;
    if copy_audio
        && copy_video
        && src
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("mp4"))
    {
        return Ok(None);
    }
    let (stage, file) = Stage::new(work, "mp4")?;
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
    .arg(src)
    .arg("-map")
    .arg(format!(
        "0:{}",
        video["index"].as_u64().ok_or("Missing video index")?
    ))
    .args(["-map", "0:a:0?", "-map", "0:s?", "-c:s", "mov_text"]);
    if copy_video {
        cmd.args(["-c:v", "copy"]);
    } else {
        cmd.args([
            "-c:v", "libx264", "-preset", "fast", "-crf", "18", "-pix_fmt", "yuv420p", "-vf",
        ])
        .arg(if resize {
            format!("scale=-2:{}", (cap / 2 * 2).max(2))
        } else {
            "scale=trunc(iw/2)*2:trunc(ih/2)*2".into()
        });
        if high_fps {
            cmd.args(["-r", "30"]);
        }
    }
    if copy_audio {
        cmd.args(["-c:a", "copy"]);
    } else {
        cmd.args([
            "-c:a",
            "aac",
            "-profile:a",
            "aac_low",
            "-ac",
            "2",
            "-b:a",
            "192k",
        ]);
    }
    println!("  Preparing compatible MP4  (Ctrl+C to cancel)");
    live::child(cmd.args(["-movflags", "+faststart"]).arg(&stage.0), false)?;
    Ok(Some(stage))
}
