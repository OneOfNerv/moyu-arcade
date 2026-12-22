mod disguise;
mod mahjong;
pub mod minimal;
mod theme;
pub mod ui;
use crossterm::event::{KeyCode as Key, KeyEvent, KeyEventKind, KeyModifiers};
pub use disguise::Scene;
use shared::*;
use std::{
    collections::BTreeSet,
    io::{self, BufReader},
    net::{Shutdown, TcpStream},
    sync::mpsc::{self, Receiver},
    thread,
    time::{Duration, Instant, SystemTime},
};

pub struct Connection {
    socket: TcpStream,
    pub events: Receiver<io::Result<Event>>,
}
impl Connection {
    pub fn open(address: &str) -> io::Result<Self> {
        let socket = TcpStream::connect(address)?;
        socket.set_nodelay(true)?;
        socket.set_write_timeout(Some(Duration::from_secs(4)))?;
        let mut reader = BufReader::new(socket.try_clone()?);
        let (tx, events) = mpsc::sync_channel(64);
        thread::spawn(move || {
            loop {
                let event = receive::<Event>(&mut reader).and_then(validate);
                let done = event.is_err();
                if tx.send(event).is_err() || done {
                    break;
                }
            }
        });
        Ok(Self { socket, events })
    }
    pub fn send(&mut self, a: &Action) -> io::Result<()> {
        send(&mut self.socket, a)
    }
}
impl Drop for Connection {
    fn drop(&mut self) {
        let _ = self.socket.shutdown(Shutdown::Both);
    }
}

// Verify indices and game data before a network snapshot reaches the renderer.
fn validate(event: Event) -> io::Result<Event> {
    if let Event::Table(t) = &event {
        let n = t.seats.len();
        if let Some(p) = &t.pool
            && (n > 2
                || t.board.is_some()
                || t.mahjong.is_some()
                || !t.hand.is_empty()
                || t.phase == Phase::Bidding
                || (t.phase != Phase::Waiting && n != 2)
                || p.breaker >= n
                || p.solids.is_some_and(|s| s >= n)
                || p.balls.iter().flatten().any(|b| {
                    !(0.0..=pool::W).contains(&b.pos.0)
                        || !(0.0..=pool::H).contains(&b.pos.1)
                        || b.vel.length() > 2000.
                }))
        {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "无效的球桌数据"));
        }
        if let Some(b) = &t.board
            && (n > 2
                || b.black >= n
                || t.phase == Phase::Bidding
                || (t.phase != Phase::Waiting && n != 2)
                || b.last
                    .is_some_and(|(x, y)| x >= SIZE || y >= SIZE || b.cells[y][x].is_none()))
        {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "无效的棋盘数据"));
        }
        if let Some(m) = &t.mahjong
            && !mahjong::valid(t, m)
        {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "无效的麻将数据"));
        }
        if !(1..=if t.mahjong.is_some() { 4 } else { 3 }).contains(&n)
            || t.me >= n
            || t.turn >= n
            || t.landlord.is_some_and(|i| i >= n)
            || (t.board.is_none()
                && t.pool.is_none()
                && t.mahjong.is_none()
                && t.phase.active()
                && (n != 3 || t.hand.is_empty()))
            || t.hand.len() > 20
            || t.kitty.len() > 3
            || t.bid > 3
            || t.hand.iter().chain(&t.kitty).any(|c| c.0 >= 54)
            || t.last
                .as_ref()
                .is_some_and(|(i, v)| *i >= n || classify(v).is_none())
        {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "无效的牌桌数据"));
        }
    }
    Ok(event)
}

#[derive(Default, PartialEq)]
enum Mode {
    #[default]
    Normal,
    Chat,
    Help,
    Confirm,
}

const GAMES: [Game; 5] = [
    Game::Landlord,
    Game::Gomoku,
    Game::Mahjong(MahjongRule::PushDown),
    Game::Mahjong(MahjongRule::BloodFlow),
    Game::Pool,
];

pub struct App {
    pub scene: Scene,
    pub auto_disguise: bool,
    choosing_scene: bool,
    disguised_since: Option<SystemTime>,
    game: Option<Game>,
    menu_index: usize,
    all_rooms: Vec<Listing>,
    exchange: BTreeSet<usize>,
    theme: theme::Theme,
    address: String,
    name: String,
    pub table: Option<Box<Table>>,
    rooms: Vec<Listing>,
    online: usize,
    room_index: usize,
    mode: Mode,
    minimal: Option<minimal::Console>,
    input: String,
    cursor: usize,
    point: Point,
    cue: ui::billiards::Cue,
    roll: Option<ui::billiards::Roll>,
    selected: BTreeSet<Card>,
    next_hint: usize,
    error: String,
    received: Instant,
    pub quit: bool,
}

impl App {
    pub fn new(address: String) -> Self {
        Self {
            scene: Scene::default(),
            auto_disguise: false,
            choosing_scene: false,
            disguised_since: None,
            theme: theme::Theme::default(),
            address,
            name: String::new(),
            table: None,
            rooms: vec![],
            game: None,
            menu_index: 0,
            all_rooms: vec![],
            exchange: BTreeSet::new(),
            online: 0,
            room_index: 0,
            mode: Mode::Normal,
            minimal: None,
            input: String::new(),
            cursor: 0,
            point: CENTER,
            cue: Default::default(),
            roll: None,
            selected: BTreeSet::new(),
            next_hint: 0,
            error: String::new(),
            received: Instant::now(),
            quit: false,
        }
    }
    pub fn apply(&mut self, event: Event) {
        match event {
            Event::Error(s) => self.error = s,
            Event::Lobby {
                name,
                rooms,
                online,
            } => {
                self.roll = None;
                let current = self.rooms.get(self.room_index).map(|r| r.id);
                self.all_rooms = rooms;
                self.filter_rooms(current);
                self.online = online;
                if self.name.is_empty() || self.table.take().is_some() {
                    self.mode = Mode::Normal;
                    self.reset_console();
                    self.selected.clear();
                    self.exchange.clear();
                    self.input.clear();
                    self.error.clear();
                }
                self.name = name;
            }
            Event::Table(t) => {
                if self.table.is_none() {
                    self.reset_console();
                    self.input.clear();
                }
                let old = self.table.as_deref();
                if t.pool.is_some()
                    && old
                        .is_none_or(|o| o.pool != t.pool || o.phase != t.phase || o.turn != t.turn)
                {
                    self.cue = Default::default();
                }
                if let Some(b) = &t.board
                    && old.is_none_or(|o| o.phase != t.phase)
                {
                    self.point = b.last.unwrap_or(CENTER);
                }
                if let Some(m) = &t.mahjong {
                    let before = old.and_then(|o| o.mahjong.as_ref());
                    if before.is_none_or(|b| {
                        b.step != m.step || b.hand != m.hand || b.can_exchange != m.can_exchange
                    }) {
                        self.exchange.clear();
                        self.cursor = m
                            .hand
                            .iter()
                            .rposition(|&tile| m.choices.contains(&MahjongMove::Discard(tile)))
                            .unwrap_or(0);
                        self.error.clear();
                    }
                } else if old.is_none_or(|o| {
                    o.hand != t.hand || o.phase != t.phase || (o.me == o.turn && t.turn != t.me)
                }) {
                    self.cursor = 0;
                    self.selected.clear();
                    self.error.clear();
                }
                if old.is_none_or(|o| o.last != t.last || o.turn != t.turn || o.phase != t.phase) {
                    self.next_hint = 0;
                    self.error.clear();
                }
                self.received = Instant::now();
                match t.pool.as_ref().filter(|p| p.moving()) {
                    None => self.roll = None,
                    Some(p)
                        if old.is_none_or(|o| o.id != t.id)
                            || self.roll.as_ref().is_none_or(|r| r.view.shots != p.shots) =>
                    {
                        self.roll = Some(ui::billiards::Roll::new(p, self.received));
                    }
                    Some(_) => {}
                }
                self.table = Some(t);
            }
        }
    }
    fn filter_rooms(&mut self, current: Option<Id>) {
        self.rooms = self
            .all_rooms
            .iter()
            .filter(|r| Some(r.game) == self.game)
            .cloned()
            .collect();
        self.room_index = self
            .rooms
            .iter()
            .position(|r| Some(r.id) == current)
            .unwrap_or(self.room_index.min(self.rooms.len().saturating_sub(1)));
    }

    fn lobby_key(&mut self, key: Key) -> Option<Action> {
        if key == Key::Char('q') {
            self.quit = true;
            return None;
        }
        if let Some(game) = self.game {
            match key {
                Key::Esc | Key::Backspace => self.game = None,
                Key::Char('n') => {
                    return Some(match game {
                        Game::Landlord => Action::Create,
                        Game::Gomoku => Action::CreateGomoku,
                        Game::Pool => Action::CreatePool,
                        Game::Mahjong(rule) => Action::CreateMahjong(rule),
                    });
                }
                Key::Up | Key::Char('k') => self.room_index = self.room_index.saturating_sub(1),
                Key::Down | Key::Char('j') => {
                    self.room_index = (self.room_index + 1).min(self.rooms.len().saturating_sub(1))
                }
                Key::Enter => return self.rooms.get(self.room_index).map(|r| Action::Join(r.id)),
                _ => {}
            }
        } else {
            match key {
                Key::Esc => self.quit = true,
                Key::Up | Key::Left | Key::Char('k') => {
                    self.menu_index = (self.menu_index + GAMES.len() - 1) % GAMES.len()
                }
                Key::Down | Key::Right | Key::Char('j') => {
                    self.menu_index = (self.menu_index + 1) % GAMES.len()
                }
                Key::Enter | Key::Char('1'..='5') => {
                    if let Key::Char(n) = key {
                        self.menu_index = (n as u8 - b'1') as usize;
                    }
                    self.game = Some(GAMES[self.menu_index]);
                    self.room_index = 0;
                    self.filter_rooms(None);
                }
                _ => {}
            }
        }
        None
    }

    fn edit(&mut self, key: Key, max: usize) -> Option<String> {
        match key {
            Key::Backspace => {
                self.input.pop();
            }
            Key::Char(c) if !c.is_control() && self.input.chars().count() < max => {
                self.input.push(c)
            }
            Key::Enter if !self.input.trim().is_empty() => {
                return Some(std::mem::take(&mut self.input));
            }
            _ => {}
        }
        None
    }
    pub fn disguised(&self) -> bool {
        self.disguised_since.is_some()
    }

    pub fn focus_lost(&mut self) {
        self.cancel_charge();
        if self.auto_disguise {
            self.disguised_since.get_or_insert_with(SystemTime::now);
        }
    }

    fn needs_action(&self) -> bool {
        self.table.as_deref().is_some_and(|t| {
            t.phase.active()
                && !t.pool.as_ref().is_some_and(pool::Pool::moving)
                && match &t.mahjong {
                    // Exchange and missing-suit choices can be simultaneous.
                    Some(m) => m.can_exchange || !m.choices.is_empty(),
                    None => t.turn == t.me,
                }
        })
    }

    pub fn key(&mut self, event: KeyEvent) -> Option<Action> {
        self.cancel_charge();
        // Keep the cover independent of chat, dialogs and server-driven mode changes.
        if event.code == Key::F(8)
            || (matches!(event.code, Key::Char('g' | 'G'))
                && event.modifiers == KeyModifiers::CONTROL)
        {
            if event.kind == KeyEventKind::Press {
                self.disguised_since = if self.disguised() {
                    None
                } else {
                    Some(SystemTime::now())
                };
            }
            return None;
        }
        if self.disguised() {
            return None;
        }
        if event.modifiers.contains(KeyModifiers::CONTROL) && event.code == Key::Char('c') {
            self.quit = true;
            return None;
        }
        if event.code == Key::F(2) {
            if event.kind == KeyEventKind::Press {
                self.theme.toggle();
            }
            return None;
        }
        if event.code == Key::F(7) {
            if event.kind == KeyEventKind::Press {
                self.choosing_scene = !self.choosing_scene;
            }
            return None;
        }
        if self.choosing_scene {
            match event.code {
                Key::Esc => self.choosing_scene = false,
                Key::Char('a' | 'A') if event.kind == KeyEventKind::Press => {
                    self.auto_disguise = !self.auto_disguise;
                }
                Key::Char(n @ '1'..='4') => {
                    self.scene = Scene::ALL[(n as u8 - b'1') as usize];
                    self.choosing_scene = false;
                }
                _ => {}
            }
            return None;
        }
        if event.code == Key::F(6) {
            if event.kind == KeyEventKind::Press {
                self.toggle_console();
            }
            return None;
        }
        if self.minimal.is_some() {
            return self.console_key(event.code);
        }
        self.error.clear();
        let key = match event.code {
            Key::Char(c) if !self.name.is_empty() && self.mode != Mode::Chat => {
                Key::Char(c.to_ascii_lowercase())
            }
            key => key,
        };
        if self.name.is_empty() {
            if key == Key::Esc {
                self.quit = true;
            }
            return self.edit(key, 10).map(Action::Login);
        }
        match self.mode {
            Mode::Chat => {
                if key == Key::Esc {
                    self.input.clear();
                    self.mode = Mode::Normal;
                    return None;
                }
                let msg = self.edit(key, 60)?;
                self.mode = Mode::Normal;
                return Some(Action::Chat(msg));
            }
            Mode::Help => {
                self.mode = Mode::Normal;
                return None;
            }
            Mode::Confirm => {
                self.mode = Mode::Normal;
                return matches!(key, Key::Enter | Key::Char('y')).then_some(Action::Leave);
            }
            Mode::Normal => {}
        }
        if key == Key::Char('?') {
            self.mode = Mode::Help;
            return None;
        }
        let Some(t) = &self.table else {
            return self.lobby_key(key);
        };
        match key {
            Key::Esc if !self.selected.is_empty() => self.selected.clear(),
            Key::Esc | Key::Char('q') if t.phase.active() => self.mode = Mode::Confirm,
            Key::Esc | Key::Char('q') => return Some(Action::Leave),
            Key::Char('/') => self.mode = Mode::Chat,
            Key::Enter | Key::Char('r') if !t.phase.active() => return Some(Action::Ready),
            Key::Char('b') if !t.phase.active() => return Some(Action::Fill),
            _ if t.pool.is_some() => return self.pool_key(key),
            _ if t.board.is_some() => return self.board_key(key),
            _ if t.mahjong.is_some() => return self.mahjong_key(key),
            Key::Char(c @ '0'..='3') if t.phase == Phase::Bidding && t.turn == t.me => {
                return Some(Action::Bid(c as u8 - b'0'));
            }
            _ if t.phase != Phase::Playing => {}
            Key::Left | Key::Char('a') => self.cursor = self.cursor.saturating_sub(1),
            Key::Right | Key::Char('d') => self.cursor = (self.cursor + 1).min(t.hand.len() - 1),
            Key::Home => self.cursor = 0,
            Key::End => self.cursor = t.hand.len() - 1,
            Key::Char(' ') | Key::Up | Key::Down => {
                let c = t.hand[self.cursor];
                if key == Key::Down || key == Key::Char(' ') && self.selected.contains(&c) {
                    self.selected.remove(&c);
                } else {
                    self.selected.insert(c);
                }
            }
            Key::Char('c') => self.selected.clear(),
            _ if t.turn != t.me => self.error = "还没轮到你，可提前选牌".into(),
            Key::Char('p') | Key::Char('0') => return Some(Action::Pass),
            Key::Char('h') | Key::Tab => self.hint(),
            Key::Enter => {
                if self.selected.is_empty() {
                    self.error = "先按空格选牌，或按 H 获取提示".into();
                } else {
                    return Some(Action::Play(self.selected.iter().copied().collect()));
                }
            }
            _ => {}
        }
        None
    }

    fn hint(&mut self) {
        let t = self.table.as_ref().unwrap();
        let choices = hints(&t.hand, t.last.as_ref().and_then(|(_, v)| classify(v)));
        if choices.is_empty() {
            self.selected.clear();
            self.error = "没有能压过的牌，按 P 过牌".into();
        } else {
            let cards = &choices[self.next_hint % choices.len()];
            self.next_hint += 1;
            self.selected = cards.iter().copied().collect();
            self.cursor = t
                .hand
                .iter()
                .position(|c| self.selected.contains(c))
                .unwrap_or(0);
        }
    }

    fn board_key(&mut self, key: Key) -> Option<Action> {
        let t = self.table.as_ref()?;
        let b = t.board.as_ref()?;
        let (x, y) = self.point;
        match key {
            Key::Left | Key::Char('a') => self.point.0 = x.saturating_sub(1),
            Key::Right | Key::Char('d') => self.point.0 = (x + 1).min(SIZE - 1),
            Key::Up | Key::Char('w') => self.point.1 = y.saturating_sub(1),
            Key::Down | Key::Char('s') => self.point.1 = (y + 1).min(SIZE - 1),
            Key::Home => self.point = CENTER,
            Key::Char('l') => self.point = b.last.unwrap_or(CENTER),
            Key::Enter | Key::Char(' ') if t.phase == Phase::Playing => {
                if t.turn != t.me {
                    self.error = "还没轮到你".into();
                } else if b.cells[y][x].is_some() {
                    self.error = "此处已有棋子".into();
                } else {
                    return Some(Action::Place(self.point));
                }
            }
            _ => {}
        }
        None
    }
}

#[cfg(test)]
mod tests;
