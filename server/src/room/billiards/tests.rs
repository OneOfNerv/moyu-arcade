use super::*;

fn room() -> Room {
    let mut r = Room::new(12, 1, "甲".into(), Game::Pool);
    r.join(2, "乙".into()).unwrap();
    r.act(0, Action::Ready).unwrap();
    r.act(1, Action::Ready).unwrap();
    r
}
fn shoot(r: &mut Room, d: V, power: u8) {
    let shot = d.shot(power);
    r.act(r.turn, shot.clone()).unwrap();
    assert!(r.act(r.turn, shot).is_err());
    assert!(r.tick(Instant::now() + Duration::from_secs(7)));
    assert!(!r.pool.as_ref().unwrap().state.moving());
}
fn set_line(r: &mut Room, n: usize) {
    let p = &mut r.pool.as_mut().unwrap().state;
    p.balls[0] = Some(Ball::at(V(500., 350.)));
    p.balls[n] = Some(Ball::at(V(500., 200.)));
}
#[test]
fn break_foul_and_free_placement_are_authoritative() {
    let mut r = room();
    assert!(r.act(1, V(1., 0.).shot(60)).is_err());
    assert!(r.act(0, Action::PutCue(200, 200)).is_err());
    for shot in [
        V(0., 0.).shot(50),
        V(1., 0.).shot(0),
        V(1., 0.).shot(101),
        Action::Pass,
    ] {
        assert!(r.act(0, shot).is_err());
    }
    shoot(&mut r, V(1., 0.), 5);
    assert_eq!(r.turn, 1);
    let deadline = r.deadline;
    assert!(
        r.act(1, Action::PutCue(pool::FOOT_SPOT as u16, 250))
            .is_err()
    );
    assert!(r.act(1, Action::PutCue(1, 1)).is_err());
    assert!(r.act(1, V(1., 0.).shot(100)).is_err());
    r.act(1, Action::PutCue(250, 250)).unwrap();
    assert_eq!(deadline, r.deadline);
    shoot(&mut r, V(1., 0.), 100);
    assert_eq!(r.pool.as_ref().unwrap().state.first_hit, Some(1));
    r.leave(2);
    assert_eq!(r.phase, Phase::Waiting);
    assert_eq!(r.view(0).pool.unwrap(), Pool::default());
}

#[test]
fn opening_stays_open_then_groups_continue_and_black_wins() {
    let mut r = room();
    for n in [1, 9] {
        set_line(&mut r, n);
        shoot(&mut r, V(0., -1.), 55);
        assert_eq!(r.turn, 0);
        let p = r.view(0).pool.unwrap();
        assert!(p.balls[n].is_none());
        assert_eq!(p.solids, if n == 1 { None } else { Some(1) });
    }
    let p = &mut r.pool.as_mut().unwrap().state;
    p.balls[9..].fill(None);
    set_line(&mut r, 8);
    shoot(&mut r, V(0., -1.), 55);
    assert_eq!(r.phase, Phase::Finished);
    assert_eq!(r.view(0).seats[0].score, 1);
    assert_eq!(r.view(1).seats[1].score, -1);
    for i in 0..2 {
        r.act(i, Action::Ready).unwrap();
    }
    assert_eq!(r.turn, 1);
    assert_eq!(r.view(0).pool.unwrap().shots, 0);
}
#[test]
fn black_respotted_on_break_then_illegal_black_loses() {
    let mut r = room();
    set_line(&mut r, 8);
    shoot(&mut r, V(0., -1.), 55);
    assert!(r.view(0).pool.unwrap().balls[8].is_some());
    let shooter = r.turn;
    set_line(&mut r, 8);
    shoot(&mut r, V(0., -1.), 55);
    assert_eq!(r.phase, Phase::Finished);
    assert_eq!(r.view(0).seats[shooter].delta, -1);
}

#[test]
fn wrong_first_ball_no_rail_and_scratch_pass_ball_in_hand() {
    for (n, power) in [(9, 55), (1, 16), (0, 55)] {
        let mut r = room();
        let p = &mut r.pool.as_mut().unwrap().state;
        p.shots = 2;
        p.solids = Some(0);
        set_line(&mut r, n);
        shoot(&mut r, V(0., -1.), power);
        assert_eq!(r.turn, 1);
        assert!(r.view(1).pool.unwrap().balls[0].is_none());
        if n == 1 {
            assert_eq!(r.pool.as_ref().unwrap().state.first_hit, Some(1));
        }
    }
}
#[test]
fn bots_can_finish_a_full_game() {
    let mut r = room();
    for _ in 0..240 {
        if r.phase == Phase::Finished {
            return;
        }
        let action = choose(&r.pool.as_ref().unwrap().state, r.turn);
        r.act(r.turn, action).unwrap();
        if r.pool.as_ref().unwrap().state.moving() {
            assert!(r.tick(Instant::now() + Duration::from_secs(7)));
        }
    }
    panic!("{:?}", r.log);
}
