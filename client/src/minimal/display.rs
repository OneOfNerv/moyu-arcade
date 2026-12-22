use super::*;

impl App {
    pub(crate) fn console_text(&self) -> String {
        let view = &self.minimal.as_ref().unwrap().view;
        let mut lines = vec![];
        if *view == View::Help {
            lines.push("输入命令后回车，空行刷新，s 详情".into());
            if self.table.is_some() {
                lines.push("b 机器人  r 准备/取消  /内容 聊天  log 记录  leave 离开".into());
                lines.push(match self.game {
                    Some(Game::Gomoku) => "坐标落子，如 h8。s 查看棋盘，X 黑 O 白",
                    Some(Game::Pool) => "中八台球请按 F6 返回球桌操作",
                    Some(Game::Mahjong(_)) => "序号打牌，换牌如 1 2 3。定缺 1万 2筒 3条\np 碰  g 杠（多种时用 g 序号）  h 胡  0 过",
                    _ => "0-3 叫分。按点数出牌，如 33、10JQKA、xd（小王大王）\nh 循环提示  go 出已选牌  p 过牌",
                }.into());
            } else {
                lines.push(
                    "输入昵称登录，1-4 选游戏，n 建房或输入房号加入\nback 换游戏，q 退出大厅"
                        .into(),
                );
            }
        } else if self.name.is_empty() {
            lines.push("输入昵称登录 (1-10 字)  ? 帮助".into());
        } else if let Some(t) = self.table.as_deref() {
            if *view == View::Log {
                lines.extend(t.log.iter().cloned());
            } else {
                table(&mut lines, t, self, *view == View::Details);
            }
        } else if let Some(game) = self.game {
            lines.push(format!("{}  {} 在线", game.label(), self.online));
            for r in &self.rooms {
                lines.push(format!(
                    "{}  {}  {}/{}  {}",
                    r.id,
                    r.host,
                    r.seats,
                    game.capacity(),
                    r.phase.label()
                ));
            }
            lines.push("n 建房  输入房号加入  back 返回  q 退出".into());
        } else {
            lines.push(format!(
                "{}  {} 在线  ? 帮助  q 退出",
                self.name, self.online
            ));
            lines.push("1 斗地主  2 五子棋  3 推倒胡  4 四川血流到底".into());
        }
        if !self.error.is_empty() {
            lines.push(format!("! {}", self.error));
        }
        if self.mode == Mode::Confirm {
            lines.push("离开将中止本局，输入 y 确认，其他输入取消".into());
        }
        lines.join("\n")
    }
}

fn table(lines: &mut Vec<String>, t: &Table, app: &App, details: bool) {
    if let Some(note) = t.log.last() {
        lines.push(note.clone());
    }
    if !t.phase.active() || details {
        let players = t
            .seats
            .iter()
            .enumerate()
            .map(|(i, seat)| {
                let me = if i == t.me { "*" } else { "" };
                let ready = if seat.ready && !t.phase.active() {
                    "已准备"
                } else {
                    ""
                };
                format!(
                    "{me}{} {}分({:+}){ready}",
                    seat.name, seat.score, seat.delta
                )
            })
            .collect::<Vec<_>>()
            .join("  ");
        lines.push(format!("#{} {}  {players}", t.id, t.phase.label()));
        if t.phase == Phase::Finished {
            lines.push(t.result.clone());
        }
    }
    if t.phase != Phase::Waiting {
        if let Some(p) = &t.pool {
            lines.push(format!("中八台球 · {} · F6 返回球桌", p.group(t.me)));
        } else if let Some(b) = &t.board {
            if details {
                lines.push("   ABCDEFGHIJKLMNO".into());
                for (y, row) in b.cells.iter().enumerate() {
                    let cells: String = row
                        .iter()
                        .map(|s| match s {
                            None => '.',
                            Some(Stone::Black) => 'X',
                            Some(Stone::White) => 'O',
                        })
                        .collect();
                    lines.push(format!("{:2} {cells}", y + 1));
                }
            }
            let mine = if b.black == t.me { "黑 X" } else { "白 O" };
            let last = b.last.map_or_else(|| "-".into(), coordinate);
            lines.push(format!("我执{mine}  上手 {last}  s 棋盘  输入坐标如 H8"));
        } else if let Some(m) = &t.mahjong {
            mahjong(lines, t, m, details);
        } else {
            let seats = t
                .seats
                .iter()
                .enumerate()
                .map(|(i, seat)| {
                    let role = if Some(i) == t.landlord { "地主" } else { "" };
                    format!("{role}{}({})", seat.name, seat.left)
                })
                .collect::<Vec<_>>()
                .join(" ");
            lines.push(format!("{seats}  底分{} x{}", t.bid, t.multiplier));
            if !t.kitty.is_empty() {
                lines.push(format!(
                    "底牌 {}  {}",
                    ranks(&t.kitty),
                    t.last.as_ref().map_or_else(
                        || "自由出牌".into(),
                        |(i, v)| format!("跟 {} {}", t.seats[*i].name, ranks(v))
                    )
                ));
            }
            lines.push(format!("手牌 {}", ranks(&t.hand)));
            if !app.selected.is_empty() {
                lines.push(format!("已选 {}  go 打出", ranks(app.selected.iter())));
            }
        }
    }
    if !t.phase.active() {
        lines.push("r 准备/取消  b 机器人  / 聊天  leave 离开  ? 帮助".into());
        return;
    }
    let seconds = t.seconds.saturating_sub(app.received.elapsed().as_secs());
    let action = if let Some(p) = &t.pool {
        if p.moving() {
            lines.push("球滚动中".into());
            return;
        }
        if t.turn == t.me {
            "F6 返回球桌".into()
        } else {
            String::new()
        }
    } else if let Some(m) = &t.mahjong {
        mahjong_prompt(m)
    } else if t.me != t.turn {
        String::new()
    } else if t.phase == Phase::Bidding {
        "1-3 叫分  0 不叫".into()
    } else if t.board.is_some() {
        "落子".into()
    } else {
        "按点数出牌  h 提示  p 过".into()
    };
    if action.is_empty() {
        lines.push(format!("等待 {}  {seconds}s", t.seats[t.turn].name));
    } else {
        lines.push(format!("轮到你 {seconds}s  {action}"));
    }
}

fn ranks<'a>(cards: impl IntoIterator<Item = &'a Card>) -> String {
    cards
        .into_iter()
        .map(|c| c.label())
        .collect::<Vec<_>>()
        .join(" ")
}

fn mahjong(lines: &mut Vec<String>, t: &Table, m: &MahjongView, details: bool) {
    let missing = |s: &MahjongSeat| {
        s.missing
            .map_or(String::new(), |n| format!("缺{}", SUITS[n as usize]))
    };
    if details {
        for (i, seat) in m.seats.iter().enumerate() {
            let mut info = format!("{} {} {}", WINDS[i], t.seats[i].name, missing(seat));
            for &(kind, tile) in &seat.melds {
                info += match kind {
                    Meld::Pong => " 碰",
                    Meld::Kong => " 杠",
                    Meld::Concealed => " 暗杠",
                };
                if kind != Meld::Concealed || i == t.me {
                    info += tile.label();
                }
            }
            for tile in &seat.wins {
                info += &format!(" 胡{}", tile.label());
            }
            lines.push(info);
            lines.push(format!(
                "牌河 {}",
                seat.river
                    .iter()
                    .map(|t| t.label())
                    .collect::<Vec<_>>()
                    .join(" ")
            ));
        }
    }
    let mut info = format!(
        "我{} {}  庄{}  余{}",
        WINDS[t.me],
        missing(&m.seats[t.me]),
        WINDS[m.dealer],
        m.wall
    );
    if let Some(tile) = m.drawn {
        info += &format!("  摸{}", tile.label());
    }
    if let Some((i, tile)) = m.offer {
        info += &format!("  {}家出{}", WINDS[i], tile.label());
    }
    lines.push(info);
    for (row, tiles) in m.hand.chunks(7).enumerate() {
        lines.push(
            tiles
                .iter()
                .enumerate()
                .map(|(i, tile)| format!("{}:{}", row * 7 + i + 1, tile.label()))
                .collect::<Vec<_>>()
                .join(" "),
        );
    }
}

fn mahjong_prompt(m: &MahjongView) -> String {
    use MahjongMove::*;
    if m.can_exchange {
        return "换三张 同花色序号如 1 2 3".into();
    }
    if m.step == MahjongStep::Missing && !m.choices.is_empty() {
        return "定缺 1万 2筒 3条".into();
    }
    let mut actions = vec![];
    let mut discards = vec![];
    for mv in &m.choices {
        match mv {
            Win => actions.push("h 胡".into()),
            Pong => actions.push("p 碰".into()),
            Skip => actions.push("0 过".into()),
            Kong(t) => {
                if let Some(i) = m.hand.iter().position(|tile| tile == t) {
                    actions.push(format!("g {} 杠{}", i + 1, t.label()));
                }
            }
            Discard(t) => discards.push(t.label()),
            _ => {}
        }
    }
    if !discards.is_empty() {
        if m.hand.iter().all(|t| discards.contains(&t.label())) {
            actions.push("输入序号打牌".into());
        } else {
            actions.push(format!("按序号打 {}", discards.join(" ")));
        }
    }
    actions.join("  ")
}
