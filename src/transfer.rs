use crate::ui::*;
use crate::{web, Result};
use serde_json::Value;
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

// Own only files that we created. An interrupted job never becomes a finished file.
pub struct Stage(pub PathBuf);
impl Drop for Stage {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
impl Stage {
    pub fn new(dest: &Path, ext: &str) -> Result<(Self, File)> {
        for i in 0..1000 {
            let path = dest.join(format!(
                ".reel-{}-{}-{i}.{ext}",
                crate::session::token(),
                std::process::id()
            ));
            match File::create_new(&path) {
                Ok(file) => return Ok((Self(path), file)),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e.into()),
            }
        }
        Err("Too many temporary files".into())
    }
    pub fn publish(self, path: &Path) -> Result<()> {
        crate::live::check()?;
        if self.0.metadata()?.len() == 0 {
            return Err("Empty download".into());
        }
        fs::hard_link(&self.0, path).map_err(|e| {
            format!(
                "Cannot save {} (use a disk supporting hard links): {e}",
                path.display()
            )
        })?;
        println!("  {}  {}", out(GREEN, "SAVED"), path.display());
        Ok(())
    }
}

pub fn fetch(dir: &Path, link: &str, headers: &Value) -> Result<Stage> {
    for attempt in 0..=3 {
        match fetch_once(dir, link, headers) {
            Ok(v) => return Ok(v),
            Err(e) => {
                let text = e.to_string();
                if attempt == 3
                    || !(text.starts_with("Network error")
                        || text.starts_with("HTTP 5")
                        || text == "HTTP 429"
                        || text == "HTTP 408")
                {
                    return Err(e);
                }
                let delay = 1 << attempt;
                let msg = format!("Retrying in {delay}s • {text}");
                eprintln!("{msg}");
                crate::gui::phase(&msg);
                for _ in 0..delay * 10 {
                    crate::live::check()?;
                    std::thread::sleep(Duration::from_millis(100))
                }
            }
        }
    }
    unreachable!()
}
fn fetch_once(dir: &Path, link: &str, headers: &Value) -> Result<Stage> {
    web(link)?;
    let client = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(45))
        .build();
    let mut req = client.get(link).set("Accept-Encoding", "identity");
    if let Some(h) = headers.as_object() {
        for (name, val) in h {
            if matches!(
                name.to_ascii_lowercase().as_str(),
                "user-agent" | "referer" | "origin" | "accept" | "accept-language"
            ) {
                if let Some(v) = val.as_str().filter(|s| !s.chars().any(char::is_control)) {
                    req = req.set(name, v)
                }
            }
        }
    }
    // Only the foreground owns files. Cancelling a blocked HTTP read drops the
    // receiver immediately, so the worker cannot create or append any files.
    use crate::live;
    use std::sync::mpsc::{sync_channel, RecvTimeoutError};
    let (tx, rx) = sync_channel::<std::result::Result<(Option<u64>, Vec<u8>), String>>(2);
    std::thread::spawn(move || {
        let read = || -> std::result::Result<(), String> {
            let res = req.call().map_err(|e| match e {
                ureq::Error::Status(n, _) => format!("HTTP {n}"),
                ureq::Error::Transport(t) => format!("Network error: {:?}", t.kind()),
            })?;
            if res.status() != 200 || res.content_type().starts_with("text/") {
                return Err("Expected a complete media response".into());
            }
            let size = res
                .header("Content-Length")
                .and_then(|v| v.parse::<u64>().ok());
            let mut input = res.into_reader();
            loop {
                let mut buf = vec![0; 65536];
                let n = input.read(&mut buf).map_err(|e| e.to_string())?;
                buf.truncate(n);
                if tx.send(Ok((size, buf))).is_err() || n == 0 {
                    return Ok(());
                }
            }
        };
        if let Err(e) = read() {
            let _ = tx.send(Err(e));
        }
    });
    let (stage, mut file) = Stage::new(dir, "part")?;
    let mut total = 0u64;
    let start = Instant::now();
    let mut last = None;
    let size = loop {
        live::check()?;
        let (size, buf) = match rx.recv_timeout(Duration::from_millis(50)) {
            Ok(v) => v?,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(_) => return Err("HTTP reader stopped".into()),
        };
        if buf.is_empty() {
            break size;
        }
        file.write_all(&buf)?;
        total += buf.len() as u64;
        if last.is_none_or(|t: Instant| t.elapsed().as_millis() > 200) {
            live::bar(
                total as f64,
                size.map(|n| n as f64),
                Some(total as f64 / start.elapsed().as_secs_f64()),
                None,
                false,
            );
            last = Some(Instant::now());
        }
    };
    if total == 0 || size.is_some_and(|s| s != total) {
        return Err("Incomplete response".into());
    }
    file.sync_all()?;
    live::bar(
        total as f64,
        Some(total as f64),
        Some(total as f64 / start.elapsed().as_secs_f64()),
        Some(0.),
        true,
    );
    Ok(stage)
}
