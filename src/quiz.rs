//! Practice questions of a lesson: what a source hands over, how it is kept in the lesson folder
//! (`quiz.json`, and `q1.webp`, `q1.jpg`, `q2.webp`...), and the small script the website loads on request.
//!
//! Texts stay as the source wrote them, with `**bold**` and `$$LaTeX$$`. Phones get finished HTML,
//! because a LaTeX library is larger than a hundred quizzes.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::Path;

pub const QUIZ: &str = "quiz.json";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Quiz {
    /// What the lesson builds on.
    pub starter: Vec<Question>,
    /// What the lesson taught.
    pub exit: Vec<Question>,
    /// What to remember.
    pub points: Vec<String>,
    pub mistakes: Vec<Mistake>,
    pub images: Vec<Image>,
    /// Questions left out, and why.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub skipped: Vec<String>,
}

/// A common mistake, and what helps against it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mistake {
    pub mistake: String,
    pub help: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Image {
    pub file: String,
    pub w: u32,
    pub h: u32,
    pub bytes: u64,
    /// Size of the copy for browsers without WebP. Quizzes from before there were copies have none.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub jpeg: u64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub alt: String,
    /// Must be shown with the picture.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub credit: String,
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Question {
    pub ask: String,
    /// Place in `Quiz::images`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<usize>,
    #[serde(flatten)]
    pub answer: Answer,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Answer {
    Choice { options: Vec<Choice>, right: Vec<usize> },
    /// Every text that counts as right, the best one first.
    Short(Vec<String>),
    Match(Vec<(String, String)>),
    /// In the right order.
    Order(Vec<String>),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Choice {
    Text(String),
    /// Place in `Quiz::images`, and a label such as "A".
    Image(usize, String),
}

impl Question {
    /// Why this question cannot be asked on a phone, if so.
    pub fn problem(&self) -> Option<String> {
        let mut texts = vec![&self.ask];
        match &self.answer {
            Answer::Choice { options, right } => {
                if right.is_empty() || right.iter().any(|r| *r >= options.len()) {
                    return Some("no right answer is given".into());
                }
                if options.len() < 2 {
                    return Some("there is nothing to choose".into());
                }
                texts.extend(options.iter().map(|o| match o {
                    Choice::Text(t) | Choice::Image(_, t) => t,
                }));
            }
            Answer::Short(accept) => {
                if !accept.iter().any(|a| typed(a).is_some()) {
                    return Some("the answer cannot be typed on a phone".into());
                }
            }
            Answer::Match(pairs) => {
                if pairs.len() < 2 {
                    return Some("there is nothing to match".into());
                }
                texts.extend(pairs.iter().flat_map(|p| [&p.0, &p.1]));
            }
            Answer::Order(items) => {
                if items.len() < 2 {
                    return Some("there is nothing to put in order".into());
                }
                texts.extend(items);
            }
        }
        texts.into_iter().find_map(|t| html(t).err())
    }
}

impl Quiz {
    pub fn questions(&self) -> usize {
        self.starter.len() + self.exit.len()
    }

    /// The questions for the website, as a script: pages opened from an SD card may not read JSON.
    pub fn script(&self) -> String {
        let text = |t: &str| html(t).unwrap_or_else(|_| escape(t));
        let notes: Vec<(String, Value)> = self
            .mistakes
            .iter()
            .map(|m| (format!("{} {}", m.mistake, m.help), json!([text(&m.mistake), text(&m.help)])))
            .chain(self.points.iter().map(|p| (p.clone(), json!([text(p)]))))
            .collect();
        let sources: Vec<HashSet<String>> = notes.iter().map(|n| words(&n.0)).collect();
        let one = |q: &Question| {
            let mut out = json!({ "q": text(&q.ask) });
            match &q.answer {
                Answer::Choice { options, right } => {
                    let answers = right.iter().filter_map(|r| match options.get(*r)? {
                        Choice::Text(t) => Some(words(t)),
                        Choice::Image(..) => None,
                    });
                    if let Some(n) = closest(&words(&q.ask), &answers.flatten().collect(), &sources) {
                        out["n"] = json!(n);
                    }
                    out["r"] = json!(right);
                    out["c"] = options
                        .iter()
                        .map(|o| match o {
                            Choice::Text(t) => json!(text(t)),
                            Choice::Image(n, t) => json!([n, text(t)]),
                        })
                        .collect();
                }
                Answer::Short(accept) => {
                    out["s"] = accept.iter().filter_map(|a| typed(a)).collect();
                }
                Answer::Match(pairs) => {
                    out["m"] = pairs.iter().map(|p| json!([text(&p.0), text(&p.1)])).collect();
                }
                Answer::Order(items) => {
                    out["o"] = items.iter().map(|i| text(i)).collect();
                }
            }
            if let Some(n) = q.image {
                out["i"] = json!(n);
            }
            out
        };
        let mut data = json!({
            "s": self.starter.iter().map(one).collect::<Vec<_>>(),
            "e": self.exit.iter().map(one).collect::<Vec<_>>(),
            "n": notes.into_iter().map(|n| n.1).collect::<Vec<_>>(),
            "i": self.images.iter().map(|i| match i.credit.as_str() {
                "" => json!([i.file, i.w, i.h, i.alt, i.bytes]),
                credit => json!([i.file, i.w, i.h, i.alt, i.bytes, credit]),
            }).collect::<Vec<_>>(),
        });
        if self.jpegs() && !self.images.is_empty() {
            data["j"] = json!(1);
        }
        // Old browsers end the line at these two characters, even inside a text.
        let data = data.to_string().replace('\u{2028}', "\\u2028").replace('\u{2029}', "\\u2029");
        format!("onebarQuiz.data({data})")
    }

    /// Whether browsers without WebP can show every picture.
    pub fn jpegs(&self) -> bool {
        self.images.iter().all(|i| i.jpeg > 0)
    }

    /// The files of all pictures.
    pub fn pictures(&self) -> Vec<String> {
        let copies = self.images.iter().filter(|_| self.jpegs()).map(|i| i.file.replace(".webp", ".jpg"));
        self.images.iter().map(|i| i.file.clone()).chain(copies).collect()
    }

    /// Checks that all files are there.
    pub fn read(folder: &Path) -> Option<Self> {
        let quiz: Self = serde_json::from_slice(&std::fs::read(folder.join(QUIZ)).ok()?).ok()?;
        quiz.pictures().iter().all(|f| folder.join(f).is_file()).then_some(quiz)
    }
}

/// The beginnings of the words that carry meaning, so that "triangle" also finds "triangles".
fn words(text: &str) -> HashSet<String> {
    const COMMON: [&str; 36] = [
        "about", "after", "answer", "because", "before", "being", "below", "between", "correct",
        "could", "does", "each", "following", "from", "have", "into", "lesson", "match", "more",
        "often", "only", "other", "over", "pupils", "should", "statement", "than", "that", "their",
        "there", "these", "they", "this", "what", "which", "with",
    ];
    text.to_lowercase()
        .split(|c: char| !c.is_alphabetic())
        .filter(|w| w.chars().count() > 3 && !COMMON.contains(w))
        .map(|w| w.chars().take(6).collect())
        .collect()
}

/// The note that explains a question, only if that is clear. Sources do not say which note belongs to
/// which question, and a wrong hint is worse than none. So the note must share three words with the
/// question and its right answer, two more than any other note, and hold most of the answer.
fn closest(ask: &HashSet<String>, answer: &HashSet<String>, notes: &[HashSet<String>]) -> Option<usize> {
    let all: HashSet<String> = ask.union(answer).cloned().collect();
    let shared = |n: usize| notes[n].intersection(&all).count();
    let best = (0..notes.len()).max_by_key(|n| shared(*n))?;
    let others = (0..notes.len()).filter(|n| *n != best).map(shared).max().unwrap_or(0);
    let explained = notes[best].intersection(answer).count();
    let clear = shared(best) >= 3
        && shared(best) >= others + 2
        && !answer.is_empty()
        && explained * 5 >= answer.len() * 3
        && shared(best) * 10 >= notes[best].len() * 3;
    clear.then_some(best)
}

/// A right answer as a student can type it, or nothing if the keyboard of a phone is not enough.
fn typed(answer: &str) -> Option<String> {
    let mut out = String::new();
    for (n, part) in answer.split("$$").enumerate() {
        if n % 2 == 1 {
            Tex::parse(part).ok()?.iter().for_each(|t| t.plain(&mut out));
        } else {
            out.push_str(part);
        }
    }
    let out = out.trim().replace("**", "");
    let easy = |c: char| (c as u32) < 0x250 || "–−‘’“”′€".contains(c);
    (!out.is_empty() && out.chars().all(easy)).then_some(out)
}

pub(crate) fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Safe HTML for a text with `**bold**`, `*stressed*`, `` `code` ``, gaps `{{ }}` and `$$LaTeX$$`.
pub fn html(text: &str) -> Result<String, String> {
    let parts: Vec<&str> = text.trim().split("$$").collect();
    if parts.len() % 2 == 0 {
        return Err("a formula has no end".into());
    }
    // Formulas wait behind single characters, so that bold text can contain them.
    let hold = |n: usize| char::from_u32(0xE000 + n as u32).unwrap_or(' ');
    let mut formulas = Vec::new();
    let mut out = String::new();
    for (n, part) in parts.iter().enumerate() {
        if n % 2 == 1 {
            let mut f = String::new();
            Tex::parse(part)?.iter().for_each(|t| t.html(&mut f));
            out.push(hold(formulas.len()));
            formulas.push(f);
        } else {
            out.push_str(&escape(part));
        }
    }
    while let Some((before, rest)) = out.split_once("{{") {
        let Some((inside, after)) = rest.split_once("}}") else { break };
        if !inside.trim().is_empty() {
            break;
        }
        out = format!("{before}____{after}");
    }
    for (mark, tag) in [("**", "b"), ("`", "code"), ("*", "i")] {
        out = marked(&out, mark, tag);
    }
    out = out.replace("\r\n", "\n").replace('\n', "<br>");
    for (n, f) in formulas.iter().enumerate() {
        out = out.replace(hold(n), f);
    }
    Ok(out)
}

fn marked(text: &str, mark: &str, tag: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once(mark) {
        match after.split_once(mark) {
            Some((inside, next)) if !inside.is_empty() && inside.trim() == inside => {
                out += &format!("{before}<{tag}>{inside}</{tag}>");
                rest = next;
            }
            _ => {
                out += before;
                out += mark;
                rest = after;
            }
        }
    }
    out + rest
}

/// The small part of LaTeX that school questions use.
#[derive(Debug, PartialEq)]
enum Tex {
    Text(String),
    Raised(Vec<Tex>),
    Lowered(Vec<Tex>),
    Fraction(Vec<Tex>, Vec<Tex>),
    Choose(Vec<Tex>, Vec<Tex>),
    /// With the sign √, ∛ or ∜.
    Root(char, Vec<Tex>),
    Bold(Vec<Tex>),
    Column(Vec<Vec<Tex>>),
}

const SYMBOLS: [(&str, &str); 43] = [
    ("times", " × "), ("div", " ÷ "), ("leq", " ≤ "), ("le", " ≤ "), ("geq", " ≥ "), ("ge", " ≥ "),
    ("neq", " ≠ "), ("ne", " ≠ "), ("approx", " ≈ "), ("equiv", " ≡ "), ("propto", " ∝ "),
    ("pm", " ± "), ("mapsto", " ↦ "), ("cdot", "·"), ("pi", "π"), ("theta", "θ"), ("alpha", "α"),
    ("beta", "β"), ("lambda", "λ"), ("mu", "μ"), ("xi", "ξ"), ("Omega", "Ω"), ("Delta", "Δ"),
    ("square", "□"), ("circ", "°"), ("triangle", "△"), ("angle", "∠"), ("emptyset", "∅"),
    ("star", "⋆"), ("uparrow", "↑"), ("prime", "′"), ("infty", "∞"), ("degree", "°"),
    ("cos", "cos "), ("sin", "sin "), ("tan", "tan "), ("arctan", "arctan "), ("quad", "  "),
    ("space", " "), (";", " "), (",", " "), (" ", " "), ("%", "%"),
];

struct Reader {
    left: std::iter::Peekable<std::vec::IntoIter<char>>,
}

impl Reader {
    /// Reads up to the end of the formula or of the current group.
    fn group(&mut self, ends: bool) -> Result<Vec<Tex>, String> {
        let mut out: Vec<Tex> = Vec::new();
        while let Some(c) = self.left.next() {
            let next = match c {
                '}' if ends => return Ok(out),
                '}' => return Err("a formula has too many brackets".into()),
                '{' => {
                    out.extend(self.group(true)?);
                    continue;
                }
                '^' => Tex::Raised(self.one()?),
                '_' => Tex::Lowered(self.one()?),
                '\\' => {
                    let name = self.name();
                    match name.as_str() {
                        // These divide everything around them.
                        "over" => return Ok(vec![Tex::Fraction(out, self.group(ends)?)]),
                        "choose" => return Ok(vec![Tex::Choose(out, self.group(ends)?)]),
                        _ => self.command(&name)?,
                    }
                }
                _ => Tex::Text(Self::sign(c, &out)),
            };
            out.push(next);
        }
        if ends { Err("a formula has too few brackets".into()) } else { Ok(out) }
    }

    /// Spaces mean nothing in formulas; signs between two things get their own.
    fn sign(c: char, before: &[Tex]) -> String {
        let between = match before.iter().rfind(|t| !matches!(t, Tex::Text(t) if t.trim().is_empty())) {
            None => false,
            Some(Tex::Text(t)) => !t.trim_end().ends_with(|c| "([,/=<>+−±×÷≤≥≠≈≡∝".contains(c)),
            Some(_) => true,
        };
        match c {
            c if c.is_whitespace() => String::new(),
            '~' => " ".into(),
            '\'' => "′".into(),
            '-' if between => " − ".into(),
            '-' => "−".into(),
            '+' | '=' | '<' | '>' | '×' | '÷' | '≤' | '≥' | '≠' | '≈' if between => format!(" {c} "),
            c => c.into(),
        }
    }

    fn name(&mut self) -> String {
        let mut name = String::new();
        while let Some(c) = self.left.next_if(|c| c.is_ascii_alphabetic() || name.is_empty()) {
            name.push(c);
            if !c.is_ascii_alphabetic() {
                break;
            }
        }
        name
    }

    fn skip_spaces(&mut self) {
        while self.left.next_if(|c| c.is_whitespace()).is_some() {}
    }

    /// What a command works on: a group, a command or a single character.
    fn one(&mut self) -> Result<Vec<Tex>, String> {
        self.skip_spaces();
        match self.left.next() {
            Some('{') => self.group(true),
            Some('\\') => {
                let name = self.name();
                Ok(vec![self.command(&name)?])
            }
            Some(c) => Ok(vec![Tex::Text(Self::sign(c, &[]))]),
            None => Err("a formula stops too early".into()),
        }
    }

    fn raw(&mut self) -> Result<String, String> {
        self.skip_spaces();
        if self.left.next() != Some('{') {
            return Err("a formula misses a bracket".into());
        }
        let mut text = String::new();
        for c in self.left.by_ref() {
            match c {
                '}' => return Ok(text),
                '\\' | '{' | '$' => break,
                c => text.push(c),
            }
        }
        Err("a formula has a text that is too complicated".into())
    }

    /// Puts a sign such as a dot on the last character.
    fn over(&mut self, sign: char) -> Result<Tex, String> {
        let mut text = String::new();
        self.one()?.iter().for_each(|t| t.plain(&mut text));
        Ok(Tex::Text(text.trim().to_owned() + &String::from(sign)))
    }

    fn command(&mut self, name: &str) -> Result<Tex, String> {
        if let Some((_, text)) = SYMBOLS.iter().find(|s| s.0 == name) {
            return Ok(Tex::Text((*text).into()));
        }
        match name {
            "frac" | "dfrac" | "tfrac" => Ok(Tex::Fraction(self.one()?, self.one()?)),
            "sqrt" => {
                let mut sign = '√';
                if self.left.next_if_eq(&'[').is_some() {
                    sign = match (self.left.next(), self.left.next()) {
                        (Some('3'), Some(']')) => '∛',
                        (Some('4'), Some(']')) => '∜',
                        _ => return Err("a formula has an unusual root".into()),
                    };
                }
                Ok(Tex::Root(sign, self.one()?))
            }
            "text" | "mathrm" | "textrm" => Ok(Tex::Text(self.raw()?)),
            "mathbf" | "textbf" => Ok(Tex::Bold(self.one()?)),
            "dot" => self.over('\u{307}'),
            "not" => self.over('\u{338}'),
            "overrightarrow" | "vec" => self.over('\u{20d7}'),
            "left" | "right" => {
                self.skip_spaces();
                match self.left.next() {
                    Some('.') | None => Ok(Tex::Text(String::new())),
                    Some('\\') => Ok(Tex::Text(self.name())),
                    Some(c) => Ok(Tex::Text(c.into())),
                }
            }
            "{" | "}" | "$" | "&" | "#" | "_" => Ok(Tex::Text(name.into())),
            "unicode" => {
                let code = self.raw()?.to_lowercase();
                let hex = code.trim_start_matches('0').strip_prefix('x');
                let number = hex.map_or_else(|| code.parse().ok(), |h| u32::from_str_radix(h, 16).ok());
                let c = number.and_then(char::from_u32).filter(|c| !c.is_control());
                c.map(|c| Tex::Text(c.into())).ok_or_else(|| "a formula has an unknown character".into())
            }
            "begin" => {
                if self.raw()? != "pmatrix" {
                    return Err("a formula has a table".into());
                }
                let mut body = String::new();
                while !body.ends_with("\\end{pmatrix}") {
                    body.push(self.left.next().ok_or("a formula has no end")?);
                }
                let body = body.trim_end_matches("\\end{pmatrix}");
                if body.contains('&') {
                    return Err("a formula has a table".into());
                }
                let rows = body.split("\\\\").filter(|r| !r.trim().is_empty());
                Ok(Tex::Column(rows.map(Tex::parse).collect::<Result<_, _>>()?))
            }
            _ => Err(format!("a formula uses \\{name}")),
        }
    }
}

impl Tex {
    fn parse(text: &str) -> Result<Vec<Self>, String> {
        let chars: Vec<char> = text.chars().collect();
        Reader { left: chars.into_iter().peekable() }.group(false)
    }

    fn html(&self, out: &mut String) {
        let all = |parts: &[Self], out: &mut String| parts.iter().for_each(|p| p.html(out));
        let mut wrap = |before: &str, parts: &[Self], after: &str| {
            out.push_str(before);
            all(parts, out);
            out.push_str(after);
        };
        match self {
            Self::Text(t) => out.push_str(&escape(t)),
            Self::Raised(t) if matches!(&t[..], [Self::Text(s)] if s == "°" || s == "′") => all(t, out),
            Self::Raised(t) => wrap("<sup>", t, "</sup>"),
            Self::Lowered(t) => wrap("<sub>", t, "</sub>"),
            Self::Bold(t) => wrap("<b>", t, "</b>"),
            Self::Root(sign, t) => wrap(&format!("{sign}<span class=\"r\">"), t, "</span>"),
            // The line is drawn by the style; the hidden sign is for reading aloud and copying.
            Self::Fraction(a, b) => {
                wrap("<span class=\"f\"><span>", a, "</span><i>/</i>");
                wrap("<span>", b, "</span></span>");
            }
            Self::Choose(a, b) => {
                wrap("(<span class=\"f v\"><span>", a, "</span><i>, </i>");
                wrap("<span>", b, "</span></span>)");
            }
            Self::Column(rows) => {
                wrap("(<span class=\"f v\">", &[], "");
                for row in rows {
                    wrap("<span>", row, "</span>");
                }
                wrap("</span>)", &[], "");
            }
        }
    }

    fn plain(&self, out: &mut String) {
        let text = |parts: &[Self]| {
            let mut t = String::new();
            parts.iter().for_each(|p| p.plain(&mut t));
            t
        };
        let group = |parts: &[Self]| {
            let t = text(parts);
            if t.chars().all(char::is_alphanumeric) { t } else { format!("({t})") }
        };
        // Two numbers must not become one: one and a half is 1 1/2, not 11/2. But 3a/2 needs no space.
        let digit = |c: char| c.is_ascii_digit();
        if matches!(self, Self::Fraction(a, _) if out.ends_with(digit) && group(a).starts_with(digit)) {
            out.push(' ');
        }
        *out += &match self {
            Self::Text(t) => t.clone(),
            Self::Raised(t) if text(t) == "°" => "°".into(),
            Self::Raised(t) => format!("^{}", group(t)),
            Self::Lowered(t) => group(t),
            Self::Bold(t) => text(t),
            Self::Root(sign, t) => format!("{sign}{}", group(t)),
            Self::Fraction(a, b) => format!("{}/{}", group(a), group(b)),
            Self::Choose(a, b) => format!("({}, {})", text(a), text(b)),
            Self::Column(rows) => {
                format!("({})", rows.iter().map(|r| text(r)).collect::<Vec<_>>().join(", "))
            }
        };
    }
}

/// Counts reasons, most frequent first, for a short report.
pub fn reasons(skipped: &[String]) -> Vec<(String, usize)> {
    let mut count: HashMap<&str, usize> = HashMap::new();
    for s in skipped {
        *count.entry(s.split(": ").next().unwrap_or(s)).or_default() += 1;
    }
    let mut all: Vec<_> = count.into_iter().map(|(r, n)| (r.to_owned(), n)).collect();
    all.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formulas_become_plain_html() {
        for (tex, expected) in [
            ("x^2 - 3x = -1", "x<sup>2</sup> − 3x = −1"),
            ("3 \\times 4 \\leq 12", "3 × 4 ≤ 12"),
            ("\\sin x = 1", "sin x = 1"),
            ("{2 \\over 5}", "<span class=\"f\"><span>2</span><i>/</i><span>5</span></span>"),
            ("1\\frac12", "1<span class=\"f\"><span>1</span><i>/</i><span>2</span></span>"),
            ("\\sqrt{a+b}", "√<span class=\"r\">a + b</span>"),
            ("\\sqrt[3]{8}", "∛<span class=\"r\">8</span>"),
            ("90^\\circ", "90°"),
            ("0.1\\dot{3}", "0.13\u{307}"),
            ("3\\text{ cm & more}", "3 cm &amp; more"),
            ("\\unicode{xB0}", "°"),
            (
                "\\begin{pmatrix} -4 \\\\ 2 \\end{pmatrix}",
                "(<span class=\"f v\"><span>−4</span><span>2</span></span>)",
            ),
        ] {
            assert_eq!(html(&format!("$${tex}$$")).as_deref(), Ok(expected), "{tex}");
        }
        for bad in ["$$\\int x$$", "$$x", "$${x$$", "$$x}$$", "$$x^$$"] {
            assert!(html(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn texts_are_marked_up_but_never_run() {
        assert_eq!(
            html("The `<h1>` is **not $$x^2$$** a *big* {{ }}\n2 * 3").unwrap(),
            "The <code>&lt;h1&gt;</code> is <b>not x<sup>2</sup></b> a <i>big</i> ____<br>2 * 3"
        );
    }

    #[test]
    fn answers_must_be_possible_to_type() {
        assert_eq!(typed("$$2 \\over 5$$").as_deref(), Some("2/5"));
        assert_eq!(typed("$$1\\frac12$$").as_deref(), Some("1 1/2"));
        assert_eq!(typed("$$3\\frac{a}{2}$$").as_deref(), Some("3a/2"));
        assert_eq!(typed("$$3\\frac{1}{x}$$").as_deref(), Some("3 1/x"));
        assert_eq!(typed(" $$x^2$$ ").as_deref(), Some("x^2"));
        assert_eq!(typed("cliché").as_deref(), Some("cliché"));
        assert_eq!(typed("$$2\\pi$$"), None);
        assert_eq!(typed(" "), None);
    }

    #[test]
    fn hints_are_shown_only_when_they_clearly_belong_to_the_question() {
        let notes = [
            "Diffusion is the movement of particles from a higher to a lower concentration.",
            "Diffusion is faster when the temperature is higher.",
        ]
        .map(words);
        let hint = |ask: &str, answer: &str| closest(&words(ask), &words(answer), &notes);
        assert_eq!(hint("What is diffusion?", "particles moving to a lower concentration"), Some(0));
        // One shared word, an answer the note does not explain, no words in the answer, two equal notes.
        assert_eq!(hint("What is diffusion?", "a kind of heat"), None);
        assert_eq!(hint("Do particles move to a lower concentration in diffusion?", "never, they stay"), None);
        assert_eq!(hint("How many particles have a lower concentration in diffusion?", "$$7$$"), None);
        let equal = ["lower concentration of particles", "particles at lower concentration"].map(words);
        assert_eq!(closest(&words("lower concentration"), &words("particles"), &equal), None);
    }
}
