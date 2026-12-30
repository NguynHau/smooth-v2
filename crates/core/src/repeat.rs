//! Events of your own that come again: by the day, by the week, by the year, and by the lunar calendar of Vietnam.
use crate::calendars::moon;
use crate::date::{minutes, Date};
use crate::store::OwnEvent;
use serde::{Deserialize, Serialize};
use std::cell::OnceCell;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Repeat {
    #[default]
    Never,
    Day,
    Week,
    Year,
    /// The same day of every lunar month, such as the full moon.
    MoonMonth,
    /// The same day of the same lunar month, such as the day somebody died.
    MoonYear,
}
impl Repeat {
    pub const ALL: [Repeat; 6] = [Repeat::Never, Repeat::Day, Repeat::Week, Repeat::Year, Repeat::MoonMonth, Repeat::MoonYear];
    pub fn never(&self) -> bool {
        *self == Repeat::Never
    }
}

/// A day that events are looked for on. Where the moon is takes a while to find out, so that happens once and only if one asks.
pub struct On {
    day: Date,
    moon: OnceCell<(u8, u8, bool)>,
}
impl On {
    pub fn new(day: Date) -> On {
        On { day, moon: OnceCell::new() }
    }
    fn moon(&self) -> (u8, u8, bool) {
        *self.moon.get_or_init(|| moon(self.day))
    }
    /// Whether day `n` of a lunar month is meant. In a month without a 30th that is its last day.
    fn lunar(&self, n: u8) -> bool {
        let d = self.moon().0;
        d == n || n == 30 && d == 29 && moon(self.day.add(1)).0 == 1
    }
    /// When the event starts on this day, if it does.
    pub fn start(&self, e: &OwnEvent) -> Option<i64> {
        let (day, first) = (self.day, Date::of(e.start));
        let is = day == first
            || day > first
                && e.until.is_none_or(|last| day <= last)
                && match e.repeat {
                    Repeat::Never => false,
                    Repeat::Day => true,
                    Repeat::Week => (day.days() - first.days()) % 7 == 0,
                    // 29 February is the 28th in most years.
                    Repeat::Year => day.m == first.m && day.d == first.d.min(day.month_len()),
                    Repeat::MoonMonth => self.lunar(moon(first).0),
                    // A month that comes twice counts the first time, as with the festivals.
                    Repeat::MoonYear => {
                        let (n, month, _) = moon(first);
                        !self.moon().2 && self.moon().1 == month && self.lunar(n)
                    }
                };
        is.then(|| day.at(minutes(e.start)))
    }
}

/// Let it come again in another way. One that no longer does stays on the day where that was chosen, not on its first one.
pub fn change(e: &mut OwnEvent, to: Repeat, shown: Date) {
    if to == e.repeat {
        return;
    }
    if to.never() {
        e.start = On::new(shown).start(e).unwrap_or(e.start);
    }
    (e.repeat, e.until) = (to, None);
}

/// All that start from one moment to another, those without a time left out: they are kept at midnight.
pub fn between(all: &[OwnEvent], from: i64, to: i64) -> impl Iterator<Item = (i64, &OwnEvent)> {
    let (first, last) = (Date::of(from), Date::of(to));
    (0..=last.days() - first.days()).flat_map(move |n| {
        let on = On::new(first.add(n));
        all.iter().filter(|e| minutes(e.start) != 0).filter_map(move |e| Some((on.start(e)?, e))).filter(move |e| (from..=to).contains(&e.0))
    })
}

/// The first of its days from `day` on.
fn after(e: &OwnEvent, day: Date) -> Option<Date> {
    let first = Date::of(e.start);
    let mut day = first.max(day);
    loop {
        if day > first && (e.repeat.never() || e.until.is_some_and(|u| day > u)) {
            return None;
        }
        let on = On::new(day);
        if on.start(e).is_some() {
            return Some(day);
        }
        day = match e.repeat {
            Repeat::Never => return None,
            Repeat::Day => day.add(1),
            Repeat::Week => day.add(7 - (day.days() - first.days()) % 7),
            Repeat::Year => {
                let that = |y| Date::new(y, first.m, first.d.min(Date::new(y, first.m, 1).month_len()));
                Some(that(day.y)).filter(|d| *d > day).unwrap_or_else(|| that(day.y + 1))
            }
            // To the day in this month, day by day at its end, or into the next month.
            Repeat::MoonMonth | Repeat::MoonYear => {
                let (d, n) = (on.moon().0, moon(first).0.min(29));
                day.add(if d < n { n - d } else { 30u8.saturating_sub(d).max(1) } as i64)
            }
        };
    }
}
/// All of its days, which may be without end.
pub fn days(e: &OwnEvent) -> impl Iterator<Item = Date> + '_ {
    std::iter::successors(after(e, Date::of(e.start)), |d| after(e, d.add(1)))
}
/// When it starts next, on another day than `but`. What is kept at midnight lasts all day.
pub fn next(e: &OwnEvent, now: i64, but: Date) -> Option<i64> {
    let today = Date::of(now);
    let start = |d: Date| d.at(minutes(e.start));
    std::iter::successors(after(e, today), |d| after(e, d.add(1))).find(|d| *d != but && (start(*d) >= now || start(*d) == today.at(0))).map(start)
}
/// Whether all of it was before that moment.
pub fn over(e: &OwnEvent, then: i64) -> bool {
    match e.until {
        _ if e.repeat.never() => e.start <= then,
        Some(last) => last.at(0) <= then,
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn event(first: Date, minutes: i64, repeat: Repeat) -> OwnEvent {
        OwnEvent { title: "x".into(), start: first.at(minutes), repeat, until: None }
    }
    fn days(e: &OwnEvent, from: Date, n: i64) -> Vec<Date> {
        (0..n).map(|i| from.add(i)).filter(|d| On::new(*d).start(e).is_some()).collect()
    }
    #[test]
    fn by_the_week_and_by_the_year() {
        let d = Date::new(2026, 12, 30);
        let e = event(d, 450, Repeat::Week);
        assert_eq!(days(&e, d.add(-14), 29), [d, d.add(7), d.add(14)]);
        assert_eq!(On::new(d.add(7)).start(&e), Some(d.add(7).at(450)));
        assert_eq!(days(&event(d, 0, Repeat::Never), d.add(-400), 800), [d]);
        let leap = event(Date::new(2028, 2, 29), 0, Repeat::Year);
        let at = |y, d| Date::new(y, 2, d);
        assert_eq!(days(&leap, Date::new(2027, 1, 1), 365 * 6), [at(2028, 29), at(2029, 28), at(2030, 28), at(2031, 28), at(2032, 29)]);
    }
    #[test]
    fn by_the_day() {
        let d = Date::new(2026, 12, 30);
        let e = OwnEvent { until: Some(d.add(3)), ..event(d, 450, Repeat::Day) };
        assert_eq!(days(&e, d.add(-3), 30), [d, d.add(1), d.add(2), d.add(3)]);
        assert_eq!(super::days(&e).count(), 4);
        assert_eq!(next(&e, d.at(500), d), Some(d.add(1).at(450)));
        assert!(serde_json::to_string(&e).unwrap().contains(r#""repeat":"day""#));
    }
    #[test]
    fn it_ends_after_its_last_day() {
        let d = Date::new(2026, 12, 30);
        let e = OwnEvent { until: Some(d.add(14)), ..event(d, 450, Repeat::Week) };
        assert_eq!(super::days(&e).collect::<Vec<_>>(), [d, d.add(7), d.add(14)]);
        assert_eq!(days(&e, d, 60), [d, d.add(7), d.add(14)]);
        assert_eq!((next(&e, d.add(8).at(0), d), next(&e, d.add(14).at(500), d)), (Some(d.add(14).at(450)), None));
        assert!(over(&e, d.add(15).at(0)) && !over(&e, d.add(13).at(0)) && !over(&OwnEvent { until: None, ..e.clone() }, d.add(999).at(0)));
        // Another way to come again begins without an end, the same one keeps it.
        let (mut same, mut other) = (e.clone(), e.clone());
        change(&mut same, Repeat::Week, d);
        change(&mut other, Repeat::MoonYear, d);
        assert_eq!((same.until, other.until), (e.until, None));
        assert_eq!(serde_json::from_str::<OwnEvent>(&serde_json::to_string(&e).unwrap()).unwrap(), e);
        // Whatever the kind, all days up to the last one and none after it.
        for repeat in [Repeat::Day, Repeat::Year, Repeat::MoonMonth, Repeat::MoonYear] {
            let free = event(d, 0, repeat);
            let five: Vec<_> = super::days(&free).take(5).collect();
            let e = OwnEvent { until: Some(five[4]), ..free };
            assert_eq!(super::days(&e).collect::<Vec<_>>(), five);
        }
    }
    #[test]
    fn one_that_stops_stays_where_that_was_chosen() {
        let d = Date::new(2026, 9, 2);
        for (shown, stays) in [(d.add(91), d.add(91)), (d.add(92), d), (d, d)] {
            let mut e = event(d, 450, Repeat::Week);
            change(&mut e, Repeat::Never, shown);
            assert_eq!(e, event(stays, 450, Repeat::Never));
        }
        let mut e = event(d, 450, Repeat::Week);
        change(&mut e, Repeat::Year, d.add(91));
        assert_eq!(e, event(d, 450, Repeat::Year));
    }
    #[test]
    fn by_the_moon() {
        // The day of the Hung Kings, 10/3.
        let e = event(Date::new(2026, 4, 26), 0, Repeat::MoonYear);
        assert_eq!(days(&e, Date::new(2026, 1, 1), 800), [Date::new(2026, 4, 26), Date::new(2027, 4, 16)]);
        // Every full moon, also in a month that comes twice.
        let full = event(Date::new(2025, 1, 14), 0, Repeat::MoonMonth);
        let all = days(&full, Date::new(2025, 1, 1), 365);
        assert!(all.len() == 12 && all.iter().all(|d| moon(*d).0 == 15), "{all:?}");
        assert_eq!(all.iter().filter(|d| moon(**d).2).count(), 1);
    }
    #[test]
    fn a_month_that_comes_twice_counts_once() {
        // 2025 had the sixth month twice. Whoever died in the second one is remembered in the only one of other years.
        let first = |y| (0..366).map(|i| Date::new(y, 1, 1).add(i)).find(|d| moon(*d) == (10, 6, y == 2025)).unwrap();
        let e = event(first(2025), 0, Repeat::MoonYear);
        assert_eq!(days(&e, Date::new(2025, 1, 1), 365 + 365), [first(2025), first(2026)]);
        let e = event(Date::new(2024, 7, 15), 0, Repeat::MoonYear);
        assert_eq!(moon(Date::of(e.start)), (10, 6, false));
        assert_eq!(days(&e, Date::new(2025, 1, 1), 365).len(), 1);
    }
    #[test]
    fn every_month_has_a_last_day() {
        let first = (0..99).map(|i| Date::new(2026, 1, 1).add(i)).find(|d| moon(*d).0 == 30).unwrap();
        let all = days(&event(first, 0, Repeat::MoonMonth), first, 740);
        assert!(all.len() >= 25 && all.iter().all(|d| moon(d.add(1)).0 == 1), "{all:?}");
        assert!(all.iter().any(|d| moon(*d).0 == 29));
    }
    #[test]
    fn the_next_one_is_the_first_that_a_search_finds() {
        let from = Date::new(2025, 1, 25);
        for repeat in Repeat::ALL {
            for (n, m) in (0..40).flat_map(|n| [(n, 0), (n, 600)]) {
                let e = event(from.add(n), m, repeat);
                for (now, but) in [(0, 0), (5, 9), (36, 36), (170, 171), (200, 0), (399, 400)] {
                    let (now, but) = (from.add(now).at(700), from.add(but));
                    let today = Date::of(now);
                    let slow = (0..800).map(|i| today.add(i)).filter(|d| *d != but).filter_map(|d| On::new(d).start(&e)).find(|s| *s >= now || *s == today.at(0));
                    assert_eq!(next(&e, now, but), slow, "{repeat:?} {n} {m}");
                }
            }
        }
    }
    #[test]
    fn what_starts_soon_goes_past_midnight() {
        let d = Date::new(2026, 12, 30);
        let all = [event(d.add(-6), 10, Repeat::Week), event(d.add(-7), 1430, Repeat::Week), event(d, 0, Repeat::Year), event(d.add(-7), 600, Repeat::Never)];
        let found: Vec<_> = between(&all, d.at(1425), d.at(1425) + 3600).map(|e| e.0).collect();
        assert_eq!(found, [d.at(1430), d.add(1).at(10)]);
    }
    #[test]
    fn lists_of_before_can_be_read() {
        let old: Vec<OwnEvent> = serde_json::from_str(r#"[{"title":"a","start":60}]"#).unwrap();
        assert_eq!(old[0].repeat, Repeat::Never);
        assert_eq!(serde_json::to_string(&old).unwrap(), r#"[{"title":"a","start":60}]"#);
        let e = event(Date::new(2026, 4, 26), 0, Repeat::MoonYear);
        let text = serde_json::to_string(&e).unwrap();
        assert!(text.contains(r#""repeat":"moon_year""#));
        assert_eq!(serde_json::from_str::<OwnEvent>(&text).unwrap(), e);
    }
}
