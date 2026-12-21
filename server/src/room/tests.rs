use super::*;

#[test]
fn host_can_free_bot_seats_for_friends() {
    let mut r = Room::new(1, 1, "房主".into(), Game::Landlord);
    r.join(2, "朋友".into()).unwrap();
    assert!(r.act(1, Action::Fill).is_err());
    r.act(0, Action::Fill).unwrap();
    assert!(r.view(1).seats[2].bot);
    r.act(0, Action::Fill).unwrap();
    r.join(3, "新人".into()).unwrap();
    assert_eq!(r.members().count(), 3);
}

fn start() -> Room {
    let mut r = Room::new(1001, 1, "甲".into(), Game::Landlord);
    r.join(2, "乙".into()).unwrap();
    r.join(3, "丙".into()).unwrap();
    for i in 0..3 {
        r.act(i, Action::Ready).unwrap();
    }
    r
}

#[test]
fn private_deal_bids_and_invalid_inputs() {
    let mut r = start();
    for i in 0..3 {
        let v = r.view(i);
        assert_eq!(v.hand.len(), 17);
        assert!(v.kitty.is_empty());
        assert!(!v.hand.iter().any(|c| r.view((i + 1) % 3).hand.contains(c)));
        assert!(v.seats.iter().all(|p| p.left == 17));
    }
    for _ in 0..3 {
        r.act(r.turn, Action::Bid(0)).unwrap();
    }
    assert_eq!(r.bids, 0);
    let a = r.turn;
    let b = (a + 1) % 3;
    assert!(r.act(b, Action::Bid(3)).is_err());
    r.act(a, Action::Bid(1)).unwrap();
    assert!(r.act(b, Action::Bid(1)).is_err());
    r.act(b, Action::Bid(2)).unwrap();
    r.act(r.turn, Action::Bid(0)).unwrap();
    assert_eq!(r.turn, b);
    assert_eq!(r.view(b).hand.len(), 20);
    assert_eq!(r.view(a).kitty.len(), 3);
    assert!(r.act(b, Action::Pass).is_err());
    let card = r.players[b].cards[0];
    assert!(r.act(b, Action::Play(vec![card, card])).is_err());
    assert!(r.act(b, Action::Play(vec![r.players[a].cards[0]])).is_err());
    assert_eq!(r.view(b).hand.len(), 20);
    r.act(b, Action::Play(vec![card])).unwrap();
    for _ in 0..2 {
        r.act(r.turn, Action::Pass).unwrap();
    }
    assert_eq!(r.turn, b);
    assert!(r.last.is_none());
}

#[test]
fn scoring_spring_bomb_and_rematch() {
    let mut r = start();
    let i = r.turn;
    r.act(i, Action::Bid(3)).unwrap();
    let bomb = vec![Card(0), Card(1), Card(2), Card(3)];
    r.players[i].cards = bomb.clone();
    r.act(i, Action::Play(bomb)).unwrap();
    assert_eq!(r.phase, Phase::Finished);
    assert_eq!(r.multiplier, 4);
    assert_eq!(r.players[i].seat.delta, 24);
    assert_eq!(r.players[(i + 1) % 3].seat.score, -12);
    for j in 0..3 {
        r.act(j, Action::Ready).unwrap();
    }
    assert_eq!(r.phase, Phase::Bidding);
    assert_eq!(r.players[i].seat.score, 24);
    assert_eq!(r.players[i].seat.delta, 0);
    r.act(i, Action::Chat("再来".into())).unwrap();
    r.leave(2);
    assert_eq!(r.phase, Phase::Waiting);
    assert!(
        r.players
            .iter()
            .all(|p| p.cards.is_empty() && !p.seat.ready)
    );
}

#[test]
fn reverse_spring() {
    let mut r = start();
    let i = r.turn;
    r.act(i, Action::Bid(1)).unwrap();
    for _ in 0..2 {
        r.act(r.turn, Action::Bid(0)).unwrap();
    }
    let j = (i + 1) % 3;
    r.players[i].cards = vec![Card(1), Card(2)];
    r.players[j].cards = vec![Card(5)];
    r.act(i, Action::Play(vec![Card(1)])).unwrap();
    r.act(j, Action::Play(vec![Card(5)])).unwrap();
    assert_eq!(r.players[i].seat.score, -4);
    assert_eq!(r.players[j].seat.score, 2);
}

#[test]
fn bots_and_timeouts_complete_games() {
    let mut r = Room::new(2, 1, "甲".into(), Game::Landlord);
    r.act(0, Action::Fill).unwrap();
    for _ in 0..32 {
        r.act(0, Action::Ready).unwrap();
        assert!(!r.tick(Instant::now()));
        for _ in 0..170 {
            if r.phase == Phase::Finished {
                break;
            }
            assert!(r.tick(r.deadline));
        }
        assert_eq!(r.phase, Phase::Finished);
        assert_eq!(r.players.iter().map(|p| p.seat.score).sum::<i32>(), 0);
    }
}

fn gomoku_room() -> Room {
    let mut r = Room::new(1, 1, "甲".into(), Game::Gomoku);
    assert_eq!(r.listing().game, Game::Gomoku);
    r.act(0, Action::Fill).unwrap();
    assert_eq!(r.players.len(), 2);
    assert!(r.join(2, "乙".into()).is_err());
    r.act(0, Action::Ready).unwrap();
    r
}

#[test]
fn gomoku_validates_moves_and_runs_bot_and_timeout() {
    let mut r = gomoku_room();
    assert!(r.act(1, Action::Place(CENTER)).is_err());
    assert!(r.act(0, Action::Place((SIZE, 0))).is_err());
    assert!(r.act(0, Action::Play(vec![Card(0)])).is_err());
    assert!(r.act(0, Action::Pass).is_err());
    assert!(r.tick(r.deadline));
    assert_eq!(r.board.as_ref().unwrap().last, Some(CENTER));
    assert!(r.act(1, Action::Place(CENTER)).is_err());
    assert!(r.tick(r.deadline));
    assert_eq!(r.turn, 0);
    for _ in 2..SIZE * SIZE {
        if r.phase == Phase::Finished {
            break;
        }
        assert!(r.tick(r.deadline));
    }
    assert_eq!(r.phase, Phase::Finished);
    assert!(r.act(r.turn, Action::Place((0, 0))).is_err());
    r.act(0, Action::Ready).unwrap();
    assert_eq!(r.turn, 1);
    assert!(r.tick(r.deadline));
    assert_eq!(r.board.unwrap().last, Some(CENTER));
}

#[test]
fn gomoku_bot_blocks_gaps_and_takes_a_win_first() {
    let mut board = Board::default();
    for x in [0, 1, 3, 4] {
        board.cells[0][x] = Some(Stone::Black);
    }
    assert_eq!(gomoku::choose(&board, 1), (2, 0));
    board.cells[1][..4].fill(Some(Stone::White));
    assert_eq!(gomoku::choose(&board, 1), (4, 1));
}

#[test]
fn gomoku_draw_on_full_board() {
    let mut r = gomoku_room();
    let board = r.board.as_mut().unwrap();
    for y in 0..SIZE {
        for x in 0..SIZE {
            board.cells[y][x] = Some(board.stone((x / 2 + y) % 2));
        }
    }
    board.cells[0][0] = None;
    r.act(0, Action::Place((0, 0))).unwrap();
    assert_eq!(r.phase, Phase::Finished);
    assert_eq!(r.result, "和棋");
    assert!(r.players.iter().all(|p| p.seat.score == 0));
}
