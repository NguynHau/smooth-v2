//! Translating English into Vietnamese on this computer, with the small model that Firefox has for it.
//!
//! It is a transformer as Marian trains them: six layers read the sentence, four with a simple recurrent unit write the translation
//! word by word. The weights are whole numbers of one byte. Every row of them belongs to one number that comes out, so a layer is
//! nothing but products of two rows (`Dots`), and they are used as they lie in the file.
use std::collections::HashMap;

/// Multiplies `x` with each of the rows that lie one after another in `rows`, as many as there is room for in `out`. The bytes are
/// signed numbers from -127 to 127.
pub type Dots = fn(x: &[i8], rows: &[u8], out: &mut [i32]);

/// For any processor.
pub fn dots(x: &[i8], rows: &[u8], out: &mut [i32]) {
    for (o, row) in out.iter_mut().zip(rows.chunks_exact(x.len())) {
        *o = x.iter().zip(row).map(|(a, b)| *a as i32 * *b as i8 as i32).sum();
    }
}

/// Numbers in one position of a sentence, and how they are shared out when it looks at the other positions.
const DIM: usize = 384;
const HEADS: usize = 8;
const HEAD: usize = DIM / HEADS;
const READ: usize = 6;
const WRITE: usize = 4;
/// The end of a sentence.
const END: usize = 0;
/// Pieces that stand for no text come first in the list.
const SIGNS: usize = 16;
/// A sentence with more pieces is cut: the model has not seen longer ones, and they take more and more time.
const LONG: usize = 120;

/// Reads the file. Everything in it is looked for by name.
struct File<'a> {
    b: &'a [u8],
    /// Where it is, how many bytes, and its shape.
    all: HashMap<&'a str, (usize, usize, usize, usize)>,
}
fn word(b: &[u8], at: usize) -> Option<usize> {
    usize::try_from(u64::from_le_bytes(b.get(at..at.checked_add(8)?)?.try_into().ok()?)).ok()
}
fn float(b: &[u8], at: usize) -> Option<f32> {
    let f = f32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?);
    f.is_finite().then_some(f)
}
impl<'a> File<'a> {
    fn new(b: &'a [u8]) -> Option<Self> {
        let n = word(b, 8).filter(|n| word(b, 0) == Some(1) && *n < 1000)?;
        let heads: Vec<[usize; 4]> = (0..n).map(|i| Some([word(b, 16 + 32 * i)?, 0, word(b, 32 + 32 * i)?, word(b, 40 + 32 * i)?])).collect::<Option<_>>()?;
        let mut at = 16 + 32 * n;
        let mut names = vec![];
        for h in &heads {
            let end = at.checked_add(h[0])?;
            names.push(std::str::from_utf8(b.get(at..end)?).ok()?.trim_end_matches('\0'));
            at = end;
        }
        let mut shapes = vec![];
        for h in &heads {
            let side = |i: usize| -> Option<usize> { Some(i32::from_le_bytes(b.get(at + 4 * i..at + 4 * i + 4)?.try_into().ok()?).max(0) as usize) };
            shapes.push(if h[2] == 2 { (side(0)?, side(1)?) } else { (0, 0) });
            at = at.checked_add(h[2].checked_mul(4)?).filter(|a| *a < b.len())?;
        }
        at = at.checked_add(8)?.checked_add(word(b, at)?)?;
        let mut all = HashMap::new();
        for ((h, name), (r, c)) in heads.iter().zip(names).zip(shapes) {
            all.insert(name, (at, h[3], r, c));
            at = at.checked_add(h[3]).filter(|a| *a <= b.len())?;
        }
        Some(File { b, all })
    }
    fn floats(&self, name: &str, n: usize) -> Option<Vec<f32>> {
        let (at, len, ..) = *self.all.get(name)?;
        (len == n * 4).then(|| (0..n).map(|i| float(self.b, at + 4 * i)).collect())?
    }
    fn one(&self, name: &str) -> Option<f32> {
        float(self.b, self.all.get(name)?.0).filter(|f| *f > 0.0)
    }
    /// Weights: where they begin, and what they were multiplied with to become whole numbers.
    fn weights(&self, name: &str, shape: (usize, usize)) -> Option<(usize, f32)> {
        let (at, len, r, c) = *self.all.get(name)?;
        let n = r.checked_mul(c)?;
        ((r, c) == shape && len >= n + 4).then_some(())?;
        Some((at, float(self.b, at + n).filter(|f| *f > 0.0)?))
    }
    /// From `from` numbers to `to` numbers, with something added to each at the end.
    fn layer(&self, name: &str, bias: Option<&str>, from: usize, to: usize) -> Option<Layer> {
        let (at, by) = self.weights(name, (from, to))?;
        let bias = match bias {
            Some(b) => self.floats(b, to)?,
            None => vec![0.0; to],
        };
        Some(Layer { at, from, to, fine: self.one(&format!("{name}_QuantMultA"))?, by, bias })
    }
    fn norm(&self, name: &str) -> Option<Norm> {
        Some(Norm { scale: self.floats(&format!("{name}_ln_scale"), DIM)?, bias: self.floats(&format!("{name}_ln_bias"), DIM)? })
    }
    fn look(&self, p: &str) -> Option<Look> {
        let one = |x: &str| self.layer(&format!("{p}_W{x}"), Some(&format!("{p}_b{x}")), DIM, DIM);
        Some(Look { q: one("q")?, k: one("k")?, v: one("v")?, o: one("o")?, norm: self.norm(&format!("{p}_Wo"))? })
    }
    fn think(&self, p: &str) -> Option<Think> {
        let wide = self.floats(&format!("{p}_b1"), 4 * DIM)?.len();
        let up = self.layer(&format!("{p}_W1"), Some(&format!("{p}_b1")), DIM, wide)?;
        Some(Think { up, down: self.layer(&format!("{p}_W2"), Some(&format!("{p}_b2")), wide, DIM)?, norm: self.norm(&format!("{p}_ffn"))? })
    }
}

struct Layer {
    at: usize,
    from: usize,
    to: usize,
    /// What comes in is multiplied with that to become whole numbers.
    fine: f32,
    by: f32,
    bias: Vec<f32>,
}
struct Norm {
    scale: Vec<f32>,
    bias: Vec<f32>,
}
impl Norm {
    /// Add what a layer made to what went into it, and bring that back to an even size.
    fn add(&self, x: &mut [f32], made: &[f32]) {
        for (x, made) in x.as_chunks_mut::<DIM>().0.iter_mut().zip(made.as_chunks::<DIM>().0.iter()) {
            x.iter_mut().zip(made).for_each(|(x, m)| *x += m);
            let mean = x.iter().sum::<f32>() / DIM as f32;
            let size = (x.iter().map(|v| (v - mean) * (v - mean)).sum::<f32>() / DIM as f32).sqrt() + 1e-9;
            for ((x, s), b) in x.iter_mut().zip(&self.scale).zip(&self.bias) {
                *x = (*x - mean) / size * s + b;
            }
        }
    }
}
/// Looks from each position at others.
struct Look {
    q: Layer,
    k: Layer,
    v: Layer,
    o: Layer,
    norm: Norm,
}
struct Think {
    up: Layer,
    down: Layer,
    norm: Norm,
}
struct Writer {
    keep: Layer,
    new: Layer,
    norm: Norm,
    look: Look,
    think: Think,
}

/// A part of a text, and what the model calls it.
struct Piece {
    text: String,
    /// One byte of a character that has no piece of its own.
    byte: Option<u8>,
}
struct Pieces {
    all: Vec<Piece>,
    /// Of each text its number, and how likely it is.
    find: HashMap<String, (usize, f32)>,
    bytes: Vec<usize>,
    /// The longest one, in characters.
    longest: usize,
    /// Less likely than any piece.
    odd: f32,
    /// Other ways to write the same characters: a tree in an array, and the texts they become.
    ways: Vec<u32>,
    texts: Vec<u8>,
}
/// The fields of a message in the format of Protocol Buffers: a number, or bytes.
enum Value<'a> {
    Number(u64),
    Bytes(&'a [u8]),
}
fn fields(mut b: &[u8]) -> Option<Vec<(u64, Value<'_>)>> {
    fn number(b: &mut &[u8]) -> Option<u64> {
        let mut n = 0u64;
        for i in 0..10 {
            let (first, rest) = b.split_first()?;
            *b = rest;
            n |= ((first & 127) as u64).checked_shl(7 * i)?;
            if *first < 128 {
                return Some(n);
            }
        }
        None
    }
    let mut out = vec![];
    while !b.is_empty() {
        let tag = number(&mut b)?;
        let n = match tag & 7 {
            0 => {
                out.push((tag >> 3, Value::Number(number(&mut b)?)));
                continue;
            }
            1 => 8,
            2 => usize::try_from(number(&mut b)?).ok()?,
            5 => 4,
            _ => return None,
        };
        let (now, rest) = (b.get(..n)?, b.get(n..)?);
        out.push((tag >> 3, Value::Bytes(now)));
        b = rest;
    }
    Some(out)
}
impl Pieces {
    fn new(b: &[u8]) -> Option<Self> {
        let mut p = Pieces { all: vec![], find: HashMap::new(), bytes: vec![0; 256], longest: 0, odd: 0.0, ways: vec![], texts: vec![] };
        for (f, v) in fields(b)? {
            match (f, v) {
                (1, Value::Bytes(v)) => {
                    let (mut text, mut likely, mut kind) = (String::new(), 0.0, 1);
                    for x in fields(v)? {
                        match x {
                            (1, Value::Bytes(t)) => text = std::str::from_utf8(t).ok()?.into(),
                            (2, Value::Bytes(f)) => likely = float(f, 0)?,
                            (3, Value::Number(n)) => kind = n,
                            _ => {}
                        }
                    }
                    let byte = if kind == 6 { Some(u8::from_str_radix(text.get(3..5)?, 16).ok()?) } else { None };
                    if let Some(b) = byte {
                        p.bytes[b as usize] = p.all.len();
                    }
                    if kind == 1 {
                        p.longest = p.longest.max(text.chars().count());
                        p.odd = p.odd.min(likely - 10.0);
                        p.find.insert(text.clone(), (p.all.len(), likely));
                    }
                    p.all.push(Piece { text, byte });
                }
                (3, Value::Bytes(v)) => {
                    let ways = fields(v)?.into_iter().find_map(|x| if let (2, Value::Bytes(w)) = x { Some(w) } else { None });
                    let Some(w) = ways.filter(|w| !w.is_empty()) else { continue };
                    let n = u32::from_le_bytes(w.get(..4)?.try_into().ok()?) as usize;
                    p.ways = w.get(4..n.checked_add(4)?)?.as_chunks::<4>().0.iter().map(|c| u32::from_le_bytes(*c)).collect();
                    p.texts = w[n + 4..].to_vec();
                }
                _ => {}
            }
        }
        Some(p)
    }
    /// The longest beginning that is written in another way, and how that is.
    fn way(&self, b: &[u8]) -> Option<(usize, &str)> {
        let next = |u: u32| ((u >> 10) << ((u & (1 << 9)) >> 6)) as usize;
        let mut at = next(*self.ways.first()?);
        let mut found = None;
        for (i, c) in b.iter().enumerate() {
            at ^= *c as usize;
            let Some(u) = self.ways.get(at).filter(|u| **u & (1 << 31 | 0xff) == *c as u32) else { break };
            at ^= next(*u);
            if u >> 8 & 1 == 1 {
                found = Some((i + 1, (*self.ways.get(at)? & 0x7fff_ffff) as usize));
            }
        }
        let (n, text) = found?;
        let t = self.texts.get(text..)?;
        Some((n, std::str::from_utf8(&t[..t.iter().position(|c| *c == 0)?]).ok()?))
    }
    /// Full-width letters, ligatures and the like become ordinary ones, and each word begins with `▁`.
    fn plain(&self, text: &str) -> String {
        let (mut s, mut rest) = (String::new(), text);
        while let Some(c) = rest.chars().next() {
            let (n, now) = self.way(rest.as_bytes()).filter(|w| rest.is_char_boundary(w.0)).unwrap_or((c.len_utf8(), &rest[..c.len_utf8()]));
            s += now;
            rest = &rest[n..];
        }
        s.split_whitespace().map(|w| format!("▁{w}")).collect()
    }
    /// The most likely way to put the text together.
    fn cut(&self, text: &str) -> Vec<usize> {
        let t = self.plain(text);
        let at: Vec<usize> = t.char_indices().map(|c| c.0).chain([t.len()]).collect();
        let n = at.len() - 1;
        let mut best = vec![(f32::MIN, 0, None); n + 1];
        best[0].0 = 0.0;
        for i in 0..n {
            for j in i + 1..=(i + self.longest.max(1)).min(n) {
                let found = self.find.get(&t[at[i]..at[j]]);
                let likely = match found {
                    Some(f) => f.1,
                    None if j == i + 1 => self.odd,
                    None => continue,
                };
                let all = best[i].0 + likely;
                if all > best[j].0 {
                    best[j] = (all, i, found.map(|f| f.0));
                }
            }
        }
        let (mut out, mut j) = (vec![], n);
        while j > 0 {
            let (_, i, id) = best[j];
            match id {
                Some(id) => out.push(id),
                None => out.extend(t[at[i]..at[j]].bytes().rev().map(|b| self.bytes[b as usize])),
            }
            j = i;
        }
        out.reverse();
        out
    }
    fn join(&self, ids: &[usize]) -> String {
        let mut b = vec![];
        for p in ids.iter().filter_map(|i| self.all.get(*i)) {
            match p.byte {
                Some(x) => b.push(x),
                None => b.extend(p.text.replace('▁', " ").bytes()),
            }
        }
        String::from_utf8_lossy(&b).trim().into()
    }
}

pub struct Model {
    file: Vec<u8>,
    dots: Dots,
    pieces: Pieces,
    /// Where the numbers of each piece are, and what they were multiplied with.
    words: (usize, f32),
    reads: Vec<(Look, Think)>,
    writes: Vec<Writer>,
    last: Layer,
}
impl Model {
    /// From the bytes of its two files, or nothing if they are not what this expects.
    pub fn new(file: Vec<u8>, pieces: &[u8], dots: Dots) -> Option<Self> {
        let pieces = Pieces::new(pieces)?;
        let n = pieces.all.len();
        let f = File::new(&file)?;
        let words = f.weights("Wemb", (n, DIM))?;
        let reads = (1..=READ).map(|l| Some((f.look(&format!("encoder_l{l}_self"))?, f.think(&format!("encoder_l{l}_ffn"))?))).collect::<Option<_>>()?;
        let writes = (1..=WRITE).map(|l| {
            let p = format!("decoder_l{l}");
            Some(Writer {
                keep: f.layer(&format!("{p}_rnn_Wf"), Some(&format!("{p}_rnn_bf")), DIM, DIM)?,
                new: f.layer(&format!("{p}_rnn_W"), None, DIM, DIM)?,
                norm: f.norm(&format!("{p}_rnn_ffn"))?,
                look: f.look(&format!("{p}_context"))?,
                think: f.think(&format!("{p}_ffn"))?,
            })
        });
        let writes = writes.collect::<Option<_>>()?;
        // What a piece means and how it is chosen are the same numbers.
        let last = Layer { at: words.0, from: DIM, to: n, fine: f.one("none_QuantMultA")?, by: words.1, bias: f.floats("decoder_ff_logit_out_b", n)? };
        (n > SIGNS).then_some(())?;
        Some(Model { file, dots, pieces, words, reads, writes, last })
    }
    fn run(&self, l: &Layer, x: &[f32]) -> Vec<f32> {
        let rows = &self.file[l.at..l.at + l.from * l.to];
        let mut out = Vec::with_capacity(x.len() / l.from * l.to);
        let (mut whole, mut sums) = (vec![0i8; l.from], vec![0i32; l.to]);
        let back = 1.0 / (l.fine * l.by);
        for x in x.chunks_exact(l.from) {
            whole.iter_mut().zip(x).for_each(|(w, x)| *w = (x * l.fine).round_ties_even().clamp(-127.0, 127.0) as i8);
            (self.dots)(&whole, rows, &mut sums);
            out.extend(sums.iter().zip(&l.bias).map(|(s, b)| *s as f32 * back + b));
        }
        out
    }
    /// `keys` and `values` are those of the positions that are looked at.
    fn look(&self, l: &Look, x: &mut [f32], keys: &[f32], values: &[f32]) {
        let q = self.run(&l.q, x);
        let mut seen = vec![0.0; x.len()];
        let mut parts = vec![0.0; keys.len() / DIM];
        for (q, seen) in q.as_chunks::<DIM>().0.iter().zip(seen.as_chunks_mut::<DIM>().0.iter_mut()) {
            for h in (0..DIM).step_by(HEAD) {
                let q = &q[h..h + HEAD];
                for (p, k) in parts.iter_mut().zip(keys.as_chunks::<DIM>().0.iter()) {
                    *p = q.iter().zip(&k[h..h + HEAD]).map(|(a, b)| a * b).sum::<f32>() / (HEAD as f32).sqrt();
                }
                shares(&mut parts);
                for (p, v) in parts.iter().zip(values.as_chunks::<DIM>().0.iter()) {
                    seen[h..h + HEAD].iter_mut().zip(&v[h..h + HEAD]).for_each(|(s, v)| *s += p * v);
                }
            }
        }
        l.norm.add(x, &self.run(&l.o, &seen));
    }
    fn think(&self, l: &Think, x: &mut [f32]) {
        let mut up = self.run(&l.up, x);
        up.iter_mut().for_each(|v| *v = v.max(0.0));
        l.norm.add(x, &self.run(&l.down, &up));
    }
    /// The numbers of a piece at that position. Before the first word there is none.
    fn word(&self, id: Option<usize>, at: usize) -> Vec<f32> {
        let half = DIM / 2;
        let size = (DIM as f32).sqrt() / self.words.1;
        let turn = |i: usize| at as f32 * (-(10000f32.ln()) / (half - 1) as f32 * i as f32).exp();
        let place = (0..half).map(|i| turn(i).sin()).chain((0..half).map(|i| turn(i).cos()));
        match id {
            Some(id) => self.file[self.words.0 + id * DIM..].iter().zip(place).map(|(b, p)| *b as i8 as f32 * size + p).collect(),
            None => place.collect(),
        }
    }
    /// One sentence. `stop` is asked again and again; nothing comes of it once that says yes.
    fn sentence(&self, ids: &[usize], stop: &dyn Fn() -> bool) -> Option<Vec<usize>> {
        let mut x: Vec<f32> = ids.iter().chain([&END]).enumerate().flat_map(|(i, id)| self.word(Some(*id), i)).collect();
        for (look, think) in &self.reads {
            if stop() {
                return None;
            }
            let (k, v) = (self.run(&look.k, &x), self.run(&look.v, &x));
            self.look(look, &mut x, &k, &v);
            self.think(think, &mut x);
        }
        let read: Vec<_> = self.writes.iter().map(|w| (self.run(&w.look.k, &x), self.run(&w.look.v, &x))).collect();
        let mut kept = vec![vec![0.0f32; DIM]; WRITE];
        let mut out = vec![];
        // A translation has no end only if it goes round in circles.
        for at in 0..ids.len() * 3 + 10 {
            if stop() {
                return None;
            }
            let mut y = self.word(out.last().copied(), at);
            for ((w, kept), (k, v)) in self.writes.iter().zip(&mut kept).zip(&read) {
                let (keep, new) = (self.run(&w.keep, &y), self.run(&w.new, &y));
                for ((c, f), n) in kept.iter_mut().zip(keep).zip(new) {
                    let f = 1.0 / (1.0 + (-f).exp());
                    *c = f * *c + (1.0 - f) * n;
                }
                let made: Vec<f32> = kept.iter().map(|c| c.max(0.0)).collect();
                w.norm.add(&mut y, &made);
                self.look(&w.look, &mut y, k, v);
                self.think(&w.think, &mut y);
            }
            let likely = self.run(&self.last, &y);
            let best = (SIGNS..likely.len()).fold(END, |b, i| if likely[i] > likely[b] { i } else { b });
            if best == END {
                break;
            }
            out.push(best);
        }
        Some(out)
    }
    /// The translation of a sentence, or of as much as was cut off by `sentences`.
    pub fn translate(&self, text: &str, stop: &dyn Fn() -> bool) -> Option<String> {
        let ids = self.pieces.cut(text);
        let mut out = String::new();
        let mut rest = &ids[..];
        while !rest.is_empty() {
            let mut n = rest.len().min(LONG);
            if n < rest.len() {
                // Not in the middle of a word, unless there is no other place.
                n = (1..n).rev().find(|i| self.pieces.all[rest[*i]].text.starts_with('▁')).unwrap_or(n);
            }
            let now = self.pieces.join(&self.sentence(&rest[..n], stop)?);
            if !out.is_empty() {
                out.push(' ');
            }
            out += &now;
            rest = &rest[n..];
        }
        Some(out)
    }
}
fn shares(v: &mut [f32]) {
    let most = v.iter().copied().fold(f32::MIN, f32::max);
    v.iter_mut().for_each(|x| *x = (*x - most).exp());
    let all: f32 = v.iter().sum();
    v.iter_mut().for_each(|x| *x /= all);
}

/// The sentences of a text. The model knows one at a time, and only the one that is being written has to be done again.
pub fn sentences(text: &str) -> Vec<&str> {
    const SHORT: [&str; 26] =
        ["mr", "mrs", "ms", "dr", "prof", "st", "vs", "e.g", "i.e", "fig", "figs", "no", "al", "approx", "eq", "sec", "vol", "pp", "p", "inc", "ltd", "co", "jr", "sr", "cf", "u.s"];
    let (mut out, mut from) = (vec![], 0);
    for (i, c) in text.char_indices() {
        if !c.is_whitespace() || i < from {
            continue;
        }
        let (now, next) = (&text[from..i], text[i..].trim_start());
        let bare = now.trim_end_matches(['"', '\'', ')', ']', '”', '’', '»']);
        let last = bare.trim_end_matches('.').rsplit(|c: char| c.is_whitespace() || c == '(').next().unwrap_or("").to_lowercase();
        let ends = match bare.chars().last() {
            Some('!' | '?' | '…') => true,
            // A letter on its own is somebody's first name.
            Some('.') => bare.ends_with("..") || !SHORT.contains(&last.as_str()) && !(last.chars().count() == 1 && last.chars().all(char::is_alphabetic)),
            _ => false,
        };
        if c == '\n' || ends && next.chars().next().is_some_and(|c| !c.is_lowercase()) {
            out.push(now.trim());
            from = text.len() - next.len();
        }
    }
    out.push(text[from..].trim());
    out.retain(|s| !s.is_empty());
    out
}
/// Is this mostly in another script? Then it cannot be English.
pub fn foreign(text: &str) -> bool {
    let (mut ours, mut others) = (0, 0);
    for c in text.chars().filter(|c| c.is_alphabetic()) {
        if c < '\u{250}' || ('\u{1e00}'..'\u{1f00}').contains(&c) {
            ours += 1;
        } else {
            // One such sign says as much as a few letters.
            others += if c >= '\u{2e80}' { 2 } else { 1 };
        }
    }
    others > ours
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_cut_into_sentences() {
        let all = sentences("Dr. Smith met J. Doe at 3.5 km. \"Really?\" Yes!  See e.g. Fig. 2 of Lee et al. 2020. it goes on... And on");
        assert_eq!(all, ["Dr. Smith met J. Doe at 3.5 km.", "\"Really?\"", "Yes!", "See e.g. Fig. 2 of Lee et al. 2020. it goes on...", "And on"]);
        assert_eq!(sentences("one\ntwo"), ["one", "two"]);
        assert!(sentences(" \n ").is_empty());
    }
    #[test]
    fn other_scripts_are_not_english() {
        assert!(!foreign("Hello 东京") && !foreign("") && !foreign("123") && !foreign("café tiếng Việt"));
        assert!(foreign("今日は天気がいい") && foreign("Привет, how") && foreign("이것은 PC 입니다"));
    }
    #[test]
    fn products_of_rows() {
        let mut out = [0; 2];
        dots(&[1, -2, 127], &[3, 4, 5, 0xff, 0x81, 0x7f], &mut out);
        assert_eq!(out, [3 - 8 + 635, -1 + 254 + 16129]);
    }
    /// A list with these pieces, as the file has it.
    fn list(all: &[(&str, f32, u8)]) -> Vec<u8> {
        let mut out = vec![];
        for (text, likely, kind) in all {
            let mut p = vec![10, text.len() as u8];
            p.extend(text.bytes());
            p.push(21);
            p.extend(likely.to_le_bytes());
            p.extend([24, *kind]);
            out.extend([10, p.len() as u8]);
            out.extend(p);
        }
        out
    }
    #[test]
    fn a_word_is_put_together_from_likely_pieces() {
        let p = Pieces::new(&list(&[("</s>", 0.0, 3), ("▁he", -3.0, 1), ("▁hel", -9.0, 1), ("llo", -2.0, 1), ("lo", -2.0, 1), ("<0xC3>", 0.0, 6), ("<0xA9>", 0.0, 6)])).unwrap();
        assert_eq!(p.cut(" hello  hello"), [1, 3, 1, 3]);
        assert_eq!(p.cut("helloé"), [1, 3, 5, 6]);
        assert_eq!(p.join(&[1, 3, 5, 6, 1]), "helloé he");
        assert!(p.cut("").is_empty());
    }
    #[test]
    fn a_broken_file_is_no_model() {
        let words = list(&[("</s>", 0.0, 3)]);
        for file in [vec![], vec![1; 40], [1u64, 2, 900, 1, 2, 3].iter().flat_map(|n| n.to_le_bytes()).collect(), [1u64, 1, u64::MAX, 1, 2, 3].iter().flat_map(|n| n.to_le_bytes()).collect()] {
            assert!(Model::new(file, &words, dots).is_none());
        }
        assert!(Pieces::new(&[10, 200]).is_none() && Pieces::new(&[255; 30]).is_none());
    }
}
