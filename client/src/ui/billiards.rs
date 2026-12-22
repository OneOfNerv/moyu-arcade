use super::*;
mod cloth;
use cloth::{draw_felt, field, world};
use crossterm::event::{
    MouseButton::{Left, Right},
    MouseEvent,
    MouseEventKind::*,
};
use shared::pool::{H, HZ, POCKETS, Pool, R, Report, V, W};

pub(super) const HELP: &[&str] = &[
    "中八台球 · 鼠标操作",
    "移动瞄准，左键蓄力，松开出杆，右键取消",
    "滚轮调力，Shift + 滚轮微调角度",
    "自由球时左键摆白球，清完本组再进黑 8",
    "1–7 全色，9–15 花色，开球后再分组",
    "先碰目标球，之后要有球进袋或碰库",
    "犯规给对方自由球，违规进黑 8 判负",
    "← → 微调角度   ↑ ↓ 调力   空格击球",
    "B 机器人   Enter 准备   / 聊天   Q 离开",
    "点击或按任意普通键返回",
];

// Keep a continuous local simulation between strike and settlement. Both
// ends run the same fixed steps, independent of network arrival times.
pub(crate) struct Roll {
    pub(crate) view: Pool,
    start: Instant,
    steps: u32,
}

impl Roll {
    pub(crate) fn new(p: &Pool, start: Instant) -> Self {
        Self {
            view: p.clone(),
            start,
            steps: 0,
        }
    }
    fn advance_to(&mut self, now: Instant) {
        let steps = (now.duration_since(self.start).as_secs_f64() * f64::from(HZ)) as u32;
        self.view.advance(
            steps.saturating_sub(self.steps).min(6 * HZ),
            &mut Report::default(),
        );
        self.steps = steps;
    }
}

pub(crate) struct Cue {
    aim: V,
    pointer: Option<V>,
    power: u8,
    charging: Option<Instant>,
}
impl Default for Cue {
    fn default() -> Self {
        Self {
            aim: V(1., 0.),
            pointer: None,
            power: 55,
            charging: None,
        }
    }
}
impl Cue {
    fn strength(&self) -> u8 {
        let held = self.charging.map_or(0, |t| t.elapsed().as_millis());
        self.power
            .saturating_add((held.saturating_sub(160) / 15).min(100) as u8)
            .min(100)
    }
}

fn button(a: Rect, i: u16, count: u16) -> Rect {
    let left = a.x + a.width * i / count;
    let right = a.x + a.width * (i + 1) / count;
    Rect::new(left, a.bottom() - 1, right - left, 1)
}
fn list_start(app: &App, a: Rect) -> usize {
    app.room_index
        .saturating_sub((a.height as usize - 3) / 2)
        .min(app.rooms.len().saturating_sub(a.height as usize - 3))
}

impl App {
    pub fn advance_pool(&mut self, now: Instant) {
        if let Some(roll) = &mut self.roll {
            roll.advance_to(now);
        }
    }
    pub fn cancel_charge(&mut self) {
        self.cue.charging = None;
    }
    pub fn wants_mouse(&self) -> bool {
        !self.name.is_empty()
            && self.minimal.is_none()
            && !self.choosing_scene
            && !self.disguised()
            && self
                .table
                .as_ref()
                .map_or(matches!(self.game, None | Some(Game::Pool)), |t| {
                    t.pool.is_some()
                })
    }
    pub fn animating(&self) -> bool {
        self.wants_mouse()
            && (self.cue.charging.is_some()
                || self
                    .table
                    .as_ref()
                    .and_then(|t| t.pool.as_ref())
                    .is_some_and(Pool::moving))
    }
    pub(crate) fn pool_key(&mut self, key: Key) -> Option<Action> {
        let p = self.table.as_ref()?.pool.as_ref()?;
        if !self.needs_action() || p.balls[0].is_none() {
            return None;
        }
        match key {
            Key::Left | Key::Right => {
                let angle: f64 = if key == Key::Left { -0.005 } else { 0.005 };
                let (s, c) = angle.sin_cos();
                let V(x, y) = self.cue.aim;
                self.cue.aim = V(c * x - s * y, s * x + c * y);
            }
            Key::Up => self.cue.power = (self.cue.power + 5).min(100),
            Key::Down => self.cue.power = self.cue.power.saturating_sub(5).max(5),
            Key::Char(' ') => return Some(self.cue.aim.shot(self.cue.power)),
            _ => {}
        }
        None
    }
    pub fn mouse(&mut self, m: MouseEvent, screen: Rect) -> Option<Action> {
        if !self.wants_mouse() || screen.width < 48 || screen.height < 5 {
            return None;
        }
        let a = center(screen, 120, 40);
        let (x, y) = (m.column, m.row);
        let hit = |r: Rect| r.contains(Position::new(x, y));
        let click = m.kind == Down(Left);
        if m.kind == Down(Right) || !hit(a) {
            self.cancel_charge();
            return None;
        }
        if self.mode != Mode::Normal {
            if click && self.mode == Mode::Help {
                self.mode = Mode::Normal;
            }
            if click && self.mode == Mode::Confirm && y == a.bottom() - 1 {
                self.mode = Mode::Normal;
                return hit(button(a, 0, 2)).then_some(Action::Leave);
            }
            return None;
        }
        if self.table.is_none() {
            if self.game.is_none() {
                let (area, start, step) = menu_area(a);
                if click
                    && let Some(i) = (0..GAMES.len())
                        .find(|&i| hit(center(row(area, start + i as u16 * step), 60, 1)))
                {
                    self.menu_index = i;
                    return self.lobby_key(Key::Enter);
                }
            } else {
                match m.kind {
                    ScrollUp => return self.lobby_key(Key::Up),
                    ScrollDown => return self.lobby_key(Key::Down),
                    Down(Left) if hit(button(a, 0, 2)) => return Some(Action::CreatePool),
                    Down(Left) if hit(button(a, 1, 2)) => return self.lobby_key(Key::Esc),
                    Down(Left) if y > a.y && y < a.bottom() - 2 => {
                        let i = list_start(self, a) + usize::from(y - a.y - 1);
                        let room = self.rooms.get(i)?;
                        self.room_index = i;
                        return Some(Action::Join(room.id));
                    }
                    _ => {}
                }
            }
            return None;
        }
        let t = self.table.as_ref()?;
        let p = t.pool.as_ref()?;
        if click && y == a.bottom() - 1 {
            self.cue.charging = None;
            let key = if !t.phase.active() && hit(button(a, 0, 4)) {
                Key::Enter
            } else if !t.phase.active()
                && t.me == 0
                && (t.seats.len() == 1 || t.seats[1].bot)
                && hit(button(a, 1, 4))
            {
                Key::Char('b')
            } else if hit(button(a, 2, 4)) {
                Key::Char('?')
            } else if hit(button(a, 3, 4)) {
                Key::Char('q')
            } else {
                return None;
            };
            return self.key(KeyEvent::new(key, KeyModifiers::NONE));
        }
        if !self.needs_action() {
            return None;
        }
        let r = field(a)?;
        if matches!(m.kind, ScrollUp | ScrollDown) {
            if m.modifiers.contains(KeyModifiers::SHIFT) {
                return self.pool_key(if m.kind == ScrollUp {
                    Key::Left
                } else {
                    Key::Right
                });
            }
            return self.pool_key(if m.kind == ScrollUp {
                Key::Up
            } else {
                Key::Down
            });
        }
        if !hit(r) {
            if m.kind == Up(Left) {
                self.cancel_charge();
            }
            return None;
        }
        let point = world(r, x, y);
        let Some(white) = p.balls[0] else {
            self.cue.pointer = Some(point);
            if click {
                let pos = V(point.0.round(), point.1.round());
                if p.clear(pos) {
                    self.error.clear();
                    return Some(Action::PutCue(pos.0 as u16, pos.1 as u16));
                }
                self.error = "白球须放在台面空白处".into();
            }
            return None;
        };
        if (matches!(m.kind, Moved | Drag(Left) | Down(Left))
            || (m.kind == Up(Left) && self.cue.charging.is_some()))
            && self.cue.pointer != Some(point)
        {
            self.cue.pointer = Some(point);
            if let Some(dir) = cloth::aim_at(r, p, white.pos, x, y) {
                self.cue.aim = dir;
            }
        }
        if click {
            self.error.clear();
            self.cue.charging = Some(Instant::now());
        } else if m.kind == Up(Left) && self.cue.charging.is_some() {
            let power = self.cue.strength();
            self.cancel_charge();
            return Some(self.cue.aim.shot(power));
        }
        None
    }
}
impl Palette {
    pub(super) fn pool_buttons(&self, f: &mut Frame, a: Rect, labels: &[&str]) {
        for (i, label) in labels.iter().enumerate() {
            if label.is_empty() {
                continue;
            }
            let r = button(a, i as u16, labels.len() as u16);
            let (fg, bg) = if i == 0 {
                (self.badge_fg, self.badge_bg)
            } else {
                (self.text, self.key)
            };
            paint(f, r, bg);
            mid(f, r, 0, *label, fg);
        }
    }
    pub(super) fn pool_lobby(&self, f: &mut Frame, app: &App, a: Rect) {
        mid(
            f,
            a,
            0,
            format!("中八台球  /  双人对战    ·    {} 人在线", app.online),
            self.accent,
        );
        let first = list_start(app, a);
        for (i, room) in app
            .rooms
            .iter()
            .enumerate()
            .skip(first)
            .take(a.height as usize - 3)
        {
            let r = row(a, 1 + (i - first) as u16);
            if i == app.room_index {
                paint(f, r, self.highlight);
            }
            mid(
                f,
                r,
                0,
                format!(
                    "#{}    {}    {}/2    {}",
                    room.id,
                    fit(&room.host, 16),
                    room.seats,
                    room.phase.label()
                ),
                self.text,
            );
        }
        if app.rooms.is_empty() {
            mid(
                f,
                a,
                (a.height - 2) / 2,
                "暂无房间，建房后可添加机器人练习",
                self.muted,
            );
        }
        mid(
            f,
            a,
            a.height - 2,
            "点击房间加入   ·   滚轮选择   ·   Enter 加入",
            self.muted,
        );
        self.pool_buttons(f, a, &["N  创建房间", "Esc  返回游戏列表"]);
    }
    pub(super) fn pool_table(&self, f: &mut Frame, app: &App, a: Rect, t: &Table, p: &Pool) {
        let moving = p.moving();
        let view = app.roll.as_ref().map_or(p, |roll| &roll.view);
        let active = t.phase.active();
        let secs = t.seconds.saturating_sub(app.received.elapsed().as_secs());
        let mut title = if t.phase == Phase::Finished {
            t.result.clone()
        } else if !active {
            "等待准备".into()
        } else if moving {
            "球滚动中".into()
        } else {
            let who = if t.turn == t.me {
                "你的回合"
            } else {
                "对手回合"
            };
            let what = if p.balls[0].is_none() {
                "自由球"
            } else if p.shots == 0 {
                "开球"
            } else if p.remaining(t.turn) == 0 {
                "黑 8"
            } else {
                "击球"
            };
            format!("{who} · {what}  {secs}s")
        };
        if moving && let Some(n) = view.first_hit {
            title.push_str(&format!("  ·  首碰 {n:02} 号"));
        } else if app.needs_action()
            && let Some(white) = p.balls[0]
        {
            let (_, target) = cloth::ray(p, white.pos, app.cue.aim, 0);
            if let Some(n) = target {
                title.push_str(&format!("  ·  瞄准 {n:02} 号"));
            }
        }
        paint(f, row(a, 0), self.panel);
        mid(
            f,
            a,
            0,
            fit(&format!("中八台球  #{}    {title}", t.id), a.width as usize),
            self.accent,
        );
        if active && p.solids.is_some() {
            paint(f, row(a, 1), DARK);
        }
        for i in 0..2 {
            let r = button(row(a, 1), i as u16, 2);
            let Some(s) = t.seats.get(i) else {
                mid(f, r, 0, "等待对手", self.muted);
                continue;
            };
            let who = if i == t.me { "我" } else { "对手" };
            let state = if !active {
                if s.ready {
                    "已准备".into()
                } else {
                    "未准备".into()
                }
            } else if p.solids.is_none() {
                "未分组".into()
            } else {
                format!("{} 剩{}", p.group(i), p.remaining(i))
            };
            let label = format!("{who} {}  {state}  {:+}", fit(&s.name, 9), s.score);
            mid(
                f,
                r,
                0,
                fit(&label, r.width as usize),
                if active && p.solids.is_some() {
                    if p.solids == Some(i) { SOLID } else { STRIPE }
                } else if active && t.turn == i {
                    self.accent
                } else {
                    self.text
                },
            );
        }
        if let Some(r) = field(a) {
            draw_felt(
                f,
                r,
                view,
                (app.needs_action() && app.mode == Mode::Normal).then_some((&app.cue, t.me)),
            );
            let guide = if !active {
                "双方准备后开局   ·   1–7 全色   9–15 花色"
            } else if moving {
                "等待球停稳"
            } else if t.me != t.turn {
                "等待对手击球"
            } else if p.balls[0].is_none() {
                "自由球 · 点击空白处摆放白球"
            } else {
                "移动瞄准  左键蓄力松开击球  滚轮调力  右键取消"
            };
            if a.width >= 96 {
                let status = row(a, a.height - 2);
                mid(f, button(status, 0, 2), 0, guide, self.text);
            } else {
                mid(f, a, a.height - 3, guide, self.text);
            }
        } else {
            mid(
                f,
                a,
                (a.height - 1) / 2,
                "中八台球请将终端放大至 64 × 20",
                self.warning,
            );
        }
        if let Some(note) = t.log.last() {
            let mut status = row(a, a.height - 2);
            if a.width >= 96 && field(a).is_some() {
                status = button(status, 1, 2);
            }
            mid(f, status, 0, fit(note, status.width as usize), self.muted);
        }
        if active {
            self.pool_buttons(f, a, &["", "", "? 帮助", "Q 离开"]);
            if app.needs_action() && p.balls[0].is_some() {
                let power = app.cue.strength();
                let bar = Rect {
                    width: a.width / 2,
                    ..row(a, a.height - 1)
                };
                let n = usize::from(bar.width).saturating_sub(13);
                let fill = n * usize::from(power) / 100;
                let color = if power >= 90 {
                    self.warning
                } else {
                    self.accent
                };
                mid(
                    f,
                    bar,
                    0,
                    format!(
                        "力度 {:>3}%  {}{}",
                        power,
                        "━".repeat(fill),
                        "·".repeat(n - fill)
                    ),
                    color,
                );
            }
        } else {
            let ready = if t.seats[t.me].ready {
                "取消准备"
            } else {
                "准备"
            };
            let bot = if t.me != 0 {
                ""
            } else if t.seats.iter().any(|s| s.bot) {
                "B 撤下"
            } else if t.seats.len() == 1 {
                "B 机器人"
            } else {
                ""
            };
            self.pool_buttons(f, a, &[ready, bot, "? 帮助", "Q 离开"]);
        }
    }
}

const FELT: Color = Color::Rgb(12, 100, 82);
const BRASS: Color = Color::Rgb(224, 179, 100);
const IVORY: Color = Color::Rgb(253, 248, 223);
const DARK: Color = Color::Rgb(13, 22, 24);
const SOLID: Color = Color::Rgb(255, 192, 77);
const STRIPE: Color = Color::Rgb(151, 220, 252);
