use super::*;
#[cfg(test)]
mod tests;
use shared::pool::{Ball, HZ, POCKETS, Pool, R, Report, V};

#[derive(Default)]
pub(super) struct Round {
    pub state: Pool,
    report: Report,
    on_black: bool,
    last: Option<Instant>,
}

impl Room {
    pub(super) fn start_pool(&mut self) {
        let first = if self.phase == Phase::Finished {
            1 - self.pool.as_ref().unwrap().state.breaker
        } else {
            0
        };
        self.reset();
        self.phase = Phase::Playing;
        self.turn = first;
        self.pool.as_mut().unwrap().state.breaker = first;
        self.note(format!("{} 开球 · 开球不分组", self.name(first)));
    }

    pub(super) fn pool_action(&mut self, action: Action) -> Check {
        let round = self.pool.as_mut().unwrap();
        let p = &mut round.state;
        if self.phase != Phase::Playing || p.moving() {
            return Err("请等待开局或球停稳");
        }
        match action {
            Action::PutCue(x, y) if p.balls[0].is_none() => {
                let pos = V(x.into(), y.into());
                if !p.clear(pos) {
                    return Err("请在台面空白处放置白球");
                }
                p.balls[0] = Some(Ball::at(pos));
                // Placing the cue doesn't renew the clock.
            }
            Action::Shoot { dx, dy, power } => {
                if p.balls[0].is_none() {
                    return Err("请先放置白球");
                }
                if (dx == 0 && dy == 0) || !(1..=100).contains(&power) {
                    return Err("击球方向或力度无效");
                }
                round.on_black = p.remaining(self.turn) == 0;
                round.report = Report::default();
                round.last = Some(Instant::now());
                p.strike(V(dx.into(), dy.into()), power);
            }
            _ => return Err("当前不能这样操作"),
        }
        Ok(())
    }

    pub(super) fn roll_pool(&mut self, now: Instant) -> bool {
        let r = self.pool.as_mut().unwrap();
        let last = r.last.unwrap();
        let steps = (now.saturating_duration_since(last).as_secs_f64() * f64::from(HZ)) as u32;
        if steps == 0 {
            return false;
        }
        r.last = Some(last + Duration::from_secs_f64(f64::from(steps) / f64::from(HZ)));
        r.state.advance(steps.min(6 * HZ), &mut r.report);
        if !r.state.moving() {
            self.settle_pool();
            self.arm();
        }
        true
    }

    fn settle_pool(&mut self) {
        let i = self.turn;
        let name = self.name(i).to_owned();
        let round = self.pool.as_mut().unwrap();
        let p = &mut round.state;
        let report = &round.report;
        let opening = p.shots == 0;
        p.shots += 1;
        let foul = match p.first_hit {
            _ if p.balls[0].is_none() => Some("白球落袋"),
            None => Some("未碰球"),
            Some(8) if !round.on_black => Some("首碰黑 8"),
            Some(n) if n != 8 && !p.belongs(i, n) => Some("首碰对方球"),
            _ if !report.rail && report.sunk.is_empty() => Some("碰球后未进袋或碰库"),
            _ => None,
        };
        if p.balls[8].is_none() {
            if opening {
                p.balls[8] = Some(Ball::at(free_spot(p, pool::FOOT_SPOT)));
            } else {
                let won = round.on_black && foul.is_none();
                let winner = if won { i } else { 1 - i };
                let reason = if won { "打进黑 8" } else { "违规进黑 8" };
                self.phase = Phase::Finished;
                for (j, player) in self.players.iter_mut().enumerate() {
                    let s = &mut player.seat;
                    s.delta = if j == winner { 1 } else { -1 };
                    s.score += s.delta;
                    s.ready = s.bot;
                }
                self.result = format!("{name} {reason} · {} 获胜", self.name(winner));
                self.note(self.result.clone());
                return;
            }
        }
        if let Some(reason) = foul {
            p.balls[0] = None;
            self.turn = 1 - i;
            self.note(format!("{name} {reason} · 对手自由球"));
            return;
        }
        if !opening
            && p.solids.is_none()
            && let Some(&n) = report.sunk.first()
        {
            p.solids = Some(if n < 8 { i } else { 1 - i });
        }
        let keep = report.sunk.iter().any(|&n| p.belongs(i, n));
        let balls = report
            .sunk
            .iter()
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join("、");
        let detail = if balls.is_empty() {
            "未进球".to_string()
        } else {
            format!("进 {balls} 号")
        };
        let next = if keep {
            "继续击球"
        } else {
            self.turn = 1 - i;
            "换手"
        };
        self.note(format!("{name} {detail} · {next}"));
    }
}

// More candidate positions than the remaining balls can obstruct.
fn free_spot(p: &Pool, x: f64) -> V {
    std::iter::once(V(x, 250.))
        .chain((0..16).map(|n| {
            V(
                200. + 200. * f64::from(n % 4),
                70. + 120. * f64::from(n / 4),
            )
        }))
        .find(|&v| p.clear(v))
        .unwrap()
}

pub(super) fn choose(p: &Pool, i: usize) -> Action {
    let Some(cue) = p.balls[0] else {
        let q = free_spot(p, 250.);
        return Action::PutCue(q.0 as u16, q.1 as u16);
    };
    if p.shots == 0 {
        return V(1., 0.).shot(100);
    }
    let start = cue.pos;
    let mut best = f64::NEG_INFINITY;
    let mut aim = V(1., 0.);
    for (n, ball) in p.balls.iter().enumerate().skip(1) {
        let Some(ball) = ball else { continue };
        if !p.target(i, n) {
            continue;
        }
        let clear = |a: V, b: V| {
            let d = b - a;
            p.balls.iter().enumerate().skip(1).all(|(j, o)| {
                j == n
                    || o.is_none_or(|o| {
                        let along = ((o.pos - a).dot(d) / d.dot(d).max(0.01)).clamp(0., 1.);
                        (o.pos - (a + d * along)).length() >= 2. * R
                    })
            })
        };
        let direct = ball.pos - start;
        let score = if clear(start, ball.pos) { 0. } else { -2000. } - direct.length();
        if score > best {
            best = score;
            aim = direct;
        }
        // Aim at the cue centre at impact for a clear, shallow cut.
        for hole in POCKETS {
            let path = hole - ball.pos;
            let ghost = ball.pos - path.unit() * (2. * R);
            let line = ghost - start;
            let cosine = line.unit().dot(path.unit());
            if cosine < 0.55 || !ghost.inside() || !clear(start, ghost) || !clear(ball.pos, hole) {
                continue;
            }
            let score = 4000. * cosine - path.length() - line.length();
            if score > best {
                best = score;
                aim = line;
            }
        }
    }
    aim.shot(70)
}
