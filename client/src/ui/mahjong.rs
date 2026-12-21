use super::*;
use MahjongMove::*;

fn prompt(m: &MahjongView, app: &App, t: &Table) -> (String, String) {
    if !t.phase.active() {
        let status = if t.phase == Phase::Finished {
            format!(
                "{}   本局 {:+}   总分 {}",
                t.result, t.seats[t.me].delta, t.seats[t.me].score
            )
        } else {
            format!("等待开局   {}/4 人   无癞子 · 可碰杠不吃", t.seats.len())
        };
        return (status, "Enter 准备|B 机器人|/ 聊天|? 帮助|Q 离开".into());
    }
    let choices = &m.choices;
    if m.can_exchange {
        return (
            format!("换三张   已选 {}/3 · 请选择同花色", app.exchange.len()),
            "←→ 移动|空格 选择|Enter 换牌|? 帮助|Q 离开".into(),
        );
    }
    if m.step == MahjongStep::Missing && !choices.is_empty() {
        return (
            "定缺 · 先打完选定花色的牌".into(),
            "1 万|2 筒|3 条|? 帮助|Q 离开".into(),
        );
    }
    if choices.is_empty() {
        let msg = match m.step {
            MahjongStep::Exchange => "已选好，等待其他玩家换牌".into(),
            MahjongStep::Missing => "已定缺，等待其他玩家".into(),
            _ => format!(
                "等待{}家 {} 行动",
                WINDS[t.turn],
                fit(&t.seats[t.turn].name, 12)
            ),
        };
        return (msg, "←→ 看牌|/ 聊天|? 帮助|Q 离开".into());
    }
    let mut keys = vec![];
    if choices.contains(&Win) {
        keys.push("H 胡");
    }
    if choices.contains(&Pong) {
        keys.push("P 碰");
    }
    let kongs: Vec<_> = choices
        .iter()
        .filter_map(|mv| {
            if let Kong(x) = mv {
                Some(x.label())
            } else {
                None
            }
        })
        .collect();
    if !kongs.is_empty() {
        keys.push("G 杠");
    }
    let msg = if let Some((from, tile)) = m.offer {
        keys.push("0 过");
        format!("{}家 {}   请选择操作", WINDS[from], tile.label())
    } else {
        keys.extend(["←→ 移动", "Enter 出牌"]);
        let mut s = format!("你的回合   选中 {}", m.hand[app.cursor].label());
        if choices.contains(&Win) {
            s.push_str("   可自摸");
        }
        if !kongs.is_empty() {
            s.push_str(&format!("   可杠 {}", kongs.join(" ")));
        }
        let seat = &m.seats[t.me];
        if !seat.wins.is_empty() {
            s.push_str("   已锁牌");
        } else if let Some(n) = seat.missing
            && m.hand.iter().any(|tile| tile.suit() == n)
        {
            s.push_str(&format!("   先打{}", SUITS[n as usize]));
        }
        s
    };
    keys.extend(["? 帮助", "Q 离开"]);
    (msg, keys.join("|"))
}

impl Palette {
    pub(super) fn mahjong(&self, f: &mut Frame, app: &App, a: Rect, t: &Table, m: &MahjongView) {
        let active = t.phase.active();
        let mine = &m.seats[t.me];
        let time = t.seconds.saturating_sub(app.received.elapsed().as_secs());
        let mut header = vec![
            tag(m.rule.label(), INK, CLAY),
            Span::raw(format!(" #{}  我{}", t.id, WINDS[t.me])).fg(self.text),
        ];
        if active {
            if let Some(n) = mine.missing {
                header.push(Span::raw(format!(" 缺{}", SUITS[n as usize])).fg(self.accent));
            }
            header.push(Span::raw(format!(" 余{}  {time}s", m.wall)).fg(self.text));
            if a.width >= 62 {
                header.push(
                    Span::raw(format!(
                        "  胡{}次 {:+}",
                        mine.wins.len(),
                        t.seats[t.me].delta
                    ))
                    .fg(self.accent),
                );
            }
        } else {
            header.push(
                Span::raw(format!("  {}  {}/4", t.phase.label(), t.seats.len())).fg(self.muted),
            );
        }
        paint(f, row(a, 0), self.panel);
        f.render_widget(Line::from(header), row(a, 0));
        let (msg, keys) = prompt(m, app, t);
        let status = row(a, a.height - 2);
        paint(f, status, self.highlight);
        mid(f, status, 0, fit(&msg, a.width as usize), self.accent);
        self.shortcuts(f, row(a, a.height - 1), &keys);

        let tall = a.height >= 11 && a.width >= 58;
        let hand_height = if !active {
            0
        } else if tall {
            3
        } else {
            1
        };
        let end = a.height - 2 - hand_height;
        if active {
            self.tiles(f, app, m, Rect::new(a.x, a.y + end, a.width, hand_height));
        }
        let framed = end >= 16 && a.width >= 64;
        let mut y = if framed { 2 } else { 1 };
        let body = if framed {
            let height = if t.phase == Phase::Waiting { 6 } else { 10 };
            self.panel(f, Rect::new(a.x, a.y + 1, a.width, height), self.edge);
            Rect::new(a.x + 2, a.y, a.width - 4, a.height)
        } else {
            a
        };
        if end >= 6 {
            let rivers = end >= 12 && t.phase != Phase::Waiting;
            for (i, wind) in WINDS.iter().enumerate() {
                let me = i == t.me;
                let seat = &m.seats[i];
                let area = row(body, y);
                if me {
                    paint(f, area, self.panel);
                }
                let turn = active
                    && i == t.turn
                    && !matches!(m.step, MahjongStep::Exchange | MahjongStep::Missing);
                let arrow = if turn { "▸" } else { " " };
                let dealer = if m.dealer == i { "庄" } else { "  " };
                let name = if me {
                    if framed {
                        format!("我·{}", fit(&t.seats[i].name, 5))
                    } else {
                        "我".to_owned()
                    }
                } else {
                    t.seats.get(i).map_or("空位".into(), |p| fit(&p.name, 8))
                };
                let mut info = format!(
                    "{arrow}{wind}{dealer} {name}{}",
                    " ".repeat(9 - name.width())
                );
                if let Some(p) = t.seats.get(i) {
                    let ready = if p.ready { "已准备" } else { "未准备" };
                    if active {
                        let lack = seat
                            .missing
                            .map_or(String::new(), |n| format!("缺{} ", SUITS[n as usize]));
                        info.push_str(&format!(
                            "{:2}张 {lack}胡{} {:+} ",
                            p.left,
                            seat.wins.len(),
                            p.delta
                        ));
                        for &(kind, tile) in &seat.melds {
                            let label = match kind {
                                Meld::Pong => "碰",
                                Meld::Kong => "杠",
                                Meld::Concealed => "暗杠",
                            };
                            let value = if !me && kind == Meld::Concealed {
                                ""
                            } else {
                                tile.label()
                            };
                            info.push_str(&format!("{label}{value} "));
                        }
                    } else {
                        if t.phase == Phase::Finished {
                            info.push_str(&format!("胡{}次 {:+}  ", seat.wins.len(), p.delta));
                        }
                        info.push_str(&format!("总分 {}   {ready}", p.score));
                    }
                }
                let fg = if turn || me { self.accent } else { self.text };
                if !seat.wins.is_empty() && info.width() + 10 <= body.width as usize {
                    let wins = seat
                        .wins
                        .iter()
                        .map(|t| t.label())
                        .collect::<Vec<_>>()
                        .join(" ");
                    info.push_str(&format!("   胡牌 {wins}"));
                }
                f.render_widget(Line::from(fit(&info, body.width as usize)).fg(fg), area);
                y += 1;
                if rivers {
                    let cap = (body.width as usize - 10) / 4;
                    let tiles = seat
                        .river
                        .iter()
                        .skip(seat.river.len().saturating_sub(cap))
                        .map(|tile| tile.label())
                        .collect::<Vec<_>>()
                        .join(" ");
                    f.render_widget(
                        Line::from(format!("  牌河   {tiles}")).fg(self.muted),
                        row(body, y),
                    );
                    y += 1;
                }
            }
        } else if !active {
            let names = t
                .seats
                .iter()
                .map(|s| format!("{}{}", fit(&s.name, 6), if s.ready { "✓" } else { "·" }))
                .collect::<Vec<_>>()
                .join(" ");
            mid(f, a, y, names, self.text);
            y += 1;
        }
        if framed {
            y += 1;
            if t.phase == Phase::Waiting {
                let hint = match m.rule {
                    MahjongRule::PushDown => "136 张 · 含风牌和箭牌，首家胡牌即结算",
                    MahjongRule::BloodFlow => "108 张 · 换三张后定缺，胡后锁牌，可反复胡牌",
                };
                mid(f, a, y + 1, hint, self.accent);
                mid(
                    f,
                    a,
                    y + 2,
                    "房主按 B 补齐空位，所有真人准备后开局",
                    self.muted,
                );
                y += 4;
            }
        }
        if end > y {
            let count = ((end - y) as usize).min(7).min(t.log.len());
            for (j, note) in t.log.iter().rev().take(count).enumerate() {
                let area = row(a, end - j as u16 - 1);
                if j == 0 {
                    paint(f, area, self.inset);
                }
                mid(
                    f,
                    area,
                    0,
                    fit(note, a.width as usize),
                    if j == 0 { self.text } else { self.muted },
                );
            }
        }
    }

    fn tiles(&self, f: &mut Frame, app: &App, m: &MahjongView, a: Rect) {
        let w = if a.width >= 72 { 4 } else { 3 };
        let gap = u16::from(a.width >= 58);
        let n = m.hand.len() as u16;
        let drawn = m.drawn.is_some();
        let split = |i: usize| {
            i > 0 && ((drawn && i + 1 == m.hand.len()) || m.hand[i - 1].suit() != m.hand[i].suit())
        };
        let mut extra = (0..m.hand.len()).filter(|&i| split(i)).count() as u16;
        let free = a.width - (w + gap) * n + gap;
        let group_suits = extra <= free;
        if !group_suits {
            extra = u16::from(drawn);
        }
        let mut x = a.x + (free - extra) / 2;
        for (i, &tile) in m.hand.iter().enumerate() {
            let cursor = app.cursor == i;
            let selected = app.exchange.contains(&i);
            if (group_suits && split(i)) || (!group_suits && drawn && i + 1 == m.hand.len()) {
                x += 1;
            }
            let area = Rect::new(x, a.y, w, a.height);
            let bg = if selected {
                self.selected
            } else if cursor {
                self.cursor
            } else {
                self.card
            };
            let fg = match tile.suit() {
                0 => SUIT_RED,
                1 => Color::Rgb(22, 48, 89),
                2 => Color::Rgb(10, 64, 44),
                _ => INK,
            };
            let label = tile.label();
            let style = Style::new().fg(fg).bg(bg).bold();
            if a.height == 1 {
                let text = Line::from(label)
                    .style(if cursor { style.underlined() } else { style })
                    .centered();
                paint(f, area, bg);
                f.render_widget(text, area);
            } else {
                let face = Rect::new(x, a.y + u16::from(!cursor), w, 2);
                paint(f, face, bg);
                let (number, suit) = if tile.0 < 27 {
                    label.split_at(1)
                } else {
                    ("", label)
                };
                for (j, s) in [number, suit].iter().enumerate() {
                    f.render_widget(Line::from(*s).style(style).centered(), row(face, j as u16));
                }
                if cursor || selected {
                    mid(
                        f,
                        area,
                        if cursor { 2 } else { 0 },
                        if selected { "✓" } else { "▲" },
                        self.accent,
                    );
                }
            }
            x += w + gap;
        }
    }
}
