//! How the tables of the desks order themselves: which column and which way, how numbers and words compare, and how a click turns one into
//! the other. No window and no clock: the view is in [`view`].

use std::cmp::Ordering;

pub mod view;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Up,
    Down,
}

impl Dir {
    pub fn flip(self) -> Dir {
        match self {
            Dir::Up => Dir::Down,
            Dir::Down => Dir::Up,
        }
    }
}

/// which column a table is ordered by and which way, if it is
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Order<K>(pub Option<(K, Dir)>);

impl<K: Copy + PartialEq> Order<K> {
    /// a click on a header: the same column turns the order over, another starts the order that suits it (A to Z for words, most first for
    /// numbers), as the web's tables do
    pub fn click(&mut self, key: K, words: bool) {
        self.0 = Some(match self.0 {
            Some((k, d)) if k == key => (k, d.flip()),
            _ => (key, if words { Dir::Up } else { Dir::Down }),
        });
    }

    pub fn dir_of(&self, key: K) -> Option<Dir> {
        self.0.filter(|(k, _)| *k == key).map(|(_, d)| d)
    }
}

fn gone(v: Option<f64>) -> bool {
    v.is_none_or(|x| !x.is_finite())
}

/// numbers by value; a missing one (none, or not finite) sinks last whichever way the order runs, as on the web
pub fn cmp_num(a: Option<f64>, b: Option<f64>, dir: Dir) -> Ordering {
    match (gone(a), gone(b)) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Greater,
        (false, true) => Ordering::Less,
        (false, false) => {
            let o = a.unwrap_or(0.0).total_cmp(&b.unwrap_or(0.0));
            if dir == Dir::Down { o.reverse() } else { o }
        }
    }
}

/// words by their letters without regard to case, a lower case letter before its capital when only that differs; a missing one sinks last
pub fn cmp_text(a: Option<&str>, b: Option<&str>, dir: Dir) -> Ordering {
    match (a, b) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(a), Some(b)) => {
            let o = a.to_lowercase().cmp(&b.to_lowercase()).then_with(|| b.cmp(a));
            if dir == Dir::Down { o.reverse() } else { o }
        }
    }
}

/// the rows in the order a table shows them (indices; the sort is stable, so equal rows stay as they came)
pub fn arrange<T>(rows: &[T], cmp: impl Fn(&T, &T) -> Ordering) -> Vec<usize> {
    let mut at: Vec<usize> = (0..rows.len()).collect();
    at.sort_by(|a, b| cmp(&rows[*a], &rows[*b]));
    at
}

#[cfg(test)]
mod tests {
    use super::*;

    /// a stand-in for a desk's columns: one that sorts as words, one as numbers
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Key {
        Text,
        Num,
    }

    #[test]
    fn a_click_turns_the_same_column_over_and_starts_another_with_the_order_that_suits_it() {
        let mut o: Order<Key> = Order(Some((Key::Num, Dir::Down)));
        o.click(Key::Num, false);
        assert_eq!(o.0, Some((Key::Num, Dir::Up)));
        o.click(Key::Num, false);
        assert_eq!(o.0, Some((Key::Num, Dir::Down)));
        o.click(Key::Text, true);
        assert_eq!(o.0, Some((Key::Text, Dir::Up)), "words start A to Z");
        o.click(Key::Num, false);
        assert_eq!(o.0, Some((Key::Num, Dir::Down)), "numbers start with the most");
        let mut none: Order<Key> = Order(None);
        none.click(Key::Num, false);
        assert_eq!(none.0, Some((Key::Num, Dir::Down)));
        assert_eq!(o.dir_of(Key::Num), Some(Dir::Down));
        assert_eq!(o.dir_of(Key::Text), None);
    }

    #[test]
    fn numbers_order_by_value_and_a_missing_one_sinks_last_whichever_way_the_order_runs() {
        use Ordering::{Equal, Greater, Less};
        assert_eq!(cmp_num(Some(1.0), Some(2.0), Dir::Up), Less);
        assert_eq!(cmp_num(Some(1.0), Some(2.0), Dir::Down), Greater);
        assert_eq!(cmp_num(Some(2.0), Some(2.0), Dir::Down), Equal);
        for dir in [Dir::Up, Dir::Down] {
            assert_eq!(cmp_num(None, Some(-9.0), dir), Greater);
            assert_eq!(cmp_num(Some(-9.0), None, dir), Less);
            assert_eq!(cmp_num(None, None, dir), Equal);
            assert_eq!(cmp_num(Some(f64::NAN), Some(1.0), dir), Greater, "not a number is missing");
            assert_eq!(cmp_num(Some(f64::INFINITY), Some(1.0), dir), Greater, "so is infinity");
            assert_eq!(cmp_num(Some(f64::NEG_INFINITY), Some(f64::NAN), dir), Equal);
        }
    }

    #[test]
    fn words_order_without_regard_to_case_and_a_missing_one_sinks_last() {
        use Ordering::{Equal, Greater, Less};
        assert_eq!(cmp_text(Some("apple"), Some("Banana"), Dir::Up), Less, "a before B");
        assert_eq!(cmp_text(Some("apple"), Some("Banana"), Dir::Down), Greater);
        assert_eq!(cmp_text(Some("a"), Some("A"), Dir::Up), Less, "a lower case letter first when only that differs");
        assert_eq!(cmp_text(Some("a"), Some("A"), Dir::Down), Greater);
        assert_eq!(cmp_text(Some("x"), Some("x"), Dir::Up), Equal);
        for dir in [Dir::Up, Dir::Down] {
            assert_eq!(cmp_text(None, Some("z"), dir), Greater);
            assert_eq!(cmp_text(Some("z"), None, dir), Less);
            assert_eq!(cmp_text(None, None, dir), Equal);
        }
    }

    #[test]
    fn equal_rows_keep_the_order_they_came_in() {
        let rows = [(1, "a"), (0, "b"), (1, "c"), (0, "d")];
        let at = arrange(&rows, |a, b| cmp_num(Some(a.0 as f64), Some(b.0 as f64), Dir::Up));
        assert_eq!(at, [1, 3, 0, 2]);
        let at = arrange(&rows, |a, b| cmp_num(Some(a.0 as f64), Some(b.0 as f64), Dir::Down));
        assert_eq!(at, [0, 2, 1, 3]);
    }
}
