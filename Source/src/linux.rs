use crate::{
    art::Art,
    config::Config,
    coverage::{fully_covered, Rect},
};
use std::{
    env,
    error::Error,
    io::{self, Write},
    path::PathBuf,
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};
use x11rb::{
    connection::Connection,
    protocol::{
        dpms, screensaver,
        xproto::{self, AtomEnum, ConnectionExt as _, ImageFormat, Window},
        Event,
    },
    rust_connection::RustConnection,
    wrapper::ConnectionExt as _,
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

x11rb::atom_manager! {
    Atoms: AtomsCookie {
        WM_PROTOCOLS,
        WM_DELETE_WINDOW,
        _NET_WM_NAME,
        UTF8_STRING,
        _NET_WM_WINDOW_TYPE,
        _NET_WM_WINDOW_TYPE_DESKTOP,
        _NET_WM_WINDOW_TYPE_DOCK,
        _NET_WM_STATE,
        _NET_WM_STATE_BELOW,
        _NET_WM_STATE_SKIP_PAGER,
        _NET_WM_STATE_SKIP_TASKBAR,
        _NET_FRAME_EXTENTS,
        _NET_WM_DESKTOP,
        _NET_CURRENT_DESKTOP,
        _NET_WORKAREA,
        _NET_CLIENT_LIST_STACKING,
        _NET_SHOWING_DESKTOP,
        _VOID_EYE_WALLPAPER,
    }
}

struct Sound {
    player: Option<Child>,
    retry: Instant,
    pcm: &'static [u8],
    volume: u8,
}

impl Sound {
    fn new(pcm: &'static [u8], volume: u8) -> Self {
        Self {
            player: None,
            retry: Instant::now(),
            pcm,
            volume,
        }
    }

    fn play(&mut self) {
        if self.volume == 0 || Instant::now() < self.retry {
            return;
        }
        if let Some(child) = &mut self.player {
            if !matches!(child.try_wait(), Ok(Some(_))) {
                return;
            }
        }
        match Command::new("pacat")
            .args([
                "--playback",
                "--raw",
                "--format=s16le",
                "--channels=2",
                "--rate=44100",
                "--latency-msec=50",
                "--client-name=Void Eye",
            ])
            .arg(format!("--volume={}", u32::from(self.volume) * 65536 / 100))
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(mut child) => {
                if let Some(mut input) = child.stdin.take() {
                    let pcm = self.pcm;
                    thread::spawn(move || {
                        let _ = input.write_all(pcm);
                    });
                }
                self.player = Some(child);
                self.retry = Instant::now() + Duration::from_secs(1);
            }
            Err(_) => self.retry = Instant::now() + Duration::from_secs(3),
        }
    }

    fn stop(&mut self) {
        if let Some(mut child) = self.player.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Drop for Sound {
    fn drop(&mut self) {
        self.stop();
    }
}

fn property(conn: &RustConnection, win: Window, key: u32) -> Vec<u32> {
    conn.get_property(false, win, key, AtomEnum::ANY, 0, 4096)
        .ok()
        .and_then(|cookie| cookie.reply().ok())
        .and_then(|reply| reply.value32().map(|items| items.collect()))
        .unwrap_or_default()
}

fn desktop_covered(
    conn: &RustConnection,
    atoms: &Atoms,
    root: Window,
    win: Window,
    screen: Rect,
) -> bool {
    if property(conn, root, atoms._NET_SHOWING_DESKTOP).first() == Some(&1) {
        return false;
    }
    let desktop = property(conn, root, atoms._NET_CURRENT_DESKTOP)
        .first()
        .copied()
        .unwrap_or(0);
    let area = property(conn, root, atoms._NET_WORKAREA)
        .chunks_exact(4)
        .nth(desktop as usize)
        .filter(|r| r[2] > 0 && r[3] > 0)
        .map(|r| {
            Rect::new(
                r[0] as i32,
                r[1] as i32,
                r[0].saturating_add(r[2]) as i32,
                r[1].saturating_add(r[3]) as i32,
            )
        })
        .unwrap_or(screen);
    let mut covers = Vec::new();
    let mut stacking = property(conn, root, atoms._NET_CLIENT_LIST_STACKING);
    if stacking.is_empty() {
        stacking = conn
            .query_tree(root)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .map(|reply| reply.children)
            .unwrap_or_default();
    }
    for other in stacking.into_iter().rev() {
        if other == win {
            break;
        }
        let kinds = property(conn, other, atoms._NET_WM_WINDOW_TYPE);
        if kinds.contains(&atoms._NET_WM_WINDOW_TYPE_DESKTOP)
            || kinds.contains(&atoms._NET_WM_WINDOW_TYPE_DOCK)
        {
            continue;
        }
        if !conn
            .get_window_attributes(other)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .is_some_and(|attributes| attributes.map_state == xproto::MapState::VIEWABLE)
        {
            continue;
        }
        let Some(geo) = conn
            .get_geometry(other)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
        else {
            continue;
        };
        let Some(position) = conn
            .translate_coordinates(other, root, 0, 0)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
        else {
            continue;
        };
        let (x, y) = (i32::from(position.dst_x), i32::from(position.dst_y));
        let extents = property(conn, other, atoms._NET_FRAME_EXTENTS);
        let bounds = if let [left, right, top, bottom] = extents.as_slice() {
            Rect::new(
                x.saturating_sub(*left as i32),
                y.saturating_sub(*top as i32),
                (x + i32::from(geo.width)).saturating_add(*right as i32),
                (y + i32::from(geo.height)).saturating_add(*bottom as i32),
            )
        } else {
            Rect::new(x, y, x + i32::from(geo.width), y + i32::from(geo.height))
        };
        if bounds.covers(area) {
            return true;
        }
        if bounds.intersects(area) {
            covers.push(bounds);
        }
    }
    fully_covered(area, &covers)
}

fn locked(conn: &RustConnection, root: Window) -> bool {
    use x11rb::protocol::{dpms::ConnectionExt as _, screensaver::ConnectionExt as _};
    conn.screensaver_query_info(root)
        .ok()
        .and_then(|r| r.reply().ok())
        .is_some_and(|r| r.state == u8::from(screensaver::State::ON))
        || conn
            .dpms_info()
            .ok()
            .and_then(|r| r.reply().ok())
            .is_some_and(|r| r.state && r.power_level != dpms::DPMSMode::ON)
}

fn configure_panel(desktop: String) {
    let desktop = desktop.to_ascii_lowercase();
    if desktop.contains("kde") {
        let _ = Command::new("gdbus")
            .args([
                "call", "--session", "--dest", "org.kde.plasmashell", "--object-path",
                "/PlasmaShell", "--method", "org.kde.PlasmaShell.evaluateScript",
                "panels().forEach(function (p) { if (p.location === 'bottom') p.hiding = 'autohide'; });",
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        return;
    }
    if !desktop.contains("xfce") {
        return;
    }
    let Ok(settings) = Command::new("xfconf-query")
        .args(["-c", "xfce4-panel", "-l"])
        .output()
    else {
        return;
    };
    if !settings.status.success() {
        return;
    }
    let settings = String::from_utf8_lossy(&settings.stdout);
    for path in settings
        .lines()
        .filter(|line| line.starts_with("/panels/panel-"))
    {
        let Some(name) = path.strip_suffix("/position") else {
            continue;
        };
        let Ok(position) = Command::new("xfconf-query")
            .args(["-c", "xfce4-panel", "-p", path])
            .output()
        else {
            continue;
        };
        let position = String::from_utf8_lossy(&position.stdout);
        if !matches!(
            position.split(';').next(),
            Some("p=2" | "p=4" | "p=8" | "p=10")
        ) {
            continue;
        }
        let setting = format!("{name}/autohide-behavior");
        let _ = Command::new("xfconf-query")
            .args([
                "-c",
                "xfce4-panel",
                "-p",
                &setting,
                "-n",
                "-t",
                "uint",
                "-s",
                "2",
            ])
            .status();
    }
}

fn config_path() -> PathBuf {
    let parent = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    parent.join("void-eye/void_settings.json")
}

pub fn run() -> Result<()> {
    let wallpaper = env::args().any(|arg| arg == "--wallpaper");
    let smoke = env::args().any(|arg| arg == "--smoke-test");
    if wallpaper && env::var("XDG_SESSION_TYPE").is_ok_and(|session| session == "wayland") {
        return Err("Live wallpaper needs an X11 session. Use --window under XWayland.".into());
    }
    let (conn, screen_index) = x11rb::connect(None)?;
    let screen = &conn.setup().roots[screen_index];
    let root = screen.root;
    let atoms = Atoms::new(&conn)?.reply()?;
    if wallpaper
        && conn
            .get_selection_owner(atoms._VOID_EYE_WALLPAPER)?
            .reply()?
            .owner
            != 0
    {
        return Ok(());
    }
    if !conn
        .setup()
        .pixmap_formats
        .iter()
        .any(|f| f.depth == screen.root_depth && f.bits_per_pixel == 32)
    {
        return Err("Void Eye requires a 32-bit X11 pixel format".into());
    }

    let width = if wallpaper {
        screen.width_in_pixels
    } else {
        1064
    };
    let height = if wallpaper {
        screen.height_in_pixels
    } else {
        598
    };
    let win = conn.generate_id()?;
    conn.create_window(
        screen.root_depth,
        win,
        root,
        0,
        0,
        width,
        height,
        0,
        xproto::WindowClass::INPUT_OUTPUT,
        screen.root_visual,
        &xproto::CreateWindowAux::new()
            .background_pixel(screen.black_pixel)
            .event_mask(xproto::EventMask::KEY_PRESS | xproto::EventMask::STRUCTURE_NOTIFY),
    )?
    .check()?;
    conn.change_property8(
        xproto::PropMode::REPLACE,
        win,
        atoms._NET_WM_NAME,
        atoms.UTF8_STRING,
        b"Void Eye Rust",
    )?;
    conn.change_property8(
        xproto::PropMode::REPLACE,
        win,
        AtomEnum::WM_NAME,
        AtomEnum::STRING,
        b"Void Eye Rust",
    )?;
    conn.change_property32(
        xproto::PropMode::REPLACE,
        win,
        atoms.WM_PROTOCOLS,
        AtomEnum::ATOM,
        &[atoms.WM_DELETE_WINDOW],
    )?;
    if wallpaper {
        conn.set_selection_owner(win, atoms._VOID_EYE_WALLPAPER, x11rb::CURRENT_TIME)?
            .check()?;
        if conn
            .get_selection_owner(atoms._VOID_EYE_WALLPAPER)?
            .reply()?
            .owner
            != win
        {
            return Ok(());
        }
        conn.change_property32(
            xproto::PropMode::REPLACE,
            win,
            atoms._NET_WM_WINDOW_TYPE,
            AtomEnum::ATOM,
            &[atoms._NET_WM_WINDOW_TYPE_DESKTOP],
        )?;
        conn.change_property32(
            xproto::PropMode::REPLACE,
            win,
            atoms._NET_WM_STATE,
            AtomEnum::ATOM,
            &[
                atoms._NET_WM_STATE_BELOW,
                atoms._NET_WM_STATE_SKIP_TASKBAR,
                atoms._NET_WM_STATE_SKIP_PAGER,
            ],
        )?;
        conn.change_property32(
            xproto::PropMode::REPLACE,
            win,
            atoms._NET_WM_DESKTOP,
            AtomEnum::CARDINAL,
            &[u32::MAX],
        )?;
    }
    let gc = conn.generate_id()?;
    conn.create_gc(gc, win, &xproto::CreateGCAux::new())?
        .check()?;
    conn.map_window(win)?.check()?;
    let mut x_size = (width, height);
    let path = config_path();
    let cfg = Config::load(&path);
    if !smoke && !path.exists() {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
            cfg.save(&path);
        }
    }
    if wallpaper && cfg.taskbar_autohide && !smoke {
        if let Ok(desktop) = env::var("XDG_CURRENT_DESKTOP") {
            thread::spawn(move || configure_panel(desktop));
        }
    }
    let fps = if wallpaper {
        cfg.wallpaper_fps
    } else {
        cfg.window_fps
    };
    let mut pixels = Vec::new();
    let mut art = Art::new();
    let mut ambient = Sound::new(
        include_bytes!("../assets/background.pcm"),
        cfg.background_volume,
    );
    let mut blink_sound = Sound::new(include_bytes!("../assets/blink.pcm"), cfg.blink_volume);
    let mut showing = true;
    let mut blocked = false;
    let mut next_check = Instant::now();
    let mut frames = 0;
    let mut last = Instant::now();
    let mut time = 0.;
    let mut blink_at = -1.;
    let mut next_blink = 3.6;
    let mut blink_count = 0u32;
    let mut gaze = (0., 0.);
    let keys = conn
        .get_keyboard_mapping(
            conn.setup().min_keycode,
            conn.setup().max_keycode - conn.setup().min_keycode + 1,
        )?
        .reply()?;
    let min_keycode = conn.setup().min_keycode;
    let mut next_frame = Instant::now();
    'main: loop {
        while let Some(event) = conn.poll_for_event()? {
            match event {
                Event::ClientMessage(e)
                    if e.window == win
                        && e.type_ == atoms.WM_PROTOCOLS
                        && e.data.as_data32()[0] == atoms.WM_DELETE_WINDOW =>
                {
                    break 'main
                }
                Event::SelectionClear(e)
                    if wallpaper && e.selection == atoms._VOID_EYE_WALLPAPER =>
                {
                    break 'main
                }
                Event::DestroyNotify(e) if e.window == win => break 'main,
                Event::ConfigureNotify(e) if e.window == win => x_size = (e.width, e.height),
                Event::MapNotify(e) if e.window == win => showing = true,
                Event::UnmapNotify(e) if e.window == win => showing = false,
                Event::KeyPress(e) if !wallpaper => {
                    let index = usize::from(e.detail.saturating_sub(min_keycode))
                        * usize::from(keys.keysyms_per_keycode);
                    match keys.keysyms.get(index) {
                        Some(0xff1b) => break 'main,
                        Some(0x20) => next_blink = time,
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        let now = Instant::now();
        if !smoke && now >= next_check {
            blocked = (cfg.pause_on_lock && locked(&conn, root))
                || (wallpaper
                    && cfg.pause_on_fullscreen
                    && desktop_covered(
                        &conn,
                        &atoms,
                        root,
                        win,
                        Rect::new(0, 0, i32::from(width), i32::from(height)),
                    ));
            next_check = now + Duration::from_millis(150);
        }
        let dt = now.saturating_duration_since(last).as_secs_f32().min(0.1);
        last = now;
        if !showing || blocked {
            ambient.stop();
            blink_sound.stop();
            thread::sleep(Duration::from_millis(65));
            next_frame = Instant::now();
            continue;
        }
        time += dt;
        if !smoke && cfg.background_sound {
            ambient.play();
        }
        if time >= next_blink {
            blink_at = time;
            blink_count = blink_count.wrapping_add(1);
            next_blink = time + 3.45 + (blink_count.wrapping_mul(71) % 113) as f32 / 113. * 3.55;
            if !smoke && cfg.blink_sound {
                blink_sound.stop();
                blink_sound.play();
            }
        }
        let cursor = conn.query_pointer(win)?.reply()?;
        let (w, h) = (usize::from(x_size.0), usize::from(x_size.1));
        let follow = 1. - (-dt * 5.6).exp();
        let x = (2. * f32::from(cursor.win_x) / w as f32 - 1.).clamp(-1., 1.);
        let y = (2. * f32::from(cursor.win_y) / h as f32 - 1.).clamp(-1., 1.);
        gaze.0 += (x * 0.35 - gaze.0) * follow;
        gaze.1 += (y * 0.19 - gaze.1) * follow;
        let blink = (std::f32::consts::PI * ((time - blink_at) / 0.245).clamp(0., 1.))
            .sin()
            .max(0.)
            .powf(0.67);
        let scale = (1064. / w as f32).min(640. / h as f32).min(1.);
        let sw = (w as f32 * scale).round().max(1.) as usize;
        let sh = (h as f32 * scale).round().max(1.) as usize;
        art.draw(
            sw,
            sh,
            time,
            gaze,
            blink,
            0.38 + 0.022 * (time * 0.75).sin(),
        );

        let rows = ((usize::from(conn.setup().maximum_request_length) * 4 - 24) / (w * 4)).max(1);
        pixels.resize(w * rows.min(h) * 4, 0);
        let big_endian = conn.setup().image_byte_order == xproto::ImageOrder::MSB_FIRST;
        for start in (0..h).step_by(rows) {
            let count = rows.min(h - start);
            let data = &mut pixels[..w * count * 4];
            for (row, destination) in data.chunks_exact_mut(w * 4).enumerate() {
                let source = &art.frame[(row + start) * sh / h * sw..][..sw];
                for (column, pixel) in destination.chunks_exact_mut(4).enumerate() {
                    let color = source[column * sw / w];
                    pixel.copy_from_slice(&if big_endian {
                        color.to_be_bytes()
                    } else {
                        color.to_le_bytes()
                    });
                }
            }
            conn.put_image(
                ImageFormat::Z_PIXMAP,
                win,
                gc,
                x_size.0,
                count as u16,
                0,
                start as i16,
                0,
                screen.root_depth,
                data,
            )?;
        }
        conn.flush()?;
        frames += 1;
        if smoke && frames == 4 {
            break;
        }
        next_frame += Duration::from_secs_f64(1. / f64::from(fps));
        if let Some(wait) = next_frame.checked_duration_since(Instant::now()) {
            thread::sleep(wait);
        } else {
            next_frame = Instant::now();
        }
    }
    if smoke && frames < 4 {
        return Err(io::Error::other("Linux smoke test ended before rendering four frames").into());
    }
    Ok(())
}
