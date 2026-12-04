use super::*;

/// A field of its own (the least a field implements): the edit commands and the transforms
/// come from the trait.
#[derive(Default)]
struct Plain {
    text: String,
    anchor: usize,
    caret: usize,
    steps: Vec<String>,
}

impl EditableText for Plain {
    fn editable_text(&self) -> &str {
        &self.text
    }
    fn ends(&self) -> (usize, usize) {
        (self.anchor, self.caret)
    }
    fn set_ends(&mut self, anchor: usize, caret: usize) {
        (self.anchor, self.caret) = (anchor, caret);
    }
    fn replace(&mut self, text: &str) {
        self.steps.push(self.text.clone());
        let range = self.anchor.min(self.caret)..self.anchor.max(self.caret);
        self.text.replace_range(range.clone(), text);
        self.caret = range.start + text.len();
        self.anchor = self.caret;
    }
    fn undo_step(&mut self) -> bool {
        self.steps.pop().map(|t| self.text = t).is_some()
    }
    fn redo_step(&mut self) -> bool {
        false
    }
}

/// Any field gets the commands and the transforms: the word at its caret, its selection,
/// one step each; an id not an edit command left to the field.
#[test]
fn every_field_gets_the_commands_and_the_transforms() {
    let mut field =
        Plain { text: "say helloWorld".into(), anchor: 6, caret: 6, ..Plain::default() };
    assert!(is_edit_command("toggle_case") && is_edit_command("cut"));
    assert!(!is_edit_command("rename"));
    assert_eq!(field.edit_command("upper_case"), Some(Edited { used: true, changed: true }));
    assert_eq!((field.text.as_str(), field.caret), ("say HELLOWORLD", 6));
    assert!(field.edit_command("undo").is_some_and(|e| e.changed));
    field.set_ends(0, 3);
    assert!(field.edit_command("cut").is_some_and(|e| e.changed));
    assert_eq!(field.text, " helloWorld");
    assert_eq!(field.edit_command("rename"), None);
}
