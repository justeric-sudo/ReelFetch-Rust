use super::*;
use jobs::State;
use std::io::IsTerminal;

fn interactive() -> bool {
    io::stdin().is_terminal() && io::stdout().is_terminal()
}

fn next_download(mode: &str, state: &State) {
    let selection = match mode {
        "best" | "list" => {
            let kind = if mode == "list" { "Playlist" } else { "Video" };
            let quality = if state.original {
                "Best available"
            } else {
                "Best up to 1080p"
            };
            format!("{kind} / {quality}")
        }
        "mp3" => "MP3 / Best available".into(),
        "mp3-64" => "MP3 Mono / 64 kbps (speech)".into(),
        "mp3-96" => "MP3 Mono / 96 kbps (PA speakers)".into(),
        "opus" | "flac" | "m4a" | "wav" => mode.to_uppercase(),
        m if m.starts_with("mp3-") => format!("MP3 / {} kbps", &m[4..]),
        height => format!("Video / {height}p"),
    };
    println!("\n  {}  {}", out(CYAN, "NEXT"), selection);
}

fn back(input: &str) -> bool {
    matches!(
        input.to_ascii_lowercase().as_str(),
        "0" | "back" | "q" | "\x1b"
    )
}

fn url_alert() {
    eprintln!(
        "  {}",
        status(
            YELLOW,
            "No URL entered. Paste a URL or press Esc to go back."
        )
    );
}

pub fn mode(key: &str) -> Result<Option<String>> {
    if back(key) {
        return Ok(None);
    }
    let s = match key {
        "" | "1" => "best",
        "2" => "2160",
        "3" => "1440",
        "4" => "1080",
        "5" => "720",
        "6" => {
            let h = input::read("Maximum height in pixels [480]   [Esc] Back")?;
            if back(&h) {
                return Ok(None);
            }
            if h.is_empty() {
                return Ok(Some("480".into()));
            }
            let n: u32 = h.parse()?;
            if !(1..=16384).contains(&n) {
                return Err("Invalid height".into());
            }
            return Ok(Some(n.to_string()));
        }
        "7" => "mp3",
        "b" | "320" => "mp3-320",
        "n" | "192" => "mp3-192",
        "m" | "128" => "mp3-128",
        "v" | "64" => "mp3-64",
        "l" | "96" => "mp3-96",
        "8" => match input::read("Audio   [1] FLAC   [2] WAV   [3] M4A   [4] Opus   [Esc] Back")?
            .as_str()
        {
            choice if back(choice) => return Ok(None),
            "1" => "flac",
            "2" => "wav",
            "3" => "m4a",
            "4" => "opus",
            _ => return Err("Invalid audio choice".into()),
        },
        "9" => "list",
        "i" => "info",
        "f" => "formats",
        _ => return Err("Choose a listed key".into()),
    };
    Ok(Some(s.into()))
}
pub(crate) fn clipboard() -> Result<String> {
    #[cfg(windows)]
    let o = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "[Console]::OutputEncoding=[Text.Encoding]::UTF8; Get-Clipboard -Raw",
        ])
        .output()?;
    #[cfg(not(windows))]
    let o = Command::new("wl-paste").output().or_else(|_| {
        Command::new("xclip")
            .args(["-selection", "clipboard", "-o"])
            .output()
    })?;
    if !o.status.success() {
        return Err("Clipboard unavailable".into());
    }
    let s = String::from_utf8(o.stdout)?.trim().to_string();
    Ok(s)
}
fn action(key: &str, state: &mut State, folder: &mut std::path::PathBuf) -> Result<()> {
    match key {
        "j" => {
            let result = queue::terminal(state.original);
            *state = State::read()?;
            return result;
        }
        "p" => {
            let root = setup::home();
            println!("  Portable folder  {}", root.display());
            println!("  Settings and history  {}", root.join("data").display());
            println!("  Copy this entire folder. Use U to install portable tools.");
            for name in ["yt-dlp", "ffmpeg", "ffprobe", "deno"] {
                let path = root
                    .join("tools")
                    .join(format!("{name}{}", env::consts::EXE_SUFFIX));
                println!(
                    "  {name:9} {}",
                    if path.is_file() {
                        "Local"
                    } else {
                        "Missing from tools"
                    }
                );
            }
            return Ok(());
        }
        "d" => return folder::change(folder),
        "o" => {
            fs::create_dir_all(&folder)?;
            Command::new(if cfg!(windows) {
                "explorer.exe"
            } else {
                "xdg-open"
            })
            .arg(folder)
            .spawn()?;
            return Ok(());
        }
        "s" => return state.options(folder),
        "c" => return state.clear_history(),
        "z" => return state.reset(folder),
        "h" => {
            if state.history.is_empty() {
                println!("  No completed jobs yet.")
            }
            for v in &state.history {
                println!("  {v}");
            }
            return Ok(());
        }
        "a" => {
            let choice = input::read(
                "Batch mode [1-9, B/N/M for MP3, L for PA mono, default 1]   [Esc] Back",
            )?;
            let Some(m) = mode(&choice.to_ascii_lowercase())? else {
                return Ok(());
            };
            let mut links = Vec::new();
            println!("  Enter starts a nonempty batch. Esc discards the batch.");
            #[cfg(windows)]
            println!("  P starts with optional shutdown after success.");
            loop {
                let line = input::read(&format!(
                    "URL [{} queued]   Right-click or Ctrl+V to paste   [Esc] Back",
                    links.len()
                ))?;
                if back(&line) {
                    return Ok(());
                }
                if line.is_empty() {
                    if links.is_empty() {
                        url_alert();
                        continue;
                    }
                    state.process(folder, &m, std::mem::take(&mut links), false)?;
                    if !interactive() {
                        return Ok(());
                    }
                    next_download(&m, state);
                    continue;
                }
                #[cfg(windows)]
                if line.eq_ignore_ascii_case("p") && !links.is_empty() {
                    if prompt("Save work first. Type SHUTDOWN to power off after success")?
                        == "SHUTDOWN"
                    {
                        return state.process(folder, &m, links, true);
                    }
                    continue;
                }
                for item in line.split_whitespace() {
                    if let Err(e) = web(item) {
                        eprintln!("  {e}");
                        continue;
                    }
                    if links.iter().any(|s| s == item) {
                        println!("  Already queued");
                        continue;
                    }
                    links.push(item.to_string());
                }
            }
        }
        _ => {}
    }
    let Some(m) = mode(key)? else {
        return Ok(());
    };
    loop {
        let link = loop {
            let input = input::read("URL   Right-click or Ctrl+V to paste   [Esc] Back")?;
            if back(&input) {
                return Ok(());
            }
            if input.is_empty() {
                url_alert();
                continue;
            }
            if let Err(e) = web(&input) {
                eprintln!("  {}  {e}", status(YELLOW, "Invalid URL"));
                continue;
            }
            break input;
        };
        if matches!(m.as_str(), "info" | "formats") {
            jobs::execute(&m, &link, folder, state)?;
            // Keep long format listings visible. Scripts and CLI calls never pause.
            if m == "formats" && interactive() {
                input::read("Scroll to review formats. Press Enter to return or [Esc] Back")?;
            }
            return Ok(());
        }
        let result = jobs::execute(&m, &link, folder, state);
        notify::finish(result.is_err());
        result?;
        state.record(&m, &link, folder);
        state.save()?;
        if !interactive() {
            return Ok(());
        }
        next_download(&m, state);
    }
}
pub fn menu() -> Result<()> {
    let mut folder = std::path::absolute(folder::current())?;
    let mut state = State::read()?;
    #[cfg(windows)]
    if !session::private() && setup::first_run()? {
        setup::update(false)?;
    }
    updates::check(false);
    let mut tools = diagnostics::check();
    loop {
        ui::menu(&folder, &tools.unavailable(), state.original);
        if session::private() {
            println!("  PRIVATE • No saved history or queue");
        }
        #[cfg(windows)]
        {
            println!("  [Y] Check for updates • Installation is manual");
            if let Some(s) = updates::info()["notice"].as_str().filter(|s| !s.is_empty()) {
                println!("  {s}   [U] Review and install")
            }
        }
        let key = prompt("Choose [1]")?.to_ascii_lowercase();
        if key == "q" {
            return Ok(());
        }
        live::reset();
        if key == "dev" {
            println!("{}", developer::report());
            let _ = prompt("Press Enter to return");
            continue;
        }
        if key == "w" {
            if session::private()
                && !queue::load()?.is_empty()
                && !prompt("Discard private queue and leave private mode? [y/N]")?
                    .eq_ignore_ascii_case("y")
            {
                continue;
            }
            session::set(!session::private());
            state = State::read()?;
            folder = folder::current();
            updates::check(false);
            continue;
        }
        #[cfg(windows)]
        if key == "y" {
            updates::check(true);
            println!("  Checking release information…");
            while updates::info()["running"] == true && !live::cancelled() {
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            println!("{}", updates::info()["details"].as_str().unwrap_or(""));
            continue;
        }
        if key == "t" || key == "u" {
            if key == "u" {
                if let Err(e) = setup::update(true) {
                    eprintln!("  {}  {e}", status(RED, "ERROR"));
                }
            }
            live::reset();
            tools = diagnostics::check();
            if let Err(e) = tools.report() {
                eprintln!("  {}  {e}", status(YELLOW, "CHECK"));
            }
            continue;
        }
        if let Err(e) = action(&key, &mut state, &mut folder) {
            if live::cancelled() {
                eprintln!("\n  {}", status(YELLOW, "Cancelled. Returning to menu."));
            } else {
                eprintln!("\n  {}  {e}", status(RED, "ERROR"));
            }
        }
    }
}
