mod billiards;
mod gomoku;
mod mahjong;
use rand::{Rng, seq::SliceRandom};
use shared::*;
use std::time::{Duration, Instant};

pub type Check = Result<(), &'static str>;

struct Player {
    id: Option<Id>,
    seat: Seat,
    cards: Vec<Card>,
    plays: usize,
}

impl Player {
    fn new(id: Option<Id>, name: String) -> Self {
        let seat = Seat {
            name,
            bot: id.is_none(),
            ready: id.is_none(),
            left: 0,
            score: 0,
            delta: 0,
            status: String::new(),
        };
        Self {
            id,
            seat,
            cards: vec![],
            plays: 0,
        }
    }
}

pub struct Room {
    id: Id,
    board: Option<Board>,
    pool: Option<billiards::Round>,
    mahjong: Option<mahjong::Round>,
    players: Vec<Player>,
    phase: Phase,
    turn: usize,
    deadline: Instant,
    bids: usize,
    bid: u8,
    leader: usize,
    landlord: Option<usize>,
    kitty: Vec<Card>,
    last: Option<(usize, Vec<Card>)>,
    multiplier: i32,
    result: String,
    log: Vec<String>,
}

impl Room {
    pub fn new(id: Id, host: Id, name: String, game: Game) -> Self {
        Self {
            id,
            board: (game == Game::Gomoku).then(Board::default),
            pool: (game == Game::Pool).then(billiards::Round::default),
            mahjong: match game {
                Game::Mahjong(rule) => Some(mahjong::Round::new(rule)),
                _ => None,
            },
            players: vec![Player::new(Some(host), name)],
            phase: Phase::Waiting,
            turn: 0,
            deadline: Instant::now(),
            bids: 0,
            bid: 0,
            leader: 0,
            landlord: None,
            kitty: vec![],
            last: None,
            multiplier: 1,
            result: String::new(),
            log: vec![
                match game {
                    Game::Landlord => "房间已创建，三人准备后自动发牌",
                    Game::Gomoku => "两人准备后开局，黑棋先手",
                    Game::Pool => "双人中八，两人准备后开球",
                    Game::Mahjong(_) => "四人准备后开局，无癞子，可碰杠不可吃",
                }
                .into(),
            ],
        }
    }
    fn game(&self) -> Game {
        if self.pool.is_some() {
            Game::Pool
        } else if self.board.is_some() {
            Game::Gomoku
        } else if let Some(m) = &self.mahjong {
            Game::Mahjong(m.rule)
        } else {
            Game::Landlord
        }
    }
    pub fn listing(&self) -> Listing {
        Listing {
            id: self.id,
            game: self.game(),
            host: self.players[0].seat.name.clone(),
            seats: self.players.len(),
            phase: self.phase,
        }
    }
    pub fn members(&self) -> impl Iterator<Item = (usize, Id)> + '_ {
        self.players
            .iter()
            .enumerate()
            .filter_map(|(i, p)| p.id.map(|id| (i, id)))
    }
    pub fn view(&self, me: usize) -> Table {
        Table {
            id: self.id,
            board: self.board.clone(),
            pool: self.pool.as_ref().map(|p| p.state.clone()),
            mahjong: self.mahjong.as_ref().map(|m| m.view(me)),
            me,
            phase: self.phase,
            turn: self.turn,
            seconds: self
                .deadline
                .saturating_duration_since(Instant::now())
                .as_millis()
                .div_ceil(1000) as u64,
            seats: self
                .players
                .iter()
                .enumerate()
                .map(|(i, p)| Seat {
                    left: self
                        .mahjong
                        .as_ref()
                        .map_or(p.cards.len(), |m| m.hands[i].len()),
                    ..p.seat.clone()
                })
                .collect(),
            landlord: self.landlord,
            bid: self.bid,
            multiplier: self.multiplier,
            hand: self.players[me].cards.clone(),
            kitty: if self.landlord.is_some() {
                self.kitty.clone()
            } else {
                vec![]
            },
            last: self.last.clone(),
            result: self.result.clone(),
            log: self.log.clone(),
        }
    }
    fn note(&mut self, s: String) {
        if self.log.len() >= 24 {
            self.log.remove(0);
        }
        self.log.push(s);
    }
    pub fn join(&mut self, id: Id, name: String) -> Check {
        if self.phase.active() || self.players.len() >= self.game().capacity() {
            return Err("房间已满或正在对局");
        }
        self.note(format!("{name} 加入房间"));
        self.players.push(Player::new(Some(id), name));
        Ok(())
    }
    pub fn leave(&mut self, id: Id) {
        let Some(i) = self.players.iter().position(|p| p.id == Some(id)) else {
            return;
        };
        let name = self.players.remove(i).seat.name;
        self.players.retain(|p| p.id.is_some());
        let reason = if self.phase.active() {
            "，本局中止，不计分"
        } else {
            ""
        };
        self.note(format!("{name} 已离开{reason}"));
        self.reset();
        for p in &mut self.players {
            p.seat.ready = false;
        }
    }
    fn reset(&mut self) {
        if let Some(p) = &mut self.pool {
            *p = billiards::Round::default();
        }
        if let Some(m) = &mut self.mahjong {
            *m = mahjong::Round::new(m.rule);
        }
        if let Some(board) = &mut self.board {
            *board = Board::default();
        }
        self.phase = Phase::Waiting;
        self.turn = 0;
        self.bids = 0;
        self.bid = 0;
        self.multiplier = 1;
        self.landlord = None;
        self.kitty.clear();
        self.last = None;
        self.result.clear();
        for p in &mut self.players {
            p.cards.clear();
            p.seat.delta = 0;
            p.seat.status.clear();
            p.plays = 0;
        }
    }
    fn deal(&mut self) {
        self.reset();
        let mut deck: Vec<_> = (0..54).map(Card).collect();
        let mut rng = rand::rng();
        deck.shuffle(&mut rng);
        for p in &mut self.players {
            p.cards = deck.split_off(deck.len() - 17);
            p.cards.sort_unstable();
        }
        self.kitty = deck;
        self.phase = Phase::Bidding;
        self.turn = rng.random_range(0..3);
        self.note(format!("开始叫分，{} 先叫", self.name(self.turn)));
    }
    fn name(&self, i: usize) -> &str {
        &self.players[i].seat.name
    }
    fn arm(&mut self) {
        if self.phase.active() {
            self.deadline = Instant::now()
                + if self
                    .mahjong
                    .as_ref()
                    .is_some_and(|m| m.automatic() || self.players[self.turn].seat.bot)
                {
                    Duration::from_millis(600)
                } else if self.players[self.turn].id.is_none() {
                    Duration::from_millis(950)
                } else {
                    Duration::from_secs(45)
                };
        }
    }
    pub fn act(&mut self, i: usize, action: Action) -> Check {
        match action {
            Action::Chat(s) => {
                let s = s.trim();
                if s.is_empty() || s.chars().count() > 60 || s.chars().any(char::is_control) {
                    return Err("请输入 1 至 60 字");
                }
                self.note(format!("{}  ›  {s}", self.name(i)));
                return Ok(());
            }
            Action::Ready | Action::Fill if !self.phase.active() => {
                let capacity = self.game().capacity();
                if action == Action::Fill {
                    if i != 0 {
                        return Err("只有房主可以管理机器人");
                    }
                    if self.players.iter().any(|p| p.seat.bot) {
                        self.players.retain(|p| !p.seat.bot);
                        self.reset();
                        for player in &mut self.players {
                            player.seat.ready = false;
                        }
                        self.note("机器人已离开，等待好友加入".into());
                        return Ok(());
                    }
                    if self.players.len() == capacity {
                        return Err("房间已满");
                    }
                    while self.players.len() < capacity {
                        let name = ["小满·机", "阿七·机", "冬青·机"][self.players.len() - 1];
                        self.players.push(Player::new(None, name.into()));
                    }
                    self.note("机器人已入座".into());
                } else {
                    let s = &mut self.players[i].seat;
                    s.ready = !s.ready;
                }
                if self.players.len() == capacity && self.players.iter().all(|p| p.seat.ready) {
                    match self.game() {
                        Game::Landlord => self.deal(),
                        Game::Gomoku => self.start_gomoku(),
                        Game::Pool => self.start_pool(),
                        Game::Mahjong(_) => self.start_mahjong(),
                    }
                }
            }
            Action::Mahjong(mv) if self.mahjong.is_some() && self.phase == Phase::Playing => {
                self.play_mahjong(i, mv)?;
                return Ok(());
            }
            _ if self.mahjong.is_some() => return Err("当前阶段不能这样操作"),
            _ if i != self.turn => return Err("还没轮到你"),
            action if self.pool.is_some() => return self.pool_action(action),
            Action::Place(point) if self.board.is_some() && self.phase == Phase::Playing => {
                self.place(i, point)?;
            }
            _ if self.board.is_some() => return Err("当前阶段不能这样操作"),
            Action::Bid(value) if self.phase == Phase::Bidding => self.call(i, value)?,
            Action::Play(cards) if self.phase == Phase::Playing => self.play(i, cards)?,
            Action::Pass if self.phase == Phase::Playing => {
                let Some((owner, _)) = &self.last else {
                    return Err("首出不能过牌");
                };
                self.turn = (i + 1) % 3;
                if *owner == self.turn {
                    self.last = None;
                    for p in &mut self.players {
                        p.seat.status.clear();
                    }
                } else {
                    self.players[i].seat.status = "不出".into();
                }
                self.note(format!("{} 不出", self.name(i)));
            }
            _ => return Err("当前阶段不能这样操作"),
        }
        self.arm();
        Ok(())
    }
    fn call(&mut self, i: usize, value: u8) -> Check {
        if value > 3 || value != 0 && value <= self.bid {
            return Err("请叫更高的分数，或按 0 不叫");
        }
        if value != 0 {
            self.leader = i;
            self.bid = value;
        }
        let status = if value == 0 {
            "不叫".into()
        } else {
            format!("叫 {value} 分")
        };
        self.note(format!("{} {status}", self.name(i)));
        self.players[i].seat.status = status;
        self.bids += 1;
        self.turn = (i + 1) % 3;
        if self.bids == 3 || value == 3 {
            if self.bid == 0 {
                self.note("无人叫分，重新发牌".into());
                self.deal();
            } else {
                self.phase = Phase::Playing;
                self.turn = self.leader;
                self.landlord = Some(self.leader);
                let hand = &mut self.players[self.leader].cards;
                hand.extend_from_slice(&self.kitty);
                hand.sort_unstable();
                for p in &mut self.players {
                    p.seat.status.clear();
                }
                self.note(format!("{} 成为地主，获得三张底牌", self.name(self.leader)));
            }
        }
        Ok(())
    }
    fn play(&mut self, i: usize, mut cards: Vec<Card>) -> Check {
        let play = classify(&cards).ok_or("牌型无效，请重新选择")?;
        if !cards.iter().all(|c| self.players[i].cards.contains(c)) {
            return Err("手中没有这些牌");
        }
        if let Some((_, last)) = &self.last
            && !play.beats(classify(last).unwrap())
        {
            return Err("所选牌不能压过桌面");
        }
        cards.sort_unstable();
        let player = &mut self.players[i];
        player.cards.retain(|c| !cards.contains(c));
        player.plays += 1;
        player.seat.status = play.kind.label().into();
        if play.kind.explosive() {
            self.multiplier *= 2;
        }
        let ranks = cards
            .iter()
            .map(|c| c.label())
            .collect::<Vec<_>>()
            .join(" ");
        self.note(format!("{}  {}  {ranks}", self.name(i), play.kind.label()));
        self.last = Some((i, cards));
        if self.players[i].cards.is_empty() {
            self.finish(i);
        } else {
            self.turn = (i + 1) % 3;
        }
        Ok(())
    }
    fn finish(&mut self, winner: usize) {
        let landlord = self.landlord.unwrap();
        let won = winner == landlord;
        let bonus = if won
            && self
                .players
                .iter()
                .enumerate()
                .all(|(i, p)| i == landlord || p.plays == 0)
        {
            " · 春天"
        } else if !won && self.players[landlord].plays == 1 {
            " · 反春"
        } else {
            ""
        };
        if !bonus.is_empty() {
            self.multiplier *= 2;
        }
        let points = self.bid as i32 * self.multiplier * if won { 1 } else { -1 };
        for (i, p) in self.players.iter_mut().enumerate() {
            p.seat.delta = if i == landlord { points * 2 } else { -points };
            p.seat.score += p.seat.delta;
            p.seat.ready = p.id.is_none();
        }
        self.phase = Phase::Finished;
        self.result = format!("{}获胜{bonus}", if won { "地主" } else { "农民" });
        self.note(format!("{} 率先出完，{}", self.name(winner), self.result));
    }
    pub fn tick(&mut self, now: Instant) -> bool {
        if self.pool.as_ref().is_some_and(|p| p.state.moving()) {
            return self.roll_pool(now);
        }
        if !self.phase.active() || now < self.deadline {
            return false;
        }
        let i = self.turn;
        let bot = self.players[i].id.is_none();
        let action = if let Some(p) = &self.pool {
            billiards::choose(&p.state, i)
        } else if let Some(m) = &self.mahjong {
            Action::Mahjong(m.choose())
        } else if let Some(board) = &self.board {
            Action::Place(gomoku::choose(board, i))
        } else if self.phase == Phase::Bidding {
            Action::Bid(if bot && self.bid == 0 { 1 } else { 0 })
        } else if !bot && self.last.is_some() {
            Action::Pass
        } else {
            let target = self.last.as_ref().and_then(|(_, v)| classify(v));
            hints(&self.players[i].cards, target)
                .into_iter()
                .next()
                .map_or(Action::Pass, Action::Play)
        };
        if !bot && !self.mahjong.as_ref().is_some_and(|m| m.automatic()) {
            self.note(format!("{} 超时，自动操作", self.name(i)));
        }
        self.act(i, action).is_ok()
    }
}

#[cfg(test)]
mod tests;
