use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
pub enum MahjongRule {
    PushDown,
    BloodFlow,
}

impl MahjongRule {
    pub fn label(self) -> &'static str {
        match self {
            Self::PushDown => "推倒胡",
            Self::BloodFlow => "四川血流到底",
        }
    }

    pub fn kinds(self) -> u8 {
        match self {
            Self::PushDown => 34,
            Self::BloodFlow => 27,
        }
    }
}

pub const SUITS: [&str; 3] = ["万", "筒", "条"];
pub const WINDS: [&str; 4] = ["东", "南", "西", "北"];

#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Tile(pub u8);

impl Tile {
    pub fn suit(self) -> u8 {
        self.0 / 9
    }

    pub fn label(self) -> &'static str {
        const LABELS: [&str; 34] = [
            "1万", "2万", "3万", "4万", "5万", "6万", "7万", "8万", "9万", "1筒", "2筒", "3筒",
            "4筒", "5筒", "6筒", "7筒", "8筒", "9筒", "1条", "2条", "3条", "4条", "5条", "6条",
            "7条", "8条", "9条", "东", "南", "西", "北", "中", "发", "白",
        ];
        LABELS.get(self.0 as usize).copied().unwrap_or("?")
    }
}

#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
pub enum MahjongMove {
    Exchange([Tile; 3]),
    Missing(u8),
    Discard(Tile),
    Pong,
    Kong(Tile),
    Win,
    Skip,
}

#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
pub enum MahjongStep {
    Exchange,
    Missing,
    Discard,
    Claim,
}

#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
pub enum Meld {
    Pong,
    Kong,
    Concealed,
}

#[derive(Debug, Default, Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct MahjongSeat {
    pub missing: Option<u8>,
    pub melds: Vec<(Meld, Tile)>,
    pub river: Vec<Tile>,
    pub wins: Vec<Tile>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct MahjongView {
    pub rule: MahjongRule,
    pub step: MahjongStep,
    pub dealer: usize,
    pub wall: usize,
    pub hand: Vec<Tile>,
    pub drawn: Option<Tile>,
    pub seats: [MahjongSeat; 4],
    pub offer: Option<(usize, Tile)>,
    // Exchange accepts any three owned tiles of the same suit.
    pub can_exchange: bool,
    pub choices: Vec<MahjongMove>,
}
