//! Line commands shared by the plain stdin client and the F6 console.
mod display;

use super::*;
use std::io::{BufRead, Write};

#[derive(Default)]
pub(super) struct Console {
    view: View,
    pub(super) scroll: u16,
}

#[derive(Default, PartialEq)]
enum View {
    #[default]
    Summary,
    Details,
    Help,
    Log,
}

// Keep the terminal in cooked mode. Network updates must arrive even while
// stdin is blocked waiting for a complete line.
pub fn run(mut conn: Connection, mut app: App, name: Option<String>) -> io::Result<()> {
    app.toggle_console();
    let (tx, lines) = mpsc::sync_channel(1);
    thread::spawn(move || {
        for line in io::stdin().lock().lines() {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    let mut out = io::stdout().lock();
    let mut previous = String::new();
    let mut pending = name.map(Action::Login);
    let mut refresh = pending.is_none();
    while !app.quit {
        // A piped script can submit several lines before the first snapshot
        // arrives. Wait for the server after sends, never after local commands.
        let event = if let Some(action) = pending.take() {
            conn.send(&action)?;
            Some(
                conn.events
                    .recv()
                    .map_err(|_| io::ErrorKind::UnexpectedEof)?,
            )
        } else {
            match conn.events.try_recv() {
                Ok(msg) => Some(msg),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(mpsc::TryRecvError::Disconnected) => {
                    return Err(io::ErrorKind::UnexpectedEof.into());
                }
            }
        };
        if let Some(event) = event {
            let event = event?;
            refresh |= match &event {
                Event::Error(_) => true,
                Event::Table(t) => {
                    !t.phase.active()
                        || t.turn == t.me
                        || t.mahjong
                            .as_ref()
                            .is_some_and(|m| m.can_exchange || !m.choices.is_empty())
                }
                Event::Lobby { .. } => true,
            };
            app.apply(event);
            app.reset_console();
        } else if !refresh {
            match lines.recv_timeout(Duration::from_millis(50)) {
                Ok(line) => {
                    pending = app.submit(&line?);
                    refresh = pending.is_none();
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => return Ok(()),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
            continue;
        }
        let text = app.console_text();
        if refresh || text != previous {
            // Avoid reprinting an unchanged hand and room info on every move.
            let mut old = previous.lines();
            for line in text.lines() {
                if refresh || old.next() != Some(line) {
                    writeln!(out, "{}", line.replace(char::is_control, ""))?;
                }
            }
            writeln!(out, ">")?;
            out.flush()?;
            previous = text;
        }
        refresh = false;
    }
    Ok(())
}

impl App {
    pub(super) fn reset_console(&mut self) {
        if let Some(c) = &mut self.minimal {
            *c = Console::default();
        }
    }

    pub(super) fn toggle_console(&mut self) {
        if self.minimal.take().is_none() {
            self.minimal = Some(Console::default());
            if self.mode == Mode::Chat {
                self.input.insert(0, '/');
                self.mode = Mode::Normal;
            } else if self.mode == Mode::Help {
                self.mode = Mode::Normal;
            }
        } else if !self.name.is_empty() {
            if self.table.is_some() && self.input.starts_with('/') {
                self.input.remove(0);
                self.input = self.input.chars().take(60).collect();
                self.mode = Mode::Chat;
            } else {
                self.input.clear();
            }
        }
    }

    pub(super) fn console_key(&mut self, key: Key) -> Option<Action> {
        let console = self.minimal.as_mut()?;
        match key {
            Key::Enter => {
                let line = std::mem::take(&mut self.input);
                return self.submit(&line);
            }
            Key::Esc => {
                self.input.clear();
                self.error.clear();
                self.mode = Mode::Normal;
                self.reset_console();
            }
            Key::Up | Key::PageUp => console.scroll = console.scroll.saturating_add(1),
            Key::Down | Key::PageDown => console.scroll = console.scroll.saturating_sub(1),
            Key::End => console.scroll = 0,
            _ => {
                self.edit(key, if self.name.is_empty() { 10 } else { 128 });
            }
        }
        None
    }

    fn submit(&mut self, line: &str) -> Option<Action> {
        self.error.clear();
        self.reset_console();
        let line = line.trim();
        let cmd = line.to_ascii_lowercase();
        if self.mode == Mode::Confirm {
            self.mode = Mode::Normal;
            return matches!(cmd.as_str(), "y" | "yes").then_some(Action::Leave);
        }
        if cmd == "?" || cmd == "help" && !self.name.is_empty() {
            self.minimal.as_mut()?.view = View::Help;
            return None;
        }
        if line.is_empty() {
            return None;
        }
        if self.name.is_empty() {
            return Some(Action::Login(line.to_owned()));
        }
        let cmd = cmd.as_str();
        if matches!(cmd, "s" | "status") {
            self.minimal.as_mut()?.view = View::Details;
            return None;
        }
        let Some(t) = self.table.as_ref() else {
            return match cmd {
                "q" | "quit" => self.lobby_key(Key::Char('q')),
                "1" | "2" | "3" | "4" if self.game.is_none() => {
                    self.lobby_key(Key::Char(cmd.chars().next()?))
                }
                "back" if self.game.is_some() => self.lobby_key(Key::Esc),
                "n" if self.game.is_some() => self.lobby_key(Key::Char('n')),
                _ => {
                    if let Ok(id) = cmd.parse::<Id>()
                        && self.rooms.iter().any(|r| r.id == id)
                    {
                        return Some(Action::Join(id));
                    }
                    self.error = "请选择游戏或输入列表中的房号，? 查看帮助".into();
                    None
                }
            };
        };
        match cmd {
            "log" => self.minimal.as_mut()?.view = View::Log,
            "leave" if t.phase.active() => self.mode = Mode::Confirm,
            "leave" => return Some(Action::Leave),
            _ if line.starts_with('/') => {
                let msg = line[1..].trim();
                if (1..=60).contains(&msg.chars().count()) {
                    return Some(Action::Chat(msg.into()));
                }
                self.error = "请在 / 后输入 1 至 60 个字".into();
            }
            _ => match self.game_command(cmd) {
                Ok(action) => return action,
                Err(msg) => self.error = msg.into(),
            },
        }
        None
    }

    fn game_command(&mut self, cmd: &str) -> Result<Option<Action>, &'static str> {
        let t = self.table.as_ref().unwrap();
        let action = if !t.phase.active() {
            match cmd {
                "r" => Action::Ready,
                "b" => Action::Fill,
                _ => return Err("r 准备，房主可用 b 管理机器人"),
            }
        } else if t.pool.is_some() {
            return Err("中八台球请按 F6 返回球桌操作");
        } else if let Some(m) = &t.mahjong {
            Action::Mahjong(mahjong_move(m, cmd)?)
        } else if t.turn != t.me {
            return Err("还没轮到你");
        } else if let Some(board) = &t.board {
            let (column, row) = cmd.split_at_checked(1).ok_or("请输入坐标，如 h8")?;
            let x = usize::from(column.as_bytes()[0].wrapping_sub(b'a'));
            let y = index(row, SIZE)
                .filter(|_| x < SIZE)
                .ok_or("坐标范围 A1 到 O15")?;
            if board.cells[y][x].is_some() {
                return Err("此处已有棋子");
            }
            self.point = (x, y);
            Action::Place(self.point)
        } else if t.phase == Phase::Bidding {
            match cmd {
                "0" | "1" | "2" | "3" => Action::Bid(cmd.as_bytes()[0] - b'0'),
                _ => return Err("输入 1 至 3 叫分，0 不叫"),
            }
        } else {
            match cmd {
                "p" | "0" => Action::Pass,
                "h" => {
                    self.hint();
                    return Ok(None);
                }
                "go" if !self.selected.is_empty() => {
                    Action::Play(self.selected.iter().copied().collect())
                }
                "go" => return Err("先输入 h 获取提示"),
                _ => Action::Play(cards(&t.hand, cmd)?),
            }
        };
        Ok(Some(action))
    }
}

fn cards(hand: &[Card], cmd: &str) -> Result<Vec<Card>, &'static str> {
    let mut available = hand.to_vec();
    let mut play = vec![];
    let mut chars = cmd.chars().filter(|c| !c.is_whitespace());
    while let Some(c) = chars.next() {
        let rank = match c {
            '3'..='9' => c as usize - '3' as usize,
            '1' if chars.next() == Some('0') => 7,
            't' => 7,
            'j' => 8,
            'q' => 9,
            'k' => 10,
            'a' => 11,
            '2' => 12,
            'x' | '小' => 13,
            'd' | '大' => 14,
            _ => return Err("按点数出牌，如 33 或 10JQKA，? 查看帮助"),
        };
        let i = available
            .iter()
            .position(|card| card.rank() == rank)
            .ok_or("手中没有这些牌")?;
        play.push(available.remove(i));
    }
    Ok(play)
}

fn index(s: &str, len: usize) -> Option<usize> {
    s.parse::<usize>().ok()?.checked_sub(1).filter(|&i| i < len)
}

fn mahjong_move(m: &MahjongView, cmd: &str) -> Result<MahjongMove, &'static str> {
    use MahjongMove::*;
    let pos = |s: &str| index(s, m.hand.len()).ok_or("请输入手牌序号，从 1 开始");
    if m.can_exchange {
        let parts: Vec<_> = cmd.split_whitespace().collect();
        let [a, b, c] = parts.as_slice() else {
            return Err("输入三个序号，空格分隔");
        };
        let ids = [pos(a)?, pos(b)?, pos(c)?];
        let tiles = ids.map(|i| m.hand[i]);
        if ids[0] == ids[1]
            || ids[0] == ids[2]
            || ids[1] == ids[2]
            || tiles.iter().any(|t| t.suit() != tiles[0].suit())
        {
            return Err("请选择三张不同的同花色手牌");
        }
        return Ok(Exchange(tiles));
    }
    if m.choices.is_empty() {
        return Err("请等待其他玩家");
    }
    let mv = match cmd {
        "1" | "2" | "3" if m.step == MahjongStep::Missing => Missing(cmd.as_bytes()[0] - b'1'),
        "h" => Win,
        "p" => Pong,
        "0" => Skip,
        "g" => {
            let mut kongs = m.choices.iter().filter(|mv| matches!(mv, Kong(_)));
            match (kongs.next(), kongs.next()) {
                (Some(&mv), None) => mv,
                _ => return Err("请用 g 加手牌序号指定可杠的牌"),
            }
        }
        _ if cmd.starts_with('g') => Kong(m.hand[pos(cmd[1..].trim())?]),
        _ if m.step == MahjongStep::Discard => Discard(m.hand[pos(cmd)?]),
        _ => return Err("请按当前提示操作"),
    };
    m.choices
        .contains(&mv)
        .then_some(mv)
        .ok_or("当前不能这样操作，请按提示选择")
}
