use serde::{Deserialize, Serialize};

pub const SIZE: usize = 15;
pub type Point = (usize, usize);
pub const CENTER: Point = (SIZE / 2, SIZE / 2);
pub const AXES: [(isize, isize); 4] = [(1, 0), (0, 1), (1, 1), (1, -1)];

pub fn coordinate((x, y): Point) -> String {
    format!("{}{}", (b'A' + x as u8) as char, y + 1)
}

#[test]
fn five_and_overlines_in_all_directions() {
    for (dx, dy) in [(1, 0), (0, 1), (1, 1), (1, -1)] {
        let mut b = Board::default();
        let point = |n: isize| {
            (
                (n * dx) as usize,
                (if dy < 0 { 14 } else { 0 } + n * dy) as usize,
            )
        };
        for (i, n) in [0, 1, 3, 4, 2, 5].into_iter().enumerate() {
            let (x, y) = point(n);
            b.cells[y][x] = Some(Stone::White);
            b.last = Some((x, y));
            assert_eq!(b.winning_line().len(), if i < 4 { 0 } else { i + 1 });
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
pub enum Stone {
    Black,
    White,
}

impl Stone {
    pub fn label(self) -> &'static str {
        match self {
            Self::Black => "● 黑",
            Self::White => "○ 白",
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Default, Clone, PartialEq, Eq)]
pub struct Board {
    pub black: usize,
    pub cells: [[Option<Stone>; SIZE]; SIZE],
    pub last: Option<Point>,
}

impl Board {
    pub fn stone(&self, seat: usize) -> Stone {
        if seat == self.black {
            Stone::Black
        } else {
            Stone::White
        }
    }

    pub fn winning_line(&self) -> Vec<Point> {
        let Some((x, y)) = self.last else {
            return vec![];
        };
        let Some(stone) = self.cells[y][x] else {
            return vec![];
        };
        let mut line = vec![];
        for (dx, dy) in AXES {
            line.clear();
            line.push((x, y));
            for sign in [-1, 1] {
                let (mut i, mut j) = (x, y);
                loop {
                    i = i.wrapping_add_signed(sign * dx);
                    j = j.wrapping_add_signed(sign * dy);
                    if i >= SIZE || j >= SIZE || self.cells[j][i] != Some(stone) {
                        break;
                    }
                    line.push((i, j));
                }
            }
            if line.len() >= 5 {
                return line;
            }
        }
        vec![]
    }
}
