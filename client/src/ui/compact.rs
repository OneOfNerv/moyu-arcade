use super::*;

// Reserve the last two rows for the same controls and feedback as the full table.
impl Palette {
    pub(super) fn compact(&self, f: &mut Frame, app: &App, a: Rect) {
        let body = Rect::new(a.x, a.y + 1, a.width, a.height - 3);
        let footer = row(a, a.height - 1);
        let status = row(a, a.height - 2);
        paint(f, row(a, 0), self.panel);
        if let Some(t) = app.table.as_deref() {
            self.short_table(f, app, t, body);
            return;
        }
        let title = if app.name.is_empty() {
            format!("♠ 摸鱼棋牌   ·   {}", fit(&app.address, 25))
        } else {
            format!(
                "{}大厅   ·   {}   ·   {} 在线",
                app.game.unwrap().label(),
                fit(&app.name, 16),
                app.online
            )
        };
        mid(f, a, 0, title, self.accent);
        if app.name.is_empty() {
            if body.height >= 16 {
                self.login(f, app, body);
            } else {
                let y = body.height / 2;
                if y >= 5 {
                    let aces = [Card(44), Card(45), Card(46), Card(47)];
                    self.cards(
                        f,
                        Rect::new(body.x, body.y + y - 5, body.width, 3),
                        &aces,
                        None,
                    );
                }
                mid(f, body, y - 1, "输入昵称", self.text);
                let field = center(row(body, y), 32, 1);
                paint(f, field, self.inset);
                mid(f, field, 0, format!("{}▏", app.input), self.accent);
                mid(f, status, 0, "最多 10 字，支持中文、字母和数字", self.muted);
            }
            self.shortcuts(f, footer, "Enter 进入大厅|F2 配色|F7 场景|F8 伪装|Esc 退出");
        } else {
            self.lobby(f, app, body);
            if !app.rooms.is_empty() {
                mid(
                    f,
                    status,
                    0,
                    format!(
                        "房间 {}/{}   ·   按下方快捷键建房",
                        app.room_index + 1,
                        app.rooms.len()
                    ),
                    self.muted,
                );
            }
            self.shortcuts(f, footer, "N 建房|↑↓ 选|Enter 加入|Esc 返回|Q 退出");
        }
    }

    pub(super) fn small_popup(&self, f: &mut Frame, a: Rect, app: &App) {
        let (color, lines): (_, &[&str]) = if app.mode == Mode::Confirm {
            (
                self.warning,
                &[
                    "离开房间？",
                    "本局将中止，所有玩家不计分。",
                    "Enter 确认离开    其他键取消",
                ],
            )
        } else if app.table.as_ref().is_some_and(|t| t.board.is_some()) {
            (
                self.accent,
                &[
                    "五子棋快捷键  ·  黑先，连五获胜",
                    "方向键 / WASD 移动    Enter / 空格 落子",
                    "L 上一手   Home 天元   超时自动落子",
                    "B 机器人   Enter 准备   / 聊天   Q 离开",
                    "F2 切换配色  F7 场景  F8 伪装  其他键返回",
                ],
            )
        } else if app.table.as_ref().is_some_and(|t| t.mahjong.is_some()) {
            (
                self.accent,
                &[
                    "麻将快捷键 · 无癞子，只碰杠不吃",
                    "←→ 移动  空格 选换牌  Enter 换牌或打牌",
                    "1万 2筒 3条 定缺  H胡 P碰 G杠 0过",
                    "血流胡后锁牌，继续摸打至牌墙摸完",
                    "B 机器人  / 聊天  Q 离开  F7 场景  F8 伪装",
                ],
            )
        } else if app.table.is_none() {
            (
                self.accent,
                &[
                    "1–4 选游戏   N 建房   Esc 返回",
                    "↑ ↓ 选择   Enter 加入   B 机器人",
                    "F2 切换配色  F7 场景  F8 伪装  其他键返回",
                ],
            )
        } else {
            (
                self.accent,
                &[
                    "快捷键  ·  N 建房  B 补位  Enter 准备",
                    "1–3 叫分   0 不叫   ← → 移动   空格 选牌",
                    "H 提示   Enter 出牌   P 过牌   C 清空",
                    "/ 聊天   Q 离开   F2 切换配色",
                    "F7 场景  F8 伪装  其他键返回",
                ],
            )
        };
        let outer = center(a, 54, lines.len() as u16 + 2);
        f.render_widget(Clear, outer);
        let inner = if outer.height >= lines.len() as u16 + 2 {
            self.panel(f, outer, color)
        } else {
            paint(f, outer, self.panel);
            center(outer, outer.width, lines.len() as u16)
        };
        for (y, s) in lines.iter().enumerate() {
            mid(
                f,
                inner,
                y as u16,
                *s,
                if y == 0 { color } else { self.text },
            );
        }
    }

    fn short_table(&self, f: &mut Frame, app: &App, t: &Table, a: Rect) {
        let head = Rect::new(a.x, a.y - 1, a.width, 1);
        let me = &t.seats[t.me];
        let active = t.phase.active();
        let mut top = vec![tag(&format!("#{}", t.id), INK, CLAY)];
        if active {
            top.push(
                Span::raw(format!(" {} 手牌 {} 张 ", role(t, t.me), t.hand.len())).fg(self.text),
            );
            let seconds = t.seconds.saturating_sub(app.received.elapsed().as_secs());
            let turn = if t.turn == t.me {
                "你的回合".into()
            } else {
                format!("等{}", fit(&t.seats[t.turn].name, 6))
            };
            if a.height == 2 {
                top.push(
                    Span::raw(format!(
                        "↑{} ↓{}",
                        t.seats[(t.me + 2) % 3].left,
                        t.seats[(t.me + 1) % 3].left
                    ))
                    .fg(self.muted),
                );
            }
            if a.width >= 68 {
                top.push(Span::raw(format!("  底分 {} ×{}  ", t.bid, t.multiplier)).fg(self.muted));
            }
            top.push(
                Span::raw(format!(" {turn} {seconds}s"))
                    .fg(if t.turn == t.me && seconds <= 10 {
                        self.warning
                    } else {
                        self.accent
                    })
                    .bold(),
            );
        } else {
            top.push(
                Span::raw(format!(
                    " {}  {}  {}分",
                    t.phase.label(),
                    fit(&me.name, 10),
                    me.score
                ))
                .fg(self.text),
            );
        }
        f.render_widget(Line::from(top).centered(), head);
        let seat_height = if a.height >= 15 && a.width >= 64 {
            4
        } else if active && a.height == 2 {
            0
        } else {
            1
        };
        if seat_height > 0 {
            let half = (a.width - 1) / 2;
            for (x, i) in [(a.x, (t.me + 2) % 3), (a.right() - half, (t.me + 1) % 3)] {
                let area = Rect::new(x, a.y, half, seat_height);
                if seat_height == 4 {
                    self.seat(f, area, t, i);
                } else {
                    self.short_seat(f, area, t, i);
                }
            }
        }
        // Allocate the hand first. Each extra row goes to a marker, suits,
        // the latest actions, then full cards once enough space is available.
        let available = a.height - seat_height;
        let hand_height = if !active {
            0
        } else {
            match available {
                2 => 1,
                3..=4 => 2,
                5..=7 => 3,
                _ if a.width >= 60 => 5,
                _ => 3,
            }
        };
        let bottom = a.height - hand_height;
        let mut y = seat_height;
        let mut shown_play = None;
        if active {
            let hand_area = Rect::new(a.x, a.y + bottom, a.width, hand_height);
            if hand_height == 5 {
                self.cards(f, hand_area, &t.hand, Some(app));
            } else {
                self.short_hand(f, hand_area, t, app);
            }
            if bottom - y >= 3 {
                let kitty = if t.kitty.is_empty() {
                    "?  ?  ?".into()
                } else {
                    t.kitty
                        .iter()
                        .map(|c| format!("{}{}", c.label(), c.suit()))
                        .collect::<Vec<_>>()
                        .join(" ")
                };
                mid(
                    f,
                    a,
                    y,
                    format!(
                        "底牌  {kitty}    ·    {}  {}分",
                        fit(&me.name, 10),
                        me.score
                    ),
                    self.muted,
                );
                y += 1;
            }
            if t.phase == Phase::Bidding {
                mid(
                    f,
                    a,
                    y,
                    format!("叫地主   ·   当前最高 {} 分", t.bid),
                    self.accent,
                );
            } else if let Some((owner, cards)) = &t.last {
                let kind = classify(cards).unwrap().kind.label();
                let name = fit(&t.seats[*owner].name, 10);
                let ranks = cards.iter().map(|c| c.label()).collect::<Vec<_>>();
                let spaced = ranks.join(" ");
                shown_play = Some(format!("{}  {kind}  {spaced}", t.seats[*owner].name));
                if bottom - y >= 5 && a.width >= 60 {
                    mid(f, a, y, format!("{name}  ·  {kind}"), self.muted);
                    self.cards(f, Rect::new(a.x, a.y + y + 1, a.width, 3), cards, None);
                    y += 3;
                } else {
                    let prefix = format!("{name}  {kind}  ");
                    let faces = if prefix.width() + spaced.width() <= a.width as usize {
                        spaced
                    } else {
                        ranks.concat()
                    };
                    let label = fit(&prefix, a.width as usize - faces.width());
                    f.render_widget(
                        Line::from(vec![
                            Span::raw(label).fg(self.muted),
                            Span::raw(faces).fg(self.text).bold(),
                        ])
                        .centered(),
                        row(a, y),
                    );
                }
            } else {
                mid(f, a, y, "—  自由出牌  —", self.accent);
            }
        } else {
            let title = if t.phase == Phase::Finished {
                format!("{}  ·  本局 {:+} 分", t.result, me.delta)
            } else {
                format!("等待开局  ·  {}/3 人入座", t.seats.len())
            };
            mid(f, a, y, title, self.accent);
        }
        y += 1;
        let mut hidden = false;
        for (i, msg) in t
            .log
            .iter()
            .rev()
            .filter(|msg| {
                if !hidden && shown_play.as_ref() == Some(*msg) {
                    hidden = true;
                    return false;
                }
                true
            })
            .take((bottom - y).min(6) as usize)
            .enumerate()
        {
            mid(
                f,
                a,
                bottom - 1 - i as u16,
                fit(msg, a.width as usize - 2),
                if i == 0 { self.text } else { self.muted },
            );
        }
    }

    fn short_seat(&self, f: &mut Frame, a: Rect, t: &Table, i: usize) {
        let turn = t.phase.active() && t.turn == i;
        paint(f, a, if turn { self.highlight } else { self.panel });
        let Some(s) = t.seats.get(i) else {
            mid(f, a, 0, "空座", self.muted);
            return;
        };
        let state = if t.phase.active() {
            format!("{}张", s.left)
        } else if s.ready {
            "已准备".to_string()
        } else {
            "未准备".to_string()
        };
        let extra = if a.width >= 34 && t.phase.active() {
            format!("  {}", s.status)
        } else {
            String::new()
        };
        let name = fit(
            &s.name,
            (a.width.saturating_sub(15 + extra.width() as u16)) as usize,
        );
        let arrow = if turn { "▶ " } else { "" };
        mid(
            f,
            a,
            0,
            format!("{arrow}{} {name}  {state}{extra}", role(t, i)),
            if turn { self.accent } else { self.text },
        );
    }

    fn short_hand(&self, f: &mut Frame, a: Rect, t: &Table, app: &App) {
        if t.hand.is_empty() {
            return;
        }
        let n = t.hand.len() as u16;
        let step = (a.width / n).min(6);
        let w = if step == 2 { 2 } else { step - 1 };
        // When only two columns per card fit, use the spare columns
        // after wide ranks so adjacent tens and jokers stay distinct.
        let extra = if step == 2 {
            t.hand.iter().filter(|c| c.label().width() == 2).count() as u16
        } else {
            0
        };
        let spaced = extra <= a.width - step * n;
        let mut x = a.x + (a.width - step * n).saturating_sub(extra) / 2;
        for (i, &c) in t.hand.iter().enumerate() {
            let cursor = app.cursor == i;
            let selected = app.selected.contains(&c);
            let card = Rect::new(x, a.y, w, a.height);
            x += step + u16::from(spaced && step == 2 && c.label().width() == 2);
            let face = Rect::new(card.x, card.y, w, if a.height == 3 { 2 } else { 1 });
            let bg = if selected {
                self.selected
            } else if cursor {
                self.cursor
            } else {
                self.card
            };
            let fg = if c.red() { SUIT_RED } else { INK };
            paint(f, face, bg);
            let mut spans = vec![Span::raw(c.label()).bold()];
            if face.height == 1 && w >= 3 && c.label().width() + c.suit().width() <= w as usize {
                spans.push(Span::raw(c.suit()));
            }
            let mut text = Line::from(spans).centered().fg(fg);
            if a.height == 1 && cursor {
                text = text.underlined();
            }
            f.render_widget(text, row(face, 0));
            if face.height == 2 {
                mid(f, face, 1, c.suit(), fg);
            }
            if a.height > 1 {
                let marker = match (cursor, selected) {
                    (true, true) => "▲✓",
                    (true, false) => "▲",
                    (false, true) => "✓",
                    _ => "",
                };
                mid(f, card, a.height - 1, marker, self.accent);
            }
        }
    }
}
