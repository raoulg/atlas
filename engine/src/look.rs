//! How a report looks where it is read: a terminal gives each piece its colour and wraps it, an agent, a pipe and a file read plain
//! text.

/// What a piece of a report is, so that whoever prints it can give each piece its own look.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ink {
    /// A part's name.
    Part,
    /// A number of questions.
    Count,
    /// A principle's id.
    Principle,
    /// What a principle asks.
    Asks,
    /// The reason all of a principle's questions give, said once above them.
    Why,
    /// Where a finding stands, `file:line`.
    At,
    /// What a finding says, and its question.
    Text,
    /// The signatures, edges and touches that show a finding.
    Evidence,
    /// The mark before a question.
    Ask,
    /// A count drawn as a bar, for the eye; plain text leaves it out.
    Bar,
    /// What there is nothing to say about.
    Quiet,
}

/// The space no line breaks at.
const TOGETHER: char = '\u{a0}';

/// `words` as one word to whoever wraps a line: a name and its number.
pub(crate) fn together(words: &str) -> String {
    words.replace(' ', &TOGETHER.to_string())
}

/// `words` with a plain space between those that stay together: as they are written, and where no line is wrapped.
pub(crate) fn spaced(words: &str) -> String {
    words.replace(TOGETHER, " ")
}

/// `a, b and c`.
pub(crate) fn listed(names: &[String]) -> String {
    match names {
        [rest @ .., last] if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => names.concat(),
    }
}

/// How a report looks: what each piece is wrapped in, and the width its lines wrap at.
pub struct Look {
    pub ink: fn(Ink, &str) -> String,
    pub width: Option<usize>,
}

impl Look {
    /// Text without colour, one line per piece: for an agent, a pipe or a file.
    pub fn plain() -> Look {
        Look { ink: |ink, s| if ink == Ink::Bar { String::new() } else { s.to_string() }, width: None }
    }

    pub(crate) fn paint(&self, ink: Ink, s: &str) -> String {
        (self.ink)(ink, s)
    }

    /// `text` in `ink`, starting at column `start` and wrapped onto lines that start at column
    /// `indent`. Words with a no-break space between them stay on one line (`together`).
    pub(crate) fn wrapped(&self, ink: Ink, text: &str, start: usize, indent: usize) -> String {
        let mut lines = vec![];
        let mut line = String::new();
        let mut col = start;
        for word in text.split(' ') {
            let w = word.chars().count();
            if !line.is_empty() && self.width.is_some_and(|width| col + 1 + w > width) {
                lines.push(std::mem::take(&mut line));
                col = indent;
            }
            if !line.is_empty() {
                line.push(' ');
                col += 1;
            }
            line += word;
            col += w;
        }
        lines.push(line);
        lines.iter().map(|l| self.paint(ink, &spaced(l))).collect::<Vec<_>>().join(&format!("\n{}", " ".repeat(indent)))
    }
}
