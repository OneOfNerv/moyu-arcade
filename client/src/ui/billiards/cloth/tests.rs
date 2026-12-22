use super::*;
use ratatui::{Terminal, backend::TestBackend};

const SIZES: [(u16, u16); 4] = [(64, 20), (80, 24), (120, 21), (120, 40)];

#[test]
fn round_glyphs_stay_visible_through_the_break() {
    for (w, h) in SIZES {
        let mut p = Pool::default();
        let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
        let r = field(Rect::new(0, 0, w, h)).unwrap();
        let mut report = Report::default();
        for frame in 0..60 {
            term.draw(|f| draw_felt(f, r, &p, None)).unwrap();
            let buf = term.backend().buffer();
            for (n, spot) in spots(r, &p).iter().enumerate() {
                let Some((x, y)) = *spot else { continue };
                let cell = &buf[(x, y)];
                assert_eq!(cell.symbol(), GLYPHS[n], "{w}×{h}, frame {frame}, ball {n}");
                assert_eq!(unicode_width::UnicodeWidthStr::width(cell.symbol()), 1);
                assert_eq!(cell.bg, FELT);
                assert_ne!(cell.fg, cell.bg);
            }
            if frame == 0 {
                p.strike(V(1., 0.), 100);
            }
            if !p.moving() {
                break;
            }
            p.advance(HZ / 20, &mut report);
        }
        assert_eq!(p.first_hit, Some(1));
        assert!(!p.moving());
    }
}

#[test]
fn pointer_and_guide_share_the_displayed_centre() {
    let p = Pool::default();
    let white = p.balls[0].unwrap().pos;
    for (w, h) in SIZES {
        let r = field(Rect::new(12, 3, w, h)).unwrap();
        let positions = spots(r, &p);
        let (x, y) = positions[0].unwrap();
        for row in [y - 3, y - 1, y, y + 1, y + 3] {
            let dir = aim_at(r, &p, white, x + 11, row).unwrap();
            let screen = scale(r, dir).unit();
            let delta = V(11., f64::from(row) - f64::from(y));
            assert!((screen - delta.unit()).length() < 1e-9);
        }
        for (n, spot) in positions.iter().enumerate().skip(1) {
            let (cx, cy) = spot.unwrap();
            let d = aim_at(r, &p, white, cx, cy).unwrap();
            assert_eq!(d, (p.balls[n].unwrap().pos - white).unit());
        }
    }
}

#[test]
fn preview_matches_first_contact_on_cut_shots_and_near_misses() {
    let from = V(250., 250.);
    for d in [V(1., 0.), V(4., 1.).unit(), V(4., -1.).unit()] {
        for offset in [0., 2. * R - 1., 2. * R + 1.] {
            let mut p = Pool::default();
            p.balls[1..].fill(None);
            let obj = from + d * 350. + V(-d.1, d.0) * offset;
            p.balls[7] = Some(Ball::at(obj));
            let (distance, target) = ray(&p, from, d, 0);
            assert_eq!(target, (offset < 2. * R).then_some(7));
            p.strike(d, 70);
            let mut report = Report::default();
            for _ in 0..115 {
                p.advance(1, &mut report);
                if p.first_hit.is_some() {
                    break;
                }
            }
            assert_eq!(p.first_hit, target);
            let white = p.balls[0].unwrap();
            assert!(white.roll > 0.);
            if target.is_some() {
                let hit = p.balls[7].unwrap();
                assert_eq!((white.impact, hit.impact), (32, 32));
                let normal = (obj - (from + d * distance)).unit();
                assert!((hit.vel.unit() - normal).length() < 0.001);
                p.advance(6, &mut report);
                let later = p.balls[7].unwrap();
                assert!(later.roll > hit.roll && later.impact < hit.impact);
                assert!(later.vel.length() < hit.vel.length());
            }
        }
    }
}
