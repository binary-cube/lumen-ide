use super::*;

/// Each step does its one thing; a chain reads as the rule it is.
#[test]
fn a_text_is_processed_step_by_step() {
    // On one line first: a tab or a newline is a control character too, and would join the
    // words if taken out before.
    let title = Text::of("  Fix\tthe\n\x1b[31mlogin  ").one_line().without_controls();
    assert_eq!(title.as_str(), "Fix the [31mlogin");
    assert_eq!(Text::of("ßtraße").upper().as_str(), "SSTRASSE");
    assert_eq!(Text::of("ĂȘTI").lower().as_str(), "ăști");
    assert_eq!(Text::of("ăîșțâ-xyz").limit(3).as_str(), "ăîș", "never a character cut in two");
    assert_eq!(Text::of("short").limit(10).as_str(), "short");
    assert_eq!(Text::of("a long title here").limit_marked(8).as_str(), "a long…");
    assert_eq!(Text::of("folder/very-long-name.php").limit_middle(12).as_str(), "folder…e.php");
    assert_eq!(Text::of("My Shop! 2").slug("-").as_str(), "my-shop-2");
    assert_eq!(Text::of("!!").slug("-").or("remote").as_str(), "remote");
    assert_eq!(Text::of("user-card_item").pascal().as_str(), "UserCardItem");
    assert_eq!(Text::of("User Card").snake().as_str(), "user_card");
    assert_eq!(Text::of("a\nb").replace("\n", " ").as_str(), "a b");
    assert_eq!(
        Text::of("x").when(false, Text::upper).when(true, |t| t.replace("x", "y")).as_str(),
        "y"
    );
    assert_eq!(Text::of("pay\u{202E}gpj.exe\u{200B}").without_invisible().as_str(), "paygpj.exe");
    assert_eq!(String::from(Text::of("done")), "done");
    assert_eq!(Text::of("shown").to_string(), "shown");
}
