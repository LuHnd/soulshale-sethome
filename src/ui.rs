//! Clickable chat texts: JSON text components with buttons and links. Words go in as plain
//! text through `quote`.

use std::fmt::Write as _;

use soulshale_plugin::prelude::*;

/// A JSON string literal, `"..."`, with quotes, backslashes and control characters escaped.
fn quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if u32::from(c) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A run of text in one color.
pub fn part(text: &str, color: &str) -> String {
    format!(r#"{{"text":{},"color":"{color}"}}"#, quote(text))
}

/// Clickable text that runs a command.
pub fn button(text: &str, color: &str, click: &str, hover: &str) -> String {
    format!(
        r#"{{"text":{},"color":"{color}","click_event":{click},"hover_event":{{"action":"show_text","value":{}}}}}"#,
        quote(text),
        quote(hover)
    )
}

/// Underlined text that puts a command into the chat box.
pub fn link(text: &str, color: &str, command: &str, hover: &str) -> String {
    format!(
        r#"{{"text":{},"color":"{color}","underlined":true,"click_event":{},"hover_event":{{"action":"show_text","value":{}}}}}"#,
        quote(text),
        suggest_command(command),
        quote(hover)
    )
}

pub fn run_command(command: &str) -> String {
    format!(r#"{{"action":"run_command","command":{}}}"#, quote(command))
}

pub fn suggest_command(command: &str) -> String {
    format!(
        r#"{{"action":"suggest_command","command":{}}}"#,
        quote(command)
    )
}

/// One chat line from parts.
pub fn line(parts: &[String]) -> Text {
    Text::json(format!(r#"{{"text":"","extra":[{}]}}"#, parts.join(",")))
}

/// Sends `player` one line in one color.
pub fn tell(player: Uuid, text: &str, color: &str) {
    let _ = Player::new(player).send(line(&[part(text, color)]));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_json() {
        assert_eq!(quote(r#"a "b" \ c"#), r#""a \"b\" \\ c""#);
        assert_eq!(quote("a\nb\u{1}"), r#""a\nb\u0001""#);
        assert_eq!(quote("дом"), "\"дом\"");
    }

    #[test]
    fn click_actions() {
        assert_eq!(
            run_command("/sethome home"),
            r#"{"action":"run_command","command":"/sethome home"}"#
        );
        assert_eq!(
            suggest_command("/home home"),
            r#"{"action":"suggest_command","command":"/home home"}"#
        );
        assert_eq!(
            button(
                "[click here]",
                "green",
                &run_command("/sethome"),
                "Overwrite home 'home'"
            ),
            r#"{"text":"[click here]","color":"green","click_event":{"action":"run_command","command":"/sethome"},"hover_event":{"action":"show_text","value":"Overwrite home 'home'"}}"#
        );
        let text = link("home", "white", "/home home", "Click");
        assert!(text.contains(r#""underlined":true"#));
        assert!(text.contains(r#""action":"suggest_command","command":"/home home""#));
    }

    #[test]
    fn line_joins_parts() {
        let text = line(&[
            part("a", "gold"),
            button("b", "green", &run_command("/b"), "b"),
        ]);
        assert_eq!(
            text.as_str(),
            r#"{"text":"","extra":[{"text":"a","color":"gold"},{"text":"b","color":"green","click_event":{"action":"run_command","command":"/b"},"hover_event":{"action":"show_text","value":"b"}}]}"#
        );
    }
}
