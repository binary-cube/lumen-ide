//! A made-up conversation, for the snapshots.

use super::*;

/// A made-up conversation (snapshots).
pub struct Sample;

impl ChatView {
    pub(super) fn show_sample(&mut self) {
        use serde_json::json;
        self.sample = true;
        self.tell(ChatMessage::Sample(Box::new(|c| {
        c.typed("Move the validation into AuthService and write the tests");
        c.update(&json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text",
            "text": "The validation is in the controller now; I'll move it and keep the error messages."}}));
        c.update(&json!({"sessionUpdate": "plan", "entries": [
            {"content": "Read AuthController and AuthService", "priority": "high", "status": "completed"},
            {"content": "Move the validation", "priority": "high", "status": "in_progress"},
            {"content": "Write the tests", "priority": "medium", "status": "pending"}]}));
        c.update(&json!({"sessionUpdate": "tool_call", "toolCallId": "t1", "title": "Read src/Http/AuthController.php",
            "kind": "read", "status": "completed"}));
        c.update(&json!({"sessionUpdate": "tool_call", "toolCallId": "t2", "title": "Edit src/Auth/AuthService.php",
            "kind": "edit", "status": "completed", "content": [
                {"type": "diff", "path": "/p/src/Auth/AuthService.php", "oldText": "a\nb", "newText": "a\nc\nd"}]}));
        c.update(&json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text",
            "text": "I moved the validation into AuthService::validate(). The controller calls it now before signing in.\n\nNext, the tests: I'm running phpunit to see what passes."}}));
        c.ask(json!(1), &json!({"toolCall": {"toolCallId": "t3", "title": "Run vendor/bin/phpunit", "kind": "execute"},
            "options": [
                {"optionId": "a", "name": "Allow", "kind": "allow_once"},
                {"optionId": "aa", "name": "Always here", "kind": "allow_always"},
                {"optionId": "r", "name": "No", "kind": "reject_once"}]}));
        })));
    }
}

/// Opens a made-up conversation (snapshots).
pub fn snapshot(host: &mut dyn workbench_model::WorkbenchHost) -> bool {
    host.open_view("refactor auth", crate::EXTENSION, &Sample)
}
