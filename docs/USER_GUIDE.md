# ReelFetch 0.9.7 • Portable

## Window controls

The menu bar stays at the top of both themes. In Classic retro the inner minus and down arrow now request taskbar minimization. In Platinum-inspired use the right-hand minimize control. Double-click the inner title bar to toggle zoom. If ReelFetch cannot identify its dedicated window, use the outer Windows minimize button.

Open ReelFetch-gui.exe again to request restoration of the running GUI. If the window was closed while a download continued, the GUI can reconnect and display progress. Use File → Quit when idle to exit.

Both editions use the waveform and play icon. Theme names now match ReelScale. Existing theme selections and colors are preserved.

## Manual updates and private sessions

**Windows tool reminders.** Turn off weekly checks in Edit → Preferences or terminal S → 12. Manual checks remain available. Resetting preferences restores weekly checks. In a normal session, ReelFetch checks stable version information from GitHub for yt-dlp and Deno and from gyan.dev for FFmpeg Essentials (including FFprobe). Checks run on launch when the cached result is at least seven days old. An open GUI also checks when due. Failed checks wait a day before an automatic retry. Hosts receive ordinary web request information such as your IP address. ReelFetch does not include media addresses or history in these requests.

- A quiet reminder lists newer releases. The terminal shows the result when the menu next appears. Tools → Check for Updates or terminal Y requests a fresh comparison. Check Tools or T tests the installed programs locally.
- Checks only read version information. Downloads and replacements require your approval through Tools → Install or Update or terminal U. A first-run setup prompt can also install missing tools with your approval. There is no scheduled updater. Custom version formats may not be recognized.
- The cache in data/tool-releases.json holds version information and check times. Release checks compare reported versions, not file integrity. Release numbers may stay the same for a repackaged build.

**Private mode.** Choose File → Private mode or W in the terminal. To start privately before any automatic release check, launch either executable with --private. For example, use ReelFetch-terminal.exe --private mp3-64 "https://example.org/speech.mp4".

- ReelFetch hides normal history and pending items. It does not add history records or save the private queue, duplicate index, folder selection or preference changes. Leaving private mode discards those temporary choices. Normal settings and queue return unchanged. Startup tool prompts and automatic version checks are skipped when launching privately. A check started before switching modes may finish.
- Private mode does not erase downloads, anonymize connections or remove traces kept by Windows, the browser, terminal scrollback or external tools. The GUI requests an isolated Edge profile under data/Edge and InPrivate browsing. The default browser fallback uses its own profile and may keep browsing data. Avoid sharing the entire data folder.

**Session and cleanup.** One GUI or terminal instance can use each portable folder at a time. The OS releases its file lock when the process exits. A remaining data/session.lock is normal. File → Quit exits immediately while idle. Closing the browser instead allows active transfers to finish, then the local backend exits after about ten idle seconds. If reopening immediately fails, wait for the previous session to exit.

- At startup, abandoned work directories and staging files from this copy are cleaned from its data, tools, Downloads and currently selected output folders. Cleanup uses the installation identifier in data/scratch-id. Unmarked older temporary folders, ordinary .part files and unrelated downloads are left alone. Locked files may need another launch.

## Windows 10 and 11 x64

Both executables share the same portable folder. Run one edition at a time. For an upgrade close both, replace the two executables and README, then keep data, tools and Downloads. For a clean installation, extract the portable ZIP and choose how to install the tools on first run. The Windows executables are unsigned.

- On first launch with missing portable tools, choose Download now or Manual setup. Put yt-dlp.exe, deno.exe, ffmpeg.exe and ffprobe.exe in tools. Use Tools → Install or Update or U later. No automatic startup downloads.
- Select Theme in the menu bar to choose **Classic retro** (previously Windows 3.11) or **Platinum-inspired (Mac OS 8 era)**. Each has six palettes plus independent desktop and accent colors. Save to remember the changes, or Cancel to revert. Drag the inner title bar to reposition the panel.
- Preview fetches details for the first link, including available artwork over HTTPS. The size refers to the source and may be unknown. Transcoding can change the final size.
- Ctrl+L selects the address. Ctrl+K adds the links using the selected format. Ctrl+J toggles Queue. Ctrl+, opens Preferences. Use the arrows to reorder or right-click a queue row to copy its URL or remove it. Run queue processes pending jobs. Pause after item keeps the remaining jobs for later. Stop cancels the current job and leaves it pending. Retry failed processes only failed rows. Queue edits are available while idle. Playlists count as one job.
- In Terminal use J to manage the saved queue. A still starts a temporary batch. Up to 100 saved jobs persist in data/queue.json, including their full URLs, which may contain private tokens. Clear Queue before sharing the folder. History and the saved queue are separate. GUI download failures can be added to the saved queue automatically.
- Transient network failures use bounded retries. Completed single downloads are indexed by URL and format with the output filename. ReelFetch skips a matching file still in the selected folder. Clearing history clears this index. Existing files are never overwritten.
- Edit → Preferences controls metadata and supported cover art, optional MP3 normalization, subtitle embedding and filename layouts. Terminal settings 8 to 11 control the same options. Metadata and images depend on the source and format. MP3 normalization targets −16 LUFS. V or 64 selects 64 kbps mono speech. L or 96 keeps the PA preset.
- Background downloads request one taskbar flash on completion or two on failure. Queue runs signal once at the end. No sound, toast or focus change. Foreground jobs and cancellations are silent. Disable flashing under Edit → Preferences or Terminal settings 5. Windows settings, custom terminal titles and browser hosts may suppress the signal. Activity shows details and Copy Error. The application never needs to take focus to signal a result.

## ReelFetch-gui

Extract everything into a writable folder and launch ReelFetch-gui.exe for the graphical interface. It opens a local window using Microsoft Edge or the default browser. ReelFetch-terminal.exe still opens the terminal. These unsigned Windows x64 programs share the same tools, downloads, settings and history. Use one at a time.

- Paste a URL, select Video, Audio or Playlist and choose Download. Enter starts the download. Shift+Enter adds another line for a batch.
- Choose Audio → MP3 → 96 kbps mono for PA speakers. Your format stays selected for the next link. Esc clears the address or closes an open dialog. Stop cancels a transfer.
- Click the folder name to open Downloads. Change selects a new destination. Use Edit → Preferences for video mode, speed limit and subtitle languages.
- Transfer includes Video Info, Available Formats and Activity. Tools includes tool verification, updates, reset and history clearing.
- File → Quit ends the session. When the browser closes first, ongoing transfers continue and the local service exits after about ten idle seconds. The browser may retain local session URLs in its history. Each session uses its own loopback address and random key.
- To upgrade, close ReelFetch and copy both new .exe files into your existing folder and update your shortcuts. Keep tools, data and Downloads.
- The keyboard shortcuts below apply to the terminal edition.

## PA speaker preset

Choose L or type 96 to mix both stereo channels into one MP3 channel at 96 kbps CBR and 44.1 kHz. This uses about 0.72 MB per minute, or 43.2 MB per hour plus file overhead. It suits single-speaker playback. Use 7 for best available MP3 quality when stereo matters.

The same shortcut works in batch mode. Paste another URL to repeat or press Esc to return to the menu. Output names end in ` - Mono 96kbps.mp3`. The command-line mode is `mp3-96`.

## Terminal repeat downloads

After a successful download, NEXT shows the active format or quality. Paste the next URL and press Enter. Press Esc at the URL prompt to return directly to the menu. This includes custom resolutions, audio formats and playlists. A completed batch starts a fresh empty queue using the same choice. A confirmed shutdown still ends the session. Command-line and redirected input keep their previous behavior.

Extract the entire folder to a writable location. Keep tools, data and Downloads with the executable. No installation or administrator rights are required. Use the matching x64 build for each operating system.

- Windows — Run ReelFetch-terminal.exe. This build is unsigned.
- Linux — Use a glibc 2.39+ x86-64 system and an executable filesystem. Run `chmod +x ReelFetch-terminal tools/*` if permissions were lost, then `./ReelFetch-terminal`.
- Install yt-dlp, Deno, FFmpeg and FFprobe separately or use the setup prompt. P shows local tools and paths. T checks the selected executables. U offers to install or update tools with SHA-256 checks. Linux updates require tar and xz. Managed tools take priority over PATH. Explicit YT_DLP, DENO, FFMPEG and FFPROBE overrides take priority over managed copies.
- The small source and binaries package omits third-party tools. Use U to fetch tools for the current platform or supply the four programs in tools.
- The app now always stores preferences and history under data. No portable marker is needed. Existing portable data stays usable. The older per-user profile is left untouched. To start fresh, extract into an empty directory.
- Use a subfolder of ReelFetch for a movable download location. Paths under ReelFetch are stored relatively. An external folder stays tied to its original path. If it is unavailable, the app falls back to Downloads. Linux relative folder choices start at the app folder.
- Tool temporary files and Deno cache use data/tmp and data/cache. The yt-dlp disk cache is disabled. Close ReelFetch before moving the folder. History travels with the folder. Clear it before sharing.
- C or S → 4 clears completed history after confirmation. Z or S → 7 restores all settings including the folder, compatibility mode, unlimited speed, no subtitles, native preference off and automatic updates off. Reset preserves history. Neither operation deletes downloads, tools or old user profiles.
- The default quality lines describe shortcuts 1 and 7. Explicit bitrate and height choices apply to one job.

## Video modes

Use S → 6 and choose 1 or 2. The main menu shows your selection. The setting also applies to command-line jobs, playlists and batches. Audio-only options are unchanged.

1. Compatibility is the default. Best targets up to 1080p and 30 fps. An explicit height such as 2160p overrides the height limit. ReelFetch prefers H.264 and AAC streams, then checks the file with FFprobe. Compatible MP4 files pass through unchanged. FFmpeg copies compatible streams and converts others to 8-bit H.264 (yuv420p) or stereo AAC-LC at a target of 192 kbps. Conversion takes additional time and temporary space. The first video and first audio stream are used for conversion.
2. Original quality keeps the selected source codecs and frame rate. Best has no 1080p limit. The output container depends on the streams and may be MKV or WebM. Use this option for HDR and high frame rates.

ReelFetch is an independent frontend for [yt-dlp](https://github.com/yt-dlp/yt-dlp).

## Controls

| Key | Action |
| --- | --- |
| 1 or Enter | Best available video and audio |
| 2, 3, 4, 5 | Maximum height 2160, 1440, 1080, 720 pixels |
| 6 | Enter a maximum height, default 480 |
| 7 | MP3 Best available. Select the best source audio and use quality 0 VBR when encoding. The output is limited by the source. |
| J | Saved queue |
| V or 64 | Speech MP3 mono, 64 kbps |
| L or 96 | MP3 Mono, 96 kbps for PA speakers |
| B, N, M | Request 320, 192 or 128 kbps MP3 respectively |
| 8 | FLAC, WAV, M4A or Opus |
| 9 | Entire playlist at best available quality |
| F, I | Show formats or inspect title, duration and size if available |
| A | Batch download. Select a mode, paste URLs one per line, then enter a blank line to start immediately. Esc cancels the batch during entry. |
| H | Last 100 successful jobs including already-present results. Times in UTC. |
| O, D | Open the download directory or change it with the Windows folder picker |
| P | Portable paths and local tools |
| C, Z | Clear history or reset settings |
| U, T, S | Install or update, check tools, settings |
| Q | Quit |

Review the pasted URL before pressing Enter. Right-click or Ctrl+V pastes at a URL prompt. Esc goes back. For a Windows batch, P at the URL prompt and the exact confirmation SHUTDOWN requests power-off only after all jobs succeed. Save other work first. Ctrl+C during the 60-second countdown cancels it. This option resets each run.

## Settings and recovery

- S then 1 sets a KiB/s cap, 0 disables it. S then 2 selects subtitle language codes such as en,ms,zh-Hans. Leave blank to disable. yt-dlp saves available captions alongside video, including automatic captions where supported.
- S then 3 opts into the 0.3 Rust transfer engine for Original quality video (best, 1080 and 720) and MP3 where supported. Rate limits and subtitles take priority. S then 4 clears history.
- The app removes temporary downloads from the current job after failure or cancellation. Retrying starts from zero. It leaves unrelated files and older partials alone. Forced termination, power loss or a file locked by another program can leave temporary data behind. Native publication needs hard-link support. For a USB drive, NTFS supports this feature.
- Identical queued mode/URL pairs are rejected. Existing output names are skipped. Different names, URLs or formats can still produce duplicate media. Move an older file if you want to replace it.
- The initial Downloads directory is beside the executable. The cyan SAVE in line shows the full location. Pending jobs use the folder and settings active when run. Existing files stay where they are.
- The temporary terminal batch lives in memory. The saved queue persists. The app saves no error log. The terminal retains previous lines, including URLs and errors, in its normal scrollback until cleared or closed. Redirected logs are left alone.
- Use trusted URLs and only save content you have permission to download. A height cap never upscales. Lossless conversion cannot restore lost source quality. Unsupported sites, DRM, account restrictions and unavailable formats may prevent a download.

## Command line and Linux

Run ReelFetch-terminal.exe --help or ./ReelFetch-terminal --help. Commands take MODE URL and an optional output folder. Quote URLs and paths. Explicit destinations apply to one job. CLI downloads run immediately outside the interactive queue.

    ReelFetch-terminal.exe mp3 "https://example.org/video.mp4"
    ReelFetch-terminal.exe 1440 "https://example.org/watch?v=123" "D:\Videos"
    ReelFetch-terminal.exe doctor


## Source and tests

Rust 1.94 and Cargo. Windows builds require Windows SDK rc.exe for MSVC or MinGW windres for GNU. The app is unsigned. Both editions embed assets/ReelFetch.ico. SHA256SUMS lists the packaged executables.

    cargo build --release --locked
    cargo test --locked
    for check in tests/*.py; do python3 "$check" || exit 1; done
    bash tests/smoke.sh

Integration tests use Linux, Python 3, FFmpeg, FFprobe and yt-dlp with generated fixtures and a loopback server. To include the Windows archive test, set REEL_TEST_7Z to the official Essentials archive with an adjacent .sha256 file and run cargo test --locked -- --include-ignored.

## Third-party programs

This release excludes third-party tools. See upstream release pages for tool licenses and sources. The yt-dlp standalone binaries include third-party components under additional licenses including GPLv3+. The yt-dlp source license alone does not cover every component.

- https://github.com/yt-dlp/yt-dlp/releases
- https://github.com/denoland/deno/releases
- https://www.gyan.dev/ffmpeg/builds/ (Windows Essentials)
- https://github.com/FFmpeg-Builds/FFmpeg-Builds
- https://github.com/FFmpeg/FFmpeg

GUI browser tests require Python Playwright and Chromium. Set CHROME to the browser executable. On Linux, the GUI test build prints its loopback URL. Run python3 tests/gui.py after building.
