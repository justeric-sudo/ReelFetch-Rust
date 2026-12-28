use super::*;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
pub static PAUSE: AtomicBool = AtomicBool::new(false);
#[derive(Serialize, Deserialize, Clone)]
pub struct Item {
    pub url: String,
    pub mode: String,
    pub original: bool,
    #[serde(default)]
    pub failed: bool,
}
pub fn load() -> Result<Vec<Item>> {
    if session::private() {
        return Ok(session::QUEUE.lock().unwrap().clone());
    }
    let path = setup::home().join("data/queue.json");
    match fs::read(path) {
        Ok(b) => Ok(serde_json::from_slice(&b)?),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(vec![]),
        Err(e) => Err(e.into()),
    }
}
pub fn save(q: &[Item]) -> Result<()> {
    if q.len() > 100 {
        return Err("The queue holds up to 100 links.".into());
    }
    for item in q {
        web(&item.url)?;
        if item.url.len() > 8192 || item.mode.len() > 16 {
            return Err("Invalid queue item".into());
        }
    }
    if session::private() {
        *session::QUEUE.lock().unwrap() = q.to_vec();
        return Ok(());
    }
    let dir = setup::home().join("data");
    let (tmp, mut f) = Stage::new(&dir, "tmp")?;
    serde_json::to_writer(&mut f, q)?;
    f.sync_all()?;
    drop(f);
    fs::rename(&tmp.0, dir.join("queue.json"))?;
    Ok(())
}
pub fn run(only_failed: bool) -> Result<String> {
    let mut q = load()?;
    let total = q.iter().filter(|x| x.failed == only_failed).count();
    if total == 0 {
        return Err(if only_failed {
            "No failed items to retry."
        } else {
            "No pending items."
        }
        .into());
    }
    let mut state = jobs::State::read()?;
    let original = state.original;
    let folder = folder::current();
    let mut i = 0;
    let mut done = 0;
    let mut failed = 0;
    while i < q.len() {
        live::check()?;
        if PAUSE.load(Ordering::Relaxed) {
            return Ok("Queue paused".into());
        }
        let item = &q[i];
        if item.failed != only_failed {
            i += 1;
            continue;
        }
        done += 1;
        let line = format!(
            "Queue {done} of {total} • {} • {}",
            item.mode,
            jobs::host(&item.url)
        );
        println!("  {line}");
        gui::phase(&line);
        gui::progress(0., "");
        state.original = item.original;
        let result = jobs::execute(&item.mode, &item.url, &folder, &state);
        state.original = original;
        live::check()?;
        match result {
            Ok(()) => {
                state.record(&item.mode, &item.url, &folder);
                state.save()?;
                q.remove(i);
            }
            Err(e) => {
                let msg = format!("{line} • {e}");
                gui::message(&msg);
                eprintln!("{msg}");
                q[i].failed = true;
                i += 1;
                failed += 1
            }
        }
        save(&q)?;
    }
    if failed > 0 {
        return Err(format!("{failed} failed. Use Retry failed in Queue.").into());
    }
    Ok("Queue complete".into())
}
pub fn terminal(original: bool) -> Result<()> {
    loop {
        let mut q = load()?;
        for (i, item) in q.iter().enumerate() {
            println!(
                "  {}  {}  {}  {}",
                i + 1,
                item.mode,
                jobs::source(&item.url),
                if item.failed { "FAILED" } else { "Pending" }
            )
        }
        let choice=prompt("Queue  [A] Add  [D] Delete  [M] Move  [G] Go  [F] Retry failed  [C] Clear  [Enter] Back")?;
        let index = |label: &str| -> Result<usize> {
            let n: usize = prompt(label)?.parse()?;
            if n == 0 || n > q.len() {
                return Err("Invalid number".into());
            }
            Ok(n - 1)
        };
        match choice.to_ascii_lowercase().as_str() {
            "a" => {
                let Some(mode) = menu::mode(&input::read("Format key [1]")?.to_ascii_lowercase())?
                else {
                    continue;
                };
                if matches!(mode.as_str(), "info" | "formats") {
                    continue;
                }
                let url = input::read("URL")?;
                web(&url)?;
                if q.iter()
                    .any(|x| x.mode == mode && x.url == url && x.original == original)
                {
                    println!("Already queued");
                    continue;
                }
                q.push(Item {
                    mode,
                    url,
                    original,
                    failed: false,
                })
            }
            "d" => {
                let n = index("Remove number")?;
                q.remove(n);
            }
            "m" => {
                let a = index("Item number")?;
                let b = index("New position")?;
                let x = q.remove(a);
                q.insert(b, x)
            }
            "g" | "f" => {
                let result = run(choice.eq_ignore_ascii_case("f"));
                notify::finish(result.is_err());
                println!("{}", result?);
                return Ok(());
            }
            "c" if prompt("Clear queue? [y/N]")?.eq_ignore_ascii_case("y") => q.clear(),
            _ => return Ok(()),
        }
        save(&q)?;
    }
}
