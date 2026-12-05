# VoidEye Rust

[![Download for Windows](https://img.shields.io/badge/DOWNLOAD-FOR_WINDOWS-238636?style=for-the-badge&logo=windows&logoColor=white)](https://github.com/DoomBri/VoidEye-Rust/releases/download/v1.0.0/Void.Eye.Rust_files.zip)

**[Download the Windows release ZIP (7.03 MB, v1.0.0)](https://github.com/DoomBri/VoidEye-Rust/releases/download/v1.0.0/Void.Eye.Rust_files.zip)** · [All releases](https://github.com/DoomBri/VoidEye-Rust/releases)

A lightweight interactive ASCII-style eye live wallpaper for Windows. The eye follows your mouse, blinks, and is surrounded by animated white and purple particles. Background audio and blink sounds are built into the application.

![Void Eye wallpaper preview](Preview.webp)

## Download and run

**Requirements:** Windows 10 (64-bit). No Python, Rust, Ollama, or internet connection is required to run the wallpaper after downloading it.

1. Click **DOWNLOAD FOR WINDOWS** above to download the ready-to-run ZIP.
2. Extract the entire ZIP into any folder. Do not run the BAT files from inside the archive.
3. Open the extracted folder and double-click **`Install Wallpaper.bat`**. When the installer finishes, press any key to close its console window.

Do not use the green **Code → Download ZIP** button or the automatically generated **Source code** archives unless you want the full source repository.

That's it! The wallpaper appears behind your desktop icons and starts automatically the next time you sign in to Windows.

## Which BAT file should I use?

| File | What it does |
| --- | --- |
| `Install Wallpaper.bat` | **Recommended for first-time setup and updates.** Installs the wallpaper, enables automatic startup, and starts it immediately. |
| `Run Wallpaper.bat` | Starts the installed wallpaper and enables automatic startup. Installs it first if necessary. |
| `Run Window.bat` | Opens the eye in a normal window instead of using it as wallpaper. |
| `Disable Autostart.bat` | Disables automatic startup at Windows sign-in. Does not uninstall the wallpaper. |

Keep all release files together when installing. Do not download only the BAT files: they need `VoidEye.exe`.

## Features

- Interactive eye that follows the mouse and blinks.
- Animated white and purple particles across the screen.
- Built-in background and blink sounds, with adjustable volume.
- Native Rust application with no separate runtime setup required.
- Fast startup at Windows sign-in, with no intentional startup delay.
- Adjustable FPS and audio settings from the system tray.
- Automatically pauses animation and background audio when a fullscreen application is detected or Windows is locked.
- Supports the primary monitor.

## Controls

Right-click the Void Eye icon in the Windows system tray (near the clock) to change volume and FPS, manage automatic startup, or stop the wallpaper. If the icon is hidden, open the tray's hidden icons menu.

In window mode:

| Key | Action |
| --- | --- |
| `Space` | Make the eye blink |
| `F11` | Toggle fullscreen |
| `Esc` | Return to windowed mode |
| `F3` | Change FPS |
| `F5` | Toggle always-on-top |

Default settings: wallpaper 30 FPS, window mode 60 FPS, background volume 30%, blink volume 55%. Settings are saved in `void_settings.json`.

## Automatic startup

The installer copies the application to `%LOCALAPPDATA%\VoidEyeRust` and registers a Task Scheduler task named `VoidEyeRust-Logon` for the current user. The task starts at Windows sign-in with no additional delay. If Task Scheduler registration is unavailable, the application falls back to normal Windows startup instead.

The first frame is rendered before audio initialization to help the wallpaper appear quickly. Actual startup time depends on the PC and Windows startup conditions.

You do not need to create a scheduled task or a startup shortcut manually. After installation, you can move or delete the original extracted release folder; the installed copy is separate.

To stop the wallpaper now, use the tray menu. To prevent it from starting at the next sign-in, run `Disable Autostart.bat` or disable startup from the tray menu.

## Updating

Download and extract the new release ZIP, then run `Install Wallpaper.bat` again. The installer replaces the installed executable while preserving existing user settings.

## Troubleshooting

- **VoidEye.exe was not found:** extract the full release ZIP and keep the executable next to the BAT files.
- **Installation failed:** close any running copy of Void Eye using its tray menu and try the installer again.
- **Wallpaper does not start automatically:** run `Install Wallpaper.bat` again and check its final message. It reports whether Task Scheduler or normal Windows startup was used.
- **Wallpaper appears frozen:** fullscreen applications and the Windows lock screen can temporarily pause animation.
- **Wallpaper starts on a different monitor than expected:** the application currently supports the primary monitor.

## Building from source (optional)

Only needed by developers who want to compile the application themselves. The prebuilt release does not require Rust.

If the repository includes the `Source` directory, open a terminal in that directory and run:

```sh
cargo build --release --locked
```

The Rust project uses locked dependencies and embedded resources. If MinGW has trouble with a path containing non-Latin characters, move the source and build tools to a directory with an ASCII-only path.

Optional benchmark command:

```powershell
.\VoidEye.exe --benchmark
```

This saves rendering timings and a reference frame next to the executable.
