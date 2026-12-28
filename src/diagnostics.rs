use super::*;
use std::{
    io::Read,
    thread,
    time::{Duration, Instant},
};

const TOOLS: [(&str, &str); 4] = [
    ("yt-dlp", "--version"),
    ("ffmpeg", "-version"),
    ("ffprobe", "-version"),
    ("deno", "--version"),
];
enum Outcome {
    Ready(String),
    Missing,
    Failed(String),
    Timeout,
    Cancelled,
}
struct Check {
    name: &'static str,
    path: std::path::PathBuf,
    outcome: Outcome,
}
pub struct Report(Vec<Check>);

impl Report {
    pub fn unavailable(&self) -> Vec<&'static str> {
        self.0
            .iter()
            .filter(|c| !matches!(c.outcome, Outcome::Ready(_)))
            .map(|c| c.name)
            .collect()
    }
    pub fn report(&self) -> Result<()> {
        for c in &self.0 {
            let (color, label, detail) = match &c.outcome {
                Outcome::Ready(v) => (GREEN, "READY", v.as_str()),
                Outcome::Missing => (YELLOW, "MISSING", "Executable not found"),
                Outcome::Failed(e) => (RED, "FAILED", e.as_str()),
                Outcome::Timeout => (RED, "TIMEOUT", "No result within 10 seconds"),
                Outcome::Cancelled => (YELLOW, "CANCELLED", "Check interrupted"),
            };
            println!(
                "  {}  {:9} {detail}",
                out(color, &format!("{label:9}")),
                c.name
            );
            println!("             {}", c.path.display());
        }
        if self.unavailable().is_empty() {
            Ok(())
        } else {
            Err(if cfg!(windows) {
                "Check the paths above. Use U to install or update tools, then T to retry."
            } else {
                "Check the paths above and install or repair the affected tools, then retry."
            }
            .into())
        }
    }
}

fn valid_version(name: &str, line: &str) -> bool {
    match name {
        "yt-dlp" => {
            line.split('.')
                .take(3)
                .filter(|part| part.starts_with(|c: char| c.is_ascii_digit()))
                .count()
                == 3
        }
        "ffmpeg" | "ffprobe" => {
            line.starts_with(&format!("{name} version "))
                && line.split_whitespace().nth(2).is_some()
        }
        "deno" => line
            .strip_prefix("deno ")
            .is_some_and(|v| v.starts_with(|c: char| c.is_ascii_digit())),
        _ => false,
    }
}

pub fn check() -> Report {
    let workers = TOOLS.map(|(name, arg)| {
        thread::spawn(move || {
            let mut cmd = tool(name);
            let path = std::path::PathBuf::from(cmd.get_program());
            let outcome = match probe(cmd.arg(arg), &path, Duration::from_secs(10)) {
                Outcome::Ready(v) if !valid_version(name, &v) => {
                    Outcome::Failed(format!("Unexpected version output  {v}"))
                }
                other => other,
            };
            Check {
                name,
                path,
                outcome,
            }
        })
    });
    Report(
        workers
            .into_iter()
            .map(|w| w.join().expect("version check"))
            .collect(),
    )
}

// Drain both pipes even for noisy tools, retaining only a short diagnostic.
fn line(mut pipe: impl Read + Send + 'static) -> thread::JoinHandle<String> {
    thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = (&mut pipe).take(4096).read_to_end(&mut buf);
        let _ = io::copy(&mut pipe, &mut io::sink());
        String::from_utf8_lossy(&buf)
            .lines()
            .map(str::trim)
            .find(|s| !s.is_empty())
            .unwrap_or("")
            .chars()
            .filter(|c| !c.is_control())
            .take(200)
            .collect()
    })
}
fn probe(cmd: &mut Command, path: &Path, timeout: Duration) -> Outcome {
    live::isolate(cmd);
    let mut child = match cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(e) if e.kind() == io::ErrorKind::NotFound && !path.is_file() => {
            return Outcome::Missing
        }
        Err(e) => return Outcome::Failed(format!("Cannot start ({e})")),
    };
    let start = Instant::now();
    let stdout = line(child.stdout.take().unwrap());
    let stderr = line(child.stderr.take().unwrap());
    let mut exit = None;
    loop {
        if exit.is_none() {
            match child.try_wait() {
                Ok(status) => exit = status,
                Err(e) => {
                    live::terminate(&mut child);
                    let _ = child.wait();
                    return Outcome::Failed(e.to_string());
                }
            }
        }
        if let Some(status) = exit {
            if stdout.is_finished() && stderr.is_finished() {
                let version = stdout.join().unwrap_or_default();
                let reason = stderr.join().unwrap_or_default();
                if !status.success() {
                    let detail = if reason.is_empty() { version } else { reason };
                    return Outcome::Failed(format!("{status}  {detail}"));
                }
                if version.is_empty() {
                    return Outcome::Failed(format!("No version returned  {reason}"));
                }
                return Outcome::Ready(version);
            }
        }
        if live::cancelled() || start.elapsed() >= timeout {
            if exit.is_none() {
                live::terminate(&mut child);
                let _ = child.wait();
            }
            return if live::cancelled() {
                Outcome::Cancelled
            } else {
                Outcome::Timeout
            };
        }
        thread::sleep(Duration::from_millis(20));
    }
}

#[cfg(all(test, unix))]
#[test]
fn timeout_stops_silent_tool() {
    let mut cmd = Command::new("/bin/sh");
    cmd.args(["-c", "sleep 15"]);
    assert!(matches!(
        probe(&mut cmd, Path::new("/bin/sh"), Duration::from_millis(100)),
        Outcome::Timeout
    ));
}

pub fn installed(name: &str) -> Option<String> {
    let mut cmd = tool(name);
    let path = std::path::PathBuf::from(cmd.get_program());
    let flag = if name == "ffmpeg" {
        "-version"
    } else {
        "--version"
    };
    match probe(cmd.arg(flag), &path, Duration::from_secs(5)) {
        Outcome::Ready(line) => Some(line),
        _ => None,
    }
}
