mod gomoku;
mod mahjong;
pub mod pool;
mod rules;
pub use gomoku::*;
pub use mahjong::*;
pub use rules::*;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::io::{self, BufRead, Read, Write};

pub const ADDRESS: &str = "127.0.0.1:9527";
pub type Id = u32;

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
pub enum Action {
    Login(String),
    Create,
    CreateGomoku,
    CreatePool,
    PutCue(u16, u16),
    Shoot { dx: i16, dy: i16, power: u8 },
    CreateMahjong(MahjongRule),
    Mahjong(MahjongMove),
    Place(Point),
    Join(Id),
    Leave,
    Ready,
    Fill,
    Bid(u8),
    Play(Vec<Card>),
    Pass,
    Chat(String),
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum Event {
    Lobby {
        name: String,
        rooms: Vec<Listing>,
        online: usize,
    },
    Table(Box<Table>),
    Error(String),
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Listing {
    pub id: Id,
    pub game: Game,
    pub host: String,
    pub seats: usize,
    pub phase: Phase,
}

#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
pub enum Game {
    Landlord,
    Gomoku,
    Pool,
    Mahjong(MahjongRule),
}

impl Game {
    pub fn capacity(self) -> usize {
        match self {
            Self::Landlord => 3,
            Self::Gomoku | Self::Pool => 2,
            Self::Mahjong(_) => 4,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Landlord => "斗地主",
            Self::Gomoku => "五子棋",
            Self::Pool => "中八台球",
            Self::Mahjong(rule) => rule.label(),
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Waiting,
    Bidding,
    Playing,
    Finished,
}

impl Phase {
    pub fn label(self) -> &'static str {
        match self {
            Self::Waiting => "等待中",
            Self::Bidding => "叫地主",
            Self::Playing => "对局中",
            Self::Finished => "已结算",
        }
    }
    pub fn active(self) -> bool {
        matches!(self, Self::Playing | Self::Bidding)
    }
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Seat {
    pub name: String,
    pub bot: bool,
    pub ready: bool,
    pub left: usize,
    pub score: i32,
    pub delta: i32,
    pub status: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Table {
    pub id: Id,
    pub board: Option<Board>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pool: Option<pool::Pool>,
    #[serde(default)]
    pub mahjong: Option<MahjongView>,
    pub me: usize,
    pub seats: Vec<Seat>,
    pub phase: Phase,
    pub turn: usize,
    pub seconds: u64,
    pub landlord: Option<usize>,
    pub bid: u8,
    pub multiplier: i32,
    pub hand: Vec<Card>,
    pub kitty: Vec<Card>,
    pub last: Option<(usize, Vec<Card>)>,
    pub result: String,
    pub log: Vec<String>,
}

// Newline-delimited JSON. Bound the read before allocating for an entire line.
pub fn receive<T: DeserializeOwned>(reader: &mut impl BufRead) -> io::Result<T> {
    const MAX: u64 = 65536;
    let mut bytes = Vec::new();
    if reader.take(MAX).read_until(b'\n', &mut bytes)? == 0 {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    if bytes.last() != Some(&b'\n') {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "消息过长或不完整",
        ));
    }
    serde_json::from_slice(&bytes).map_err(io::Error::other)
}

pub fn send(writer: &mut impl Write, value: &impl Serialize) -> io::Result<()> {
    let mut bytes = serde_json::to_vec(value)?;
    bytes.push(b'\n');
    writer.write_all(&bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn separate_frames_and_reject_truncation() {
        let mut data = Vec::new();
        let action = Action::Chat("你好\n世界".into());
        send(&mut data, &action).unwrap();
        send(&mut data, &Action::Pass).unwrap();
        let mut input = data.as_slice();
        assert_eq!(receive::<Action>(&mut input).unwrap(), action);
        assert_eq!(receive::<Action>(&mut input).unwrap(), Action::Pass);
        assert!(receive::<Action>(&mut &b"\"Pass\""[..]).is_err());
        assert!(receive::<Action>(&mut vec![b' '; 65536].as_slice()).is_err());
    }
}
