use super::*;
use serde::{Deserialize, Serialize};
use std::{
    io::Read,
    sync::Mutex,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
const WEEK: u64 = 7 * 86400;
const TOOLS: [(&str, &str); 3] = [
    (
        "yt-dlp",
        "https://api.github.com/repos/yt-dlp/yt-dlp/releases/latest",
    ),
    (
        "deno",
        "https://api.github.com/repos/denoland/deno/releases/latest",
    ),
    (
        "ffmpeg",
        "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.7z.ver",
    ),
];
#[derive(Default, Clone, Serialize, Deserialize)]
struct Release {
    checked: u64,
    version: String,
    #[serde(default)]
    failed: u64,
}
#[derive(Default)]
struct Display {
    notice: String,
    details: String,
    running: bool,
    epoch: u64,
}
static INFO: Mutex<Display> = Mutex::new(Display {
    notice: String::new(),
    details: String::new(),
    running: false,
    epoch: 0,
});
fn clock() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn numbers(s: &str) -> Option<[u32; 4]> {
    let mut n = [0; 4];
    let mut count = 0;
    for (i, part) in s.trim().trim_start_matches('v').split('.').enumerate() {
        if i >= 4 || part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        n[i] = part.parse().ok()?;
        count += 1;
    }
    (count >= 2).then_some(n)
}
fn parse(name: &str, line: &str) -> Option<String> {
    let raw = match name {
        "ffmpeg" => line
            .strip_prefix("ffmpeg version ")?
            .split_whitespace()
            .next()?
            .split('-')
            .next()?,
        "deno" => line.strip_prefix("deno ")?.split_whitespace().next()?,
        _ => line.split_whitespace().next()?,
    };
    numbers(raw)?;
    Some(raw.into())
}
fn latest(url: &str) -> Result<String> {
    let mut raw = String::new();
    ureq::get(url)
        .timeout(Duration::from_secs(9))
        .set(
            "User-Agent",
            concat!("ReelFetch/", env!("CARGO_PKG_VERSION")),
        )
        .call()?
        .into_reader()
        .take(2_000_000)
        .read_to_string(&mut raw)?;
    let version = if url.ends_with(".ver") {
        raw.trim().to_owned()
    } else {
        serde_json::from_str::<Value>(&raw)?["tag_name"]
            .as_str()
            .ok_or("No stable tag")?
            .trim_start_matches('v')
            .to_owned()
    };
    if numbers(&version).is_none() {
        return Err("Invalid stable version".into());
    }
    Ok(version)
}
fn cache() -> std::path::PathBuf {
    setup::home().join("data/tool-releases.json")
}
fn fresh(r: &Release, now: u64) -> bool {
    r.checked <= now && now - r.checked < WEEK && numbers(&r.version).is_some()
}
fn compare(old: &str, new: &str) -> bool {
    matches!((numbers(old),numbers(new)),(Some(a),Some(b)) if b>a)
}
pub fn info() -> Value {
    let v = INFO.lock().unwrap();
    serde_json::json!({"notice":v.notice,"details":v.details,"running":v.running})
}
pub fn reset() {
    let mut v = INFO.lock().unwrap();
    let epoch = v.epoch + 1;
    *v = Display {
        epoch,
        ..Default::default()
    };
}
pub fn check(force: bool) {
    if !cfg!(windows)
        || (!force && (session::private() || jobs::State::read().map_or(true, |s| s.no_checks)))
    {
        return;
    }
    let epoch = {
        let mut v = INFO.lock().unwrap();
        if v.running {
            return;
        }
        v.running = true;
        v.epoch
    };
    let private = session::private();
    std::thread::spawn(move || {
        let now = clock();
        let cache_data: [Release; 3] = fs::read(cache())
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let workers = TOOLS
            .into_iter()
            .zip(cache_data)
            .map(|((name, url), mut r)| {
                std::thread::spawn(move || {
                    let local = diagnostics::installed(name).and_then(|v| parse(name, &v));
                    if numbers(&r.version).is_none() {
                        r.version.clear();
                    }
                    let mut offline = r.failed > 0 && r.failed <= now && now - r.failed < 86400;
                    if local.is_some() && (force || (!offline && !fresh(&r, now))) {
                        match latest(url) {
                            Ok(version) => {
                                r = Release {
                                    checked: now,
                                    version,
                                    failed: 0,
                                };
                                offline = false
                            }
                            Err(_) => {
                                offline = true;
                                r.failed = now
                            }
                        }
                    }
                    (name, local, r, offline)
                })
            })
            .collect::<Vec<_>>();
        let mut details = vec![];
        let mut changes = vec![];
        let mut releases = vec![];
        for worker in workers {
            if let Ok((name, local, r, offline)) = worker.join() {
                let label = if name == "ffmpeg" {
                    "FFmpeg Essentials"
                } else {
                    name
                };
                if let Some(old) = local {
                    let newer = compare(&old, &r.version);
                    if newer {
                        changes.push(format!("{label} {}", r.version));
                    }
                    let state = if offline {
                        "offline, last known"
                    } else if newer {
                        "available"
                    } else {
                        "latest stable"
                    };
                    details.push(format!(
                        "{label}   {old}   •   {state} {}",
                        if r.version.is_empty() {
                            "unknown"
                        } else {
                            &r.version
                        }
                    ));
                } else {
                    details.push(format!("{label}   •   missing or unrecognized version"))
                }
                releases.push(r);
            }
        }
        let mut v = INFO.lock().unwrap();
        if epoch != v.epoch {
            return;
        }
        if !private && releases.len() == 3 {
            let bytes = serde_json::to_vec(&releases).unwrap();
            if fs::read(cache()).ok().as_ref() != Some(&bytes) {
                let _ = fs::write(cache(), bytes);
            }
        }
        v.running = false;
        v.details = details.join("\n");
        v.notice = if changes.is_empty() {
            String::new()
        } else {
            format!("Updates available • {}", changes.join(", "))
        };
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn releases() {
        assert!(compare("2026.09.30", "2026.10.01"));
        assert!(compare("2.9.9", "v2.10.0"));
        assert!(!compare("9.1", "9.1.0"));
        assert!(!compare("9.2", "9.1"));
        assert!(!compare("1.0", "<html>"));
        assert_eq!(
            parse("ffmpeg", "ffmpeg version 9.1-essentials_build-www.gyan.dev").as_deref(),
            Some("9.1")
        );
        assert_eq!(
            parse("deno", "deno 2.9.10 (stable)").as_deref(),
            Some("2.9.10")
        );
        let r = Release {
            version: "2.0".into(),
            checked: 1,
            failed: 0,
        };
        assert!(fresh(&r, WEEK));
        assert!(!fresh(&r, WEEK + 1));
    }
}
