//! What programs offer in the menu of their button on the taskbar: recent folders, sites, things to do.

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Jump {
    pub label: String,
    /// Empty for a file that the program itself opens.
    pub exe: String,
    pub args: String,
}
/// Without a title these are the tasks of the program, which stay the same.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Group {
    pub title: String,
    pub jumps: Vec<Jump>,
}

/// Windows names the file of a program after the CRC-64 of its id in capitals.
pub fn file_name(id: &str) -> String {
    let mut c = u64::MAX;
    for b in id.to_uppercase().encode_utf16().flat_map(u16::to_le_bytes) {
        c ^= b as u64;
        for _ in 0..8 {
            c = if c & 1 == 1 { c >> 1 ^ 0x92C6_4265_D321_39A4 } else { c >> 1 };
        }
    }
    format!("{c:x}.customDestinations-ms")
}

/// Does the program list anything recent itself? Many only have tasks and leave the files to Windows.
pub fn has_recent(groups: &[Group]) -> bool {
    groups.iter().any(|g| !g.title.is_empty() && g.jumps.iter().any(|j| !j.label.is_empty()))
}
/// Files as lines of a menu, by their names. Where two have the same one, the folder tells them apart.
pub fn documents(files: Vec<String>) -> Vec<Jump> {
    // One in the cloud has an address in place of a path.
    let parts = |f: &String| match f.contains("://") {
        true => f.split('?').next().and_then(|f| f.rsplit_once('/')).map(|(at, n)| (plain(at), plain(n))),
        false => f.rsplit_once('\\').map(|(at, n)| (at.to_string(), n.to_string())),
    };
    let (folders, names): (Vec<_>, Vec<_>) = files.iter().map(|f| parts(f).unwrap_or_else(|| (String::new(), f.clone()))).unzip();
    let twice = |n: &str| names.iter().filter(|x| x.eq_ignore_ascii_case(n)).count() > 1;
    let label = |n: &str, at: &str| if twice(n) { format!("{n} — {at}") } else { n.to_string() };
    files.iter().zip(names.iter().zip(&folders)).map(|(f, (n, at))| Jump { label: label(n, at), exe: String::new(), args: f.clone() }).collect()
}
/// An address with its `%20` and the like as what they stand for.
fn plain(address: &str) -> String {
    let (b, mut out, mut i) = (address.as_bytes(), vec![], 0);
    while i < b.len() {
        let code = b.get(i + 1..i + 3).filter(|_| b[i] == b'%').and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok());
        out.push(code.unwrap_or(b[i]));
        i += if code.is_some() { 3 } else { 1 };
    }
    String::from_utf8(out).unwrap_or_else(|_| address.into())
}

/// What Office calls the program with that id, if it is one that keeps a list of the files it opened.
pub fn office(id: &str) -> Option<&'static str> {
    let id = id.to_uppercase();
    [("WINWORD.EXE", "Word"), ("EXCEL.EXE", "Excel"), ("POWERPNT.EXE", "PowerPoint")].into_iter().find(|(exe, _)| id.contains(exe)).map(|(_, name)| name)
}
/// One line of that list, `[F00000000][T01DCD91724260960][O00000000]*C:\a.docx`: when it was opened, and what.
fn opened(line: &str) -> Option<(i64, &str)> {
    let (marks, path) = line.split_once('*')?;
    // Windows counts tenths of microseconds since 1601.
    let t = i64::from_str_radix(marks.split_once("[T")?.1.split(']').next()?, 16).ok()?;
    (!path.is_empty()).then_some((t / 10_000_000 - 11_644_473_600, path))
}
/// The files that were opened since then, the last one first.
pub fn since(lines: &[String], then: i64) -> Vec<String> {
    let mut all: Vec<_> = lines.iter().filter_map(|l| opened(l)).filter(|o| o.0 >= then).collect();
    all.sort_by_key(|o| std::cmp::Reverse(o.0));
    let mut out: Vec<String> = vec![];
    for (_, path) in all {
        if !out.iter().any(|o| o.to_lowercase() == path.to_lowercase()) {
            out.push(path.into());
        }
    }
    out
}

/// What fits in a menu: the program's own order, no more than `most` in all, without `known`, which the menu has already.
/// Its tasks are few, so they come before a long list of files takes all the room.
pub fn fit(groups: &[Group], most: usize, known: &[&str]) -> Vec<Group> {
    let mut left = most;
    let mut take = |g: &Group| {
        let fresh = g.jumps.iter().filter(|j| !j.label.is_empty() && !(g.title.is_empty() && known.iter().any(|k| k.to_lowercase() == j.label.to_lowercase())));
        let jumps: Vec<_> = fresh.take(left).cloned().collect();
        left -= jumps.len();
        Group { title: g.title.clone(), jumps }
    };
    let tasks: Vec<_> = groups.iter().map(|g| g.title.is_empty().then(|| take(g))).collect();
    let mut out: Vec<Group> = groups.iter().zip(tasks).map(|(g, t)| t.unwrap_or_else(|| take(g))).collect();
    out.retain(|g| !g.jumps.is_empty());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn files_are_named_like_windows_does() {
        assert_eq!(file_name("Microsoft.VisualStudioCode"), "1ced32d74a95c7bc.customDestinations-ms");
        assert_eq!(file_name("chrome"), "5d696d521de238c3.customDestinations-ms");
    }
    #[test]
    fn a_menu_takes_what_fits() {
        let g = |title: &str, labels: &[&str]| Group { title: title.into(), jumps: labels.iter().map(|l| Jump { label: l.to_string(), ..Default::default() }).collect() };
        let all = [g("", &["New Window", "Agents"]), g("Recent", &["a", "", "New window", "b", "c"]), g("More", &["d"])];
        assert_eq!(fit(&all, 4, &["New window"]), [g("", &["Agents"]), g("Recent", &["a", "New window", "b"])]);
        assert_eq!(fit(&all, 0, &[]), []);
        assert_eq!(fit(&[all[1].clone(), all[0].clone()], 3, &[]), [g("Recent", &["a"]), all[0].clone()]);
        assert!(has_recent(&all) && !has_recent(&[all[0].clone(), g("Recent", &[""])]));
    }
    #[test]
    fn files_with_the_same_name_say_where_they_are() {
        let files = [r"D:\My work\画板.slnx", r"C:\One\Demo.sln", r"C:\Two\DEMO.sln"].map(String::from);
        let all = documents(files.to_vec());
        assert_eq!(all.iter().map(|j| j.label.as_str()).collect::<Vec<_>>(), ["画板.slnx", r"Demo.sln — C:\One", r"DEMO.sln — C:\Two"]);
        assert!(all.iter().zip(&files).all(|(j, f)| j.exe.is_empty() && j.args == *f));
        let cloud = ["https://d.docs.live.net/1/B%C3%A1o%20c%C3%A1o.docx?web=1", "https://x.net/100%.docx", "a.docx"].map(String::from);
        assert_eq!(documents(cloud.to_vec()).iter().map(|j| j.label.as_str()).collect::<Vec<_>>(), ["Báo cáo.docx", "100%.docx", "a.docx"]);
    }
    #[test]
    fn office_says_when_a_file_was_opened() {
        assert_eq!(["Microsoft.Office.WINWORD.EXE.15", r"C:\Office16\excel.exe", "Notes"].map(office), [Some("Word"), Some("Excel"), None]);
        let line = |t: i64, path: &str| format!("[F00000000][T{:016X}][O00000000]*{path}", (t + 11_644_473_600) * 10_000_000);
        let all = [line(50, r"C:\old.docx"), line(100, r"C:\a*.docx"), line(300, r"C:\b.docx"), line(200, r"c:\B.docx"), line(400, ""), "[T1]".into(), "[Tx]*C:\\c".into(), String::new()];
        assert_eq!(since(&all, 100), [r"C:\b.docx", r"C:\a*.docx"]);
        assert!(since(&all, 301).is_empty());
    }
}
