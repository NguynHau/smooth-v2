//! Days worth knowing about: those of Viet Nam, of the world, and of mathematics.
use crate::calendars::moon;
use crate::date::Date;
use crate::i18n::tr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Holiday {
    name: &'static str,
    /// Whose birthday it is.
    who: Option<&'static str>,
}
impl Holiday {
    /// A day of mathematics, or the birthday of one who did it.
    pub fn maths(&self) -> bool {
        self.who.is_some() || MATHS.iter().any(|d| d.2 == self.name)
    }
    pub fn name(&self) -> String {
        match self.who {
            Some(who) => tr(self.name).replace("{}", who),
            None => tr(self.name).into(),
        }
    }
}

/// Month, day, name.
type Day = (u8, u8, &'static str);

/// By the lunar calendar.
const MOON: [Day; 10] = [
    (1, 1, "Lunar New Year"),
    (1, 2, "Lunar New Year"),
    (1, 3, "Lunar New Year"),
    (1, 15, "First Full Moon Festival"),
    (3, 10, "Hung Kings' Festival"),
    (4, 15, "Buddha's Birthday"),
    (5, 5, "Doan Ngo Festival"),
    (7, 15, "Vu Lan Festival"),
    (8, 15, "Mid-Autumn Festival"),
    (12, 23, "Kitchen Gods' Day"),
];
const VIET_NAM: [Day; 10] = [
    (1, 9, "Vietnamese Students' Day"),
    (2, 3, "Communist Party of Viet Nam founded"),
    (3, 26, "Youth Union Day"),
    (4, 30, "Reunification Day"),
    (5, 19, "Ho Chi Minh's Birthday"),
    (7, 27, "War Invalids and Martyrs Day"),
    (9, 2, "National Day of Viet Nam"),
    (10, 20, "Vietnamese Women's Day"),
    (11, 20, "Vietnamese Teachers' Day"),
    (12, 22, "People's Army Day"),
];
const WORLD: [Day; 9] = [
    (1, 1, "New Year's Day"),
    (2, 14, "Valentine's Day"),
    (3, 8, "International Women's Day"),
    (4, 22, "Earth Day"),
    (5, 1, "International Workers' Day"),
    (6, 1, "Children's Day"),
    (10, 31, "Halloween"),
    (12, 24, "Christmas Eve"),
    (12, 25, "Christmas Day"),
];
const MATHS: [Day; 6] =
    [(2, 7, "e Day"), (3, 14, "International Day of Mathematics"), (5, 12, "Women in Mathematics Day"), (6, 28, "Tau Day"), (7, 22, "Pi Approximation Day"), (11, 23, "Fibonacci Day")];
const BORN: [Day; 14] = [
    (1, 4, "Newton"),
    (1, 15, "Kovalevskaya"),
    (1, 23, "Hilbert"),
    (3, 23, "Noether"),
    (3, 29, "Lê Văn Thiêm"),
    (3, 31, "Descartes"),
    (4, 15, "Euler"),
    (4, 30, "Gauss"),
    (6, 23, "Turing"),
    (7, 1, "Leibniz"),
    (8, 5, "Abel"),
    (9, 17, "Riemann"),
    (10, 25, "Galois"),
    (12, 22, "Ramanujan"),
];

/// Easter Sunday, after the anonymous Gregorian computus.
fn easter(y: i32) -> Date {
    let (a, b, c) = (y % 19, y / 100, y % 100);
    let h = (19 * a + b - b / 4 - (b - (b + 8) / 25 + 1) / 3 + 15) % 30;
    let l = (32 + 2 * (b % 4) + 2 * (c / 4) - h - c % 4) % 7;
    let n = h + l - 7 * ((a + 11 * h + 22 * l) / 451) + 114;
    Date::new(y, (n / 31) as u8, (n % 31 + 1) as u8)
}

/// What day `d` is, those of Viet Nam first.
pub fn on(d: Date) -> Vec<Holiday> {
    let mut v = Vec::new();
    let (day, month, leap) = moon(d);
    let mut add = |name, who| v.push(Holiday { name, who });
    let found = |days: &'static [Day], m: u8, n: u8| days.iter().filter(move |x| (x.0, x.1) == (m, n)).map(|x| x.2);
    // A month that comes twice has its festivals the first time.
    if !leap {
        found(&MOON, month, day).for_each(|n| add(n, None));
    }
    // The last month has 29 or 30 days.
    if month == 12 && day >= 29 && moon(d.add(1)).1 == 1 {
        add("Lunar New Year's Eve", None);
    }
    found(&VIET_NAM, d.m, d.d).for_each(|n| add(n, None));
    if d.y >= 2026 && (d.m, d.d) == (11, 24) {
        add("Viet Nam Culture Day", None);
    }
    found(&WORLD, d.m, d.d).for_each(|n| add(n, None));
    if d.weekday() == 6 {
        // Which Sunday of the month it is.
        match (d.m, d.d.div_ceil(7)) {
            (5, 2) => add("Mother's Day", None),
            (6, 3) => add("Father's Day", None),
            (3 | 4, _) if d == easter(d.y) => add("Easter", None),
            _ => {}
        }
    }
    found(&MATHS, d.m, d.d).for_each(|n| add(n, None));
    found(&BORN, d.m, d.d).for_each(|n| add("Birthday of {}", Some(n)));
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    fn names(y: i32, m: u8, d: u8) -> Vec<&'static str> {
        on(Date::new(y, m, d)).iter().map(|h| h.name).collect()
    }
    #[test]
    fn festivals_follow_the_moon() {
        assert_eq!(names(2026, 2, 16), ["Lunar New Year's Eve"]);
        assert_eq!(names(2026, 2, 17), ["Lunar New Year"]);
        assert_eq!(names(2026, 4, 26), ["Hung Kings' Festival"]);
        assert_eq!(names(2026, 9, 25), ["Mid-Autumn Festival"]);
        assert_eq!(names(2027, 2, 5), ["Lunar New Year's Eve"]);
        assert_eq!(names(2027, 2, 6), ["Lunar New Year"]);
        // 2025 had the sixth month twice; every year has each of them once.
        for y in 2024..2029 {
            let year: Vec<_> = (0..365).flat_map(|i| on(Date::new(y, 1, 1).add(i))).map(|h| h.name).collect();
            for (n, times) in [("Lunar New Year's Eve", 1), ("Lunar New Year", 3), ("Hung Kings' Festival", 1), ("Vu Lan Festival", 1), ("Mid-Autumn Festival", 1)] {
                assert_eq!(year.iter().filter(|x| **x == n).count(), times, "{n} in {y}");
            }
        }
    }
    #[test]
    fn days_that_move_with_the_week() {
        for (y, m, d) in [(2024, 3, 31), (2025, 4, 20), (2026, 4, 5), (2027, 3, 28)] {
            assert!(names(y, m, d).contains(&"Easter"), "{y}");
        }
        assert_eq!(names(2026, 5, 10), ["Mother's Day"]);
        assert_eq!(names(2026, 6, 21), ["Father's Day"]);
    }
    #[test]
    fn knows_the_days_of_mathematics() {
        let maths = |m, d| on(Date::new(2027, m, d)).iter().map(Holiday::maths).collect::<Vec<_>>();
        assert!(MATHS.iter().chain(&BORN).all(|d| maths(d.0, d.1).contains(&true)));
        assert_eq!((maths(3, 14), maths(4, 30), maths(5, 19)), (vec![true], vec![false, true], vec![false]));
    }
    #[test]
    fn several_on_one_day() {
        assert_eq!(names(2027, 4, 30), ["Reunification Day", "Birthday of {}"]);
        assert_eq!(names(2027, 3, 14), ["International Day of Mathematics"]);
        assert!(names(2025, 11, 24).is_empty() && names(2026, 11, 24) == ["Viet Nam Culture Day"]);
        assert!(on(Date::new(2027, 4, 15))[0].name().contains("Euler"));
    }
}
