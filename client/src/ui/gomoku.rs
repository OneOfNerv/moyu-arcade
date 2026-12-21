use super::*;

const WIDTH: u16 = 4 + 2 * SIZE as u16;
const WOOD: Color = Color::Rgb(239, 205, 155);
const GRID: Color = Color::Rgb(108, 75, 43);

impl Palette {
    pub(super) fn gomoku(&self, f: &mut Frame, app: &App, a: Rect, t: &Table, b: &Board) {
        let me = &t.seats[t.me];
        let playing = t.phase == Phase::Playing;
        let state = match t.phase {
            Phase::Finished => format!("{}  {:+} 分", t.result, me.delta),
            Phase::Playing => {
                let turn = if t.turn == t.me {
                    "你的回合"
                } else {
                    "等待对手"
                };
                let seconds = t.seconds.saturating_sub(app.received.elapsed().as_secs());
                format!("{turn}  {seconds}s")
            }
            _ if t.seats.len() == 1 => "等待加入".into(),
            _ => "等待准备".into(),
        };
        paint(f, row(a, 0), self.panel);
        f.render_widget(
            Line::from(vec![
                tag(&format!("五子棋 #{}", t.id), INK, CLAY),
                Span::raw(if t.me == b.black {
                    "  我执黑棋  "
                } else {
                    "  我执白棋  "
                })
                .fg(self.text),
                Span::raw(state).fg(self.accent).bold(),
            ])
            .centered(),
            row(a, 0),
        );

        let body = center(
            Rect::new(a.x, a.y + 1, a.width, a.height - 3),
            76,
            SIZE as u16 + 1,
        );
        let left = WIDTH + if body.width >= 60 { 3 } else { 1 };
        let side = Rect::new(body.x + left, body.y, body.width - left, body.height);
        self.grid(f, body, b, app.point);
        self.players(f, side, t, b);

        let last = b.last.map(coordinate).unwrap_or_else(|| "—".into());
        let mut prompt = if playing {
            format!("光标 {}    上一手 {last}", coordinate(app.point))
        } else if me.ready {
            "已准备，等待对手".into()
        } else if t.phase == Phase::Finished {
            "按 Enter 再来一局，交换黑白".into()
        } else if t.seats.len() == 1 {
            "邀请好友加入，或按 B 添加机器人".into()
        } else {
            "双方按 Enter 准备，黑棋先行".into()
        };
        if body.height < 4
            && let Some(chat) = t.log.last().filter(|s| s.contains("  ›  "))
        {
            prompt = fit(&format!("{prompt}  {chat}"), a.width as usize);
        }
        mid(f, a, a.height - 2, prompt, self.accent);
        let keys = if playing {
            if a.width >= 64 {
                "方向键 移动|Enter 落子|L 上一手|/ 聊天|? 帮助|Q 离开"
            } else {
                "↑↓←→ 移动|Enter 落子|L 上一手|? 帮助|Q 离开"
            }
        } else if t.me == 0 && (t.seats.len() == 1 || t.seats[1].bot) {
            "Enter 准备/取消|B 机器人|/ 聊天|? 帮助|Q 离开"
        } else {
            "Enter 准备/取消|/ 聊天|? 帮助|Q 离开"
        };
        self.shortcuts(f, row(a, a.height - 1), keys);
    }

    fn players(&self, f: &mut Frame, a: Rect, t: &Table, b: &Board) {
        let step = if a.height >= 8 { 3 } else { 1 };
        for i in 0..2 {
            let y = i as u16 * step;
            let active = t.phase.active() && t.turn == i;
            let color = if active { self.accent } else { self.text };
            paint(
                f,
                row(a, y),
                if active { self.highlight } else { self.panel },
            );
            let name = t.seats.get(i).map_or("待加入", |s| s.name.as_str());
            let label = format!(
                "{}  {}",
                b.stone(i).label(),
                fit(name, a.width as usize - 6)
            );
            mid(f, a, y, label, color);
            if step > 1
                && let Some(s) = t.seats.get(i)
            {
                let state = if t.phase.active() {
                    if active { "落子中" } else { "等待" }
                } else if s.ready {
                    "已准备"
                } else {
                    "未准备"
                };
                mid(f, a, y + 1, format!("{state}  {}分", s.score), self.muted);
            }
        }
        let start = 2 * step;
        if a.height > start + 2 {
            mid(f, a, start, "近期动态", self.accent);
        }
        let count = a.height.saturating_sub(start + 1);
        for (n, msg) in t.log.iter().rev().take(count as usize).enumerate() {
            mid(
                f,
                a,
                a.height - 1 - n as u16,
                fit(msg, a.width as usize),
                if n == 0 { self.text } else { self.muted },
            );
        }
    }

    fn grid(&self, f: &mut Frame, a: Rect, b: &Board, cursor: Point) {
        let rows = (a.height as usize).min(SIZE);
        let start = cursor.1.saturating_sub(rows / 2).min(SIZE - rows);
        let top = a.y + a.height - rows as u16;
        if rows < a.height as usize {
            let columns = (0..SIZE)
                .map(|x| format!("{} ", (b'A' + x as u8) as char))
                .collect::<String>();
            f.render_widget(
                Line::from(columns).fg(self.muted),
                Rect::new(a.x + 4, a.y, WIDTH - 4, 1),
            );
        }
        let winning = b.winning_line();
        for y in start..start + rows {
            let line = Rect::new(a.x, top + (y - start) as u16, WIDTH, 1);
            let mut spans = vec![
                Span::raw(format!("{:>2} ", y + 1))
                    .fg(self.muted)
                    .bg(self.canvas),
            ];
            for x in 0..SIZE {
                spans.push(Span::raw(if x == 0 { " " } else { "─" }));
                let symbol = match b.cells[y][x] {
                    Some(Stone::Black) => "●",
                    Some(Stone::White) => "○",
                    None if cursor == (x, y) => "+",
                    None => intersection(x, y),
                };
                let mut node = Span::raw(symbol);
                if b.cells[y][x].is_some() {
                    node = node.fg(INK).bold();
                }
                if winning.contains(&(x, y)) || b.last == Some((x, y)) {
                    node = node.bg(CLAY);
                } else if cursor == (x, y) {
                    node = node.fg(INK).bg(self.cursor).bold();
                }
                spans.push(node);
            }
            spans.push(Span::raw(" "));
            if cursor.1 == y {
                let bracket = |s| Span::raw(s).fg(INK).bg(self.cursor).bold();
                spans[1 + 2 * cursor.0] = bracket("[");
                spans[3 + 2 * cursor.0] = bracket("]");
            }
            f.render_widget(Line::from(spans).fg(GRID).bg(WOOD), line);
        }
    }
}

fn intersection(x: usize, y: usize) -> &'static str {
    const END: usize = SIZE - 1;
    match (x, y) {
        (0, 0) => "┌",
        (END, 0) => "┐",
        (0, END) => "└",
        (END, END) => "┘",
        (0, _) => "├",
        (END, _) => "┤",
        (_, 0) => "┬",
        (_, END) => "┴",
        (3 | 11, 3 | 11) | CENTER => "╋",
        _ => "┼",
    }
}
