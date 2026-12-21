use serde::{Deserialize, Serialize};

/// 0..52 in rank-major order, then black and red joker.
#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Card(pub u8);
impl Card {
    pub fn rank(self) -> usize {
        match self.0 {
            52 => 13,
            53 => 14,
            x => x as usize / 4,
        }
    }
    pub fn label(self) -> &'static str {
        [
            "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K", "A", "2", "小", "大",
        ][self.rank()]
    }
    pub fn suit(self) -> &'static str {
        if self.0 >= 52 {
            "王"
        } else {
            ["♠", "♥", "♣", "♦"][self.0 as usize % 4]
        }
    }
    pub fn red(self) -> bool {
        self.0 % 2 == 1
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Single,
    Pair,
    Triple,
    ThreeOne,
    ThreePair,
    Straight,
    Pairs,
    Plane,
    PlaneSingles,
    PlanePairs,
    FourSingles,
    FourPairs,
    Bomb,
    Rocket,
}
impl Kind {
    pub fn label(self) -> &'static str {
        use Kind::*;
        match self {
            Single => "单张",
            Pair => "对子",
            Triple => "三张",
            ThreeOne => "三带一",
            ThreePair => "三带二",
            Straight => "顺子",
            Pairs => "连对",
            Plane => "飞机",
            PlaneSingles => "飞机带单",
            PlanePairs => "飞机带对",
            FourSingles => "四带二",
            FourPairs => "四带两对",
            Bomb => "炸弹",
            Rocket => "王炸",
        }
    }
    pub fn explosive(self) -> bool {
        matches!(self, Self::Bomb | Self::Rocket)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Play {
    pub kind: Kind,
    high: usize,
    len: usize,
}
impl Play {
    pub fn beats(self, other: Self) -> bool {
        use Kind::*;
        if self.kind == other.kind {
            return self.len == other.len && self.high > other.high;
        }
        self.kind == Rocket || (self.kind == Bomb && other.kind != Rocket)
    }
}

pub fn classify(cards: &[Card]) -> Option<Play> {
    use Kind::*;
    let n = cards.len();
    if !(1..=20).contains(&n) {
        return None;
    }
    let mut counts = [0usize; 15];
    let mut seen = 0u64;
    for &card in cards {
        if card.0 >= 54 || seen & (1 << card.0) != 0 {
            return None;
        }
        seen |= 1 << card.0;
        counts[card.rank()] += 1;
    }
    let make = |kind, high| Some(Play { kind, high, len: n });
    if n == 2 && counts[13] + counts[14] == 2 {
        return make(Rocket, 14);
    }
    let low = counts.iter().position(|&v| v > 0)?;
    let high = counts.iter().rposition(|&v| v > 0)?;
    if low == high {
        return make([Single, Pair, Triple, Bomb][n - 1], high);
    }
    let pairs = counts.iter().filter(|&&v| v == 2).count();
    if let Some(i) = counts.iter().position(|&v| v == 4) {
        match n {
            6 => return make(FourSingles, i),
            8 if pairs == 2 => return make(FourPairs, i),
            _ => {}
        }
    }
    if high < 12 {
        let run = &counts[low..=high];
        if run.len() >= 5 && run.iter().all(|&v| v == 1) {
            return make(Straight, high);
        }
        if run.len() >= 3 && run.iter().all(|&v| v == 2) {
            return make(Pairs, high);
        }
    }
    // A run of triples may not donate its fourth cards as wings.
    for unit in 3..=5 {
        if !n.is_multiple_of(unit) {
            continue;
        }
        let size = n / unit;
        let limit = if size == 1 { 13 } else { 12 };
        for end in (size..=limit).rev() {
            if !counts[end - size..end].iter().all(|&v| v == 3) {
                continue;
            }
            let kind = match (unit, size) {
                (3, 1) => Triple,
                (3, _) => Plane,
                (4, 1) => ThreeOne,
                (4, _) => PlaneSingles,
                (5, 1) if pairs == 1 => ThreePair,
                (5, _) if pairs == size => PlanePairs,
                _ => continue,
            };
            return make(kind, end - 1);
        }
    }
    None
}

/// One inexpensive set of wings per body. Both the UI and bots use this
/// generator, but the server checks submitted plays independently.
pub fn hints(hand: &[Card], target: Option<Play>) -> Vec<Vec<Card>> {
    let mut ranks: [Vec<Card>; 15] = Default::default();
    for &c in hand {
        ranks[c.rank()].push(c);
    }
    let mut options = Vec::new();
    let mut add = |mut v: Vec<Card>| {
        let Some(p) = classify(&v) else {
            return;
        };
        if target.is_some_and(|t| !p.beats(t)) {
            return;
        }
        v.sort_unstable();
        let split_bomb = v.iter().any(|c| {
            ranks[c.rank()].len() == 4 && v.iter().filter(|x| x.rank() == c.rank()).count() < 4
        });
        options.push((
            (
                v.len() != hand.len(),
                p.kind.explosive(),
                split_bomb,
                20 - v.len(),
                p.high,
            ),
            v,
        ));
    };
    if !ranks[13].is_empty() && !ranks[14].is_empty() {
        add(vec![Card(52), Card(53)]);
    }
    for start in 0..15 {
        for width in 1..=4 {
            let mut body = Vec::new();
            for (end, group) in ranks.iter().enumerate().skip(start) {
                let size = end + 1 - start;
                if group.len() < width || (size > 1 && (end >= 12 || width == 4)) {
                    break;
                }
                body.extend_from_slice(&group[..width]);
                if size > 1 && (width == 1 && size < 5 || width == 2 && size < 3) {
                    continue;
                }
                add(body.clone());
                if width < 3 {
                    continue;
                }
                let wings = if width == 4 { 2 } else { size };
                for unit in 1..=2 {
                    let mut rest: Vec<_> = ranks
                        .iter()
                        .enumerate()
                        .filter(|(i, g)| !(start..=end).contains(i) && g.len() >= unit)
                        .map(|(_, g)| g)
                        .collect();
                    rest.sort_by_key(|g| g.len());
                    let mut v = body.clone();
                    for g in rest {
                        if v.len() == body.len() + unit * wings {
                            break;
                        }
                        let take = if unit == 2 {
                            2
                        } else {
                            (body.len() + wings - v.len()).min(g.len())
                        };
                        v.extend_from_slice(&g[..take]);
                    }
                    if v.len() == body.len() + unit * wings {
                        add(v);
                    }
                }
            }
        }
    }
    options.sort_by_key(|x| x.0);
    options.into_iter().map(|(_, v)| v).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cards(s: &str) -> Vec<Card> {
        let mut used = [0; 15];
        s.chars()
            .map(|c| {
                let i = "34567890JQKA2xy".find(c).unwrap();
                let id = (i * 4).min(52) + used[i] + usize::from(i == 14);
                used[i] += 1;
                Card(id as u8)
            })
            .collect()
    }
    #[test]
    fn patterns_and_hints() {
        use Kind::*;
        for (s, k) in [
            ("3", Single),
            ("99", Pair),
            ("222", Triple),
            ("KKKx", ThreeOne),
            ("33322", ThreePair),
            ("0JQKA", Straight),
            ("445566", Pairs),
            ("333444", Plane),
            ("44455577", PlaneSingles),
            ("4445556677", PlanePairs),
            ("9999xy", FourSingles),
            ("44445566", FourPairs),
            ("2222", Bomb),
            ("xy", Rocket),
        ] {
            let hand = cards(s);
            assert_eq!(classify(&hand).unwrap().kind, k);
            assert_eq!(hints(&hand, None)[0], hand, "{s}");
        }
        for s in [
            "",
            "3333A",
            "3456",
            "JQKA2",
            "AA22",
            "AAA222",
            "33344445",
            "3334445567",
            "44445555",
        ] {
            assert_eq!(classify(&cards(s)), None, "{s}");
        }
        assert!(classify(&[Card(0), Card(0)]).is_none());
        assert!(classify(&[Card(255)]).is_none());
    }
    #[test]
    fn comparison_and_responses() {
        let p = |s| classify(&cards(s)).unwrap();
        assert!(p("xy").beats(p("2222")));
        assert!(!p("2222").beats(p("xy")));
        assert!(p("3333").beats(p("22")));
        assert!(!p("456789").beats(p("34567")));
        assert!(!p("AA").beats(p("3")));
        let t = p("44455567");
        let options = hints(&cards("333366677789xy"), Some(t));
        assert_eq!(options.len(), 3);
        assert!(options.iter().all(|v| classify(v).unwrap().beats(t)));
    }
}
