# ReelFetch

Portable audio and video downloader for Windows 10 and 11 x64. ReelFetch uses Rust for the interface, queue and download management. It calls yt-dlp for site support and FFmpeg for media processing.

**0.9.8 is unsigned.** Windows may block these executables. Keep security protections enabled. Our SignPath Foundation application is pending. See [Code signing policy](docs/SIGNING.md) for verification and release details.

## Get started

1. Extract the entire Windows x64 Portable ZIP to a writable folder. The Source ZIP is for developers.
2. Open **ReelFetch-gui.exe** for a retro desktop in Edge or **ReelFetch-terminal.exe** for a keyboard menu. Run one edition per folder at a time.
3. Install tools at the first prompt, or put yt-dlp.exe, deno.exe, ffmpeg.exe and ffprobe.exe in the empty **tools** folder. Use trusted upstream builds. External tools are distributed separately.
4. Paste a link you have permission to download, select a preset and start the download. Files go into **Downloads** beside the app unless you change the folder.

Use **Classic retro** or **Platinum-inspired (Mac OS 8 era)** with custom colors. Both editions share preferences, history and the queue. Choose compatible MP4, original video, MP3 or another audio format. For speech over a PA, try 96 kbps mono.

[User guide and keyboard shortcuts](docs/USER_GUIDE.md) · [Privacy and removal](docs/PRIVACY.md) · [GitHub releases](https://github.com/justeric-sudo/ReelFetch-Rust/releases)

## Changes in 0.9.8

Added an on-demand local diagnostic report to both editions. See the [developer test guide](docs/DEVELOPER.md).

## Changes in 0.9.7

- Disable weekly tool checks in **Edit → Preferences** or **S → 12**. Manual checks still work. Installs and updates always require your choice.
- If a replacement fails, ReelFetch tries to restore that tool's previous files and checksum records. An earlier successful update to a different tool stays installed. Power loss and locked files can still require manual recovery.
- Windows tests cover version information and terminal startup in a Unicode folder. The packaging script creates separate source and portable archives with executable hashes in the portable ZIP.

To upgrade, close both editions, back up the folder and replace both executables and documentation together. Keep your data, tools and Downloads.

## Build from source

Use Rust 1.94.0, the Visual Studio C++ build tools and Windows SDK. Open an x64 developer PowerShell with rc.exe on PATH. Run these commands from the project root.

    cargo test --locked
    cargo build --release --locked
    ./tests/windows.ps1

Both executables are in target/release. The [release guide](docs/SIGNING.md) covers packaging from a Git checkout and manual Windows checks.

## License

The original ReelFetch code, interface, project artwork and documentation use the [MIT license](LICENSE). Keep the license and copyright notice when redistributing substantial portions. Dependencies retain their own terms. [Third-party notices](THIRD_PARTY_NOTICES.txt) cover the locked dependency inventory, including build and platform-specific packages.

ReelFetch is independent of the upstream tools and operating system vendors. External programs and media retain their own licenses and usage restrictions. Check the [upstream projects](docs/USER_GUIDE.md#third-party-programs) before redistributing tools.
