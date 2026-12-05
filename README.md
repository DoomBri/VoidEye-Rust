# Void Eye Rust

A lightweight interactive ASCII-style eye live wallpaper for Windows. The eye follows your mouse, blinks, and is surrounded by animated white and purple particles. Background audio and blink sounds are built into the application.

![Void Eye wallpaper preview](Preview.webp)

## Download and run

[**Download Void Eye for Windows x64**](https://github.com/DoomBri/VoidEye-Rust/releases/latest/download/Void.Eye.Rust_files.zip)

[All releases](https://github.com/DoomBri/VoidEye-Rust/releases)

**Requirements:** Windows 10 or Windows 11 (64-bit). No Python, Rust, Ollama, or internet connection is required to run the wallpaper after downloading it.

1. Download the ready-to-run ZIP using the link above.
2. Extract all files to a folder.
3. Double-click **`Install Wallpaper.bat`**. When the installer finishes, press any key to close its console window.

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
- Pauses animation and both sounds when a fullscreen app, maximized browser, or tiled windows cover the desktop work area, or when the session is locked.
- Supports the primary monitor.

## Controls

Right-click the Void Eye icon in the Windows system tray (near the clock) to change volume and FPS, manage automatic startup, change Windows taskbar auto-hide, or stop the wallpaper. If the icon is hidden, open the tray's hidden icons menu.

In window mode:

| Key | Action |
| --- | --- |
| `Space` | Make the eye blink |
| `F11` | Toggle fullscreen |
| `Esc` | Return to windowed mode |
| `F3` | Change FPS |
| `F5` | Toggle always-on-top |

Default settings: wallpaper 30 FPS, window mode 60 FPS, background volume 30%, blink volume 55%. Settings are saved in `void_settings.json`.

To check the blink sound on Windows, open window mode from the tray and press **Space**. Confirm that **Blink sound** is checked and **Blink volume** is above 0%. If the sound is still muted, check the Void Eye volume and output device in the Windows volume mixer while the app is playing.

## Automatic startup

The installer copies the application to `%LOCALAPPDATA%\VoidEyeRust` and registers a Task Scheduler task named `VoidEyeRust-Logon` for the current user. The task starts at Windows sign-in with no additional delay. If Task Scheduler registration is unavailable, the application falls back to normal Windows startup instead.

The first frame is rendered before audio initialization to help the wallpaper appear quickly. Actual startup time depends on the PC and Windows startup conditions.

Wallpaper mode enables Windows taskbar auto-hide by default. The taskbar reappears when the pointer reaches its edge. Change **Automatically hide Windows taskbar** in the tray menu to keep the taskbar visible. Windows also shows the taskbar when needed, for example when Start is open. Void Eye uses Explorer's WorkerW or the layered Progman host on newer Windows 11 builds. Insider builds and third-party shells can change that layout.

## Linux x86-64

Download and extract the Linux tarball from [All releases](https://github.com/DoomBri/VoidEye-Rust/releases). From the extracted folder:

    ./void-eye --window
    ./void-eye --wallpaper

Wallpaper mode requires an X11 session and a window manager that supports EWMH desktop windows. A desktop shell with its own opaque desktop window may cover Void Eye. Wayland can run window mode through XWayland. For audio, install the package that supplies `pacat` and use PulseAudio or PipeWire with its PulseAudio compatibility service.

Linux settings are stored in `~/.config/void-eye/void_settings.json` or under `XDG_CONFIG_HOME`. On supported Xfce and KDE Plasma desktops, wallpaper mode can enable auto-hide for the bottom panel. Other desktops manage their own docks and panels. To keep the desktop's own panel setting, set `taskbar_autohide` to `false` in the config and restart the app.

To run at login, add the absolute path to `void-eye --wallpaper` in your desktop's Startup Applications settings.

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

Open a terminal in the `Source` directory and run:

```sh
cargo build --release --locked
```

The Rust project uses locked dependencies and embedded resources. If MinGW has trouble with a path containing non-Latin characters, move the source and build tools to a directory with an ASCII-only path.

Optional benchmark command:

```powershell
.\VoidEye.exe --benchmark
```

This saves rendering timings and a reference frame next to the executable.

Developers can follow the [release checklist](RELEASE.md) to build and publish an update.
