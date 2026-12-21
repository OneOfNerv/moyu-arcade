use super::*;

// The first remaining tile can only form a triplet or start a run.
// Try both paths when the two interpretations overlap.
fn groups(counts: &mut [u8; 34]) -> bool {
    let Some(i) = counts.iter().position(|&n| n > 0) else {
        return true;
    };
    if counts[i] >= 3 {
        counts[i] -= 3;
        let ok = groups(counts);
        counts[i] += 3;
        if ok {
            return true;
        }
    }
    if i >= 27 || i % 9 >= 7 || counts[i + 1] == 0 || counts[i + 2] == 0 {
        return false;
    }
    for n in &mut counts[i..i + 3] {
        *n -= 1;
    }
    let ok = groups(counts);
    for n in &mut counts[i..i + 3] {
        *n += 1;
    }
    ok
}

pub(super) fn points(hand: &[Tile], seat: &MahjongSeat, extra: Option<Tile>) -> Option<i32> {
    if hand.len() + usize::from(extra.is_some()) + seat.melds.len() * 3 != 14 {
        return None;
    }
    let mut counts = [0; 34];
    let mut suits = 0u8;
    for &tile in hand.iter().chain(extra.iter()) {
        if Some(tile.suit()) == seat.missing {
            return None;
        }
        *counts.get_mut(tile.0 as usize)? += 1;
        suits |= 1 << tile.suit();
    }
    for &(kind, tile) in &seat.melds {
        suits |= 1 << tile.suit();
        if counts[tile.0 as usize] > u8::from(kind == Meld::Pong) {
            return None;
        }
    }
    if counts.iter().any(|&n| n > 4) {
        return None;
    }
    if seat.melds.is_empty()
        && [0, 8, 9, 17, 18, 26, 27, 28, 29, 30, 31, 32, 33]
            .iter()
            .all(|&i| counts[i] > 0)
        && counts.contains(&2)
    {
        return Some(8);
    }
    let flush = if matches!(suits, 1 | 2 | 4) { 4 } else { 1 };
    if seat.melds.is_empty() && counts.iter().all(|&n| n % 2 == 0) {
        return Some(4 * flush);
    }
    if counts.iter().filter(|&&n| n == 2).count() == 1
        && counts.iter().all(|&n| matches!(n, 0 | 2 | 3))
    {
        return Some(2 * flush);
    }
    for i in 0..34 {
        if counts[i] >= 2 {
            counts[i] -= 2;
            if groups(&mut counts) {
                return Some(flush);
            }
            counts[i] += 2;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shapes_and_no_wildcards() {
        let score = |tiles: [u8; 14]| points(&tiles.map(Tile), &MahjongSeat::default(), None);
        assert_eq!(
            score([0, 1, 2, 9, 10, 11, 18, 19, 20, 27, 27, 27, 31, 31]),
            Some(1)
        );
        assert_eq!(
            score([0, 1, 2, 9, 10, 11, 18, 19, 20, 27, 28, 29, 31, 31]),
            None
        );
        assert_eq!(
            score([0, 1, 2, 7, 8, 9, 18, 19, 20, 27, 27, 27, 31, 31]),
            None
        );
        assert_eq!(
            score([0, 1, 31, 9, 10, 11, 18, 19, 20, 27, 27, 27, 28, 28]),
            None
        );
        assert_eq!(score([0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6]), Some(16));
        assert_eq!(score([0, 0, 0, 1, 1, 1, 2, 2, 2, 3, 3, 3, 6, 6]), Some(8));
        assert_eq!(
            score([0, 8, 9, 17, 18, 26, 27, 28, 29, 30, 31, 32, 33, 33]),
            Some(8)
        );
    }
}
