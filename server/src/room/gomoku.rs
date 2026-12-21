use super::*;

impl Room {
    pub(super) fn start_gomoku(&mut self) {
        let black = if self.phase == Phase::Finished {
            1 - self.board.as_ref().unwrap().black
        } else {
            0
        };
        self.reset();
        self.board.as_mut().unwrap().black = black;
        self.turn = black;
        self.phase = Phase::Playing;
        self.note(format!("{} 执黑先行", self.name(black)));
    }

    pub(super) fn place(&mut self, i: usize, (x, y): Point) -> Check {
        let board = self.board.as_mut().unwrap();
        if x >= SIZE || y >= SIZE {
            return Err("落子超出棋盘");
        }
        if board.cells[y][x].is_some() {
            return Err("此处已有棋子");
        }
        let stone = board.stone(i);
        board.cells[y][x] = Some(stone);
        board.last = Some((x, y));
        let won = !board.winning_line().is_empty();
        let full = board.cells.iter().flatten().all(Option::is_some);
        self.note(format!(
            "{}  {}  {}",
            stone.label(),
            coordinate((x, y)),
            self.name(i)
        ));
        if !won && !full {
            self.turn = 1 - i;
            return Ok(());
        }
        self.phase = Phase::Finished;
        self.result = if won {
            format!("{}棋获胜", stone.label())
        } else {
            "和棋".into()
        };
        for (idx, player) in self.players.iter_mut().enumerate() {
            let seat = &mut player.seat;
            seat.delta = if !won {
                0
            } else if idx == i {
                1
            } else {
                -1
            };
            seat.score += seat.delta;
            seat.ready = seat.bot;
        }
        self.note(self.result.clone());
        Ok(())
    }
}

// Score every unblocked five-point segment for both sides. An immediate win
// outweighs any combination of blocks, then blocking a win takes priority.
pub(super) fn choose(board: &Board, seat: usize) -> Point {
    let mut scores = [[0; SIZE]; SIZE];
    let mine = board.stone(seat);
    for (dx, dy) in AXES {
        for y in 0..SIZE {
            for x in 0..SIZE {
                if x.wrapping_add_signed(4 * dx) >= SIZE || y.wrapping_add_signed(4 * dy) >= SIZE {
                    continue;
                }
                let mut own = 0;
                let mut other = 0;
                let points = [0, 1, 2, 3, 4]
                    .map(|n| (x.wrapping_add_signed(n * dx), y.wrapping_add_signed(n * dy)));
                for (i, j) in points {
                    if let Some(s) = board.cells[j][i] {
                        if s == mine { own += 1 } else { other += 1 }
                    }
                }
                let weight = match (own, other) {
                    (1..=4, 0) => [0, 3, 32, 400, 2_000_000][own],
                    (0, 1..=4) => [0, 2, 24, 350, 50_000][other],
                    _ => continue,
                };
                for (i, j) in points {
                    scores[j][i] += weight;
                }
            }
        }
    }
    (0..SIZE)
        .flat_map(|y| (0..SIZE).map(move |x| (x, y)))
        .filter(|&(x, y)| board.cells[y][x].is_none())
        .max_by_key(|&(x, y)| {
            (
                scores[y][x],
                std::cmp::Reverse(x.abs_diff(CENTER.0) + y.abs_diff(CENTER.1)),
            )
        })
        .expect("a full board ends the game")
}
