//! Ball glyphs, hit testing and guides share the centre of a terminal cell.
use super::*;
#[cfg(test)]
use shared::pool::Ball;

#[cfg(test)]
mod tests;

type Spot = (u16, u16);

pub(super) fn field(a: Rect) -> Option<Rect> {
    if a.width < 64 || a.height < 20 {
        return None;
    }
    let body = Rect::new(
        a.x,
        a.y + 2,
        a.width,
        a.height - if a.width >= 96 { 4 } else { 5 },
    );
    // Keep the centerline on a single row, including in shallow terminals.
    let max_h = (body.height - 2).min((a.width - 4) / 4);
    let h = (max_h - 1) | 1;
    let w = (a.width - 4).min(h * 13 / 2) & !1;
    Some(center(body, w, h))
}

fn scale(r: Rect, d: V) -> V {
    V(d.0 * f64::from(r.width) / W, d.1 * f64::from(r.height) / H)
}
fn unscale(r: Rect, d: V) -> V {
    V(d.0 * W / f64::from(r.width), d.1 * H / f64::from(r.height))
}
pub(super) fn world(r: Rect, x: u16, y: u16) -> V {
    unscale(r, V(f64::from(x - r.x) + 0.5, f64::from(y - r.y) + 0.5))
}
fn project(r: Rect, pos: V) -> Spot {
    let V(x, y) = scale(r, pos);
    (
        r.x + (x as u16).min(r.width - 1),
        r.y + (y as u16).min(r.height - 1),
    )
}

fn spots(r: Rect, p: &Pool) -> [Option<Spot>; 16] {
    p.balls.map(|b| b.map(|b| project(r, b.pos)))
}

pub(super) fn aim_at(r: Rect, p: &Pool, white: V, x: u16, y: u16) -> Option<V> {
    let positions = spots(r, p);
    let (cx, cy) = positions[0]?;
    for (i, spot) in positions.iter().enumerate() {
        if spot.is_some_and(|(u, v)| v == y && x == u) {
            return (i != 0).then(|| (p.balls[i].unwrap().pos - white).unit());
        }
    }
    let d = unscale(
        r,
        V(f64::from(x) - f64::from(cx), f64::from(y) - f64::from(cy)),
    );
    Some(d.unit())
}

fn mix(a: Color, b: Color, t: f64) -> Color {
    let (Color::Rgb(r, g, b), Color::Rgb(x, y, z)) = (a, b) else {
        return a;
    };
    let blend = |a: u8, b: u8| (f64::from(a) * (1. - t) + f64::from(b) * t).round() as u8;
    Color::Rgb(blend(r, x), blend(g, y), blend(b, z))
}

// Draw using 2 x 4 dots per character. The cue and sight line use the same
// centre and direction even at shallow angles and between character rows.
fn dot(buf: &mut Buffer, r: Rect, start: Spot, offset: V, color: Color) {
    const BITS: [[u32; 2]; 4] = [[1, 8], [2, 16], [4, 32], [64, 128]];
    let u = (i32::from(start.0) - i32::from(r.x)) * 2 + 1 + offset.0.floor() as i32;
    let v = (i32::from(start.1) - i32::from(r.y)) * 4 + 2 + offset.1.floor() as i32;
    if u < 0 || v < 0 || u >= i32::from(r.width) * 2 || v >= i32::from(r.height) * 4 {
        return;
    }
    let cell = &mut buf[(r.x + u as u16 / 2, r.y + v as u16 / 4)];
    let old = cell.symbol().chars().next().unwrap_or(' ') as u32;
    let mask = if (0x2800..=0x28ff).contains(&old) {
        old
    } else {
        0x2800
    };
    cell.set_char(char::from_u32(mask | BITS[v as usize % 4][u as usize % 2]).unwrap())
        .set_fg(color);
}

fn trace(buf: &mut Buffer, r: Rect, start: Spot, delta: V, color: Color, pull: Option<f64>) {
    let V(dx, dy) = scale(r, delta);
    let d = V(2. * dx, 4. * dy);
    let steps = d.0.abs().max(d.1.abs()).ceil() as i32;
    let thickness = if d.0.abs() >= d.1.abs() {
        V(0., 0.5)
    } else {
        V(0.5, 0.)
    };
    for i in 1..=steps {
        let t = f64::from(i) / f64::from(steps);
        if let Some(gap) = pull {
            let q = d * (gap + t);
            dot(buf, r, start, q - thickness, color);
            dot(buf, r, start, q + thickness, color);
        } else if i % 3 == 0 {
            dot(buf, r, start, d * t, color);
        }
    }
}

pub(super) fn ray(p: &Pool, from: V, dir: V, exclude: usize) -> (f64, Option<usize>) {
    let mut length = f64::INFINITY;
    for (pos, v, bound) in [(from.0, dir.0, W), (from.1, dir.1, H)] {
        if v > 0. {
            length = length.min((bound - R - pos) / v);
        }
        if v < 0. {
            length = length.min((R - pos) / v);
        }
    }
    let mut nearest = None;
    for (i, b) in p.balls.iter().enumerate().skip(1) {
        let Some(b) = b else { continue };
        if i == exclude {
            continue;
        }
        let d = b.pos - from;
        let along = d.dot(dir);
        let offset = d.dot(d) - along * along;
        if along > 0. && offset <= 4. * R * R {
            let hit = (along - (4. * R * R - offset).sqrt()).max(0.);
            if hit < length {
                length = hit;
                nearest = Some(i);
            }
        }
    }
    (length.max(0.), nearest)
}

fn guide(
    buf: &mut Buffer,
    r: Rect,
    p: &Pool,
    positions: &[Option<Spot>; 16],
    cue: &Cue,
    seat: usize,
) {
    let Some(white) = p.balls[0] else {
        if let Some(pos) = cue.pointer {
            let (x, y) = project(r, pos);
            let ink = if p.clear(V(pos.0.round(), pos.1.round())) {
                IVORY
            } else {
                Color::LightRed
            };
            buf.set_string(x, y, "○", Style::new().fg(ink));
        }
        return;
    };
    let dir = cue.aim;
    let anchor = positions[0].unwrap();
    let (distance, target) = ray(p, white.pos, dir, 0);
    let color = if target.is_some_and(|n| !p.target(seat, n)) {
        Color::LightRed
    } else {
        IVORY
    };
    let pull = if cue.charging.is_some() {
        f64::from(cue.strength()) / 190.
    } else {
        0.
    };
    trace(buf, r, anchor, dir * -150., BRASS, Some(pull));
    trace(buf, r, anchor, dir * distance, color, None);
    if let Some(n) = target {
        // The outline marks where the centre of the cue ball stops on contact.
        if distance > 2. * R {
            for i in 0..20 {
                let (s, c) = (std::f64::consts::TAU * f64::from(i) / 20.).sin_cos();
                let V(x, y) = scale(r, dir * distance + V(c, s) * R);
                dot(buf, r, anchor, V(x * 2., y * 4.), mix(FELT, color, 0.65));
            }
        }
        let obj = p.balls[n].unwrap().pos;
        let normal = (obj - (white.pos + dir * distance)).unit();
        let (path, _) = ray(p, obj, normal, n);
        trace(
            buf,
            r,
            positions[n].unwrap(),
            normal * path.min(185.),
            BRASS,
            None,
        );
    }
}
pub(crate) const GLYPHS: [&str; 16] = [
    "●", "①", "②", "③", "④", "⑤", "⑥", "⑦", "❽", "⑨", "⑩", "⑪", "⑫", "⑬", "⑭", "⑮",
];

pub(super) fn draw_felt(f: &mut Frame, r: Rect, p: &Pool, control: Option<(&Cue, usize)>) {
    let rail = Rect::new(r.x - 2, r.y - 1, r.width + 4, r.height + 2);
    paint(f, rail, Color::Rgb(101, 60, 40));
    paint(f, r, FELT);
    let buf = f.buffer_mut();
    for y in r.y..r.bottom() {
        buf[(r.x + r.width / 4, y)]
            .set_symbol("┊")
            .set_fg(Color::Rgb(37, 126, 106));
    }
    for i in [1, 2, 3, 5, 6, 7] {
        for y in [rail.y, rail.bottom() - 1] {
            buf[(r.x + r.width * i / 8, y)]
                .set_symbol("◆")
                .set_fg(BRASS);
        }
    }
    for i in 1..4 {
        for x in [rail.x, rail.right() - 1] {
            buf[(x, r.y + r.height * i / 4)]
                .set_symbol("◆")
                .set_fg(BRASS);
        }
    }
    for hole in POCKETS {
        let x = r.x + scale(r, hole).0 as u16;
        let (outer, inside) = if hole.1 == 0. {
            (rail.y, r.y)
        } else {
            (rail.bottom() - 1, r.bottom() - 1)
        };
        for col in x - 2..x + 2 {
            buf[(col, outer)].set_bg(DARK);
            buf[(col, inside)].set_bg(DARK);
        }
    }

    let positions = spots(r, p);
    if let Some((cue, seat)) = control {
        guide(buf, r, p, &positions, cue, seat);
    }
    for (n, spot) in positions.iter().enumerate() {
        let Some(pos) = *spot else { continue };
        let ink = match n {
            0 => IVORY,
            8 => Color::Rgb(6, 9, 16),
            1..=7 => SOLID,
            _ => STRIPE,
        };
        buf[pos].set_symbol(GLYPHS[n]).set_fg(ink).set_bg(FELT);
    }
}
