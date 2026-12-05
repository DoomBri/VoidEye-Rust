use art::Art;
use audio::Audio;
use crate::config::Config;
use crate::coverage::{fully_covered, Rect};
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::{
    env, fs,
    mem::{size_of, zeroed},
    path::Path,
    ptr::{null, null_mut},
    sync::atomic::{AtomicU32, Ordering},
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS},
    Graphics::Gdi::*,
    System::{
        LibraryLoader::GetModuleHandleW, Registry::*, StationsAndDesktops::*,
        Threading::CreateMutexW,
    },
    UI::{Shell::*, WindowsAndMessaging::*},
};

const OPEN: u32 = 1;
const WALL: u32 = 2;
const STOP: u32 = 3;
const EXIT: u32 = 4;
const BLINK: u32 = 5;
const MUTE_BG: u32 = 6;
const MUTE_BLINK: u32 = 7;
const AUTOSTART: u32 = 8;
const TOP: u32 = 9;
const FULL: u32 = 10;
const ESCAPE: u32 = 11;
const FPS: u32 = 12;
const AUTOHIDE: u32 = 13;
const TRAY_EVENT: u32 = WM_APP + 17;
const CONTROL: u32 = WM_APP + 19;
static COMMAND: AtomicU32 = AtomicU32::new(0);
static TASKBAR: AtomicU32 = AtomicU32::new(0);

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Window,
    Wallpaper,
    Tray,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn cls() -> Vec<u16> {
    wide("VoidEyeRustSurface_1")
}
fn ctl() -> Vec<u16> {
    wide("VoidEyeRustController_1")
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == TASKBAR.load(Ordering::Relaxed) && msg != 0 {
        if FindWindowW(ctl().as_ptr(), null()) == hwnd {
            tray(hwnd, NIM_ADD);
        }
        return 0;
    }
    match msg {
        CONTROL => {
            COMMAND.store(w as u32, Ordering::Relaxed);
            0
        }
        TRAY_EVENT => {
            let event = l as u32;
            if event == WM_LBUTTONDBLCLK {
                COMMAND.store(OPEN, Ordering::Relaxed);
            }
            if matches!(event, WM_RBUTTONUP | WM_CONTEXTMENU) {
                COMMAND.store(1000, Ordering::Relaxed);
            }
            0
        }
        WM_CLOSE => {
            COMMAND.store(EXIT, Ordering::Relaxed);
            0
        }
        WM_KEYDOWN => {
            match w as u32 {
                27 => COMMAND.store(ESCAPE, Ordering::Relaxed),
                32 => COMMAND.store(BLINK, Ordering::Relaxed),
                112 => COMMAND.store(1000, Ordering::Relaxed),
                114 => COMMAND.store(FPS, Ordering::Relaxed),
                116 => COMMAND.store(TOP, Ordering::Relaxed),
                122 => COMMAND.store(FULL, Ordering::Relaxed),
                _ => {}
            }
            0
        }
        WM_LBUTTONDOWN => {
            COMMAND.store(BLINK, Ordering::Relaxed);
            0
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps = zeroed();
            BeginPaint(hwnd, &mut ps);
            EndPaint(hwnd, &ps);
            0
        }
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}

unsafe fn app_icon(instance: HINSTANCE, small: bool) -> HICON {
    let (width, height) = if small {
        (GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON))
    } else {
        (GetSystemMetrics(SM_CXICON), GetSystemMetrics(SM_CYICON))
    };
    LoadImageW(instance, 1usize as *const u16, IMAGE_ICON, width, height, LR_SHARED) as HICON
}

unsafe fn register(name: &[u16], instance: HINSTANCE) -> bool {
    let wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(proc),
        hInstance: instance,
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        hIcon: app_icon(instance, false),
        hIconSm: app_icon(instance, true),
        lpszClassName: name.as_ptr(),
        ..zeroed()
    };
    RegisterClassExW(&wc) != 0
}

unsafe fn desktop_host() -> (HWND, HWND) {
    let prog = FindWindowW(wide("Progman").as_ptr(), null());
    if prog.is_null() {
        return (null_mut(), null_mut());
    }
    let raised = GetWindowLongW(prog, GWL_EXSTYLE) as u32 & WS_EX_NOREDIRECTIONBITMAP != 0;
    if raised {
        let icons = FindWindowExW(prog, null_mut(), wide("SHELLDLL_DefView").as_ptr(), null());
        let worker = wide("WorkerW");
        if FindWindowExW(prog, null_mut(), worker.as_ptr(), null()).is_null() {
            let mut response = 0;
            SendMessageTimeoutW(prog, 0x052c, 0x0d, 1, SMTO_ABORTIFHUNG, 110, &mut response);
        }
        return if icons.is_null() { (null_mut(), null_mut()) } else { (prog, icons) };
    }
    let existing = find_wallpaper_layer(prog, false);
    if !existing.is_null() {
        return (existing, null_mut());
    }
    let mut response = 0usize;
    SendMessageTimeoutW(prog, 0x052c, 0, 0, SMTO_ABORTIFHUNG, 110, &mut response);
    let host = find_wallpaper_layer(prog, true);
    let icons = FindWindowExW(host, null_mut(), wide("SHELLDLL_DefView").as_ptr(), null());
    (host, icons)
}

unsafe fn find_wallpaper_layer(prog: HWND, allow_progman: bool) -> HWND {
    let worker = wide("WorkerW");
    let def = wide("SHELLDLL_DefView");
    let mut window = GetTopWindow(null_mut());
    while !window.is_null() {
        if !FindWindowExW(window, null_mut(), def.as_ptr(), null()).is_null() {
            let behind = FindWindowExW(null_mut(), window, worker.as_ptr(), null());
            if !behind.is_null() {
                return behind;
            }
            if allow_progman && window == prog {
                return prog;
            }
        }
        window = GetWindow(window, GW_HWNDNEXT);
    }
    null_mut()
}

unsafe fn surface(mode: Mode, instance: HINSTANCE, topmost: bool) -> HWND {
    let title = wide("Void Eye Rust");
    let class = cls();
    match mode {
        Mode::Wallpaper => {
            let (host, icons) = desktop_host();
            let raised = !icons.is_null()
                && GetWindowLongW(host, GWL_EXSTYLE) as u32 & WS_EX_NOREDIRECTIONBITMAP != 0;
            if host.is_null() {
                return null_mut();
            }
            let (w, h) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
            let win = CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | if raised { WS_EX_LAYERED } else { 0 },
                class.as_ptr(),
                title.as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS,
                0,
                0,
                w,
                h,
                host,
                null_mut(),
                instance,
                null(),
            );
            if !win.is_null() {
                if raised && SetLayeredWindowAttributes(win, 0, 255, LWA_ALPHA) == 0 {
                    DestroyWindow(win);
                    return null_mut();
                }
                let insert_after = if icons.is_null() { HWND_TOP } else { icons };
                if SetWindowPos(win, insert_after, 0, 0, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW) == 0 {
                    DestroyWindow(win);
                    return null_mut();
                }
            }
            win
        }
        Mode::Window => {
            let win = CreateWindowExW(
                if topmost { WS_EX_TOPMOST } else { 0 },
                class.as_ptr(),
                title.as_ptr(),
                WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                1180,
                720,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            win
        }
        Mode::Tray => null_mut(),
    }
}

unsafe fn tray(hwnd: HWND, operation: u32) {
    let mut icon: NOTIFYICONDATAW = zeroed();
    icon.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    icon.hWnd = hwnd;
    icon.uID = 1;
    icon.uFlags = NIF_ICON | NIF_TIP | NIF_MESSAGE;
    icon.uCallbackMessage = TRAY_EVENT;
    icon.hIcon = app_icon(GetModuleHandleW(null()), true);
    let title = wide("Void Eye Rust");
    icon.szTip[..title.len()].copy_from_slice(&title);
    Shell_NotifyIconW(operation, &icon);
}

fn startup_entry() -> Vec<u16> {
    wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run")
}
const STARTUP_TASK: &str = "VoidEyeRust-Logon";
const CREATE_NO_WINDOW: u32 = 0x08000000;

fn task_exists() -> bool {
    Command::new("schtasks.exe")
        .args(["/Query", "/TN", STARTUP_TASK])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .is_ok_and(|r| r.status.success())
}

fn change_logon_task(exe: &Path, enable: bool) -> bool {
    Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            include_str!("startup.ps1"),
        ])
        .env("VOID_EYE_EXE", exe)
        .env(
            "VOID_EYE_STARTUP",
            if enable { "enable" } else { "disable" },
        )
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .is_ok_and(|r| r.status.success())
}

unsafe fn set_startup(exe: &Path, enabled: bool) -> bool {
    if enabled {
        if change_logon_task(exe, true) {
            let _ = registry_startup(exe, false);
            true
        } else {
            registry_startup(exe, true)
        }
    } else {
        let removed_task = !task_exists() || change_logon_task(exe, false);
        let removed_registry = registry_startup(exe, false);
        removed_task && removed_registry
    }
}

unsafe fn startup_enabled() -> bool {
    registry_startup_enabled() || task_exists()
}

unsafe fn registry_startup(exe: &Path, enabled: bool) -> bool {
    let mut key = null_mut();
    if RegCreateKeyExW(
        HKEY_CURRENT_USER,
        startup_entry().as_ptr(),
        0,
        null(),
        0,
        KEY_SET_VALUE,
        null(),
        &mut key,
        null_mut(),
    ) != 0
    {
        return false;
    }
    let name = wide("VoidEyeRust");
    let result = if enabled {
        let val = wide(&format!("\"{}\" --wallpaper", exe.display()));
        RegSetValueExW(
            key,
            name.as_ptr(),
            0,
            REG_SZ,
            val.as_ptr().cast(),
            (val.len() * 2) as u32,
        )
    } else {
        RegDeleteValueW(key, name.as_ptr())
    };
    RegCloseKey(key);
    result == 0 || (!enabled && result == 2)
}
unsafe fn registry_startup_enabled() -> bool {
    let mut key = null_mut();
    if RegOpenKeyExW(
        HKEY_CURRENT_USER,
        startup_entry().as_ptr(),
        0,
        KEY_QUERY_VALUE,
        &mut key,
    ) != 0
    {
        return false;
    }
    let n = wide("VoidEyeRust");
    let found = RegQueryValueExW(
        key,
        n.as_ptr(),
        null_mut(),
        null_mut(),
        null_mut(),
        null_mut(),
    ) == 0;
    RegCloseKey(key);
    found
}

unsafe fn add(menu: HMENU, id: u32, label: &str, checked: bool) {
    AppendMenuW(
        menu,
        MF_STRING | if checked { MF_CHECKED } else { 0 },
        id as usize,
        wide(label).as_ptr(),
    );
}
unsafe fn tray_menu(hwnd: HWND, c: &Config) -> u32 {
    let menu = CreatePopupMenu();
    add(menu, OPEN, "Open window", false);
    add(menu, WALL, "Start wallpaper", false);
    add(menu, STOP, "Stop wallpaper", false);
    add(menu, TOP, "Window always on top", c.topmost);
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    let fps = CreatePopupMenu();
    for val in [15, 30, 60] {
        add(
            fps,
            100 + val,
            &format!("{val} FPS"),
            c.wallpaper_fps == val,
        );
    }
    AppendMenuW(menu, MF_POPUP, fps as usize, wide("Wallpaper FPS").as_ptr());
    add(menu, MUTE_BG, "Background sound", c.background_sound);
    add(menu, MUTE_BLINK, "Blink sound", c.blink_sound);
    for (label, base, current) in [
        ("Background volume", 200, c.background_volume),
        ("Blink volume", 400, c.blink_volume),
    ] {
        let sub = CreatePopupMenu();
        for v in [0, 15, 30, 45, 55, 75, 100] {
            add(sub, base + v, &format!("{v}%"), current as u32 == v);
        }
        AppendMenuW(menu, MF_POPUP, sub as usize, wide(label).as_ptr());
    }
    add(menu, AUTOSTART, "Start with Windows", startup_enabled());
    add(menu, AUTOHIDE, "Automatically hide Windows taskbar", c.taskbar_autohide);
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    add(menu, EXIT, "Exit", false);
    let mut pt = zeroed();
    GetCursorPos(&mut pt);
    SetForegroundWindow(hwnd);
    let return_id = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
        pt.x,
        pt.y,
        0,
        hwnd,
        null(),
    ) as u32;
    PostMessageW(hwnd, WM_NULL, 0, 0);
    DestroyMenu(menu);
    return_id
}

unsafe fn paused(win: HWND, c: &Config) -> bool {
    let mut state = 0;
    SHQueryUserNotificationState(&mut state);
    if c.pause_on_lock {
        if state == 1 {
            return true;
        }
        let input = OpenInputDesktop(0, 0, DESKTOP_READOBJECTS);
        if input.is_null() {
            return true;
        }
        let mut name = [0u16; 64];
        let mut bytes = 0;
        let read = GetUserObjectInformationW(
            input,
            UOI_NAME,
            name.as_mut_ptr().cast(),
            (name.len() * 2) as u32,
            &mut bytes,
        );
        CloseDesktop(input);
        if read != 0
            && !String::from_utf16_lossy(&name)
                .trim_end_matches('\0')
                .eq_ignore_ascii_case("default")
        {
            return true;
        }
    }
    if !c.pause_on_fullscreen {
        return false;
    }
    if matches!(state, 2 | 3 | 4) {
        return true;
    }
    desktop_covered(win)
}

unsafe fn set_taskbar_autohide(enabled: bool) {
    let hwnd = FindWindowW(wide("Shell_TrayWnd").as_ptr(), null());
    if hwnd.is_null() {
        return;
    }
    let mut appbar: APPBARDATA = zeroed();
    appbar.cbSize = size_of::<APPBARDATA>() as u32;
    appbar.hWnd = hwnd;
    let state = SHAppBarMessage(ABM_GETSTATE, &mut appbar);
    if (state & ABS_AUTOHIDE as usize != 0) != enabled {
        appbar.lParam = ((state & !(ABS_AUTOHIDE as usize))
            | if enabled { ABS_AUTOHIDE as usize } else { 0 }) as isize;
        SHAppBarMessage(ABM_SETSTATE, &mut appbar);
    }
}

unsafe fn desktop_covered(win: HWND) -> bool {
    if win.is_null() {
        return true;
    }
    let monitor = MonitorFromWindow(win, MONITOR_DEFAULTTOPRIMARY);
    let mut info: MONITORINFO = zeroed();
    info.cbSize = size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(monitor, &mut info) == 0 {
        return false;
    }
    // The Windows taskbar uses the remainder of this monitor.
    let area = rect(info.rcWork);
    let desktop = GetAncestor(win, GA_ROOT);
    let mut covers = Vec::new();
    let mut window = GetTopWindow(null_mut());
    while !window.is_null() && window != desktop {
        if let Some(bounds) = app_bounds(window) {
            if bounds.covers(area) {
                return true;
            }
            if bounds.intersects(area) {
                covers.push(bounds);
            }
        }
        window = GetWindow(window, GW_HWNDNEXT);
    }
    fully_covered(area, &covers)
}

fn rect(r: RECT) -> Rect {
    Rect::new(r.left, r.top, r.right, r.bottom)
}

unsafe fn app_bounds(window: HWND) -> Option<Rect> {
    if IsWindowVisible(window) == 0 || IsIconic(window) != 0 {
        return None;
    }
    let style = GetWindowLongW(window, GWL_EXSTYLE) as u32;
    if style & (WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) != 0
        && IsZoomed(window) == 0
        && window != GetForegroundWindow()
    {
        return None;
    }
    let mut cls = [0u16; 64];
    let n = GetClassNameW(window, cls.as_mut_ptr(), cls.len() as i32);
    if n <= 0 || matches!(
        String::from_utf16_lossy(&cls[..n as usize]).as_str(),
        "WorkerW" | "Progman" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "DV2ControlHost"
    ) {
        return None;
    }
    let mut cloaked = 0u32;
    DwmGetWindowAttribute(window, DWMWA_CLOAKED as u32, (&mut cloaked as *mut u32).cast(), 4);
    if cloaked != 0 {
        return None;
    }
    let mut bounds: RECT = zeroed();
    let visible_frame = IsZoomed(window) == 0
        && DwmGetWindowAttribute(window, DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            (&mut bounds as *mut RECT).cast(), size_of::<RECT>() as u32) == 0;
    if !visible_frame && GetWindowRect(window, &mut bounds) == 0 {
        return None;
    }
    Some(rect(bounds))
}

unsafe fn draw(win: HWND, art: &mut Art, t: f32, gaze: (f32, f32), blink: f32, pupil: f32) {
    let mut rect: RECT = zeroed();
    if GetClientRect(win, &mut rect) == 0 {
        return;
    }
    let (w, h) = (rect.right, rect.bottom);
    if w <= 0 || h <= 0 {
        return;
    }
    let scale = (1064.0 / w as f32).min(640.0 / h as f32).min(1.);
    let sw = (w as f32 * scale).round().max(1.) as usize;
    let sh = (h as f32 * scale).round().max(1.) as usize;
    art.draw(sw, sh, t, gaze, blink, pupil);
    let mut bmi: BITMAPINFO = zeroed();
    bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = sw as i32;
    bmi.bmiHeader.biHeight = -(sh as i32);
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB;
    let dc = GetDC(win);
    if !dc.is_null() {
        SetStretchBltMode(dc, HALFTONE);
        StretchDIBits(
            dc,
            0,
            0,
            w,
            h,
            0,
            0,
            sw as i32,
            sh as i32,
            art.frame.as_ptr().cast(),
            &bmi,
            DIB_RGB_COLORS,
            SRCCOPY,
        );
        ReleaseDC(win, dc);
    }
}

fn benchmark(path: &Path) {
    let mut art = Art::new();
    art.draw(1064, 598, 0., (0., 0.), 0., 0.37);
    let start = Instant::now();
    for i in 0..240 {
        art.draw(
            1064,
            598,
            i as f32 / 30.,
            ((i as f32).sin() * 0.25, 0.04),
            0.,
            0.37,
        );
    }
    let mut ppm = format!("P6\n{} {}\n255\n", 1064, 598).into_bytes();
    for pixel in &art.frame {
        ppm.extend([(pixel >> 16) as u8, (pixel >> 8) as u8, *pixel as u8]);
    }
    let _ = fs::write(path.with_file_name("preview.ppm"), ppm);
    let summary = format!(
        "240 frames at 1064 x 598, rendering only\n{:.2} ms/frame\n",
        start.elapsed().as_secs_f64() * 1000. / 240.
    );
    let _ = fs::write(path, summary);
}
unsafe fn run() -> Result<(), String> {
    let entry = Instant::now();
    let exe = env::current_exe().map_err(|e| e.to_string())?;
    let dir = exe.parent().ok_or("No executable folder")?;
    let cfg_path = dir.join("void_settings.json");
    let args: Vec<String> = env::args().skip(1).collect();
    let has = |name: &str| args.iter().any(|a| a == name);
    if has("--audio-test") {
        return if Audio::probe() {
            Ok(())
        } else {
            Err("Audio test: waveOut open, queue, pause or resume failed".into())
        };
    }
    if has("--benchmark") {
        benchmark(&dir.join("benchmark.txt"));
        return Ok(());
    }
    if has("--enable-autostart") || has("--disable-autostart") {
        return if set_startup(&exe, has("--enable-autostart")) {
            Ok(())
        } else {
            Err("Could not change Windows startup".into())
        };
    }
    let smoke = has("--smoke-test");
    let mutex = CreateMutexW(null(), 0, wide("Local\\VoidEyeRust.Active").as_ptr());
    if mutex.is_null() {
        return Err("Could not create the session mutex".into());
    }
    let exists = GetLastError() == ERROR_ALREADY_EXISTS;
    if exists && !smoke {
        let mut other = null_mut();
        for _ in 0..30 {
            other = FindWindowW(ctl().as_ptr(), null());
            if !other.is_null() {
                break;
            }
            thread::sleep(Duration::from_millis(35));
        }
        let command = if has("--exit") {
            EXIT
        } else if has("--stop-wallpaper") {
            STOP
        } else if has("--wallpaper") {
            WALL
        } else {
            OPEN
        };
        if !other.is_null() {
            PostMessageW(other, CONTROL, command as usize, 0);
        }
        CloseHandle(mutex);
        return Ok(());
    }
    if has("--exit") || has("--stop-wallpaper") {
        CloseHandle(mutex);
        return Ok(());
    }
    SetProcessDPIAware();
    let inst = GetModuleHandleW(null());
    if !register(&cls(), inst) || !register(&ctl(), inst) {
        CloseHandle(mutex);
        return Err("Window class registration failed".into());
    }
    let control = CreateWindowExW(
        WS_EX_TOOLWINDOW,
        ctl().as_ptr(),
        wide("Void Eye control").as_ptr(),
        0,
        0,
        0,
        0,
        0,
        null_mut(),
        null_mut(),
        inst,
        null(),
    );
    if control.is_null() {
        CloseHandle(mutex);
        return Err("Control window could not be created".into());
    }
    TASKBAR.store(
        RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()),
        Ordering::Relaxed,
    );
    let mut tray_ready = smoke;
    let mut cfg = Config::load(&cfg_path);
    let mut mode = if has("--wallpaper") {
        Mode::Wallpaper
    } else {
        Mode::Window
    };
    let mut win = surface(mode, inst, cfg.topmost);
    if win.is_null() && mode == Mode::Window {
        return Err("Render window creation failed".into());
    }
    let mut art = Art::new();
    let mut audio = Audio {
        ambient: None,
        blink: None,
    };
    let started = Instant::now();
    let mut last = started;
    let mut next_check = started;
    let mut next_taskbar_check = started;
    let mut next_audio_retry = started;
    let mut t = 0.0_f32;
    let mut blink_at = -1.0_f32;
    let mut next_blink = 3.6_f32;
    let mut blink_id = 0_u32;
    let mut gaze = (0.0_f32, 0.0_f32);
    let mut suspended = false;
    let mut frames = 0;
    let mut restore: Option<RECT> = None;
    let mut rc: RECT = zeroed();
    let mut cursor: POINT = zeroed();
    let mut msg: MSG = zeroed();
    loop {
        let turn = Instant::now();
        while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let mut command = COMMAND.swap(0, Ordering::Relaxed);
        if command == 1000 {
            command = tray_menu(control, &cfg);
        }
        let next_mode = match command {
            OPEN => Mode::Window,
            WALL => Mode::Wallpaper,
            STOP => Mode::Tray,
            _ => mode,
        };
        if next_mode != mode {
            if !win.is_null() && IsWindow(win) != 0 {
                DestroyWindow(win);
            }
            mode = next_mode;
            win = surface(mode, inst, cfg.topmost);
            next_check = Instant::now();
            next_taskbar_check = next_check;
            suspended = false;
            restore = None;
        }
        match command {
            EXIT => break,
            BLINK => next_blink = t,
            MUTE_BG => cfg.background_sound = !cfg.background_sound,
            MUTE_BLINK => {
                cfg.blink_sound = !cfg.blink_sound;
                if !cfg.blink_sound {
                    audio.stop_blink();
                }
            }
            AUTOHIDE => {
                cfg.taskbar_autohide = !cfg.taskbar_autohide;
                set_taskbar_autohide(cfg.taskbar_autohide);
            }
            AUTOSTART => {
                let _ = set_startup(&exe, !startup_enabled());
            }
            TOP => {
                cfg.topmost = !cfg.topmost;
                if mode == Mode::Window && !win.is_null() {
                    SetWindowPos(
                        win,
                        if cfg.topmost {
                            HWND_TOPMOST
                        } else {
                            HWND_NOTOPMOST
                        },
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                    );
                }
            }
            FULL | ESCAPE if mode == Mode::Window && !win.is_null() => {
                if let Some(old) = restore.take() {
                    SetWindowLongW(win, GWL_STYLE, (WS_OVERLAPPEDWINDOW | WS_VISIBLE) as i32);
                    SetWindowPos(
                        win,
                        null_mut(),
                        old.left,
                        old.top,
                        old.right - old.left,
                        old.bottom - old.top,
                        SWP_FRAMECHANGED | SWP_NOZORDER,
                    );
                } else if command == FULL {
                    let mut old = zeroed();
                    GetWindowRect(win, &mut old);
                    restore = Some(old);
                    let mon = MonitorFromWindow(win, MONITOR_DEFAULTTONEAREST);
                    let mut info: MONITORINFO = zeroed();
                    info.cbSize = size_of::<MONITORINFO>() as u32;
                    if GetMonitorInfoW(mon, &mut info) != 0 {
                        let screen = info.rcMonitor;
                        SetWindowLongW(win, GWL_STYLE, (WS_POPUP | WS_VISIBLE) as i32);
                        SetWindowPos(
                            win,
                            null_mut(),
                            screen.left,
                            screen.top,
                            screen.right - screen.left,
                            screen.bottom - screen.top,
                            SWP_FRAMECHANGED | SWP_NOZORDER,
                        );
                    }
                }
            }
            FPS => {
                let fps = if mode == Mode::Wallpaper {
                    &mut cfg.wallpaper_fps
                } else {
                    &mut cfg.window_fps
                };
                *fps = match *fps {
                    15 => 30,
                    30 => 60,
                    _ => 15,
                };
            }
            115 | 130 | 160 => cfg.wallpaper_fps = command - 100,
            200..=300 => {
                cfg.background_volume = (command - 200) as u8;
                if audio.ambient.as_mut().is_some_and(|wave| !wave.volume(cfg.background_volume)) {
                    audio.ambient = None;
                }
            }
            400..=500 => {
                cfg.blink_volume = (command - 400) as u8;
                if audio.blink.as_mut().is_some_and(|wave| !wave.volume(cfg.blink_volume)) {
                    audio.blink = None;
                }
            }
            _ => {}
        }
        if command != 0 && !smoke {
            cfg.save(&cfg_path);
        }
        if mode == Mode::Wallpaper && turn >= next_check {
            let missing = win.is_null() || IsWindow(win) == 0 || GetParent(win).is_null();
            next_check = turn + Duration::from_millis(if missing { 90 } else { 140 });
            if missing {
                if !win.is_null() && IsWindow(win) != 0 {
                    DestroyWindow(win);
                }
                win = surface(mode, inst, false);
            }
            suspended = !smoke && paused(win, &cfg);
        }
        if !smoke && mode == Mode::Wallpaper && cfg.taskbar_autohide && turn >= next_taskbar_check {
            set_taskbar_autohide(true);
            next_taskbar_check = turn + Duration::from_secs(2);
        }
        let active = mode != Mode::Tray
            && !win.is_null()
            && IsWindow(win) != 0
            && (smoke || IsWindowVisible(win) != 0)
            && IsIconic(win) == 0
            && (mode != Mode::Wallpaper || !suspended);
        if let Some(wave) = &mut audio.ambient {
            let ok = if active && cfg.background_sound && cfg.background_volume > 0 {
                wave.play()
            } else {
                wave.pause()
            };
            if !ok {
                audio.ambient = None;
            }
        }
        let dt = turn.saturating_duration_since(last).as_secs_f32().min(0.10);
        last = turn;
        if active {
            t += dt;
            if GetCursorPos(&mut cursor) != 0 && GetWindowRect(win, &mut rc) != 0 {
                let x = (2.0 * (cursor.x - rc.left) as f32 / (rc.right - rc.left).max(1) as f32
                    - 1.0)
                    .clamp(-1., 1.);
                let y = (2.0 * (cursor.y - rc.top) as f32 / (rc.bottom - rc.top).max(1) as f32
                    - 1.0)
                    .clamp(-1., 1.);
                let follow = 1.0 - (-dt * 5.6).exp();
                gaze.0 += (x * 0.35 - gaze.0) * follow;
                gaze.1 += (y * 0.19 - gaze.1) * follow;
            }
            if t >= next_blink {
                blink_at = t;
                blink_id += 1;
                next_blink = t + 3.45 + ((blink_id.wrapping_mul(71) % 113) as f32 / 113.) * 3.55;
                if cfg.blink_sound && cfg.blink_volume > 0 {
                    audio.play_blink(cfg.blink_volume);
                }
            }
            let phase = ((t - blink_at) / 0.245).clamp(0., 1.);
            let blink = (std::f32::consts::PI * phase).sin().max(0.).powf(0.67);
            let pupil = 0.38 + 0.022 * (t * 0.75).sin();
            draw(win, &mut art, t, gaze, blink, pupil);
            if smoke && frames == 0 {
                let _ = fs::write(
                    dir.join("startup_test.txt"),
                    format!(
                        "First rendered frame: {} ms from entry",
                        entry.elapsed().as_millis()
                    ),
                );
            }
            frames += 1;
        } else {
            audio.stop_blink();
        }
        // Draw before contacting the audio device or the notification area.
        if !tray_ready && (frames > 0 || entry.elapsed().as_millis() >= 250) {
            tray(control, NIM_ADD);
            tray_ready = true;
        }
        if !smoke && active && frames >= 3 && turn >= next_audio_retry {
            audio.ensure_devices(cfg.background_volume, cfg.blink_volume);
            next_audio_retry = turn + Duration::from_secs(2);
        }
        if smoke && (frames >= 4 || started.elapsed() > Duration::from_secs(6)) {
            break;
        }
        let frame_time = if active {
            Duration::from_secs_f64(
                1.0 / if mode == Mode::Wallpaper {
                    cfg.wallpaper_fps as f64
                } else {
                    cfg.window_fps as f64
                },
            )
        } else {
            Duration::from_millis(85)
        };
        if let Some(wait) = frame_time.checked_sub(turn.elapsed()) {
            thread::sleep(wait);
        }
    }
    if !smoke {
        tray(control, NIM_DELETE);
        cfg.save(&cfg_path);
    }
    if !win.is_null() && IsWindow(win) != 0 {
        DestroyWindow(win);
    }
    DestroyWindow(control);
    CloseHandle(mutex);
    if smoke && frames < 4 {
        return Err("Smoke test: the render surface did not draw four frames".into());
    }
    Ok(())
}
fn main() {
    if let Err(message) = unsafe { run() } {
        let fallback = env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("void_error.log")));
        if let Some(path) = fallback {
            let _ = fs::write(path, message);
        }
        std::process::exit(1);
    }
}
