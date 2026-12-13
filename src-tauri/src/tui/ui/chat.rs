//! Chat message list with role-based styling, streaming cursor, and markdown rendering.

use pulldown_cmark::{Event, Parser, Tag, TagEnd};
use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders, Paragraph, Scrollbar, ScrollbarOrientation, ScrollbarState, Wrap};

use crate::tui::app::TuiApp;
use crate::tui::theme;

pub fn render(app: &TuiApp, frame: &mut Frame, area: Rect) {
    let block = Block::default()
        .borders(Borders::NONE);

    let inner = block.inner(area);
    frame.render_widget(block, area);

    let mut lines: Vec<Line> = Vec::new();

    for msg in &app.messages {
        let (prefix, style) = match msg.role.as_str() {
            "user" => ("You: ", theme::user_style()),
            "assistant" => ("DM: ", theme::assistant_style()),
            "system" => ("System: ", theme::system_style()),
            "error" => ("Error: ", theme::error_style()),
            _ => ("", Style::default()),
        };

        // Blank line between messages
        if !lines.is_empty() {
            lines.push(Line::default());
        }

        if msg.role == "assistant" {
            // Render assistant messages with markdown
            let md_lines = render_markdown(&msg.content);
            for (i, md_line) in md_lines.into_iter().enumerate() {
                if i == 0 {
                    let mut spans = vec![Span::styled(prefix, style)];
                    spans.extend(md_line.spans);
                    lines.push(Line::from(spans));
                } else {
                    let indent = " ".repeat(prefix.len());
                    let mut spans = vec![Span::raw(indent)];
                    spans.extend(md_line.spans);
                    lines.push(Line::from(spans));
                }
            }
        } else {
            // User / system / error — plain text
            let content = &msg.content;
            for (i, text_line) in content.lines().enumerate() {
                if i == 0 {
                    lines.push(Line::from(vec![
                        Span::styled(prefix, style),
                        Span::raw(text_line),
                    ]));
                } else {
                    let indent = " ".repeat(prefix.len());
                    lines.push(Line::from(vec![
                        Span::raw(indent),
                        Span::raw(text_line),
                    ]));
                }
            }
        }
    }

    // Streaming content (assistant response in progress)
    if app.is_streaming && !app.current_stream_content.is_empty() {
        if !lines.is_empty() {
            lines.push(Line::default());
        }
        let cursor = if app.cursor_visible { "▌" } else { " " };

        // Render streaming content with markdown too
        let md_lines = render_markdown(&app.current_stream_content);
        for (i, md_line) in md_lines.into_iter().enumerate() {
            if i == 0 {
                let mut spans = vec![Span::styled("DM: ", theme::assistant_style())];
                spans.extend(md_line.spans);
                lines.push(Line::from(spans));
            } else {
                let mut spans = vec![Span::raw("    ")];
                spans.extend(md_line.spans);
                lines.push(Line::from(spans));
            }
        }

        // Append blinking cursor to last line
        if let Some(last) = lines.last_mut() {
            last.spans.push(Span::styled(cursor, theme::assistant_style()));
        }
    }

    // Calculate scroll
    let total_lines = lines.len() as u16;
    let visible_height = inner.height;
    let max_scroll = total_lines.saturating_sub(visible_height) as usize;
    let scroll = if app.auto_scroll {
        max_scroll
    } else {
        app.scroll_offset.min(max_scroll)
    };

    let paragraph = Paragraph::new(lines)
        .wrap(Wrap { trim: false })
        .scroll((scroll as u16, 0));

    frame.render_widget(paragraph, inner);

    // Scrollbar
    if total_lines > visible_height {
        let mut scrollbar_state = ScrollbarState::new(max_scroll)
            .position(scroll);
        let scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight)
            .begin_symbol(None)
            .end_symbol(None);
        frame.render_stateful_widget(scrollbar, inner, &mut scrollbar_state);
    }
}

// ============================================================================
// Markdown → ratatui Lines
// ============================================================================

/// Parse markdown text into styled ratatui `Line`s.
fn render_markdown(text: &str) -> Vec<Line<'static>> {
    let parser = Parser::new(text);
    let mut lines: Vec<Line<'static>> = Vec::new();
    let mut current_spans: Vec<Span<'static>> = Vec::new();

    // Style stack for nested emphasis
    let mut bold = false;
    let mut italic = false;
    let mut in_code_block = false;
    let mut code_buffer = String::new();
    let mut list_depth: usize = 0;

    for event in parser {
        match event {
            // Headers
            Event::Start(Tag::Heading { level, .. }) => {
                flush_line(&mut lines, &mut current_spans);
                let prefix = match level {
                    pulldown_cmark::HeadingLevel::H1 => "# ",
                    pulldown_cmark::HeadingLevel::H2 => "## ",
                    pulldown_cmark::HeadingLevel::H3 => "### ",
                    _ => "#### ",
                };
                current_spans.push(Span::styled(
                    prefix.to_string(),
                    Style::default().fg(theme::HEADING_COLOR).add_modifier(theme::BOLD_MOD),
                ));
            }
            Event::End(TagEnd::Heading(_)) => {
                // Mark all pending spans as heading style
                for span in &mut current_spans {
                    span.style = span.style.fg(theme::HEADING_COLOR).add_modifier(theme::BOLD_MOD);
                }
                flush_line(&mut lines, &mut current_spans);
            }

            // Code blocks
            Event::Start(Tag::CodeBlock(_kind)) => {
                flush_line(&mut lines, &mut current_spans);
                in_code_block = true;
                code_buffer.clear();
                // Top border
                lines.push(Line::from(Span::styled(
                    "───".to_string(),
                    Style::default().fg(theme::MUTED),
                )));
            }
            Event::End(TagEnd::CodeBlock) => {
                // Flush code buffer as styled lines
                for code_line in code_buffer.lines() {
                    lines.push(Line::from(Span::styled(
                        format!(" {} ", code_line),
                        Style::default().fg(theme::CODE_FG).bg(theme::CODE_BG),
                    )));
                }
                code_buffer.clear();
                in_code_block = false;
                // Bottom border
                lines.push(Line::from(Span::styled(
                    "───".to_string(),
                    Style::default().fg(theme::MUTED),
                )));
            }

            // Inline code
            Event::Code(code) => {
                current_spans.push(Span::styled(
                    format!("`{}`", code),
                    Style::default().fg(theme::CODE_FG).bg(theme::CODE_BG),
                ));
            }

            // Lists
            Event::Start(Tag::List(_)) => {
                list_depth += 1;
            }
            Event::End(TagEnd::List(_)) => {
                list_depth = list_depth.saturating_sub(1);
            }
            Event::Start(Tag::Item) => {
                flush_line(&mut lines, &mut current_spans);
                let indent = "  ".repeat(list_depth.saturating_sub(1));
                current_spans.push(Span::styled(
                    format!("{}• ", indent),
                    Style::default().fg(theme::ASSISTANT_COLOR),
                ));
            }
            Event::End(TagEnd::Item) => {
                flush_line(&mut lines, &mut current_spans);
            }

            // Emphasis
            Event::Start(Tag::Strong) => {
                bold = true;
            }
            Event::End(TagEnd::Strong) => {
                bold = false;
            }
            Event::Start(Tag::Emphasis) => {
                italic = true;
            }
            Event::End(TagEnd::Emphasis) => {
                italic = false;
            }

            // Text content
            Event::Text(text) => {
                if in_code_block {
                    code_buffer.push_str(&text);
                } else {
                    let mut style = Style::default().fg(theme::ASSISTANT_COLOR);
                    if bold {
                        style = style.add_modifier(theme::BOLD_MOD);
                    }
                    if italic {
                        style = style.add_modifier(theme::ITALIC_MOD);
                    }
                    // Split on newlines to create separate Line entries
                    let text_str = text.to_string();
                    let parts: Vec<&str> = text_str.split('\n').collect();
                    for (i, part) in parts.iter().enumerate() {
                        if i > 0 {
                            flush_line(&mut lines, &mut current_spans);
                        }
                        if !part.is_empty() {
                            current_spans.push(Span::styled(part.to_string(), style));
                        }
                    }
                }
            }

            // Paragraphs
            Event::Start(Tag::Paragraph) => {}
            Event::End(TagEnd::Paragraph) => {
                flush_line(&mut lines, &mut current_spans);
                lines.push(Line::default()); // blank line after paragraph
            }

            // Line breaks
            Event::SoftBreak => {
                current_spans.push(Span::raw(" "));
            }
            Event::HardBreak => {
                flush_line(&mut lines, &mut current_spans);
            }

            _ => {}
        }
    }

    // Flush remaining spans
    flush_line(&mut lines, &mut current_spans);

    // Remove trailing blank lines
    while lines.last().map(|l| l.spans.is_empty()).unwrap_or(false) {
        lines.pop();
    }

    // Fallback: if parsing produced nothing, return plain text
    if lines.is_empty() {
        for line in text.lines() {
            lines.push(Line::from(Span::styled(
                line.to_string(),
                Style::default().fg(theme::ASSISTANT_COLOR),
            )));
        }
    }

    lines
}

/// Push the current spans as a Line and reset the buffer.
fn flush_line<'a>(lines: &mut Vec<Line<'a>>, spans: &mut Vec<Span<'a>>) {
    if !spans.is_empty() {
        lines.push(Line::from(std::mem::take(spans)));
    }
}
