# YouTube Transcript

[Read this README in Spanish](README.es.md).

A Windows desktop app for retrieving and copying available YouTube captions. Paste a video link, choose the subtitle languages, and select **Get transcript**. The app does not download the video.

## Features

- Simple desktop window with a link field and a copyable transcript area.
- Inspect the subtitle tracks offered by a video and select one or more before retrieval. Spanish is selected by default, then English if Spanish is unavailable.
- A command-line version for running transcript extraction from PowerShell.
- Deno and `yt-dlp` are downloaded into the project folder; you do not need to install them or add them to `PATH`.

The app accepts HTTP or HTTPS video links using YouTube's `watch`, `shorts`, `live`, and `embed` formats, including YouTube subdomains, as well as `youtu.be` links. Playlist-only links and other hosts are rejected before `yt-dlp` starts.

## Requirements

- 64-bit Windows 10 or 11 to run the app.
- To build from source: PowerShell, an Internet connection, and GCC for Windows (MinGW-w64) available as the `gcc` command.

Rustup uses `rsproxy.cn` as its download mirror. Local tools are stored in `.tools/` and are not installed system-wide.

## Download the ready-to-run app

Download the [latest Windows x64 package](https://github.com/Michael4288/YoutubeLink-to-text/releases/latest/download/texto-youtube-windows-x64.zip), extract the ZIP, and keep its four files together in the same folder. Double-click `texto-youtube.exe` to open the app. You do not need to install Rust, Node.js, or Deno.

The same release also includes a versioned per-user MSI (`texto-youtube-windows-x64-X.Y.Z.msi`). Double-click it to install under `%LOCALAPPDATA%\Programs\TextoYoutube`; it does not require administrator privileges. A newer MSI upgrades the existing installation. Uninstall it from **Settings > Apps > Installed apps**. To repair an installation, run `msiexec /fa "path\to\texto-youtube-windows-x64-X.Y.Z.msi"`. Uninstall removes the app and Start menu shortcut while preserving `%APPDATA%\TextoYoutube` preferences and files outside the installation folder. Choose the ZIP for a portable app without an installer.

To use the command-line app, open PowerShell in the extracted folder and run:

```powershell
.\texto-youtube-cli.exe "https://www.youtube.com/watch?v=VIDEO_ID" es,en
```

## Build from source

Open PowerShell in the project folder and run:

```powershell
.\setup.ps1
.\build.ps1
```

Setup downloads Rust, `yt-dlp`, and Deno into `.tools/`. The build places the executables in `target\release`.

## Launch the app

Double-click `target\release\texto-youtube.exe`, or run it from PowerShell:

```powershell
.\target\release\texto-youtube.exe
```

Keep these four files together when sharing the app: `texto-youtube.exe`, `texto-youtube-cli.exe`, `yt-dlp.exe`, and `deno.exe`.

## Choose subtitle languages

1. Paste a YouTube link and select **Search languages**.
2. The list shows the available manual and automatic caption tracks. Spanish is selected by default; if unavailable, English is selected; otherwise the first available track is selected.
3. Select one or more tracks. Hold **Ctrl** while clicking to add or remove tracks, then select **Get transcript**. Each retrieved track appears in the result with its language code.

Use the local filter above the track list to search by language code, display name, or manual/automatic source. Filtering does not change your selections; selected tracks remain selected while hidden and are included when you retrieve the transcript.

To process several videos, paste one URL per line. Search languages to load tracks from the first valid URL, select the languages for the queue, then select **Prepare queue**. Review invalid lines in the result and select **Start queue** to process the valid links in order. The app continues after a video fails. **Cancel queue** stops the active `yt-dlp` process, cleans up its temporary files, and marks remaining videos as canceled. The combined result can be copied with **Copy text**.

Select **Save text** beside **Copy text** to save exactly what is shown in the result as UTF-8 plain text. The Save As dialog suggests `transcript-<video-id>.txt`; canceling leaves the result unchanged.

When retrieval starts, the app remembers the selected language codes in `%APPDATA%\TextoYoutube\preferences.json`. On the next search it preselects all remembered languages available for that video. If none are available, it falls back to Spanish, then English, then the first track. Delete `preferences.json` to reset this preference; it stores language codes only.

The app checks which tracks are available before downloading captions. It does not download every track automatically. To reduce request limit errors, it spaces out requests and retries failed HTTP requests. If YouTube returns HTTP 429, wait a few minutes before trying again.

WebVTT cue tags are removed and common text entities are decoded, including quotes, non-breaking spaces, and valid decimal or hexadecimal character references. Unknown and malformed entities remain visible.
Downloaded subtitle files are kept in a per-request temporary folder and cleaned up after retrieval.

## Use the command line

The language argument is optional. If omitted, the app requests Spanish and English subtitles:

Use `--help` or `-h` for usage and `--version` or `-V` to print the package version. Usage errors are written to stderr and exit with code 2.
Run the offline Rust regression suite from the project folder with `cargo test --locked`.

```powershell
.\target\release\texto-youtube-cli.exe "https://www.youtube.com/watch?v=VIDEO_ID" es,en
```

## Limitations and troubleshooting

- The app can only retrieve captions published by the channel or generated automatically. It cannot create a transcript when no captions are available for the selected languages.
- If YouTube returns HTTP 429, it has temporarily limited requests. Wait a few minutes before trying again and request only the languages you need.
- If `yt-dlp.exe` or `deno.exe` is missing, run `setup.ps1` and then `build.ps1` again.
- If setup cannot download the tools, check your Internet connection and run `setup.ps1` again.

## Local build files

`.tools/` contains local tools and `target/` contains compiled executables. Git ignores both folders; `Cargo.lock` is tracked in the repository.
