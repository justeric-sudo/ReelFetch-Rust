use std::{
    env,
    io::{self, IsTerminal},
    sync::OnceLock,
};
// Explicit RGB foregrounds keep the palette independent of terminal ANSI mappings.
type Color = (u8, u8, u8);
pub const CYAN: Color = (78, 230, 242);
pub const GREEN: Color = (107, 240, 135);
pub const YELLOW: Color = (255, 217, 91);
pub const RED: Color = (255, 106, 113);
pub const ORANGE: Color = (255, 161, 85);
const TITLE: Color = (183, 255, 54);
const VIDEO: Color = (104, 179, 255);
const AUDIO: Color = (255, 132, 208);
const SOURCE: Color = (64, 231, 172);
const SYSTEM: Color = (193, 155, 255);
const TEXT: Color = (231, 235, 241);
#[cfg(windows)]
fn enable(err: bool) -> bool {
    use std::ffi::c_void;
    #[link(name = "kernel32")]
    extern "system" {
        fn GetStdHandle(id: u32) -> *mut c_void;
        fn GetConsoleMode(handle: *mut c_void, mode: *mut u32) -> i32;
        fn SetConsoleMode(handle: *mut c_void, mode: u32) -> i32;
    }
    // The system owns these standard handles. Keep existing flags and add VT processing.
    unsafe {
        let h = GetStdHandle(if err { -12i32 } else { -11i32 } as u32);
        let mut flags = 0;
        GetConsoleMode(h, &mut flags) != 0 && SetConsoleMode(h, flags | 4) != 0
    }
}
#[cfg(not(windows))]
fn enable(_: bool) -> bool {
    true
}
fn paint(err: bool, color: Color, text: &str) -> String {
    static OUT: OnceLock<bool> = OnceLock::new();
    static ERR: OnceLock<bool> = OnceLock::new();
    let enabled = if err { &ERR } else { &OUT };
    if *enabled.get_or_init(|| {
        let tty = if err {
            io::stderr().is_terminal()
        } else {
            io::stdout().is_terminal()
        };
        tty && env::var_os("NO_COLOR").is_none()
            && env::var("TERM").as_deref() != Ok("dumb")
            && enable(err)
    }) {
        let (r, g, b) = color;
        format!("\x1b[38;2;{r};{g};{b}m{text}\x1b[0m")
    } else {
        text.into()
    }
}
pub fn out(c: Color, t: &str) -> String {
    paint(false, c, t)
}
pub fn status(c: Color, t: &str) -> String {
    paint(true, c, t)
}
fn shortcuts(color: Color, line: &str) -> String {
    let mut row = String::new();
    for item in line.split_inclusive(']') {
        if let Some((before, key)) = item.split_once('[') {
            if !before.is_empty() {
                row.push_str(&out(TEXT, before));
            }
            row.push_str(&out(color, &format!("[{key}")));
        } else {
            row.push_str(&out(TEXT, item));
        }
    }
    row
}
pub fn menu(folder: &std::path::Path, unavailable: &[&str], original: bool) {
    println!(
        "\n  {}",
        out(
            TITLE,
            concat!(
                "ReelFetch-terminal Media Downloader v",
                env!("CARGO_PKG_VERSION")
            )
        )
    );
    println!(
        "  {}\n",
        out(CYAN, &format!("SAVE in {}", folder.display()))
    );
    println!(
        "  {}",
        out(
            VIDEO,
            if original {
                "VIDEO DEFAULT   Best available  /  Original quality"
            } else {
                "VIDEO DEFAULT   Best up to 1080p 30 fps  /  MP4 H.264 + AAC"
            }
        )
    );
    println!(
        "  {}\n",
        out(AUDIO, "AUDIO DEFAULT   MP3  /  Best available (VBR)")
    );
    for (color, label, lines) in [
        (
            VIDEO,
            "VIDEO",
            &[
                "[1] Best available   [2] 4K / 2160p   [3] 1440p",
                "[4] 1080p            [5] 720p         [6] Custom / 480p",
            ][..],
        ),
        (
            AUDIO,
            "AUDIO",
            &[
                "[7] MP3 / Best available              [8] Other formats",
                "[B] MP3 320 kbps     [N] MP3 192 kbps [M] MP3 128 kbps",
                "[L] MP3 Mono / 96 kbps (PA speakers)  [V] 64 kbps speech",
            ][..],
        ),
        (
            SOURCE,
            "SOURCE",
            &[
                "[9] Playlist         [F] Formats      [I] Video info",
                "[A] Batch download   [J] Saved queue",
            ][..],
        ),
        (
            YELLOW,
            "MANAGE",
            &[
                "[H] History          [O] Open folder  [D] Change folder",
                "[C] Clear history    [Z] Reset settings",
            ][..],
        ),
        (
            SYSTEM,
            "SYSTEM",
            &[
                "[U] Install / update [T] Check tools  [S] Settings",
                "[P] Portable info    [W] Private mode [Q] Quit",
            ][..],
        ),
    ] {
        for (i, line) in lines.iter().enumerate() {
            let name = if i == 0 { label } else { "" };
            println!(
                "  {}  {}",
                out(color, &format!("{name:7}")),
                shortcuts(color, line)
            )
        }
        println!();
    }
    let tools = if unavailable.is_empty() {
        out(CYAN, "4/4 tools verified")
    } else {
        out(
            YELLOW,
            &format!("{} unavailable  [T] Details", unavailable.join(", ")),
        )
    };
    println!(
        "  {}    {tools}    {}\n",
        if unavailable.is_empty() {
            out(GREEN, "READY")
        } else {
            out(YELLOW, "CHECK")
        },
        out(YELLOW, "Portable ON")
    );
}
