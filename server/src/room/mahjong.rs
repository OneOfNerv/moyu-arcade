mod scoring;
#[cfg(test)]
mod tests;
use super::*;
use MahjongMove::{Kong, Pong, Skip, Win};
use MahjongStep::*;
use scoring::points;

#[derive(Clone, Copy)]
struct Offer {
    from: usize,
    tile: Tile,
    upgrade: bool,
    wins_only: bool,
    claimed: bool,
    next: usize,
}

pub(super) struct Round {
    pub(super) rule: MahjongRule,
    pub(super) hands: [Vec<Tile>; 4],
    seats: [MahjongSeat; 4],
    wall: Vec<Tile>,
    dealer: usize,
    turn: usize,
    step: MahjongStep,
    exchanges: [Option<[Tile; 3]>; 4],
    drawn: Option<Tile>,
    offer: Option<Offer>,
    delta: [i32; 4],
    result: String,
    notes: Vec<String>,
}

fn remove(hand: &mut Vec<Tile>, tile: Tile) {
    hand.remove(hand.iter().position(|&t| t == tile).unwrap());
}

impl Round {
    pub(super) fn new(rule: MahjongRule) -> Self {
        Self {
            rule,
            hands: Default::default(),
            seats: Default::default(),
            wall: vec![],
            dealer: 0,
            turn: 0,
            step: Discard,
            exchanges: [None; 4],
            drawn: None,
            offer: None,
            delta: [0; 4],
            result: String::new(),
            notes: vec![],
        }
    }

    fn deal(&mut self, dealer: usize) {
        self.dealer = dealer;
        self.wall = (0..self.rule.kinds()).flat_map(|n| [Tile(n); 4]).collect();
        self.wall.shuffle(&mut rand::rng());
        for hand in &mut self.hands {
            *hand = self.wall.split_off(self.wall.len() - 13);
            hand.sort_unstable();
        }
        if self.rule == MahjongRule::BloodFlow {
            self.step = Exchange;
            self.notes.push("换三张 · 选三张同花色的牌".into());
        } else {
            self.draw(dealer);
        }
    }

    fn pending(&self, i: usize) -> bool {
        match self.step {
            Exchange => self.exchanges[i].is_none(),
            Missing => self.seats[i].missing.is_none(),
            _ => self.turn == i,
        }
    }

    pub(super) fn view(&self, me: usize) -> MahjongView {
        let mut seats = self.seats.clone();
        for (i, seat) in seats.iter_mut().enumerate() {
            if i != me {
                if self.step == Missing {
                    seat.missing = None;
                }
                for (kind, tile) in &mut seat.melds {
                    if *kind == Meld::Concealed {
                        *tile = Tile(0);
                    }
                }
            }
        }
        MahjongView {
            rule: self.rule,
            step: self.step,
            dealer: self.dealer,
            seats,
            wall: self.wall.len(),
            hand: self.hands[me].clone(),
            drawn: self.drawn.filter(|_| self.turn == me),
            offer: self.offer.map(|o| (o.from, o.tile)),
            can_exchange: self.step == Exchange && self.pending(me),
            choices: self.choices(me),
        }
    }

    fn choices(&self, i: usize) -> Vec<MahjongMove> {
        let hand = &self.hands[i];
        let seat = &self.seats[i];
        if !self.result.is_empty() || hand.is_empty() || !self.pending(i) {
            return vec![];
        }
        match self.step {
            Exchange => vec![],
            Missing => (0..3).map(MahjongMove::Missing).collect(),
            Claim => {
                let mut moves = self.claims(i, self.offer.unwrap());
                moves.push(Skip);
                moves
            }
            Discard => {
                let mut moves = vec![];
                if self.drawn.is_some() && points(hand, seat, None).is_some() {
                    moves.push(Win);
                }
                if !seat.wins.is_empty() {
                    moves.push(MahjongMove::Discard(self.drawn.unwrap()));
                    return moves;
                }
                let must_clear = hand.iter().any(|t| Some(t.suit()) == seat.missing);
                for &t in hand {
                    if must_clear && Some(t.suit()) != seat.missing {
                        continue;
                    }
                    if moves.contains(&MahjongMove::Discard(t)) {
                        continue;
                    }
                    if !must_clear
                        && self.drawn.is_some()
                        && !self.wall.is_empty()
                        && (hand.iter().filter(|&&x| x == t).count() == 4
                            || seat.melds.contains(&(Meld::Pong, t)))
                    {
                        moves.push(Kong(t));
                    }
                    moves.push(MahjongMove::Discard(t));
                }
                moves
            }
        }
    }

    fn claims(&self, i: usize, o: Offer) -> Vec<MahjongMove> {
        let seat = &self.seats[i];
        let hand = &self.hands[i];
        if Some(o.tile.suit()) == seat.missing {
            return vec![];
        }
        if o.wins_only {
            return if points(hand, seat, Some(o.tile)).is_some() {
                vec![Win]
            } else {
                vec![]
            };
        }
        if !seat.wins.is_empty() || self.wall.is_empty() {
            return vec![];
        }
        match hand.iter().filter(|&&t| t == o.tile).count() {
            3 => vec![Pong, Kong(o.tile)],
            2 => vec![Pong],
            _ => vec![],
        }
    }

    fn prepare(&mut self, i: usize, mv: MahjongMove) -> Check {
        if !self.pending(i) {
            return Err("已提交，请等待其他玩家");
        }
        match (self.step, mv) {
            (Exchange, MahjongMove::Exchange(tiles)) => {
                let mut hand = self.hands[i].clone();
                for tile in tiles {
                    if tile.suit() != tiles[0].suit() || !hand.contains(&tile) {
                        return Err("请选择手中三张同花色的牌");
                    }
                    remove(&mut hand, tile);
                }
                self.exchanges[i] = Some(tiles);
            }
            (Missing, MahjongMove::Missing(s)) if s < 3 => self.seats[i].missing = Some(s),
            _ => return Err("请按提示换牌或定缺"),
        }
        if let Some(next) = (0..4).find(|&j| self.pending(j)) {
            self.turn = next;
        } else if self.step == Exchange {
            let shift = rand::rng().random_range(1..=3);
            for (j, hand) in self.hands.iter_mut().enumerate() {
                for t in self.exchanges[j].unwrap() {
                    remove(hand, t);
                }
                hand.extend(self.exchanges[(j + 4 - shift) % 4].unwrap());
                hand.sort_unstable();
            }
            self.notes.push(format!(
                "已将三张牌传给{}，请定缺",
                ["下家", "对家", "上家"][shift - 1]
            ));
            self.step = Missing;
            self.turn = 0;
        } else {
            self.notes.push("定缺完成，庄家先出".into());
            self.draw(self.dealer);
        }
        Ok(())
    }

    fn draw(&mut self, i: usize) {
        self.offer = None;
        self.step = Discard;
        self.turn = i;
        self.drawn = self.wall.pop();
        if let Some(t) = self.drawn {
            self.hands[i].push(t);
        } else {
            self.result = if self.seats.iter().all(|s| s.wins.is_empty()) {
                "牌墙摸完 · 流局".into()
            } else {
                "牌墙摸完 · 血流到底".into()
            };
        }
    }

    fn offer(&mut self, from: usize, tile: Tile, upgrade: bool) {
        self.drawn = None;
        self.step = Claim;
        self.offer = Some(Offer {
            from,
            tile,
            upgrade,
            wins_only: true,
            claimed: false,
            next: 1,
        });
        self.advance();
    }

    // Offer wins in seat order before allowing any pong or kong. A claimed
    // discard can pay several winners, but is only removed from the river once.
    fn advance(&mut self) {
        let mut o = self.offer.unwrap();
        loop {
            while o.next < 4 {
                let i = (o.from + o.next) % 4;
                o.next += 1;
                if !self.claims(i, o).is_empty() {
                    self.offer = Some(o);
                    self.turn = i;
                    return;
                }
            }
            if o.claimed || o.upgrade || !o.wins_only {
                break;
            }
            o.wins_only = false;
            o.next = 1;
        }
        if o.upgrade && !o.claimed {
            let meld = self.seats[o.from]
                .melds
                .iter_mut()
                .find(|m| **m == (Meld::Pong, o.tile))
                .unwrap();
            meld.0 = Meld::Kong;
            self.pay(o.from, None, 1);
            self.draw(o.from);
        } else {
            self.draw((o.from + 1) % 4);
        }
    }

    fn pay(&mut self, winner: usize, payer: Option<usize>, amount: i32) {
        for i in 0..4 {
            if i != winner && payer.is_none_or(|p| p == i) {
                self.delta[i] -= amount;
                self.delta[winner] += amount;
            }
        }
    }

    fn win(&mut self, i: usize) {
        let extra = self.offer.map(|o| o.tile);
        let value = points(&self.hands[i], &self.seats[i], extra).unwrap();
        let tile = extra.or(self.drawn).unwrap();
        let kind = match self.offer {
            None => "自摸",
            Some(o) if o.upgrade => "抢杠胡",
            Some(_) => "胡",
        };
        self.pay(i, self.offer.map(|o| o.from), value);
        self.seats[i].wins.push(tile);
        let gain = if extra.is_none() { value * 3 } else { value };
        let note = format!("{}家{kind} {} +{gain}", WINDS[i], tile.label());
        self.notes.push(note.clone());
        if let Some(o) = &mut self.offer {
            if !o.claimed && !o.upgrade {
                self.seats[o.from].river.pop();
            }
            o.claimed = true;
        }
        if self.rule == MahjongRule::PushDown {
            self.result = note;
            self.offer = None;
        } else if extra.is_some() {
            self.advance();
        } else {
            // Lock the thirteen-tile wait. A self-drawn winning tile is spent.
            self.hands[i].pop();
            self.draw((i + 1) % 4);
        }
    }

    fn play(&mut self, i: usize, mv: MahjongMove) -> Check {
        if matches!(self.step, Exchange | Missing) {
            return self.prepare(i, mv);
        }
        if i != self.turn {
            return Err("还没轮到你");
        }
        if !self.choices(i).contains(&mv) {
            return Err("操作无效，请先打缺门牌或按提示操作");
        }
        let wind = WINDS[i];
        match mv {
            MahjongMove::Discard(tile) => {
                remove(&mut self.hands[i], tile);
                self.hands[i].sort_unstable();
                self.seats[i].river.push(tile);
                self.notes.push(format!("{wind}家 打出 {}", tile.label()));
                self.offer(i, tile, false);
            }
            Win => self.win(i),
            Skip => self.advance(),
            Pong | Kong(_) if self.offer.is_some() => {
                let o = self.offer.take().unwrap();
                self.seats[o.from].river.pop();
                let (kind, count, label) = if mv == Pong {
                    (Meld::Pong, 2, "碰")
                } else {
                    (Meld::Kong, 3, "明杠")
                };
                for _ in 0..count {
                    remove(&mut self.hands[i], o.tile);
                }
                self.seats[i].melds.push((kind, o.tile));
                self.notes
                    .push(format!("{wind}家 {label} {}", o.tile.label()));
                if mv == Pong {
                    self.step = Discard;
                } else {
                    self.pay(i, Some(o.from), 2);
                    self.draw(i);
                }
            }
            Kong(tile) => {
                let upgrade = self.seats[i].melds.contains(&(Meld::Pong, tile));
                for _ in 0..if upgrade { 1 } else { 4 } {
                    remove(&mut self.hands[i], tile);
                }
                self.hands[i].sort_unstable();
                if upgrade {
                    self.notes.push(format!("{wind}家 补杠 {}", tile.label()));
                    self.offer(i, tile, true);
                } else {
                    self.seats[i].melds.push((Meld::Concealed, tile));
                    self.notes.push(format!("{wind}家 暗杠"));
                    self.pay(i, None, 2);
                    self.draw(i);
                }
            }
            _ => unreachable!(),
        }
        Ok(())
    }

    pub(super) fn automatic(&self) -> bool {
        self.step == Discard
            && !self.seats[self.turn].wins.is_empty()
            && !self.choices(self.turn).contains(&Win)
    }

    // Keep pairs and connected tiles. Only inspect our own hand and legal actions.
    pub(super) fn choose(&self) -> MahjongMove {
        let i = self.turn;
        let hand = &self.hands[i];
        let strength = |t: Tile| {
            hand.iter()
                .map(|x| {
                    if *x == t {
                        5
                    } else if t.0 < 27 && x.suit() == t.suit() {
                        match t.0.abs_diff(x.0) {
                            1 => 3,
                            2 => 1,
                            _ => 0,
                        }
                    } else {
                        0
                    }
                })
                .sum::<usize>()
        };
        if matches!(self.step, Exchange | Missing) {
            let suit = (0..3)
                .map(|s| (s, hand.iter().filter(|t| t.suit() == s).count()))
                .filter(|&(_, n)| self.step == Missing || n >= 3)
                .min_by_key(|&(_, n)| n)
                .unwrap()
                .0;
            if self.step == Missing {
                return MahjongMove::Missing(suit);
            }
            let mut tiles: Vec<_> = hand.iter().copied().filter(|t| t.suit() == suit).collect();
            tiles.sort_by_key(|t| strength(*t));
            return MahjongMove::Exchange([tiles[0], tiles[1], tiles[2]]);
        }
        let choices = self.choices(i);
        if choices.contains(&Win) {
            return Win;
        }
        if let Some(&mv) = choices.iter().find(|m| matches!(m, Kong(_))) {
            return mv;
        }
        if choices.contains(&Pong) {
            return Pong;
        }
        choices
            .into_iter()
            .min_by_key(|m| match m {
                MahjongMove::Discard(t) => strength(*t),
                _ => usize::MAX,
            })
            .unwrap()
    }
}

impl Room {
    pub(super) fn start_mahjong(&mut self) {
        let dealer = if self.phase == Phase::Finished {
            (self.mahjong.as_ref().unwrap().dealer + 1) % 4
        } else {
            0
        };
        self.reset();
        self.phase = Phase::Playing;
        self.note(format!("{}坐庄 · 无癞子", self.name(dealer)));
        self.mahjong.as_mut().unwrap().deal(dealer);
        self.sync_mahjong();
    }

    pub(super) fn play_mahjong(&mut self, i: usize, mv: MahjongMove) -> Check {
        let round = self.mahjong.as_mut().unwrap();
        let step = round.step;
        round.play(i, mv)?;
        // Submissions in the same preparation stage share one deadline.
        let rearm = step != round.step
            || !matches!(step, Exchange | Missing)
            || self.players[self.turn].seat.bot != self.players[round.turn].seat.bot;
        self.sync_mahjong();
        if rearm {
            self.arm();
        }
        Ok(())
    }

    fn sync_mahjong(&mut self) {
        let m = self.mahjong.as_mut().unwrap();
        self.turn = m.turn;
        self.result = m.result.clone();
        if !m.result.is_empty() {
            self.phase = Phase::Finished;
        }
        for (i, p) in self.players.iter_mut().enumerate() {
            p.seat.delta = m.delta[i];
            if self.phase == Phase::Finished {
                p.seat.score += p.seat.delta;
                p.seat.ready = p.seat.bot;
            }
        }
        let notes = std::mem::take(&mut m.notes);
        for note in notes {
            self.note(note);
        }
    }
}
