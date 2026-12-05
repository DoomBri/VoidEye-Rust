use std::f32::consts::PI;

const COLS: usize = 154;
const ROWS: usize = 86;
const GLYPHS: &[u8] = include_bytes!("../assets/glyphs.bin");

#[derive(Clone, Copy)]
struct Sample {
    x: f32,
    y: f32,
    upper: f32,
    lower: f32,
    relief: f32,
    grain: f32,
    haze: f32,
    noise: f32,
    sclera: f32,
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let k = ((x - a) / (b - a)).clamp(0., 1.);
    k * k * (3. - 2. * k)
}
fn noise(mut x: u32) -> f32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846ca68b);
    (x ^ (x >> 16)) as f32 / (u32::MAX as f32)
}
fn curve(x: f32, table: &[f32; 12]) -> f32 {
    const XS: [f32; 12] = [
        20., 60., 100., 145., 185., 230., 285., 345., 405., 465., 520., 560.,
    ];
    let x = x * 211. + 290.;
    let i = XS.partition_point(|a| *a < x).saturating_sub(1).min(10);
    let span = XS[i + 1] - XS[i];
    let t = ((x - XS[i]) / span).clamp(0., 1.);
    let before = i.saturating_sub(1);
    let after = (i + 2).min(11);
    let m0 = (table[i + 1] - table[before]) / (XS[i + 1] - XS[before]);
    let m1 = (table[after] - table[i]) / (XS[after] - XS[i]);
    let v = t * t;
    ((2. * v * t - 3. * v + 1.) * table[i]
        + (v * t - 2. * v + t) * span * m0
        + (-2. * v * t + 3. * v) * table[i + 1]
        + (v * t - v) * span * m1
        - 510.)
        / 211.
}
fn gaussian(x: f32) -> f32 {
    (-x * x).exp()
}

pub struct Art {
    points: Vec<Sample>,
    pub frame: Vec<u32>,
    base: Vec<u32>,
    size: (usize, usize),
    squares: Vec<Square>,
    last_t: Option<f32>,
}
impl Art {
    pub fn new() -> Self {
        let mut points = Vec::with_capacity(COLS * ROWS);
        let upper = [
            442., 412., 397., 389., 382., 383., 392., 405., 430., 468., 520., 573.,
        ];
        let lower = [
            442., 505., 544., 556., 575., 595., 611., 622., 625., 622., 608., 573.,
        ];
        for row in 0..ROWS {
            for col in 0..COLS {
                let x = (col as f32 / (COLS - 1) as f32 - 0.5) * 3.40;
                let y = (row as f32 / (ROWS - 1) as f32 - 0.5) * 1.92;
                let n = noise((col + row * COLS) as u32);
                let u = curve(x, &upper);
                let l = curve(x, &lower);
                let g = (0.76 + 0.37 * n)
                    * (0.88 + 0.10 * (28. * y + 7. * x + 1.4 * (x * 5.).sin()).sin());
                let haze = (-((x + 0.08) / 1.30).powi(6) - ((y - 0.04) / 0.91).powi(8)).exp();
                let brow = 0.38 * gaussian((y - u + 0.228) / 0.10);
                let mound = 0.82 * gaussian((x + 0.16) / 0.77) * gaussian((y - l - 0.258) / 0.155)
                    + 0.26 * gaussian((x - 0.35) / 0.68) * gaussian((y - l - 0.145) / 0.097);
                let sphere = (1. - (x / 1.48).powi(2) - (y / 0.95).powi(2))
                    .max(0.)
                    .sqrt();
                points.push(Sample {
                    x,
                    y,
                    upper: u,
                    lower: l,
                    relief: (brow + mound) * haze * g,
                    grain: g,
                    haze,
                    noise: n,
                    sclera: (0.29 + 0.36 * sphere)
                        * (0.82 + 0.18 * n + 0.062 * (44. * y + 13. * x).sin()),
                });
            }
        }
        Self {
            points,
            frame: Vec::new(),
            base: Vec::new(),
            size: (0, 0),
            squares: (0..1120).map(|id| Square::initial(id, id < 340)).collect(),
            last_t: None,
        }
    }

    fn vignette(&mut self, w: usize, h: usize) {
        self.size = (w, h);
        self.base = vec![0; w * h];
        self.frame.resize(w * h, 0);
        for y in 0..h {
            let fy = y as f32 / h as f32 * 2. - 1.;
            for x in 0..w {
                let fx = x as f32 / w as f32 * 2. - 1.;
                let wing = gaussian((fx.abs() - 0.70 - 0.08 * fy) * 5.) * gaussian(fy * 1.47);
                let rip =
                    0.74 + 0.15 * (26. * fx - 17. * fy).sin() + 0.11 * (12. * fx + 22. * fy).sin();
                let b = wing * rip;
                self.base[y * w + x] = rgb((b * 13.) as u32, (b * 6.) as u32, (b * 28.) as u32);
            }
        }
    }

    pub fn draw(
        &mut self,
        w: usize,
        h: usize,
        t: f32,
        gaze: (f32, f32),
        blink: f32,
        dilation: f32,
    ) {
        if self.size != (w, h) {
            self.vignette(w, h);
        }
        self.frame.copy_from_slice(&self.base);
        let dt = self
            .last_t
            .map_or(0.0, |before| (t - before).clamp(0.0, 0.10));
        self.last_t = Some(t);
        draw_squares(&mut self.frame, w, h, &mut self.squares, dt, t);
        let scale = (h as f32 * 0.375).min(w as f32 * 0.373);
        let tw = (scale * 3.4 / (COLS - 1) as f32).round().max(2.) as usize;
        let th = (scale * 1.92 / (ROWS - 1) as f32).round().max(2.) as usize;
        for p in &self.points {
            let x = p.x;
            let y = p.y;
            let du = y - (p.upper + (p.lower - p.upper) * 0.52 * blink);
            let dl = y - (p.lower - (p.lower - p.upper) * 0.48 * blink);
            let visible = x.abs() < 1.28 && du > 0. && dl < 0.;
            let mut pale;
            let mut level;
            if visible {
                let dx = x - gaze.0 - 0.015;
                let dy = y - gaze.1;
                let rr = dx * dx + dy * dy;
                let edge = smooth(-0.005, 0.040, du.min(-dl));
                if rr < dilation * dilation {
                    level = edge
                        * (0.84 * gaussian((dx + 0.125) / 0.058) * gaussian((dy + 0.164) / 0.047)
                            + 0.36
                                * gaussian((dx - 0.015) / 0.044)
                                * gaussian((dy - 0.077) / 0.029)
                            + 0.51
                                * gaussian((dx - 0.148) / 0.041)
                                * gaussian((dy - 0.139) / 0.039));
                    pale = 0.93;
                } else if rr < 0.858 * 0.858 {
                    let rad = rr.sqrt() / 0.858;
                    let a = dy.atan2(dx);
                    let spoke = 0.76
                        + 0.10 * (191. * a + rad * 14.).sin()
                        + 0.09 * (81. * a - rad * 8. + (a * 11.).sin()).sin();
                    level = (0.53 * spoke
                        + 0.071 * (46. * rad + 5.5 * (7. * a).cos()).sin()
                        + 0.09 * p.noise)
                        * smooth(1., 0.94, rad)
                        * edge
                        + 0.08 * edge;
                    pale = 0.76 + 0.22 * p.noise;
                } else {
                    level = p.sclera * (0.57 + 0.43 * smooth(0., 0.38, du)) * edge;
                    pale = 0.78 + 0.18 * p.noise;
                }
            } else {
                let mut rim = 0.65 * gaussian((du + 0.098) / 0.080);
                if ((x + 0.08) * 37. + du * 18. + 0.55 * (x * 12.).sin()).sin()
                    > 0.29 + 0.6 * (du + 0.095).abs()
                {
                    rim *= 0.10;
                }
                let wet = 0.34
                    * gaussian((dl - 0.053) / 0.046)
                    * (0.55 + 0.45 * (33. * x + 12. * dl).sin().powi(2));
                let shut = blink
                    * (0.57 * gaussian((du + 0.060) / 0.057)
                        + 0.58 * gaussian((dl - 0.114) / 0.071));
                level = (p.relief + (rim + wet + shut) * p.grain * p.haze)
                    * (1. - 0.82 * gaussian((du + 0.008) / 0.028))
                    * (1. - 0.58 * gaussian((dl - 0.005) / 0.023))
                    * (0.76 + 0.24 * gaussian((x + 0.64) / 0.70));
                pale = 0.30 + 0.27 * p.noise + 0.20 * gaussian((x + 0.64) / 0.70);
            }
            // Two running reflections trace the moving lower lid. The inner
            // reflection touches the white, while the second line sits in the fold.
            if x.abs() < 1.27 && (-0.021..0.109).contains(&dl) {
                let sweep = t * 1.72;
                let wave = (0.5 + 0.5 * (12.0 * x - sweep + 2.2 * x * x).cos()).powi(3);
                let echo = (0.5 + 0.5 * (17.0 * x + sweep * 1.3 + 117.0 * dl).sin()).powi(4);
                let ends = smooth(1.27, 0.94, x.abs());
                let inside_cap = if visible { 0.29 } else { 1.0 };
                let inner = gaussian((dl - 0.012) / 0.022) * (0.09 + 0.76 * wave);
                let fold = gaussian((dl - 0.069) / 0.025) * (0.04 + 0.47 * echo);
                let glint = ends * inside_cap * (inner + fold) * (1.0 - 0.43 * blink);
                level = (level + glint).min(1.0);
                pale = (pale * (1.0 - 0.38 * glint) + 0.20 * glint).min(1.0);
            }
            // The upper highlight follows the lid profile and runs between its lashes.
            if x.abs() < 1.28 && (-0.122..0.018).contains(&du) {
                let travel = t * 2.14;
                let motion = (0.5 + 0.5 * (11.5 * x + travel + 2.3 * x * x).sin()).powi(3);
                let pattern = (0.5 + 0.5 * (36.0 * x + 16.0 * du).cos()).powi(2);
                let ridge = gaussian((du + 0.033) / 0.024) * (0.09 + 0.56 * motion);
                let outer = gaussian((du + 0.090) / 0.026) * (0.028 + 0.32 * motion * pattern);
                let shade = smooth(1.28, 0.95, x.abs()) * if visible { 0.24 } else { 1.0 };
                let highlight = (ridge + outer) * shade * (1.0 - 0.31 * blink);
                level = (level + highlight).min(1.0);
                pale = (pale * (1.0 - 0.27 * highlight) + 0.30 * highlight).min(1.0);
            }
            if level < 0.022 {
                continue;
            }
            let index = if level > 0.42 {
                11 + usize::from(p.noise > 0.63)
            } else if level > 0.25 {
                8 + usize::from(p.noise > 0.60)
            } else {
                1 + (level * 14.) as usize
            };
            let gain = ((level.sqrt() * 1.38).min(1.) * 255.) as u32;
            let px = (w as f32 * 0.5 + x * scale) as i32 - tw as i32 / 2;
            let py = (h as f32 * 0.5 + y * scale) as i32 - th as i32 / 2;
            let rgba = rgb(
                (138. + 104. * pale) as u32,
                (76. + 157. * pale) as u32,
                (240. + 15. * pale) as u32,
            );
            stamp(&mut self.frame, w, h, index, (px, py), tw, th, rgba, gain);
        }
    }
}
fn rgb(r: u32, g: u32, b: u32) -> u32 {
    (r << 16) | (g << 8) | b
}
struct Square {
    x: f32,
    y: f32,
    phase: f32,
    spread: f32,
    pace: f32,
    bright: bool,
    size: u32,
    eye_born: bool,
    seed: u32,
    age: f32,
}

impl Square {
    fn initial(id: u32, eye_born: bool) -> Self {
        let seed = id * 19 + 1537;
        let theta = noise(seed + 2) * 2.0 * PI;
        let mut square = Self {
            x: noise(seed + 4),
            y: noise(seed + 5),
            phase: theta,
            spread: 0.016 + 0.042 * noise(seed + 6),
            pace: 0.76 + 0.50 * noise(seed + 7),
            bright: noise(seed + 8) > 0.73,
            size: if noise(seed + 9) > 0.94 {
                3
            } else if noise(seed + 10) > 0.55 {
                2
            } else {
                1
            },
            eye_born,
            seed,
            age: 2.0 * noise(seed + 11),
        };
        if eye_born && noise(seed + 13) > 0.56 {
            square.emit();
            square.age = noise(seed + 14) * 1.8;
        }
        square
    }
    fn emit(&mut self) {
        self.seed = self.seed.wrapping_add(9217);
        self.phase = noise(self.seed + 2) * 2.0 * PI;
        if self.eye_born {
            self.x = 0.50 + self.phase.cos() * (0.233 + 0.037 * noise(self.seed + 3));
            self.y = 0.52 + self.phase.sin() * (0.233 + 0.022 * noise(self.seed + 4));
        } else {
            self.x = 0.013 + 0.974 * noise(self.seed + 4);
            self.y = -0.012;
        }
        self.age = 0.;
    }
}

fn fall_speed(distance: f32, pace: f32) -> f32 {
    (0.022 + 0.31 * smooth(0.32, 1.26, distance)) * pace
}

/// The eye sheds specks into a gravity field whose downward pull grows away
/// from the center. Outside particles enter at the top to fill the whole screen.
fn draw_squares(frame: &mut [u32], w: usize, h: usize, squares: &mut [Square], dt: f32, time: f32) {
    for p in squares {
        let dx = (p.x - 0.50) / 0.48;
        let dy = (p.y - 0.52) / 0.50;
        let distance = (dx * dx + dy * dy).sqrt();
        let speed = fall_speed(distance, p.pace);
        let outward = if p.eye_born {
            p.phase.cos() * p.spread
        } else {
            0.0
        };
        p.x += (outward + 0.008 * (p.phase + time * 0.92).sin()) * dt;
        p.y += speed * dt;
        p.age += dt;
        if p.y > 1.02 || p.x < -0.025 || p.x > 1.025 {
            p.emit();
            continue;
        }

        // Keep the pupil clear; fine fragments can graze the outer socket.
        let mask = smooth(
            0.77,
            1.08,
            (((p.x - 0.50) / 0.236).powi(2) + ((p.y - 0.51) / 0.255).powi(2)).sqrt(),
        );
        let flicker = 0.70 + 0.30 * (time * (1.6 + p.pace) + p.phase).sin().abs();
        let fade = smooth(0.0, 0.36, p.age) * mask * flicker;
        if fade < 0.045 {
            continue;
        }
        let ink = if p.bright {
            [228., 215., 254.]
        } else {
            [144., 98., 222.]
        };
        let opacity = fade * if p.eye_born { 0.80 } else { 0.58 };
        let x = (p.x * w as f32) as i32;
        let y = (p.y * h as f32) as i32;
        // Faster flakes leave a tapering, broken trail; the smallest specks
        // stay single pixels so the surrounding field retains depth.
        if speed > 0.13 && p.size > 1 {
            let length = (speed * h as f32 * 0.062).clamp(2., 14.) as i32;
            let drift = if p.eye_born { p.phase.cos() * 0.38 } else { 0. };
            for n in 1..=length {
                if n % 3 == 2 {
                    continue;
                }
                let scale = (1.0 - n as f32 / (length + 1) as f32).powi(2);
                particle_pixel(
                    frame,
                    w,
                    h,
                    x - (n as f32 * drift) as i32,
                    y - n,
                    ink,
                    opacity * scale * 0.45,
                );
            }
        }
        for sy in 0..p.size as i32 {
            let py = y + sy;
            if py < 0 || py >= h as i32 {
                continue;
            }
            for sx in 0..p.size as i32 {
                let px = x + sx;
                if px < 0 || px >= w as i32 {
                    continue;
                }
                particle_pixel(frame, w, h, px, py, ink, opacity);
            }
        }
    }
}

fn particle_pixel(
    frame: &mut [u32],
    w: usize,
    h: usize,
    x: i32,
    y: i32,
    ink: [f32; 3],
    opacity: f32,
) {
    if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
        return;
    }
    let color = &mut frame[y as usize * w + x as usize];
    let r = (((*color >> 16) & 255) as f32).max(ink[0] * opacity);
    let g = (((*color >> 8) & 255) as f32).max(ink[1] * opacity);
    let b = ((*color & 255) as f32).max(ink[2] * opacity);
    *color = rgb(r as u32, g as u32, b as u32);
}

#[cfg(test)]
mod particle_tests {
    use super::*;
    #[test]
    fn squares_fall_faster_at_the_edge() {
        assert!(fall_speed(1.15, 1.0) > 4.0 * fall_speed(0.45, 1.0));
    }
}

fn stamp(
    p: &mut [u32],
    w: usize,
    h: usize,
    i: usize,
    pos: (i32, i32),
    tw: usize,
    th: usize,
    color: u32,
    gain: u32,
) {
    if pos.0 < 0 || pos.1 < 0 || pos.0 as usize + tw >= w || pos.1 as usize + th >= h {
        return;
    }
    let tile = &GLYPHS[i * 135..i * 135 + 135];
    for j in 0..th {
        let source = (j * 15 / th) * 9;
        let start = (pos.1 as usize + j) * w + pos.0 as usize;
        for k in 0..tw {
            let a = tile[source + k * 9 / tw] as u32 * gain / 255;
            if a != 0 {
                let current = p[start + k];
                let rb =
                    (((color & 0xff00ff) * a + (current & 0xff00ff) * (255 - a)) >> 8) & 0xff00ff;
                let g = (((color & 0xff00) * a + (current & 0xff00) * (255 - a)) >> 8) & 0xff00;
                p[start + k] = rb | g;
            }
        }
    }
}
