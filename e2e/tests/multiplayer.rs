use client::{App, Connection};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use shared::*;
use std::{net::TcpListener, time::Duration};

fn listen() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    std::thread::spawn(move || server::serve(listener).unwrap());
    addr
}

struct Peer {
    net: Connection,
    app: App,
}

impl Peer {
    fn login(addr: &str, name: &str) -> Self {
        let mut peer = Peer {
            net: Connection::open(addr).unwrap(),
            app: App::new(addr.to_string()),
        };
        for ch in name.chars() {
            peer.press(KeyCode::Char(ch));
        }
        peer.press(KeyCode::Enter);
        peer.wait(|e| matches!(e, Event::Lobby { .. }));
        peer
    }
    fn press(&mut self, key: KeyCode) {
        if let Some(action) = self.app.key(KeyEvent::new(key, KeyModifiers::NONE)) {
            self.net.send(&action).unwrap();
        }
    }
    fn command(&mut self, line: &str) {
        for c in line.chars() {
            self.press(KeyCode::Char(c));
        }
        self.press(KeyCode::Enter);
    }
    fn wait(&mut self, check: impl Fn(&Event) -> bool) {
        loop {
            let event = self
                .net
                .events
                .recv_timeout(Duration::from_secs(4))
                .unwrap()
                .unwrap();
            if let Event::Error(msg) = &event {
                panic!("unexpected server error: {msg}");
            }
            let done = check(&event);
            self.app.apply(event);
            if done {
                break;
            }
        }
    }
    fn recv_table(&mut self) {
        self.wait(|e| matches!(e, Event::Table(_)));
    }
    fn table(&self) -> &Table {
        self.app.table.as_ref().unwrap()
    }
    fn create(&mut self) -> Id {
        self.press(KeyCode::Char('1'));
        self.press(KeyCode::Char('n'));
        self.recv_table();
        self.table().id
    }
}

fn ready(group: &mut [Peer]) {
    for i in 0..3 {
        group[i].press(KeyCode::Enter);
        for p in group.iter_mut() {
            p.recv_table();
        }
    }
    for p in group {
        assert_eq!(p.table().phase, Phase::Bidding);
        assert_eq!(p.table().hand.len(), 17);
        assert!(p.table().kitty.is_empty());
    }
}

#[test]
fn pool_two_players_share_shots_fouls_and_disconnect() {
    let addr = listen();
    let mut a = Peer::login(&addr, "甲");
    a.press(KeyCode::Char('5'));
    a.press(KeyCode::Char('n'));
    a.recv_table();
    let mut b = Peer::login(&addr, "乙");
    b.press(KeyCode::Char('5'));
    b.press(KeyCode::Enter);
    for p in [&mut a, &mut b] {
        p.recv_table();
    }
    a.press(KeyCode::Enter);
    for p in [&mut a, &mut b] {
        p.recv_table();
    }
    b.press(KeyCode::Enter);
    for p in [&mut a, &mut b] {
        p.recv_table();
        assert_eq!(p.table().phase, Phase::Playing);
    }
    a.net.send(&pool::V(1., 0.).shot(5)).unwrap();
    for p in [&mut a, &mut b] {
        p.recv_table();
        assert!(p.table().pool.as_ref().unwrap().moving());
        p.wait(|e| matches!(e, Event::Table(t) if t.turn==1));
        assert!(p.table().pool.as_ref().unwrap().balls[0].is_none());
    }
    b.net.send(&Action::PutCue(250, 250)).unwrap();
    for p in [&mut a, &mut b] {
        p.recv_table();
    }
    b.press(KeyCode::Char(' '));
    for p in [&mut a, &mut b] {
        p.wait(|e| matches!(e,Event::Table(t) if t.pool.as_ref().unwrap().shots==2));
    }
    assert_eq!(a.table().pool, b.table().pool);
    assert_eq!(a.table().turn, b.table().turn);
    drop(b);
    a.recv_table();
    assert_eq!(a.table().phase, Phase::Waiting);
    assert_eq!(a.table().pool, Some(pool::Pool::default()));
}

#[test]
fn three_clients_play_rematch_disconnect_and_cleanup() {
    let addr = listen();
    let mut a = Peer::login(&addr, "甲");
    let rid = a.create();
    let mut b = Peer::login(&addr, "乙");
    b.press(KeyCode::Char('1'));
    b.press(KeyCode::Enter);
    a.recv_table();
    b.recv_table();
    let mut c = Peer::login(&addr, "丙");
    c.press(KeyCode::Char('1'));
    c.press(KeyCode::Enter);
    let mut group = vec![a, b, c];
    for (i, p) in group.iter_mut().enumerate() {
        p.recv_table();
        assert_eq!(p.table().me, i);
        assert_eq!(p.table().id, rid);
    }
    let mut observer = Peer::login(&addr, "丁");
    let other = observer.create();
    assert_ne!(other, rid);
    ready(&mut group);
    let first = group[0].table().turn;
    group[first].press(KeyCode::Char('3'));
    for p in &mut group {
        p.recv_table();
    }
    let mut deck: Vec<Card> = group.iter().flat_map(|p| p.table().hand.clone()).collect();
    deck.sort();
    assert_eq!(deck, (0..54).map(Card).collect::<Vec<_>>());
    assert_eq!(group[first].table().hand.len(), 20);
    for step in 1..=162 {
        let actor = group[0].table().turn;
        let t = group[actor].table();
        let no_move = hints(&t.hand, t.last.as_ref().and_then(|(_, v)| classify(v))).is_empty();
        if no_move {
            group[actor].press(KeyCode::Char('p'));
        } else {
            group[actor].press(KeyCode::Char('h'));
            group[actor].press(KeyCode::Enter);
        }
        for p in &mut group {
            p.recv_table();
        }
        let t = group[0].table();
        assert!(group.iter().all(|p| p.table().turn == t.turn
            && p.table().phase == t.phase
            && p.table().last == t.last));
        if t.phase == Phase::Finished {
            println!("房间 #{rid} 第 {step} 手结束，{}", t.result);
            assert_eq!(t.seats.iter().map(|s| s.delta).sum::<i32>(), 0);
            assert!(t.seats.iter().all(|s| s.delta != 0));
            break;
        }
    }
    assert_eq!(group[0].table().phase, Phase::Finished);
    assert!(observer.net.events.try_recv().is_err(), "跨房间消息泄漏");
    ready(&mut group);
    drop(group.remove(0));
    for p in &mut group {
        p.recv_table();
        assert_eq!(p.table().phase, Phase::Waiting);
        assert_eq!(p.table().seats.len(), 2);
        assert!(p.table().hand.is_empty());
    }
    drop(group);
    observer.press(KeyCode::Esc);
    observer.wait(|e| matches!(e,Event::Lobby{rooms,online:1,..} if rooms.is_empty()));
}

#[test]
fn reject_full_table_and_duplicate_name_then_chat() {
    let addr = listen();
    let mut host = Peer::login(&addr, "猫");
    let rid = host.create();
    let mut visitor = Connection::open(&addr).unwrap();
    let read = |v: &Connection| {
        v.events
            .recv_timeout(Duration::from_secs(3))
            .unwrap()
            .unwrap()
    };
    visitor.send(&Action::Login("猫".into())).unwrap();
    assert!(matches!(read(&visitor), Event::Error(_)));
    visitor.send(&Action::Login("狗".into())).unwrap();
    assert!(matches!(read(&visitor), Event::Lobby { .. }));
    host.press(KeyCode::Char('b'));
    host.recv_table();
    assert!(matches!(read(&visitor), Event::Lobby { .. }));
    visitor.send(&Action::Join(rid)).unwrap();
    assert!(matches!(read(&visitor), Event::Error(_)));
    for c in "/你好".chars() {
        host.press(KeyCode::Char(c));
    }
    host.press(KeyCode::Enter);
    host.recv_table();
    assert!(host.table().log.last().unwrap().contains("你好"));
    host.press(KeyCode::Enter);
    host.recv_table();
    assert_eq!(host.table().phase, Phase::Bidding);
}

#[test]
fn minimal_guest_joins_and_plays_with_full_screen_host() {
    let addr = listen();
    let mut host = Peer::login(&addr, "甲");
    host.press(KeyCode::Char('2'));
    host.press(KeyCode::Char('n'));
    host.recv_table();
    let mut guest = Peer::login(&addr, "乙");
    guest.press(KeyCode::F(6));
    guest.command("2");
    guest.command(&host.table().id.to_string());
    for p in [&mut host, &mut guest] {
        p.recv_table();
    }
    guest.command("r");
    host.recv_table();
    guest.recv_table();
    host.press(KeyCode::Enter);
    host.recv_table();
    guest.recv_table();
    host.press(KeyCode::Enter);
    host.recv_table();
    guest.recv_table();
    guest.command("i8");
    host.recv_table();
    guest.recv_table();
    assert_eq!(host.table().board, guest.table().board);
    assert_eq!(host.table().board.as_ref().unwrap().last, Some((8, 7)));
    guest.command("leave");
    guest.command("y");
    host.recv_table();
    guest.wait(|event| matches!(event, Event::Lobby { .. }));
    assert_eq!(host.table().phase, Phase::Waiting);
    assert!(guest.app.table.is_none());
}

#[test]
fn gomoku_play_swap_colors_and_disconnect() {
    let addr = listen();
    let mut host = Peer::login(&addr, "甲");
    host.press(KeyCode::Char('2'));
    host.press(KeyCode::Char('n'));
    host.recv_table();
    let mut guest = Peer::login(&addr, "乙");
    guest.press(KeyCode::Char('2'));
    guest.press(KeyCode::Enter);
    let mut pair = [host, guest];
    for p in &mut pair {
        p.recv_table();
        assert_eq!(p.table().seats.len(), 2);
    }
    let prepare = |pair: &mut [Peer; 2]| {
        for i in 0..2 {
            pair[i].press(KeyCode::Enter);
            for p in &mut *pair {
                p.recv_table();
            }
        }
    };
    prepare(&mut pair);
    pair[1].press(KeyCode::Down);
    for n in 0..9 {
        let player = &mut pair[n % 2];
        if n >= 2 {
            player.press(KeyCode::Right);
        }
        player.press(KeyCode::Enter);
        for p in &mut pair {
            p.recv_table();
        }
        let board = pair[0].table().board.as_ref().unwrap();
        assert_eq!(board.last, Some((7 + n / 2, 7 + n % 2)));
        assert_eq!(Some(board), pair[1].table().board.as_ref());
    }
    for p in &pair {
        assert_eq!(p.table().phase, Phase::Finished);
        assert_eq!(p.table().seats[0].score, 1);
        assert_eq!(p.table().seats[1].score, -1);
    }
    prepare(&mut pair);
    let [host, mut guest] = pair;
    assert_eq!(guest.table().turn, 1);
    assert_eq!(guest.table().board.as_ref().unwrap().black, 1);
    guest.press(KeyCode::Char(' '));
    guest.recv_table();
    assert_eq!(guest.table().board.as_ref().unwrap().last, Some(CENTER));
    drop(host);
    guest.recv_table();
    assert_eq!(guest.table().phase, Phase::Waiting);
    assert_eq!(guest.table().seats[0].score, -1);
    assert_eq!(guest.table().board, Some(Board::default()));
}

#[test]
fn four_clients_play_both_mahjong_rules() {
    for (key, rule) in [('3', MahjongRule::PushDown), ('4', MahjongRule::BloodFlow)] {
        let addr = listen();
        let mut group = Vec::<Peer>::new();
        for name in ["甲", "乙", "丙", "丁"] {
            let mut p = Peer::login(&addr, name);
            p.press(KeyCode::Char(key));
            p.press(if group.is_empty() {
                KeyCode::Char('n')
            } else {
                KeyCode::Enter
            });
            group.push(p);
            for peer in &mut group {
                peer.recv_table();
            }
        }
        for i in 0..4 {
            group[i].press(KeyCode::Enter);
            for p in &mut group {
                p.recv_table();
            }
        }
        for _ in 0..240 {
            let turn = group[0].table().turn;
            let p = &mut group[turn];
            let m = p.table().mahjong.as_ref().unwrap().clone();
            assert_eq!(m.rule, rule);
            assert_eq!(p.table().seats[turn].left, m.hand.len());
            assert!(p.table().hand.is_empty());
            match m.step {
                MahjongStep::Exchange => {
                    let start = m
                        .hand
                        .windows(3)
                        .position(|ts| ts[0].suit() == ts[2].suit())
                        .unwrap();
                    p.press(KeyCode::Home);
                    for _ in 0..start {
                        p.press(KeyCode::Right);
                    }
                    for _ in 0..3 {
                        p.press(KeyCode::Char(' '));
                        p.press(KeyCode::Right);
                    }
                    p.press(KeyCode::Enter);
                }
                MahjongStep::Missing => p.press(KeyCode::Char('3')),
                _ if m.choices.contains(&MahjongMove::Win) => p.press(KeyCode::Char('h')),
                MahjongStep::Claim => p.press(KeyCode::Char('0')),
                MahjongStep::Discard => {
                    let pos = m
                        .hand
                        .iter()
                        .position(|&t| m.choices.contains(&MahjongMove::Discard(t)))
                        .unwrap();
                    p.press(KeyCode::Home);
                    for _ in 0..pos {
                        p.press(KeyCode::Right);
                    }
                    p.press(KeyCode::Enter);
                }
            }
            for peer in &mut group {
                peer.recv_table();
            }
            let t = group[0].table();
            assert!(
                group
                    .iter()
                    .all(|p| p.table().phase == t.phase && p.table().turn == t.turn)
            );
            if t.phase == Phase::Finished {
                break;
            }
        }
        let t = group[0].table();
        assert_eq!(t.phase, Phase::Finished);
        assert_eq!(t.seats.iter().map(|s| s.score).sum::<i32>(), 0);
        if rule == MahjongRule::BloodFlow {
            assert_eq!(t.mahjong.as_ref().unwrap().wall, 0);
        }
        for i in 0..4 {
            group[i].press(KeyCode::Enter);
            for p in &mut group {
                p.recv_table();
            }
        }
        assert_eq!(group[0].table().mahjong.as_ref().unwrap().dealer, 1);
        drop(group.remove(0));
        for p in &mut group {
            p.recv_table();
            assert_eq!(p.table().phase, Phase::Waiting);
            assert!(p.table().mahjong.as_ref().unwrap().hand.is_empty());
        }
    }
}
