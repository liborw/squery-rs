//! Live query inspection. Run with `cargo run --example ratatui` in a terminal.

use std::io;

use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::{
    layout::{Constraint, Layout},
    text::Line,
    widgets::{Block, Paragraph, Wrap},
    DefaultTerminal, Frame,
};

fn main() -> io::Result<()> {
    let mut terminal = ratatui::try_init()?;
    let result = run(&mut terminal);
    ratatui::restore();
    result
}

fn run(terminal: &mut DefaultTerminal) -> io::Result<()> {
    let mut input = String::from("hello status:open comments:>10 author:");
    let mut scroll = 0;
    loop {
        terminal.draw(|frame| draw(frame, &input, scroll))?;
        if let Event::Key(key) = event::read()? {
            if handle_key(&mut input, &mut scroll, key) {
                return Ok(());
            }
        }
    }
}

/// Append-only editing keeps the example small; backspace removes one Unicode scalar.
fn handle_key(input: &mut String, scroll: &mut u16, key: KeyEvent) -> bool {
    if key.kind == KeyEventKind::Release {
        return false;
    }
    if key.code == KeyCode::Esc
        || (key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c'))
    {
        return true;
    }
    match key.code {
        KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => input.clear(),
        KeyCode::Char(ch)
            if !key
                .modifiers
                .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
        {
            input.push(ch);
        }
        KeyCode::Backspace => {
            input.pop();
        }
        KeyCode::Up => {
            *scroll = scroll.saturating_sub(1);
            return false;
        }
        KeyCode::Down => {
            *scroll = scroll.saturating_add(1);
            return false;
        }
        _ => return false,
    }
    *scroll = 0;
    false
}

fn draw(frame: &mut Frame, input: &str, scroll: u16) {
    let [header, body, footer] = Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(frame.area());
    let search_block = Block::bordered().title(" Search ");
    let inner = search_block.inner(header);
    let width = Line::from(input).width();
    let offset = width.saturating_sub(usize::from(inner.width.saturating_sub(1)));
    frame.render_widget(
        Paragraph::new(input)
            .block(search_block)
            .scroll((0, offset.min(u16::MAX as usize) as u16)),
        header,
    );
    if inner.width > 0 && inner.height > 0 {
        frame.set_cursor_position((inner.x + (width - offset) as u16, inner.y));
    }
    let parsed = squery::parse(input);
    frame.render_widget(
        Paragraph::new(format!("{parsed:#?}"))
            .block(Block::bordered().title(" Parsed values (live) "))
            .wrap(Wrap { trim: false })
            .scroll((scroll, 0)),
        body,
    );
    frame.render_widget(
        Paragraph::new("Type to search · Backspace · Ctrl+U clear · ↑/↓ scroll · Esc/Ctrl+C quit"),
        footer,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{backend::TestBackend, Terminal};

    #[test]
    fn editing_and_exit_keys() {
        let mut input = String::new();
        let mut scroll = 5;
        for ch in "ž hello".chars() {
            assert!(!handle_key(
                &mut input,
                &mut scroll,
                KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE)
            ));
        }
        assert_eq!(squery::parse(&input).query.text_string(), "ž hello");
        assert_eq!(scroll, 0);
        input = "ž".into();
        handle_key(
            &mut input,
            &mut scroll,
            KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE),
        );
        assert!(input.is_empty());
        input = "clear me".into();
        handle_key(
            &mut input,
            &mut scroll,
            KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL),
        );
        assert!(input.is_empty());
        handle_key(
            &mut input,
            &mut scroll,
            KeyEvent::new(KeyCode::Down, KeyModifiers::NONE),
        );
        assert_eq!(scroll, 1);
        assert!(handle_key(
            &mut input,
            &mut scroll,
            KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)
        ));
        assert!(handle_key(
            &mut input,
            &mut scroll,
            KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL)
        ));
    }

    #[test]
    fn renders_search_terms_and_diagnostics_even_in_small_terminals() {
        let mut terminal = Terminal::new(TestBackend::new(100, 80)).unwrap();
        terminal
            .draw(|frame| draw(frame, "hello status:open and is:draft author:", 0))
            .unwrap();
        let buffer = terminal.backend().buffer();
        let screen: String = buffer.content.iter().map(|cell| cell.symbol()).collect();
        for expected in [
            "Search",
            "hello status:open and is:draft author:",
            "Parsed values",
            "Text",
            "Filter",
            "Logical",
            "And",
            "IncompleteFilter",
        ] {
            assert!(screen.contains(expected), "missing {expected}");
        }
        for (width, height) in [(0, 0), (1, 1), (5, 2)] {
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            terminal
                .draw(|frame| draw(frame, "very long 日本語 query", 0))
                .unwrap();
        }
    }
}
