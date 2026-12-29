use super::*;
use serde_json::json;
use std::{
    io::{BufRead, BufReader, Read},
    net::{TcpListener, TcpStream},
    sync::{LazyLock, Mutex},
    thread,
    time::{Duration, Instant},
};

pub fn enabled() -> bool {
    env!("CARGO_BIN_NAME") == "ReelFetch-gui"
}
static STATUS: LazyLock<Mutex<Value>> =
    LazyLock::new(|| Mutex::new(json!({"busy":false,"note":"Ready","percent":0,"log":""})));
pub fn message(s: &str) {
    if !enabled() {
        return;
    }
    let mut status = STATUS.lock().unwrap();
    let mut log = status["log"].as_str().unwrap_or("").to_owned();
    log.push_str(s);
    log.push('\n');
    if log.len() > 50000 {
        log = log.chars().skip(16000).collect()
    }
    status["log"] = json!(log);
}
pub fn phase(s: &str) {
    if enabled() {
        STATUS.lock().unwrap()["note"] = json!(s)
    }
}
pub fn progress(ratio: f64, line: &str) {
    if !enabled() {
        return;
    }
    let mut v = STATUS.lock().unwrap();
    v["percent"] = json!((ratio * 100.).round() as u32);
    v["speed"] = json!(line.split_once(']').map(|x| x.1.trim()).unwrap_or(""));
}
fn work(action: &str, data: Value) -> Result<String> {
    match action {
        "tools" => {
            let report = diagnostics::check();
            let missing = report.unavailable();
            for name in ["yt-dlp", "deno", "ffmpeg", "ffprobe"] {
                message(&format!(
                    "{}   {}   {}",
                    if missing.contains(&name) {
                        "Check"
                    } else {
                        "Ready"
                    },
                    name,
                    tool(name).get_program().to_string_lossy()
                ));
            }
            if !missing.is_empty() {
                return Err(format!("Check tools: {}", missing.join(", ")).into());
            }
            Ok("All four tools are ready".into())
        }
        "install" | "missing" => {
            let result = setup::update(action == "install");
            if result.is_err() {
                updates::check(false);
            }
            result?;
            live::check()?;
            Ok("Tools updated".into())
        }
        "choose" => {
            folder::change(&mut folder::current())?;
            Ok("Ready".into())
        }
        "runqueue" | "retry" => queue::run(action == "retry"),
        "preview" => {
            let url = data["urls"]
                .as_str()
                .and_then(|x| x.split_whitespace().next())
                .ok_or("Enter a URL")?;
            web(url)?;
            let info = inspect(url)?;
            let size = info["filesize"]
                .as_u64()
                .or_else(|| info["filesize_approx"].as_u64());
            let thumb = info["thumbnail"]
                .as_str()
                .filter(|s| s.starts_with("https://") && web(s).is_ok());
            STATUS.lock().unwrap()["preview"] = json!({"title":info["title"],"image":thumb,"author":info["uploader"],"duration":info["duration_string"],"resolution":info["resolution"],"size":size});
            Ok("Preview ready".into())
        }
        "start" => {
            let mode = data["mode"].as_str().ok_or("Choose a format")?;
            let urls = data["urls"]
                .as_str()
                .unwrap_or("")
                .split_whitespace()
                .collect::<Vec<_>>();
            if urls.is_empty() || urls.len() > 100 {
                return Err("Enter 1 to 100 links".into());
            }
            for url in &urls {
                web(url)?;
            }
            let dir = folder::current();
            let mut state = jobs::State::read()?;
            let mut skipped = 0;
            let mut failed = 0;
            for (i, url) in urls.iter().enumerate() {
                live::check()?;
                phase(&format!(
                    "Processing {} of {} • {}",
                    i + 1,
                    urls.len(),
                    mode
                ));
                progress(0., "");
                if jobs::existing(mode, url, &dir, &state).is_some() {
                    skipped += 1;
                    message("Already saved • duplicate skipped");
                    continue;
                }
                match jobs::execute(mode, url, &dir, &state) {
                    Ok(()) => {
                        state.record(mode, url, &dir);
                        if !matches!(mode, "formats" | "info") {
                            state.save()?;
                        }
                    }
                    Err(e) => {
                        live::check()?;
                        message(&e.to_string());
                        failed += 1;
                        if !matches!(mode, "info" | "formats") {
                            let mut q = queue::load()?;
                            if q.len() < 100
                                && !q.iter().any(|x| {
                                    x.url == *url && x.mode == mode && x.original == state.original
                                })
                            {
                                q.push(queue::Item {
                                    mode: mode.into(),
                                    url: url.to_string(),
                                    original: state.original,
                                    failed: true,
                                });
                                queue::save(&q)?;
                            }
                        }
                    }
                }
            }
            if failed > 0 {
                return Err(format!("{failed} failed. See Activity for details.").into());
            }
            if skipped > 0 {
                return Ok(format!("Already saved • {skipped} skipped"));
            }
            Ok(if matches!(mode, "formats" | "info") {
                "Results in Activity".into()
            } else {
                "Download complete".into()
            })
        }
        _ => Err("Unknown action".into()),
    }
}
fn api(data: Value, quit: &mut bool) -> Result<Value> {
    let action = data["action"].as_str().unwrap_or("").to_owned();
    let busy = STATUS.lock().unwrap()["busy"] == true;
    if action == "releases" {
        return Ok(updates::info());
    }
    if action == "status" {
        return Ok(STATUS.lock().unwrap().clone());
    }
    if action == "cancel" && busy {
        live::cancel();
        phase("Cancelling…");
        return Ok(json!({}));
    }
    if action == "pause" && busy {
        queue::PAUSE.store(true, std::sync::atomic::Ordering::Relaxed);
        return Ok(json!({}));
    }
    #[cfg(windows)]
    if action == "bind" {
        return Ok(json!({"found":notify::bind()}));
    }
    if action == "minimize" {
        #[cfg(windows)]
        let minimized = DEDICATED.load(std::sync::atomic::Ordering::Relaxed) && notify::show(true);
        #[cfg(not(windows))]
        let minimized = false;
        return Ok(json!({"minimized":minimized}));
    }
    if busy && action != "config" {
        return Err("Please wait for the current task.".into());
    }
    match action.as_str() {
        "dev-test" => return Ok(json!({"report":developer::report()})),
        "close" => *quit = true,
        "periodic" => {
            updates::check(false);
        }
        "check-releases" => {
            updates::check(true);
            return Ok(updates::info());
        }
        "private" => {
            session::set(data["on"] == true);
            *STATUS.lock().unwrap() = json!({"busy":false,"percent":0,"note":"Ready","log":""});
            updates::check(false);
        }

        "appearance" => {
            let mut s = jobs::State::read()?;
            s.appearance = Some(data["appearance"].clone());
            s.save()?;
        }
        "queue" => {
            let q: Vec<queue::Item> = serde_json::from_value(data["items"].clone())?;
            queue::save(&q)?;
        }
        "first" => {
            #[cfg(windows)]
            return Ok(json!({"ask":!session::private()&&setup::first_run()?}));
            #[cfg(not(windows))]
            return Ok(json!({"ask":false}));
        }
        "open" => {
            let p = folder::current();
            fs::create_dir_all(&p)?;
            Command::new(if cfg!(windows) {
                "explorer.exe"
            } else {
                "xdg-open"
            })
            .arg(&p)
            .spawn()?;
        }
        "config" | "preferences" | "clear" | "reset" => {
            let mut s = jobs::State::read()?;
            let previous = s.no_checks;
            match action.as_str() {
                "preferences" => {
                    s.tags = data["tags"] == true;
                    s.normalize = data["normalize"] == true;
                    s.no_checks = data["no_checks"].as_bool().unwrap_or(s.no_checks);
                    s.quiet = data["quiet"] == true;
                    s.embed = data["embed"] == true;
                    s.naming = data["naming"].as_str().unwrap_or("").into();
                    s.original = data["original"] == true;
                    s.rate = u32::try_from(data["rate"].as_u64().ok_or("Enter a whole number")?)?;
                    s.subs = data["subs"].as_str().unwrap_or("").trim().to_owned();
                    if !s.subs.is_empty()
                        && !s.subs.split(',').all(|x| {
                            x.starts_with(|c: char| c.is_ascii_alphabetic())
                                && x.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
                        })
                    {
                        return Err("Use language codes such as en,ms".into());
                    }
                    s.save()?;
                }
                "clear" => {
                    s.history.clear();
                    s.saved.clear();
                    s.save()?;
                }
                "reset" => {
                    s = jobs::State {
                        history: s.history,
                        saved: s.saved,
                        ..Default::default()
                    };
                    s.save()?;
                    folder::reset()?;
                }
                _ => {}
            }
            if previous != s.no_checks {
                updates::reset();
                updates::check(false);
            }
            return Ok(
                json!({"private":session::private(),"queue":queue::load()?,"win":cfg!(windows),"pid":std::process::id(),"folder":folder::current(),"settings":s,"version":env!("CARGO_PKG_VERSION")}),
            );
        }
        "start" | "choose" | "tools" | "install" | "missing" | "runqueue" | "retry" | "preview" => {
            queue::PAUSE.store(false, std::sync::atomic::Ordering::Relaxed);
            live::reset();
            *STATUS.lock().unwrap() =
                json!({"busy":true,"note":"Working…","log":"","percent":0,"action":action});
            thread::spawn(move || {
                let transfer = matches!(action.as_str(), "runqueue" | "retry")
                    || (action == "start"
                        && !matches!(data["mode"].as_str(), Some("formats" | "info")));
                let result = work(&action, data);
                if transfer
                    && !live::cancelled()
                    && !result
                        .as_ref()
                        .is_ok_and(|v| v == "Queue paused" || v.starts_with("Already saved"))
                {
                    notify::finish(result.is_err());
                }
                let mut v = STATUS.lock().unwrap();
                v["busy"] = json!(false);
                v["speed"] = json!("");
                if live::cancelled() {
                    v["note"] = json!("Cancelled");
                    v["percent"] = json!(0);
                    v["error"] = json!(true)
                } else {
                    match result {
                        Ok(s) => {
                            v["note"] = json!(&s);
                            if transfer && s != "Queue paused" {
                                v["percent"] = json!(100)
                            }
                        }
                        Err(e) => {
                            v["note"] = json!(e.to_string());
                            v["error"] = json!(true)
                        }
                    }
                }
            });
        }
        _ => return Err("Unknown command".into()),
    }
    Ok(json!({}))
}

fn respond(mut stream: TcpStream, host: &str, key: &str, quit: &mut bool) -> Result<bool> {
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    stream.set_write_timeout(Some(Duration::from_secs(3)))?;
    let mut r = BufReader::new((&stream).take(100000));
    let mut first = String::new();
    r.read_line(&mut first)?;
    let mut authorized = false;
    let mut valid_host = false;
    let mut size = 0;
    loop {
        let mut s = String::new();
        if r.read_line(&mut s)? == 0 {
            return Ok(false);
        }
        if s.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = s.split_once(':') {
            match k.to_ascii_lowercase().as_str() {
                "host" => valid_host = v.trim() == host,
                "origin" if v.trim() != format!("http://{host}") => return Ok(false),
                "x-reelfetch" => authorized = v.trim() == key,
                "content-length" => size = v.trim().parse::<usize>()?,
                _ => {}
            }
        }
    }
    if !valid_host || size > 80000 {
        return Ok(false);
    }
    let mut active = false;
    let body;
    let (kind, bytes): (&str, &[u8]) = match first
        .split_whitespace()
        .take(2)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["GET", "/"] => (
            "text/html; charset=utf-8",
            include_bytes!("../gui/index.html"),
        ),
        ["GET", "/icon.ico"] => ("image/x-icon", include_bytes!("../assets/ReelFetch.ico")),
        ["POST", "/presence"] if authorized && size == 0 => {
            stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n.")?;
            use std::sync::atomic::Ordering;
            CLIENTS.fetch_add(1, Ordering::Relaxed);
            thread::spawn(move || {
                let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
                let mut byte = [0u8; 1];
                loop {
                    match stream.read(&mut byte) {
                        Err(e)
                            if matches!(
                                e.kind(),
                                io::ErrorKind::WouldBlock
                                    | io::ErrorKind::TimedOut
                                    | io::ErrorKind::Interrupted
                            ) =>
                        {
                            continue
                        }
                        _ => break,
                    }
                }
                CLIENTS.fetch_sub(1, Ordering::Relaxed);
            });
            return Ok(true);
        }
        ["POST", "/api"] if authorized => {
            let mut b = vec![0; size];
            r.read_exact(&mut b)?;
            active = true;
            body = serde_json::to_vec(
                &api(serde_json::from_slice(&b)?, quit)
                    .unwrap_or_else(|e| json!({"problem":e.to_string()})),
            )?;
            ("application/json", &body)
        }
        _ => return Ok(false),
    };
    write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'none'; frame-ancestors 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src 'self' data: https:; connect-src 'self'; base-uri 'none'\r\n\r\n",bytes.len())?;
    stream.write_all(bytes)?;
    Ok(active)
}
static CLIENTS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
#[cfg(windows)]
static DEDICATED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[cfg(windows)]
fn launch(url: &str) -> Result<bool> {
    use std::os::windows::process::CommandExt;
    let edge = ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"]
        .iter()
        .filter_map(env::var_os)
        .map(|v| std::path::PathBuf::from(v).join("Microsoft/Edge/Application/msedge.exe"))
        .find(|p| p.is_file());
    let app = edge.is_some_and(|p| {
        let mut cmd = Command::new(p);
        let profile = setup::home().join("data/Edge");
        if fs::create_dir_all(&profile).is_err() {
            return false;
        }
        cmd.arg(format!("--user-data-dir={}", profile.display()))
            .args([
                "--no-first-run",
                "--no-default-browser-check",
                "--disable-background-mode",
                "--inprivate",
            ])
            .arg(format!("--app={url}"))
            .arg("--window-size=1100,800")
            .creation_flags(0x08000000)
            .spawn()
            .is_ok()
    });
    if !app {
        Command::new("explorer.exe").arg(&url).spawn()?;
    }
    DEDICATED.store(app, std::sync::atomic::Ordering::Relaxed);
    Ok(app)
}
pub fn start() -> Result<()> {
    updates::check(false);
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let host = listener.local_addr()?.to_string();
    let mut bytes = [0u8; 24];
    getrandom::getrandom(&mut bytes).map_err(|_| "No random source")?;
    let key = bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
    let url = format!("http://{host}/#{key}");
    #[cfg(windows)]
    let restore = notify::RestoreEvent::create();
    #[cfg(windows)]
    launch(&url)?;
    #[cfg(not(windows))]
    println!("{url}");
    listener.set_nonblocking(true)?;
    let mut connected = false;
    let mut last = Instant::now();
    let mut quit = false;
    while !quit {
        #[cfg(windows)]
        if restore.pending() {
            if CLIENTS.load(std::sync::atomic::Ordering::Relaxed) == 0 && connected {
                if launch(&url).is_ok() {
                    connected = false;
                }
            } else {
                notify::show(false);
            }
            last = Instant::now();
        }
        match listener.accept() {
            Ok((s, _)) => {
                s.set_nonblocking(false)?;
                if respond(s, &host, &key, &mut quit).unwrap_or(false) {
                    connected = true;
                    last = Instant::now()
                }
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(25))
            }
            Err(e) => return Err(e.into()),
        }
        if CLIENTS.load(std::sync::atomic::Ordering::Relaxed) > 0
            || STATUS.lock().unwrap()["busy"] == true
        {
            last = Instant::now()
        }
        if last.elapsed() > Duration::from_secs(if connected { 10 } else { 60 }) {
            break;
        }
    }
    Ok(())
}
