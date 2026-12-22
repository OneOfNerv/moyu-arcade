pub(crate) mod billiards;
mod compact;
mod gomoku;
mod mahjong;
use super::*;
use ratatui::{
    prelude::*,
    widgets::{Block, BorderType, Clear, Paragraph, Wrap},
};
use unicode_width::UnicodeWidthStr;

use crate::theme::Palette;

fn row(a: Rect, y: u16) -> Rect {
    Rect::new(a.x, a.y + y, a.width, 1)
}
fn center(a: Rect, w: u16, h: u16) -> Rect {
    let w = w.min(a.width);
    let h = h.min(a.height);
    Rect::new(a.x + (a.width - w) / 2, a.y + (a.height - h) / 2, w, h)
}
fn menu_area(a: Rect) -> (Rect, u16, u16) {
    if a.height >= 16 && a.width >= 60 {
        let body = Rect {
            height: a.height - 1,
            ..a
        };
        let area = center(body, 68, 19).inner(Margin::new(1, 1));
        (area, (area.height - 10) / 2, 2)
    } else {
        (a, a.height.saturating_sub(6) / 2, 1)
    }
}
fn paint(f: &mut Frame, a: Rect, bg: Color) {
    f.render_widget(Block::new().bg(bg), a);
}
pub fn draw(f: &mut Frame, app: &App) {
    if let Some(start) = app.disguised_since {
        app.scene.draw(f, start, app.needs_action());
    } else if let Some(console) = &app.minimal
        && !app.choosing_scene
    {
        let area = f.area();
        if area.is_empty() {
            return;
        }
        let palette = app.theme.palette();
        paint(f, area, palette.canvas);
        let height = area.height - 1;
        let text = Paragraph::new(app.console_text())
            .fg(palette.text)
            .wrap(Wrap { trim: false });
        let bottom = text.line_count(area.width).saturating_sub(height as usize) as u16;
        let offset = bottom.saturating_sub(console.scroll);
        f.render_widget(text.scroll((offset, 0)), Rect { height, ..area });
        let mut input = app.input.as_str();
        let width = area.width.saturating_sub(3) as usize;
        while input.width() > width {
            input = &input[input.chars().next().unwrap().len_utf8()..];
        }
        let prompt = if offset < bottom {
            "v"
        } else if bottom > 0 {
            "^"
        } else {
            ">"
        };
        f.render_widget(
            Line::from(format!("{prompt} {input}_")).fg(palette.accent),
            row(area, height),
        );
        let tip = if bottom > 0 {
            "? 帮助  ↑↓ 滚动  F6 返回"
        } else {
            "? 帮助  F6 返回"
        };
        if input.width() + tip.width() + 5 <= area.width as usize {
            f.render_widget(
                Line::from(tip).fg(palette.muted).right_aligned(),
                row(area, height),
            );
        }
    } else {
        app.theme.palette().render(f, app);
    }
}

impl Palette {
    fn panel(&self, f: &mut Frame, a: Rect, border: Color) -> Rect {
        let b = Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(Style::new().fg(border))
            .bg(self.panel);
        let inner = b.inner(a);
        f.render_widget(b, a);
        inner
    }
}
fn mid(f: &mut Frame, a: Rect, y: u16, text: impl Into<String>, color: Color) {
    f.render_widget(Line::from(text.into()).fg(color).centered(), row(a, y));
}
fn tag(s: &str, fg: Color, bg: Color) -> Span<'static> {
    Span::styled(format!(" {s} "), Style::new().fg(fg).bg(bg).bold())
}
fn fit(s: &str, max: usize) -> String {
    if s.width() <= max {
        return s.into();
    }
    let mut v = String::new();
    for c in s.chars() {
        if v.width() + unicode_width::UnicodeWidthChar::width(c).unwrap_or(0) >= max {
            break;
        }
        v.push(c);
    }
    v.push('…');
    v
}
impl Palette {
    fn badge(&self, label: &str) -> Span<'static> {
        tag(label, self.badge_fg, self.badge_bg)
    }

    fn shortcuts(&self, f: &mut Frame, a: Rect, keys: &str) {
        let mut spans = vec![];
        let tight = keys.width() + keys.split('|').count() * 3 + 1 > a.width as usize;
        for item in keys.split('|') {
            let Some((key, title)) = item.split_once(' ') else {
                continue;
            };
            let (fg, bg) = if matches!(key, "Enter" | "N" | "G") {
                (self.badge_fg, self.badge_bg)
            } else {
                (self.text, self.key)
            };
            if tight {
                spans.push(Span::raw(key.to_owned()).fg(fg).bg(bg).bold());
                spans.push(Span::raw(format!(" {title} ")).fg(self.muted));
            } else {
                spans.push(tag(key, fg, bg));
                spans.push(Span::raw(format!(" {title}  ")).fg(self.muted));
            }
        }
        f.render_widget(Line::from(spans).centered(), a);
    }

    fn render(&self, f: &mut Frame, app: &App) {
        let screen = f.area();
        paint(f, screen, self.canvas);
        if screen.width < 48 || screen.height < 5 {
            mid(
                f,
                screen,
                screen.height / 2,
                "请放大终端至 48 × 5",
                self.accent,
            );
            return;
        }
        let a = center(screen, 120, 40);
        if app.choosing_scene {
            self.scene_picker(f, a, app);
            return;
        }
        let compact = screen.width < 64 || screen.height < 22;
        let status = row(a, a.height - 2);
        let footer = row(a, a.height - 1);
        if let Some(t) = app.table.as_deref()
            && let Some(p) = &t.pool
        {
            self.pool_table(f, app, a, t, p);
            self.overlays(f, app, a, status, footer);
            if app.mode == Mode::Confirm {
                self.pool_buttons(f, a, &["确认离开", "继续对局"]);
            }
            return;
        }
        if app.table.is_none() && app.game == Some(Game::Pool) {
            self.pool_lobby(f, app, a);
            self.overlays(f, app, a, status, footer);
            return;
        }
        if let Some(t) = app.table.as_deref()
            && let Some(board) = &t.board
        {
            self.gomoku(f, app, a, t, board);
            self.overlays(f, app, a, status, footer);
            return;
        }
        if let Some(t) = app.table.as_deref()
            && let Some(m) = &t.mahjong
        {
            self.mahjong(f, app, a, t, m);
        } else if app.table.is_none() && !app.name.is_empty() && app.game.is_none() {
            self.menu(f, app, a);
        } else if compact {
            self.compact(f, app, a);
        } else {
            self.full(f, app, a);
        }
        if let Some(t) = app.table.as_deref()
            && t.mahjong.is_none()
        {
            self.controls(f, app, t, status, footer);
        }
        self.overlays(f, app, a, status, footer);
    }

    fn scene_picker(&self, f: &mut Frame, a: Rect, app: &App) {
        let p = if a.height >= 11 {
            self.panel(f, center(a, 48, 11), self.edge)
        } else {
            center(a, 46, 7)
        };
        let start = if p.height < 9 { 0 } else { 2 };
        if start > 0 {
            mid(f, p, 0, "选择伪装日志   ·   F8 或 Ctrl+G 切换", self.accent);
        }
        for (i, scene) in Scene::ALL.into_iter().enumerate() {
            let line = row(p, start + i as u16);
            let active = scene == app.scene;
            if active {
                paint(f, line, self.highlight);
            }
            mid(
                f,
                line,
                0,
                format!(
                    "{}  {}   {}",
                    if active { "▸" } else { " " },
                    i + 1,
                    scene.label()
                ),
                if active { self.accent } else { self.text },
            );
        }
        let state = if app.auto_disguise { "开" } else { "关" };
        let toggle = format!("A 失焦自动伪装 [{state}]");
        if p.height == 5 {
            mid(
                f,
                p,
                4,
                format!("{toggle}   Esc 关闭   F8 伪装"),
                self.accent,
            );
            return;
        }
        mid(f, p, start + 4, toggle, self.accent);
        if p.height >= 7 {
            mid(f, p, start + 5, "日志右下角绿点表示轮到你操作", self.muted);
        }
        mid(
            f,
            p,
            p.height - 1,
            "1–4 保存    Esc 关闭    F8 伪装",
            self.muted,
        );
    }

    fn full(&self, f: &mut Frame, app: &App, a: Rect) {
        let title = if app.table.is_some() {
            "♠ 摸鱼斗地主"
        } else {
            "♠ 摸鱼棋牌"
        };
        let mut head = vec![self.badge(title)];
        let right = if let Some(t) = &app.table {
            head.push(Span::raw(format!("  #{}  /  {}", t.id, t.phase.label())).fg(self.text));
            format!("底分 {}   × {}   ", t.bid, t.multiplier)
        } else if app.name.is_empty() {
            head.push(Span::raw("  /  斗地主 · 五子棋 · 麻将").fg(self.muted));
            format!(
                "●  {}  ",
                fit(&app.address, (a.width as usize - 46).min(30))
            )
        } else {
            head.push(Span::raw(format!("  /  {}大厅", app.game.unwrap().label())).fg(self.text));
            format!(
                "{}    ● {} 在线  ",
                fit(&app.name, a.width as usize - 52),
                app.online
            )
        };
        paint(f, row(a, 0), self.panel);
        f.render_widget(Line::from(head), row(a, 0));
        f.render_widget(
            Line::from(Span::raw(right).fg(self.muted)).right_aligned(),
            row(a, 0),
        );
        let body = Rect::new(a.x + 1, a.y + 2, a.width - 2, a.height - 4);
        let footer = row(a, a.height - 1);
        if app.name.is_empty() {
            self.login(f, app, body);
            self.shortcuts(
                f,
                footer,
                &format!(
                    "Enter 进入大厅|F2 {}|F6 极简|F7 场景|F8 伪装|Esc 退出",
                    self.name
                ),
            );
        } else if let Some(t) = app.table.as_deref() {
            self.table(f, app, t, body);
        } else {
            self.lobby(f, app, body);
            self.shortcuts(f, footer, "N 建房|↑↓ 选择|Enter 加入|Esc 换游戏|Q 退出");
        }
    }
    fn overlays(&self, f: &mut Frame, app: &App, a: Rect, status: Rect, footer: Rect) {
        if !app.error.is_empty() {
            f.render_widget(Clear, status);
            paint(f, status, self.warning_bg);
            mid(
                f,
                status,
                0,
                fit(&app.error, status.width as usize),
                self.warning,
            );
        }
        if app.mode == Mode::Chat {
            f.render_widget(Clear, status);
            f.render_widget(Clear, footer);
            paint(f, status, self.inset);
            let mut s = app.input.as_str();
            while s.width() + 11 > status.width as usize {
                s = &s[s.chars().next().unwrap().len_utf8()..];
            }
            f.render_widget(
                Line::from(vec![
                    Span::raw("  聊天 › ").fg(self.accent).bold(),
                    Span::raw(s).fg(self.text),
                    Span::raw("▏").fg(self.accent),
                ]),
                status,
            );
            paint(f, footer, self.canvas);
            self.shortcuts(f, footer, "Enter 发送|Esc 取消");
        }
        if matches!(app.mode, Mode::Confirm | Mode::Help) {
            if a.height < 17 || a.width < 60 {
                self.small_popup(f, a, app);
                return;
            }
            let lines: &[&str] = if app.mode == Mode::Confirm {
                &[
                    "离开房间？",
                    "本局将中止，所有玩家不计分。",
                    "Enter 确认离开    其他键取消",
                ]
            } else if app.table.as_ref().is_some_and(|t| t.pool.is_some()) {
                billiards::HELP
            } else if app.table.as_ref().is_some_and(|t| t.board.is_some()) {
                &[
                    "五子棋  ·  玩法与快捷键",
                    "",
                    "房主按 B 添加或撤下机器人，双方按 Enter 准备",
                    "黑棋先行，横、竖或斜向连成五子及以上即胜",
                    "每手 45 秒，超时自动落子。下一局交换黑白",
                    "",
                    "方向键 / WASD 移动    Enter / 空格 落子",
                    "L 定位上一手    Home 回到天元",
                    "小窗口随光标滚动，放大到 18 行可看全盘",
                    "/ 聊天    Q 离开    F2 切换配色",
                    "F6 极简    F7 场景    F8 或 Ctrl+G 伪装",
                    "按其他键返回",
                ]
            } else if app.table.as_ref().is_some_and(|t| t.mahjong.is_some()) {
                &[
                    "麻将  ·  四人无癞子",
                    "",
                    "推倒胡含风箭牌，首家胡牌结束",
                    "四川血流到底只用万筒条，换三张后定缺",
                    "须先打完缺门牌，胡后锁牌，可多次胡至牌墙摸完",
                    "两种玩法都能碰杠，不能吃。平胡、七对均可胡",
                    "",
                    "← → 移动    空格 选换牌    Enter 换牌或出牌",
                    "定缺  1 万   2 筒   3 条    H 胡    P 碰    0 过",
                    "G 杠，多种可杠时先移到对应牌",
                    "B 机器人    / 聊天    Q 离开    F2 配色",
                    "F6 极简    F7 场景    F8 或 Ctrl+G 伪装",
                    "按其他键返回",
                ]
            } else if app.table.is_none() {
                &[
                    "游戏大厅  ·  快捷键",
                    "",
                    "1–5 选择游戏    Esc 返回选游戏    N 创建房间",
                    "↑ ↓ 选择房间，按 Enter 加入",
                    "房主按 B 补齐机器人，所有玩家按 Enter 准备",
                    "进入房间后按 ? 查看对应玩法",
                    "F6 极简    F7 场景    F8 或 Ctrl+G 伪装",
                    "F2 切换配色    Q 退出    其他键返回",
                ]
            } else {
                &[
                    "玩法与快捷键",
                    "",
                    "N 建房，选择房间后 Enter 加入，B 补齐机器人",
                    "三人准备后发牌。叫分须高于前一位，3 分直接当地主",
                    "地主先出。跟牌须同牌型、同张数且点数更高",
                    "炸弹可压普通牌，王炸最大。连续两家过牌后可自由出",
                    "地主先出完则地主赢，任一农民出完则农民赢",
                    "炸弹、王炸、春天或反春各翻倍。每回合限时 45 秒",
                    "",
                    "← → 移动   空格 选牌   ↑ 选中   ↓ 取消   C 清空",
                    "H 循环提示   Enter 出牌   P 过牌   / 聊天   Q 离开",
                    "F6 极简    F7 场景    F8 或 Ctrl+G 伪装",
                    "F2 切换主题    其他键返回",
                ]
            };
            let outer = center(a, 60, lines.len() as u16 + 4);
            f.render_widget(Clear, outer);
            let heading = if app.mode == Mode::Confirm {
                self.warning
            } else {
                self.accent
            };
            let p = self.panel(f, outer, heading);
            for (i, s) in lines.iter().enumerate() {
                mid(
                    f,
                    p,
                    i as u16 + 1,
                    *s,
                    if i == 0 {
                        heading
                    } else if i + 1 == lines.len() {
                        self.muted
                    } else {
                        self.text
                    },
                );
            }
        }
    }

    fn login(&self, f: &mut Frame, app: &App, a: Rect) {
        let box_ = self.panel(f, center(a, 54, 16), self.edge);
        mid(
            f,
            box_,
            1,
            "斗地主  ·  五子棋  ·  麻将  ·  中八台球",
            self.accent,
        );
        let aces = [Card(44), Card(45), Card(46), Card(47)];
        self.cards(f, Rect::new(box_.x, box_.y + 3, box_.width, 4), &aces, None);
        mid(f, box_, 8, "输入昵称", self.text);
        let entry = center(row(box_, 10), 32, 1);
        paint(f, entry, self.inset);
        f.render_widget(
            Line::from(vec![
                Span::raw(&app.input).fg(self.text),
                Span::raw("▏").fg(self.accent),
            ])
            .centered(),
            entry,
        );
        mid(f, box_, 12, "最多 10 字，支持中文、字母和数字", self.muted);
    }

    fn menu(&self, f: &mut Frame, app: &App, a: Rect) {
        let labels = [
            "斗地主",
            "五子棋",
            "麻将 · 推倒胡",
            "麻将 · 四川血流到底",
            "中八台球",
        ];
        let hints = [
            "三人  ·  叫分抢地主",
            "双人  ·  连五获胜",
            "四人  ·  无癞子，先胡即胜",
            "四人  ·  无癞子，胡后继续",
            "双人  ·  鼠标瞄准击球",
        ];
        let (area, start, step) = menu_area(a);
        let spacious = step == 2;
        if spacious {
            self.panel(
                f,
                center(
                    Rect {
                        height: a.height - 1,
                        ..a
                    },
                    68,
                    19,
                ),
                self.edge,
            );
        }
        if start > 0 {
            mid(
                f,
                area,
                if spacious && start > 2 { 1 } else { 0 },
                "摸鱼棋牌    /    选择游戏",
                self.accent,
            );
        }
        for (i, game) in GAMES.iter().enumerate() {
            let selected = i == app.menu_index;
            let r = center(row(area, start + i as u16 * step), 60, 1);
            if selected {
                paint(f, r, self.highlight);
            }
            let label = labels[i];
            let count = app.all_rooms.iter().filter(|r| r.game == *game).count();
            let mut spans = vec![
                Span::raw(if selected { " ▸ " } else { "   " }).fg(self.accent),
                if selected {
                    self.badge(&(i + 1).to_string())
                } else {
                    tag(&(i + 1).to_string(), self.text, self.key)
                },
                Span::raw(format!("  {label}{}", " ".repeat(22 - label.width())))
                    .fg(if selected { self.accent } else { self.text })
                    .bold(),
            ];
            let desc = if spacious {
                hints[i].to_string()
            } else {
                format!("{count} 个房间")
            };
            spans.push(Span::raw(desc).fg(self.muted));
            f.render_widget(Line::from(spans), r);
        }
        if spacious {
            mid(
                f,
                area,
                area.height - 2,
                format!(
                    "{}  ·  {} 人在线  ·  F2 主题 {}",
                    app.name, app.online, self.name
                ),
                self.muted,
            );
        }
        if a.height == 5 {
            return;
        }
        self.shortcuts(
            f,
            row(a, a.height - 1),
            if a.width < 52 {
                "1-5 进入|F6 极简|F7 场景|F8 伪装|Q 退出"
            } else {
                "↑↓ 选择|Enter 进入|F6 极简|F7 场景|F8 伪装|Q 退出"
            },
        );
    }

    fn lobby(&self, f: &mut Frame, app: &App, a: Rect) {
        let small = a.height < 12 || a.width < 60;
        let a = if small {
            center(a, 86, a.height)
        } else {
            self.panel(f, center(a, 86, 26), self.edge)
        };
        if small && app.rooms.is_empty() {
            let y = (a.height - 2) / 2;
            mid(f, a, y, "大厅暂无房间", self.text);
            mid(f, a, y + 1, "按 N 创建房间，Esc 返回选游戏", self.muted);
            return;
        }
        if !small {
            mid(
                f,
                a,
                1,
                format!(
                    "{}    /    {} 个房间",
                    app.game.unwrap().label(),
                    app.rooms.len()
                ),
                self.accent,
            );
            if app.rooms.is_empty() {
                mid(
                    f,
                    a,
                    a.height / 2 - 2,
                    format!("{} 人桌", app.game.unwrap().capacity()),
                    self.accent,
                );
                mid(f, a, a.height / 2, "大厅暂无房间", self.text);
                mid(
                    f,
                    a,
                    a.height / 2 + 2,
                    "按 N 创建房间，Esc 返回选游戏",
                    self.muted,
                );
                return;
            }
        }
        let start = if small { 0 } else { 3 };
        let cap = (a.height - 2 * start) as usize;
        let offset = (app.room_index / cap) * cap;
        for (i, r) in app.rooms.iter().enumerate().skip(offset).take(cap) {
            let active = i == app.room_index;
            let color = if active {
                self.accent
            } else if r.seats == r.game.capacity() {
                self.muted
            } else {
                self.text
            };
            let area = row(a, (i - offset) as u16 + start);
            if active {
                paint(f, area, self.highlight);
            }
            let space = (a.width as usize - 30 - r.game.label().width()).min(20);
            let host = fit(&r.host, space);
            let pad = " ".repeat(space - host.width());
            let arrow = if active { "▸" } else { " " };
            mid(
                f,
                area,
                0,
                format!(
                    "{arrow}  #{:<6}  {}  {host}{pad}  {}/{}    {}",
                    r.id,
                    r.game.label(),
                    r.seats,
                    r.game.capacity(),
                    r.phase.label()
                ),
                color,
            );
        }
        if small {
            return;
        }
        mid(
            f,
            a,
            a.height - 2,
            format!(
                "第 {} / {} 页    ·    房间列表自动更新",
                offset / cap + 1,
                app.rooms.len().div_ceil(cap)
            ),
            self.muted,
        );
    }
}
fn role(t: &Table, i: usize) -> &'static str {
    match t.landlord {
        Some(j) if i == j => "地主",
        Some(_) => "农民",
        None if i == 0 => "房主",
        _ => "玩家",
    }
}
impl Palette {
    fn seat(&self, f: &mut Frame, a: Rect, t: &Table, i: usize) {
        let turn = t.phase.active() && t.turn == i;
        let p = self.panel(f, a, if turn { self.accent } else { self.edge });
        if turn {
            paint(f, p, self.highlight);
        }
        let Some(s) = t.seats.get(i) else {
            mid(f, p, 0, "空座", self.muted);
            mid(f, p, 1, "等待加入", self.muted);
            return;
        };
        let name = fit(&s.name, (p.width - 12) as usize);
        let first = format!("{}{}  {name}", if turn { "▶ " } else { "" }, role(t, i));
        mid(f, p, 0, first, if turn { self.accent } else { self.text });
        let info = if t.phase.active() {
            format!("{} 张   {}   {} 分", s.left, s.status, s.score)
        } else {
            let state = if s.ready { "已准备" } else { "未准备" };
            let delta = if t.phase == Phase::Finished {
                format!(" ({:+})", s.delta)
            } else {
                String::new()
            };
            format!("{state}   {} 分{delta}", s.score)
        };
        mid(
            f,
            p,
            1,
            info,
            if s.ready && !t.phase.active() {
                self.accent
            } else {
                self.muted
            },
        );
    }

    fn table(&self, f: &mut Frame, app: &App, t: &Table, a: Rect) {
        let half = (a.width - 1) / 2;
        self.seat(f, Rect::new(a.x, a.y, half, 4), t, (t.me + 2) % 3);
        self.seat(
            f,
            Rect::new(a.right() - half, a.y, half, 4),
            t,
            (t.me + 1) % 3,
        );
        let me = &t.seats[t.me];
        let own = a.height - 6;
        let log_start;
        if t.phase.active() {
            let mut info = vec![Span::raw("底牌  ").fg(self.muted)];
            if t.kitty.is_empty() {
                info.push(Span::raw("▧  ▧  ▧").fg(self.muted));
            }
            for c in &t.kitty {
                info.push(
                    Span::raw(format!("{}{} ", c.label(), c.suit())).fg(if c.red() {
                        self.warning
                    } else {
                        self.text
                    }),
                );
            }
            let seconds = t.seconds.saturating_sub(app.received.elapsed().as_secs());
            let turn = if t.turn == t.me {
                "你的回合".to_owned()
            } else {
                format!("等待 {}", t.seats[t.turn].name)
            };
            info.push(Span::raw("    "));
            if t.turn == t.me {
                info.push(self.badge(&turn));
            } else {
                info.push(Span::raw(turn).fg(self.muted));
            }
            info.push(
                Span::raw(format!("  {seconds}s")).fg(if seconds <= 10 && t.turn == t.me {
                    self.warning
                } else {
                    self.text
                }),
            );
            f.render_widget(Line::from(info).centered(), row(a, 4));
            if t.phase == Phase::Bidding {
                mid(
                    f,
                    a,
                    7,
                    format!("叫地主    /    当前最高 {} 分", t.bid),
                    self.accent,
                );
            } else {
                if let Some((i, v)) = &t.last {
                    let kind = classify(v).unwrap().kind.label();
                    mid(
                        f,
                        a,
                        5,
                        format!("{}  ·  {kind}", t.seats[*i].name),
                        self.muted,
                    );
                    self.cards(f, Rect::new(a.x, a.y + 6, a.width, 3), v, None);
                } else {
                    mid(f, a, 7, "—  自由出牌  —", self.accent);
                }
            }
            log_start = 9;
            self.cards(
                f,
                Rect::new(a.x, a.y + own + 1, a.width, 5),
                &t.hand,
                Some(app),
            );
        } else {
            let finished = t.phase == Phase::Finished;
            let title = if finished {
                t.result.clone()
            } else {
                format!("等待开局   ·   {}/3 人入座", t.seats.len())
            };
            mid(f, a, 5, title, self.accent);
            mid(
                f,
                a,
                7,
                if finished {
                    "按 Enter 准备下一局"
                } else if t.me == 0 && t.seats.len() < 3 {
                    "好友可在大厅按房号加入，或按 B 补齐机器人"
                } else {
                    "三人准备后自动发牌"
                },
                self.muted,
            );
            log_start = 9;
            let ready = if me.ready { "已准备" } else { "未准备" };
            let change = if finished {
                format!("    本局 {:+} 分", me.delta)
            } else {
                String::new()
            };
            mid(
                f,
                a,
                own + 2,
                format!("{ready}{change}"),
                if me.ready { self.accent } else { self.muted },
            );
        }
        let visible = (own - log_start).min(7) as usize;
        for (i, msg) in t.log.iter().rev().take(visible).enumerate() {
            let y = own - i as u16 - 1;
            let text = fit(msg, a.width as usize - 4);
            mid(f, a, y, text, if i == 0 { self.text } else { self.muted });
        }
        paint(
            f,
            row(a, own),
            if t.phase.active() && t.turn == t.me {
                self.highlight
            } else {
                self.panel
            },
        );
        let text = format!(
            "  {}  ·  {} (我)     {} 分",
            role(t, t.me),
            me.name,
            me.score
        );
        f.render_widget(Line::from(text).fg(self.accent), row(a, own));
        if t.phase.active() {
            f.render_widget(
                Line::from(Span::raw(format!("手牌 {} 张  ", t.hand.len())).fg(self.text))
                    .right_aligned(),
                row(a, own),
            );
        }
    }

    fn controls(&self, f: &mut Frame, app: &App, t: &Table, status: Rect, footer: Rect) {
        let me = &t.seats[t.me];
        let (prompt, keys) = match t.phase {
            Phase::Bidding => {
                let prompt = if t.turn == t.me {
                    format!(
                        "可叫 {}   或按 0 不叫",
                        ((t.bid + 1)..=3)
                            .map(|v| v.to_string())
                            .collect::<Vec<_>>()
                            .join(" / ")
                    )
                } else {
                    "等待其他玩家叫分".into()
                };
                let keys = "1-3 叫分|0 不叫|/ 聊天|? 帮助|Q 离开";
                (prompt, keys)
            }
            Phase::Playing => {
                let prompt = if app.selected.is_empty() {
                    if t.turn != t.me {
                        "可提前选牌"
                    } else if t.last.is_none() {
                        "你先出牌"
                    } else {
                        "请跟牌或按 P 过牌"
                    }
                    .into()
                } else {
                    let v = app.selected.iter().copied().collect::<Vec<_>>();
                    let label = match classify(&v) {
                        Some(p)
                            if t.last
                                .as_ref()
                                .is_some_and(|(_, last)| !p.beats(classify(last).unwrap())) =>
                        {
                            "不能压过桌面"
                        }
                        Some(p) => p.kind.label(),
                        None => "尚未组成牌型",
                    };
                    format!("已选 {} 张  ·  {label}", v.len())
                };
                let keys = if footer.width >= 86 {
                    "←→ 移动|空格 选牌|H 提示|Enter 出牌|P 过|C 清空|/ 聊天|? 帮助"
                } else {
                    "←→ 移|空格 选|H 提示|Enter 出牌|P 过|? 帮助"
                };
                (prompt, keys)
            }
            Phase::Waiting | Phase::Finished => {
                let prompt = if me.ready {
                    "已准备，等待其他玩家"
                } else {
                    "按 Enter 准备"
                }
                .into();
                let keys = if t.me == 0 && t.seats.iter().any(|s| s.bot) {
                    "Enter 准备/取消|B 撤机器人|/ 聊天|? 帮助|Q 离开"
                } else if t.me == 0 && t.seats.len() < 3 {
                    "Enter 准备/取消|B 补位|/ 聊天|? 帮助|Q 离开"
                } else {
                    "Enter 准备/取消|/ 聊天|? 帮助|Q 离开"
                };
                (prompt, keys)
            }
        };
        // In a shallow panel the log may have no rows. Keep the latest
        // chat visible next to the action prompt without covering it.
        if f.area().height <= 7
            && let Some(message) = t.log.last().filter(|s| s.contains("  ›  "))
        {
            let remaining = (status.width as usize).saturating_sub(prompt.width() + 3);
            f.render_widget(
                Line::from(vec![
                    Span::raw(prompt).fg(self.accent),
                    Span::raw("   "),
                    Span::raw(fit(message, remaining)).fg(self.text),
                ])
                .centered(),
                status,
            );
        } else {
            mid(f, status, 0, prompt, self.accent);
        }
        self.shortcuts(f, footer, keys);
    }

    fn cards(&self, f: &mut Frame, a: Rect, hand: &[Card], app: Option<&App>) {
        if hand.is_empty() {
            return;
        }
        let n = hand.len() as u16;
        let step = (a.width / n).min(6);
        let w = step - 1;
        let x = a.x + (a.width - step * n) / 2;
        for (i, &c) in hand.iter().enumerate() {
            let selected = app.is_some_and(|v| v.selected.contains(&c));
            let cursor = app.is_some_and(|v| v.cursor == i);
            let y = a.y + u16::from(app.is_some() && !selected);
            let h = if app.is_some() { 3 } else { a.height };
            let card = Rect::new(x + step * i as u16, y, w, h);
            let face = self.face(cursor, selected);
            let fg = face.rank(c.red());
            paint(f, card, face.bg);
            f.render_widget(Line::from(c.label()).fg(fg).bold().centered(), row(card, 0));
            mid(f, card, 1, c.suit(), fg);
            if selected {
                mid(f, card, h - 1, "✓", face.ink);
            } else if w >= 4 {
                f.render_widget(
                    Line::from(format!("{} ", c.label())).right_aligned().fg(fg),
                    row(card, h - 1),
                );
            }
            if cursor {
                mid(
                    f,
                    Rect::new(card.x, a.bottom() - 1, w, 1),
                    0,
                    "▲",
                    self.accent,
                );
            }
        }
    }
}
