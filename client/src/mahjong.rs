use super::*;
use MahjongMove::*;

pub(super) fn valid(t: &Table, m: &MahjongView) -> bool {
    let valid_tile = |tile: &Tile| tile.0 < m.rule.kinds();
    t.board.is_none()
        && t.hand.is_empty()
        && t.phase != Phase::Bidding
        && (t.phase == Phase::Waiting || (t.seats.len() == 4 && !m.hand.is_empty()))
        && m.dealer < t.seats.len()
        && m.wall <= 136
        && m.hand.len() <= 14
        && m.hand.iter().all(valid_tile)
        && m.drawn.as_ref().is_none_or(valid_tile)
        && m.offer.is_none_or(|(i, tile)| i < 4 && valid_tile(&tile))
        && m.seats.iter().all(|s| {
            s.missing.is_none_or(|n| n < 3)
                && s.melds.len() <= 4
                && s.melds.iter().all(|(_, tile)| valid_tile(tile))
                && s.river.iter().chain(&s.wins).all(valid_tile)
        })
        && m.choices.iter().all(|mv| match mv {
            Kong(tile) | Discard(tile) => valid_tile(tile),
            Missing(s) => *s < 3,
            Exchange(_) => false,
            _ => true,
        })
}

impl App {
    pub(super) fn mahjong_key(&mut self, key: Key) -> Option<Action> {
        let table = self.table.as_ref()?;
        let m = table.mahjong.as_ref()?;
        if !table.phase.active() {
            return None;
        }
        let tile = *m.hand.get(self.cursor)?;
        let mv = match key {
            Key::Left | Key::Char('a') => {
                self.cursor = self.cursor.saturating_sub(1);
                return None;
            }
            Key::Right | Key::Char('d') => {
                self.cursor = (self.cursor + 1).min(m.hand.len() - 1);
                return None;
            }
            Key::Home => {
                self.cursor = 0;
                return None;
            }
            Key::End => {
                self.cursor = m.hand.len() - 1;
                return None;
            }
            Key::Char(' ') if m.can_exchange => {
                if !self.exchange.remove(&self.cursor) {
                    if self.exchange.len() >= 3
                        || self
                            .exchange
                            .iter()
                            .any(|&j| m.hand[j].suit() != tile.suit())
                    {
                        self.error = "换三张须选同一花色，空格可取消".into();
                    } else {
                        self.exchange.insert(self.cursor);
                    }
                }
                return None;
            }
            Key::Enter if m.can_exchange => {
                let tiles: Vec<_> = self.exchange.iter().map(|&j| m.hand[j]).collect();
                if let Ok(three) = tiles.try_into() {
                    return Some(Action::Mahjong(Exchange(three)));
                }
                self.error = "请用空格选三张同花色的牌".into();
                return None;
            }
            Key::Char(c @ '1'..='3') => Missing(c as u8 - b'1'),
            Key::Char('h') => Win,
            Key::Char('p') => Pong,
            Key::Char('g') => {
                let mut kongs = m.choices.iter().filter(|mv| matches!(mv, Kong(_)));
                match (kongs.next(), kongs.next()) {
                    (Some(&mv), None) => mv,
                    _ => Kong(tile),
                }
            }
            Key::Char('0') | Key::Char(' ') if m.step == MahjongStep::Claim => Skip,
            Key::Enter if m.step == MahjongStep::Discard => Discard(tile),
            _ => return None,
        };
        if m.choices.contains(&mv) {
            return Some(Action::Mahjong(mv));
        }
        self.error = match mv {
            Discard(_) if !m.seats[table.me].wins.is_empty() => "胡后锁牌，只能打出摸到的牌",
            Discard(_) if table.turn == table.me => "请先打完定缺的花色",
            Kong(_) => "请移到可杠的牌再按 G",
            _ => "当前不能这样操作",
        }
        .into();
        None
    }
}
