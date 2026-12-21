use super::*;
use MahjongRule::*;

fn room(rule: MahjongRule) -> Room {
    let mut room = Room::new(1, 1, "甲".into(), Game::Mahjong(rule));
    room.act(0, Action::Fill).unwrap();
    room.act(0, Action::Ready).unwrap();
    room
}

#[test]
fn automatic_games_finish_and_rematch() {
    for rule in [PushDown, BloodFlow] {
        let mut r = room(rule);
        for round in 0..64 {
            let m = r.mahjong.as_ref().unwrap();
            assert_eq!(m.dealer, round % 4);
            let mut tiles = m.wall.clone();
            tiles.extend(m.hands.iter().flatten());
            tiles.sort();
            assert_eq!(
                tiles,
                (0..rule.kinds())
                    .flat_map(|x| [Tile(x); 4])
                    .collect::<Vec<_>>()
            );
            assert_eq!(r.players.len(), 4);
            assert!(r.act(0, Action::Pass).is_err());
            for _ in 0..240 {
                if r.phase == Phase::Finished {
                    break;
                }
                assert!(r.tick(r.deadline));
                assert_eq!(r.players.iter().map(|p| p.seat.delta).sum::<i32>(), 0);
            }
            assert_eq!(r.phase, Phase::Finished);
            let m = r.mahjong.as_ref().unwrap();
            if rule == BloodFlow {
                assert!(m.wall.is_empty());
            } else {
                assert!(m.seats.iter().map(|s| s.wins.len()).sum::<usize>() <= 1);
            }
            assert_eq!(r.players.iter().map(|p| p.seat.score).sum::<i32>(), 0);
            r.act(0, Action::Ready).unwrap();
            assert!(r.players.iter().all(|p| p.seat.delta == 0));
        }
    }
}

#[test]
fn private_exchange_and_mandatory_missing_suit() {
    let mut m = Round::new(BloodFlow);
    m.deal(0);
    assert!(m.play(0, MahjongMove::Exchange([Tile(255); 3])).is_err());
    let mut before: Vec<_> = m.hands.iter().flatten().copied().collect();
    before.sort();
    for i in 0..4 {
        let action = m.choose();
        m.play(i, action).unwrap();
        assert!(m.play(i, action).is_err());
    }
    let mut after: Vec<_> = m.hands.iter().flatten().copied().collect();
    after.sort();
    assert_eq!(before, after);
    assert_eq!(m.step, Missing);
    assert!(m.play(0, MahjongMove::Missing(3)).is_err());
    let suit = m.hands[0][0].suit();
    for i in (0..4).rev() {
        m.play(i, MahjongMove::Missing(suit)).unwrap();
        if i != 0 {
            assert_eq!(m.view(0).seats[i].missing, None);
        }
    }
    assert!(m.view(0).seats.iter().all(|s| s.missing == Some(suit)));
    assert_eq!(m.hands[0].len(), 14);
    assert_eq!(m.view(1).drawn, None);
    assert!(m.view(1).choices.is_empty());
    assert!(
        m.choices(0)
            .iter()
            .all(|mv| matches!(mv,MahjongMove::Discard(t) if t.suit()==suit))
    );
    assert!(m.play(1, Win).is_err());
}

fn wait_hand() -> Vec<Tile> {
    [0, 1, 2, 3, 4, 5, 9, 10, 11, 12, 13, 14, 8]
        .map(Tile)
        .to_vec()
}

#[test]
fn blood_flow_multiple_winners_then_repeat_self_draw_and_lock() {
    let mut m = Round::new(BloodFlow);
    m.hands[0] = vec![Tile(8)];
    m.hands[1] = wait_hand();
    m.hands[2] = wait_hand();
    m.wall = vec![Tile(7), Tile(8)];
    m.play(0, MahjongMove::Discard(Tile(8))).unwrap();
    assert_eq!(m.choices(1), vec![Win, Skip]);
    m.play(1, Win).unwrap();
    m.play(2, Win).unwrap();
    assert_eq!(m.delta, [-2, 1, 1, 0]);
    assert!(m.seats[0].river.is_empty());
    assert_eq!(m.turn, 1);
    m.play(1, Win).unwrap();
    assert_eq!(m.seats[1].wins.len(), 2);
    assert_eq!(m.delta, [-3, 4, 0, -1]);
    assert_eq!(m.hands[1], wait_hand());
    assert!(m.automatic());
    assert!(m.play(2, MahjongMove::Discard(Tile(0))).is_err());
    m.play(2, MahjongMove::Discard(Tile(7))).unwrap();
    assert!(!m.result.is_empty());
}

#[test]
fn win_precedes_pong_and_upgrade_can_be_robbed() {
    let mut m = Round::new(PushDown);
    m.hands[0] = vec![Tile(8)];
    m.hands[1] = vec![Tile(8), Tile(8), Tile(1)];
    m.hands[2] = wait_hand();
    m.wall = vec![Tile(3)];
    m.play(0, MahjongMove::Discard(Tile(8))).unwrap();
    assert_eq!(m.turn, 2);
    m.play(2, Skip).unwrap();
    m.play(1, Pong).unwrap();
    assert_eq!(m.hands[1], vec![Tile(1)]);
    assert_eq!(m.drawn, None);
    m.hands[1].push(Tile(8));
    m.drawn = Some(Tile(8));
    m.play(1, Kong(Tile(8))).unwrap();
    m.play(2, Win).unwrap();
    assert!(m.result.contains("抢杠胡"));
    assert_eq!(m.delta, [0, -1, 1, 0]);
    assert_eq!(m.seats[1].melds[0].0, Meld::Pong);
}

#[test]
fn kong_replacement_privacy_and_interrupted_round() {
    let mut r = room(PushDown);
    let m = r.mahjong.as_mut().unwrap();
    m.hands[0] = vec![Tile(11); 4];
    let left = m.wall.len();
    r.act(0, Action::Mahjong(Kong(Tile(11)))).unwrap();
    assert_eq!(r.view(0).mahjong.unwrap().wall, left - 1);
    assert_eq!(r.view(0).seats[0].delta, 6);
    assert_eq!(r.view(0).seats[0].score, 0);
    assert_ne!(r.view(1).mahjong.unwrap().seats[0].melds[0].1, Tile(11));
    r.act(0, Action::Chat("好".into())).unwrap();
    r.leave(1);
    assert_eq!(r.phase, Phase::Waiting);
    assert!(r.mahjong.unwrap().wall.is_empty());
}

#[test]
fn exposed_and_added_kongs_draw_and_pay_once() {
    for upgrade in [true, false] {
        let mut m = Round::new(PushDown);
        m.wall = vec![Tile(9), Tile(10)];
        if upgrade {
            m.hands[1] = vec![Tile(7), Tile(5)];
            m.seats[1].melds.push((Meld::Pong, Tile(5)));
            m.drawn = Some(Tile(5));
            m.turn = 1;
        } else {
            m.hands[0] = vec![Tile(5)];
            m.hands[1] = vec![Tile(5), Tile(5), Tile(5), Tile(7)];
            m.play(0, MahjongMove::Discard(Tile(5))).unwrap();
            assert_eq!(m.choices(1), vec![Pong, Kong(Tile(5)), Skip]);
        }
        m.play(1, Kong(Tile(5))).unwrap();
        assert_eq!(m.turn, 1);
        assert_eq!(m.drawn, Some(Tile(10)));
        assert_eq!(m.hands[1], [Tile(7), Tile(10)]);
        assert_eq!(m.seats[1].melds, [(Meld::Kong, Tile(5))]);
        assert_eq!(
            m.delta,
            if upgrade {
                [-1, 3, -1, -1]
            } else {
                [-2, 2, 0, 0]
            }
        );
        assert!(m.play(1, Kong(Tile(5))).is_err());
    }
}
