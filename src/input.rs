// Keep normal line input for scripts. Interactive prompts need individual key
// events so Esc can discard the current line without requiring Enter.
use super::*;
use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    terminal,
};
use std::io::IsTerminal;

struct InputMode;
impl Drop for InputMode {
    fn drop(&mut self) {
        #[cfg(unix)]
        let _ = crossterm::execute!(io::stdout(), event::DisableBracketedPaste);
        let _ = terminal::disable_raw_mode();
    }
}

pub fn read(label: &str) -> Result<String> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return prompt(label);
    }
    terminal::enable_raw_mode()?;
    let guard = InputMode;
    #[cfg(unix)]
    crossterm::execute!(io::stdout(), event::EnableBracketedPaste)?;
    let prefix = out(ORANGE, &format!("{label} >"));
    print!("  {prefix} ");
    io::stdout().flush()?;
    let mut line = String::new();
    let mut pos = 0;
    loop {
        let paste = match event::read()? {
            Event::Paste(text) => text,
            Event::Key(key) if key.kind != KeyEventKind::Release => {
                let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
                match key.code {
                    KeyCode::Esc => {
                        line = "\x1b".into();
                        break;
                    }
                    KeyCode::Char('c' | 'C' | 'd') if ctrl => {
                        line = "\x1b".into();
                        break;
                    }
                    KeyCode::Enter => break,
                    KeyCode::Char('j') if ctrl => break,
                    KeyCode::Char('v' | 'V' | '\x16')
                        if ctrl || key.code == KeyCode::Char('\x16') =>
                    {
                        match menu::clipboard() {
                            Ok(s) if !s.is_empty() => s,
                            _ => {
                                print!(
                                    "\r\n  {}\r\n  {prefix} {line}",
                                    out(
                                        YELLOW,
                                        "Clipboard unavailable or empty. Use terminal paste."
                                    )
                                );
                                pos = line.len();
                                io::stdout().flush()?;
                                continue;
                            }
                        }
                    }
                    KeyCode::Char(c)
                        if !c.is_control()
                            && (!ctrl || key.modifiers.contains(KeyModifiers::ALT)) =>
                    {
                        c.to_string()
                    }
                    KeyCode::Backspace if pos > 0 => {
                        pos = line[..pos].char_indices().next_back().unwrap().0;
                        line.remove(pos);
                        print!(
                            "\x08{} {}",
                            &line[pos..],
                            "\x08".repeat(line[pos..].chars().count() + 1)
                        );
                        io::stdout().flush()?;
                        continue;
                    }
                    KeyCode::Delete if pos < line.len() => {
                        line.remove(pos);
                        print!(
                            "{} {}",
                            &line[pos..],
                            "\x08".repeat(line[pos..].chars().count() + 1)
                        );
                        io::stdout().flush()?;
                        continue;
                    }
                    KeyCode::Left if pos > 0 => {
                        pos = line[..pos].char_indices().next_back().unwrap().0;
                        print!("\x08");
                        io::stdout().flush()?;
                        continue;
                    }
                    KeyCode::Right if pos < line.len() => {
                        let ch = line[pos..].chars().next().unwrap();
                        pos += ch.len_utf8();
                        print!("{ch}");
                        io::stdout().flush()?;
                        continue;
                    }
                    _ => continue,
                }
            }
            _ => continue,
        };
        // Never replay clipboard control characters as terminal commands.
        let text: String = paste
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect();
        let tail = line[pos..].chars().count();
        line.insert_str(pos, &text);
        print!("{}{}", &line[pos..], "\x08".repeat(tail));
        pos += text.len();
        io::stdout().flush()?;
    }
    drop(guard);
    println!();
    Ok(line.trim().to_owned())
}
