//! A browser's command line made into the command that opens a page: its words split as the
//! system splits them (quotes kept together), the page put where the system's mark says
//! (`%u`, `%U`, `%f`, `%F` on Linux; `%1` on Windows), the other marks dropped; no mark, the
//! page goes last.

/// The marks a page goes in place of (alone, or inside a word: `--url=%1`).
const PAGE_MARKS: [&str; 5] = ["%u", "%U", "%f", "%F", "%1"];

/// `command_line`'s words, then the page: the words to run (the program first); `None` when
/// it has no program.
pub fn for_page(command_line: &str, page: &str) -> Option<Vec<String>> {
    let mut words = Vec::new();
    let mut placed = false;
    for word in split(command_line) {
        if let Some(mark) = PAGE_MARKS.iter().find(|m| word.contains(**m)) {
            // The page once; a second mark (`%U` after `%u`) is dropped with its word.
            if !placed {
                words.push(word.replacen(mark, page, 1));
                placed = true;
            }
            continue;
        }
        // Linux's other field codes (an icon, a name, a file's place): nothing for a page.
        if word.len() == 2 && word.starts_with('%') && word != "%%" {
            continue;
        }
        words.push(word.replace("%%", "%"));
    }
    if words.is_empty() {
        return None;
    }
    if !placed {
        words.push(page.to_owned());
    }
    Some(words)
}

/// The program of `command_line` (its first word).
pub fn program_of(command_line: &str) -> Option<String> {
    split(command_line).into_iter().next()
}

/// `line`'s words: split at spaces outside double quotes, the quotes dropped, `\"` and `\\`
/// inside quotes as the character.
pub fn split(line: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let (mut quoted, mut started) = (false, false);
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                quoted = !quoted;
                started = true;
            }
            '\\' if quoted && matches!(chars.peek(), Some('"' | '\\')) => {
                word.extend(chars.next());
            }
            c if c.is_whitespace() && !quoted => {
                if started || !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                }
                started = false;
            }
            c => word.push(c),
        }
    }
    if started || !word.is_empty() {
        words.push(word);
    }
    words
}

#[cfg(test)]
#[path = "../tests/unit/command.rs"]
mod tests;
