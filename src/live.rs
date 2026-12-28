use super::*;
use std::{
    io::{BufRead, BufReader, IsTerminal, Read},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::Duration,
};
static CANCEL: AtomicBool = AtomicBool::new(false);
pub fn install() -> Result<()> {
    ctrlc::set_handler(|| CANCEL.store(true, Ordering::SeqCst))?;
    Ok(())
}
pub fn cancel() {
    CANCEL.store(true, Ordering::SeqCst);
}
pub fn reset() {
    CANCEL.store(false, Ordering::SeqCst)
}
pub fn cancelled() -> bool {
    CANCEL.load(Ordering::SeqCst)
}
pub fn check() -> Result<()> {
    if cancelled() {
        return Err("Cancelled".into());
    }
    Ok(())
}
#[cfg(windows)]
pub fn wait(duration: Duration) -> Result<()> {
    let end = std::time::Instant::now() + duration;
    loop {
        check()?;
        let left = end.saturating_duration_since(std::time::Instant::now());
        if left.is_zero() {
            return Ok(());
        }
        thread::sleep(left.min(Duration::from_millis(50)))
    }
}
fn amount(n: f64) -> String {
    if n >= 1073741824. {
        format!("{:.2}GiB", n / 1073741824.)
    } else if n >= 1048576. {
        format!("{:.1}MiB", n / 1048576.)
    } else {
        format!("{:.1}KiB", n / 1024.)
    }
}
pub fn bar(done: f64, total: Option<f64>, speed: Option<f64>, eta: Option<f64>, finished: bool) {
    let total = if finished && done > 0. {
        Some(done)
    } else {
        total
    };
    let total = total.filter(|v| *v > 0.);
    let ratio = total
        .map(|t| (done / t).clamp(0., 1.))
        .unwrap_or(if finished { 1. } else { 0. });
    let len = 14;
    let filled = (ratio * len as f64) as usize;
    let gauge = if total.is_none() && !finished {
        let pos = (done as usize / 65536) % (len - 2);
        format!("{}###{}", "-".repeat(pos), "-".repeat(len - pos - 3))
    } else {
        format!("{}{}", "=".repeat(filled), "-".repeat(len - filled))
    };
    let pct = if total.is_none() && !finished {
        "   --%".into()
    } else {
        format!("{:5.1}%", ratio * 100.)
    };
    let eta = eta
        .or_else(|| Some((total? - done).max(0.) / speed.filter(|s| *s > 0.)?))
        .map(|s| format!("{:02}:{:02}", s as u64 / 60, s as u64 % 60))
        .unwrap_or_else(|| "--:--".into());
    let line = format!(
        "[{gauge}] {pct}  {}/{}  {}/s  ETA {eta}",
        amount(done),
        total.map(amount).unwrap_or_else(|| "?".into()),
        speed.map(amount).unwrap_or_else(|| "--".into())
    );
    gui::progress(ratio, &line);
    if io::stderr().is_terminal() {
        eprint!(
            "\r{}{}",
            status(if finished { GREEN } else { CYAN }, &format!("{line:<74}")),
            if finished { "\n" } else { "" }
        );
    } else {
        eprintln!("{line}")
    }
}
fn reader(
    stream: impl Read + Send + 'static,
    capture: bool,
    work: Option<(std::path::PathBuf, naming::Output, bool)>,
) -> thread::JoinHandle<io::Result<Vec<u8>>> {
    thread::spawn(move || {
        let mut input = BufReader::new(stream);
        let mut bytes = Vec::new();
        if capture {
            input.read_to_end(&mut bytes)?;
            return Ok(bytes);
        }
        for line in input.split(b'\n') {
            let data = line?;
            let text = String::from_utf8_lossy(&data);
            if let (Some((dir, output, title_only)), Some(json)) =
                (&work, text.trim().strip_prefix("RRY_DONE|"))
            {
                naming::finish(dir, json, *output, *title_only)?;
            } else if let Some(fields) = text.trim().strip_prefix("RRY|") {
                let mut parts = fields.split('|');
                let done = parts.next() == Some("finished");
                let mut nums = parts.map(|s| s.trim().parse::<f64>().ok());
                let bytes = nums.next().flatten().unwrap_or(0.);
                let size = nums.next().flatten();
                let estimate = nums.next().flatten();
                bar(
                    bytes,
                    size.or(estimate),
                    nums.next().flatten(),
                    nums.next().flatten(),
                    done,
                );
            } else if !text.is_empty() {
                gui::message(text.trim_end());
                eprintln!("{}", text.trim_end())
            }
        }
        Ok(bytes)
    })
}
pub fn isolate(cmd: &mut Command) {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(if gui::enabled() { 0x08000200 } else { 0x200 });
    }
}
pub fn terminate(child: &mut std::process::Child) {
    #[cfg(unix)]
    unsafe {
        libc::kill(-(child.id() as i32), libc::SIGKILL);
    }
    #[cfg(windows)]
    {
        let path = std::path::PathBuf::from(
            env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into()),
        )
        .join("System32/taskkill.exe");
        let _ = Command::new(path)
            .args(["/PID", &child.id().to_string(), "/T", "/F"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    let _ = child.kill();
}
pub fn child(cmd: &mut Command, capture: bool) -> Result<Vec<u8>> {
    run_child(cmd, capture, None)
}
fn run_child(
    cmd: &mut Command,
    capture: bool,
    work: Option<(std::path::PathBuf, naming::Output, bool)>,
) -> Result<Vec<u8>> {
    check()?;
    isolate(cmd);
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let output = reader(child.stdout.take().unwrap(), capture, work);
    let errors = reader(child.stderr.take().unwrap(), false, None);
    let exit = loop {
        if let Some(s) = child.try_wait()? {
            break s;
        }
        if cancelled() {
            terminate(&mut child);
            break child.wait()?;
        }
        thread::sleep(Duration::from_millis(50))
    };
    let data = output.join().map_err(|_| "Tool output error")??;
    errors.join().map_err(|_| "Tool progress error")??;
    check()?;
    if !exit.success() {
        return Err(format!(
            "{} exited with {exit}",
            Path::new(cmd.get_program())
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
        )
        .into());
    }
    Ok(data)
}
struct Work(std::path::PathBuf);
impl Drop for Work {
    fn drop(&mut self) {
        for _ in 0..5 {
            if fs::remove_dir_all(&self.0).is_ok() || !self.0.exists() {
                return;
            }
            thread::sleep(Duration::from_millis(100))
        }
        eprintln!("Could not remove temporary folder {}", self.0.display());
    }
}
pub fn website(
    cmd: &mut Command,
    folder: &Path,
    link: &str,
    output: naming::Output,
    naming: &str,
) -> Result<()> {
    let path = folder.join(format!(
        ".rry-{}-{}-{}",
        crate::session::token(),
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
    ));
    fs::create_dir(&path)?;
    let work = Work(path);
    fs::write(work.0.join(".reelfetch-work"), crate::session::token())?;
    // Apply the same filename template to regular jobs and native fallbacks.
    cmd.args([
        "-o",
        if naming == "artist" {
            "%(autonumber)s/%(artist,uploader|Unknown).45B - %(title).95B.%(ext)s"
        } else {
            "%(autonumber)s/%(title).140B.%(ext)s"
        },
        "--print",
        "after_move:RRY_DONE|[%(filepath)j,%(title|\"Unknown\")j,%(artist,uploader|\"Unknown\")j]",
        "--no-simulate",
        "-P",
    ])
    .arg(&work.0);
    cmd.args(["--no-continue","--part","--progress","--newline","--progress-delta","0.2","--progress-template","download:RRY|%(progress.status)s|%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress.speed)s|%(progress.eta)s","-P"]).arg(format!("temp:{}",work.0.display())).args(["--",link]);
    run_child(
        cmd,
        false,
        Some((work.0.clone(), output, naming == "title")),
    )?;
    Ok(())
}
