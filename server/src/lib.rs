mod room;
use room::{Check, Room};
use shared::*;
use std::{
    collections::{BTreeMap, HashMap},
    io::{self, BufReader},
    net::{Shutdown, TcpListener, TcpStream},
    sync::mpsc::{self, SyncSender},
    thread,
    time::{Duration, Instant},
};

enum Message {
    Connect(TcpStream),
    Input(Id, Action),
    Closed(Id),
    Tick,
}

struct Client {
    name: String,
    room: Option<Id>,
    out: SyncSender<Event>,
    since: Instant,
}

#[derive(Default)]
struct Server {
    clients: HashMap<Id, Client>,
    rooms: BTreeMap<Id, Room>,
    next_room: Id,
    next_user: Id,
}

impl Server {
    fn connect(&mut self, stream: TcpStream, tx: SyncSender<Message>) -> io::Result<()> {
        if self.clients.len() >= 128 {
            return Ok(());
        }
        stream.set_nodelay(true)?;
        stream.set_write_timeout(Some(Duration::from_secs(5)))?;
        let mut writer = stream.try_clone()?;
        let (out, rx) = mpsc::sync_channel::<Event>(64);
        self.next_user += 1;
        let id = self.next_user;
        self.clients.insert(
            id,
            Client {
                name: String::new(),
                room: None,
                out,
                since: Instant::now(),
            },
        );
        thread::spawn(move || {
            let mut reader = BufReader::new(stream);
            while let Ok(action) = receive(&mut reader) {
                if tx.send(Message::Input(id, action)).is_err() {
                    return;
                }
            }
            let _ = tx.send(Message::Closed(id));
        });
        thread::spawn(move || {
            for event in rx {
                if send(&mut writer, &event).is_err() {
                    break;
                }
            }
            let _ = writer.shutdown(Shutdown::Both);
        });
        Ok(())
    }
    // A full outbound queue must not stall other rooms. Closing the writer
    // wakes this connection's reader, which posts Closed to the event loop.
    fn emit(&mut self, id: Id, event: Event) {
        if let Some(c) = self.clients.get_mut(&id)
            && c.out.try_send(event).is_err()
        {
            let (closed, _) = mpsc::sync_channel(0);
            c.out = closed;
        }
    }
    fn lobby(&mut self) {
        let rooms: Vec<_> = self.rooms.values().map(Room::listing).collect();
        let online = self.clients.values().filter(|c| !c.name.is_empty()).count();
        let viewers: Vec<_> = self
            .clients
            .iter()
            .filter(|(_, c)| c.room.is_none() && !c.name.is_empty())
            .map(|(&id, c)| (id, c.name.clone()))
            .collect();
        for (id, name) in viewers {
            self.emit(
                id,
                Event::Lobby {
                    name,
                    rooms: rooms.clone(),
                    online,
                },
            );
        }
    }
    fn update(&mut self, rid: Id) {
        let room = &self.rooms[&rid];
        let events: Vec<_> = room
            .members()
            .map(|(i, id)| (id, Event::Table(Box::new(room.view(i)))))
            .collect();
        if events.is_empty() {
            self.rooms.remove(&rid);
        }
        for (id, event) in events {
            self.emit(id, event);
        }
    }
    fn leave(&mut self, id: Id) {
        if let Some(rid) = self.clients.get_mut(&id).unwrap().room.take() {
            self.rooms.get_mut(&rid).unwrap().leave(id);
            self.update(rid);
        }
    }
    fn input(&mut self, id: Id, action: Action) -> Check {
        let Some(c) = self.clients.get(&id) else {
            return Ok(());
        };
        if c.name.is_empty() {
            let Action::Login(name) = action else {
                return Err("请先登录");
            };
            let name = name.trim();
            if name.is_empty()
                || name.chars().count() > 10
                || !name
                    .chars()
                    .all(|v| v.is_alphanumeric() || matches!(v, '_' | '-'))
            {
                return Err("昵称限 1 至 10 个中英文、数字、下划线或短横线");
            }
            if self.clients.values().any(|c| c.name == name) {
                return Err("昵称已被使用，请换一个昵称");
            }
            self.clients.get_mut(&id).unwrap().name = name.into();
            self.lobby();
        } else if let Some(rid) = c.room {
            if action == Action::Leave {
                self.leave(id);
                self.lobby();
            } else {
                let room = self.rooms.get_mut(&rid).unwrap();
                let i = room.members().find(|&(_, v)| v == id).unwrap().0;
                let before = room.listing();
                room.act(i, action)?;
                let after = room.listing();
                self.update(rid);
                if before.phase != after.phase || before.seats != after.seats {
                    self.lobby();
                }
            }
        } else {
            let rid = match action {
                Action::Create
                | Action::CreateGomoku
                | Action::CreatePool
                | Action::CreateMahjong(_) => {
                    self.next_room += 1;
                    let rid = self.next_room;
                    let game = match action {
                        Action::CreateGomoku => Game::Gomoku,
                        Action::CreatePool => Game::Pool,
                        Action::CreateMahjong(rule) => Game::Mahjong(rule),
                        _ => Game::Landlord,
                    };
                    self.rooms
                        .insert(rid, Room::new(rid, id, c.name.clone(), game));
                    rid
                }
                Action::Join(rid) => {
                    self.rooms
                        .get_mut(&rid)
                        .ok_or("房间已关闭")?
                        .join(id, c.name.clone())?;
                    rid
                }
                _ => return Err("请先进入房间"),
            };
            self.clients.get_mut(&id).unwrap().room = Some(rid);
            self.update(rid);
            self.lobby();
        }
        Ok(())
    }
    fn tick(&mut self) {
        self.clients
            .retain(|_, c| !c.name.is_empty() || c.since.elapsed() < Duration::from_secs(120));
        let now = Instant::now();
        let mut changed = vec![];
        let mut lobby = false;
        for (&id, r) in &mut self.rooms {
            let phase = r.listing().phase;
            if r.tick(now) {
                changed.push(id);
                lobby |= phase != r.listing().phase;
            }
        }
        for id in changed {
            self.update(id);
        }
        if lobby {
            self.lobby();
        }
    }
}

pub fn serve(listener: TcpListener) -> io::Result<()> {
    let (tx, rx) = mpsc::sync_channel(256);
    let accept = tx.clone();
    thread::spawn(move || {
        for stream in listener.incoming() {
            match stream {
                Ok(s) => {
                    if accept.send(Message::Connect(s)).is_err() {
                        break;
                    }
                }
                Err(e) => {
                    eprintln!("连接失败 {e}");
                    thread::sleep(Duration::from_millis(250));
                }
            }
        }
    });
    let timer = tx.clone();
    thread::spawn(move || {
        loop {
            thread::sleep(Duration::from_millis(150));
            if timer.send(Message::Tick).is_err() {
                break;
            }
        }
    });
    let mut server = Server {
        next_room: 1000,
        ..Default::default()
    };
    for message in rx {
        match message {
            Message::Connect(s) => {
                if let Err(e) = server.connect(s, tx.clone()) {
                    eprintln!("{e}");
                }
            }
            Message::Input(id, a) => {
                if let Err(msg) = server.input(id, a) {
                    server.emit(id, Event::Error(msg.into()));
                }
            }
            Message::Closed(id) => {
                if server.clients.contains_key(&id) {
                    server.leave(id);
                    server.clients.remove(&id);
                    server.lobby();
                }
            }
            Message::Tick => server.tick(),
        }
    }
    Ok(())
}
