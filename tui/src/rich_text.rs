use crate::{theme::Palette, ui::clean};
use ratatui::{
    style::{Modifier, Style},
    text::{Line, Span},
};
use scraper::{ElementRef, Html, Node};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Default)]
enum Role {
    #[default]
    Text,
    Heading,
    Quote,
    Code,
    Link,
    Mention,
}

#[derive(Clone, Copy)]
struct Format {
    role: Role,
    modifiers: Modifier,
}

impl Default for Format {
    fn default() -> Self {
        Self {
            role: Role::Text,
            modifiers: Modifier::empty(),
        }
    }
}

impl Format {
    fn with(self, role: Role) -> Self {
        Self { role, ..self }
    }

    fn emphasis(self, modifiers: Modifier) -> Self {
        Self {
            modifiers: self.modifiers | modifiers,
            ..self
        }
    }

    fn style(self, palette: &Palette) -> Style {
        let style = match self.role {
            Role::Text => Style::new().fg(palette.text),
            Role::Heading => Style::new().fg(palette.text).add_modifier(Modifier::BOLD),
            Role::Quote => Style::new().fg(palette.muted),
            Role::Code => Style::new().fg(palette.accent).bg(palette.track),
            Role::Link => Style::new()
                .fg(palette.accent)
                .add_modifier(Modifier::UNDERLINED),
            Role::Mention => Style::new()
                .fg(palette.accent)
                .bg(palette.highlight)
                .add_modifier(Modifier::BOLD),
        };
        style.add_modifier(self.modifiers)
    }
}

#[derive(Clone)]
struct Run {
    text: String,
    format: Format,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Link {
    pub label: String,
    pub target: String,
}

#[derive(Clone, Default)]
pub struct RichText {
    lines: Vec<Vec<Run>>,
    pub links: Vec<Link>,
}

impl RichText {
    pub fn from_description_with_members(
        html: Option<&str>,
        fallback: Option<&str>,
        members: &BTreeMap<String, String>,
    ) -> Self {
        if let Some(html) = html.filter(|html| !html.trim().is_empty()) {
            let document = Html::parse_fragment(html);
            let mut writer = Writer {
                members: Some(members),
                ..Writer::default()
            };
            writer.children(document.root_element(), Format::default(), 0);
            let content = writer.finish();
            if !content.lines.is_empty() {
                return content;
            }
        }
        let mut writer = Writer::default();
        for line in fallback.unwrap_or("No description").lines() {
            writer.text(line, Format::default());
            writer.line_break();
        }
        writer.finish()
    }

    pub fn lines(&self, palette: &Palette) -> Vec<Line<'static>> {
        self.lines
            .iter()
            .map(|line| {
                Line::from(
                    line.iter()
                        .map(|run| Span::styled(run.text.clone(), run.format.style(palette)))
                        .collect::<Vec<_>>(),
                )
            })
            .collect()
    }
}

#[derive(Default)]
struct Writer<'a> {
    members: Option<&'a BTreeMap<String, String>>,
    content: RichText,
    current: Vec<Run>,
    spaces: bool,
    indent: usize,
    quote: usize,
    item: Option<String>,
}

impl Writer<'_> {
    fn finish(mut self) -> RichText {
        self.flush();
        while self.content.lines.last().is_some_and(Vec::is_empty) {
            self.content.lines.pop();
        }
        self.content
    }

    fn flush(&mut self) {
        if !self.current.is_empty() {
            self.content.lines.push(std::mem::take(&mut self.current));
        }
        self.spaces = false;
    }

    fn line_break(&mut self) {
        if self.current.is_empty() {
            self.content.lines.push(Vec::new());
        } else {
            self.flush();
        }
    }

    fn block(&mut self) {
        self.flush();
        if self.item.is_none()
            && self
                .content
                .lines
                .last()
                .is_some_and(|line| !line.is_empty())
        {
            self.content.lines.push(Vec::new());
        }
    }

    fn prefix(&mut self) {
        if !self.current.is_empty() {
            return;
        }
        let format = Format::default().with(Role::Quote);
        if self.quote > 0 {
            self.current.push(Run {
                text: "│ ".repeat(self.quote),
                format,
            });
        }
        if self.indent > 1 {
            self.current.push(Run {
                text: "  ".repeat(self.indent - 1),
                format,
            });
        }
        if let Some(item) = self.item.take() {
            self.current.push(Run { text: item, format });
        }
    }

    fn literal(&mut self, text: String, format: Format) {
        if text.is_empty() {
            return;
        }
        if self.spaces && !self.current.is_empty() {
            self.current.push(Run {
                text: " ".into(),
                format: Format::default(),
            });
        }
        self.prefix();
        self.current.push(Run { text, format });
        self.spaces = false;
    }

    fn text(&mut self, text: &str, format: Format) {
        let mut chunk = String::new();
        let initial_space = text.chars().next().is_some_and(char::is_whitespace);
        if initial_space {
            self.spaces = true;
        }
        for word in text.split_whitespace() {
            let word = clean(word);
            if word.is_empty() {
                continue;
            }
            if !chunk.is_empty() {
                chunk.push(' ');
            }
            chunk.push_str(&word);
        }
        self.literal(chunk, format);
        if text.chars().last().is_some_and(char::is_whitespace) {
            self.spaces = true;
        }
    }

    fn children(&mut self, element: ElementRef<'_>, format: Format, depth: usize) {
        if depth >= 64 {
            return;
        }
        for child in element.children() {
            if let Node::Text(text) = child.value() {
                self.text(text, format);
            } else if let Some(child) = ElementRef::wrap(child) {
                self.element(child, format, depth + 1);
            }
        }
    }

    fn element(&mut self, element: ElementRef<'_>, format: Format, depth: usize) {
        let name = element.value().name();
        if matches!(
            name,
            "script" | "style" | "iframe" | "object" | "template" | "svg"
        ) {
            return;
        }

        if name == "mention-component" || element.attr("data-type") == Some("mention") {
            let contents = element.text().collect::<String>();
            let resolved = element
                .attr("entity_identifier")
                .or_else(|| element.attr("id"))
                .or_else(|| element.attr("data-id"))
                .and_then(|id| self.members?.get(id))
                .map(String::as_str);
            let label = element
                .attr("entity_name")
                .or_else(|| element.attr("data-label"))
                .or_else(|| (!contents.trim().is_empty()).then_some(contents.as_str()))
                .or(resolved)
                .unwrap_or("Unknown member");
            let label = clean(label.trim().trim_start_matches('@'));
            self.literal(format!("@{label}"), format.with(Role::Mention));
            return;
        }

        match name {
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                self.block();
                self.children(element, format.with(Role::Heading), depth);
                self.block();
            }
            "p" | "div" | "section" | "article" => {
                self.block();
                self.children(element, format, depth);
                self.block();
            }
            "blockquote" => {
                self.block();
                self.quote += 1;
                self.children(element, format.with(Role::Quote), depth);
                self.block();
                self.quote -= 1;
            }
            "br" => self.line_break(),
            "hr" => {
                self.block();
                self.literal("────────".into(), format.with(Role::Quote));
                self.block();
            }
            "strong" | "b" => self.children(element, format.emphasis(Modifier::BOLD), depth),
            "em" | "i" => self.children(element, format.emphasis(Modifier::ITALIC), depth),
            "u" => self.children(element, format.emphasis(Modifier::UNDERLINED), depth),
            "s" | "del" | "strike" => {
                self.children(element, format.emphasis(Modifier::CROSSED_OUT), depth)
            }
            "mark" => self.children(element, format.with(Role::Mention), depth),
            "code" | "kbd" => self.children(element, format.with(Role::Code), depth),
            "pre" => {
                self.block();
                let text = element.text().collect::<String>().replace('\t', "    ");
                for line in text.lines() {
                    self.literal(format!("  {}", clean(line)), format.with(Role::Code));
                    self.flush();
                }
                self.block();
            }
            "ol" | "ul" => self.list(element, format, depth),
            "a" => {
                if let Some(target) = element.attr("href").and_then(web_url) {
                    let label = clean(element.text().collect::<String>().trim());
                    let label = if label.is_empty() {
                        target.clone()
                    } else {
                        label
                    };
                    let link = Link { label, target };
                    if !self.content.links.contains(&link) {
                        self.content.links.push(link);
                    }
                    self.children(element, format.with(Role::Link), depth);
                } else {
                    self.children(element, format, depth);
                }
            }
            "img" | "image-component" => {
                if let Some(label) = element.attr("alt").filter(|label| !label.is_empty()) {
                    self.literal(
                        format!("[Image: {}]", clean(label)),
                        format.with(Role::Quote),
                    );
                }
            }
            _ => self.children(element, format, depth),
        }
    }

    fn list(&mut self, element: ElementRef<'_>, format: Format, depth: usize) {
        if self.indent == 0 {
            self.block();
        } else {
            self.flush();
        }
        self.indent += 1;
        let ordered = element.value().name() == "ol";
        let start = element
            .attr("start")
            .and_then(|value| value.parse::<usize>().ok())
            .unwrap_or(1);
        for (index, item) in element
            .child_elements()
            .filter(|item| item.value().name() == "li")
            .enumerate()
        {
            self.item = Some(match item.attr("data-checked") {
                Some("true") => "☑ ".to_owned(),
                Some("false") => "☐ ".to_owned(),
                _ if ordered => format!("{}. ", start.saturating_add(index)),
                _ => "• ".to_owned(),
            });
            self.children(item, format, depth);
            self.flush();
            self.item = None;
            while self.content.lines.last().is_some_and(Vec::is_empty) {
                self.content.lines.pop();
            }
        }
        self.indent -= 1;
        if self.indent == 0 {
            self.block();
        }
    }
}

fn web_url(url: &str) -> Option<String> {
    let candidate = url.trim();
    let (scheme, address) = candidate.split_once("://")?;
    let host = address.split(['/', '?', '#']).next().unwrap_or_default();
    if !(scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http"))
        || host.is_empty()
        || host.contains('@')
        || candidate.chars().any(|character| {
            character.is_whitespace() || character.is_control() || character == '\\'
        })
    {
        return None;
    }
    Some(candidate.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_plane_mentions_and_markup_and_collects_safe_links() {
        let text = RichText::from_description_with_members(
            Some(
                r#"
            <h2>Review &amp; verify</h2>
            <p><mention-component entity_name="Maya Chen"></mention-component>
                <strong>please <em>verify</em></strong> the <a href="https://example.test/a">guide</a>.
                <a href="javascript:alert(1)">Unsafe target</a><script>hidden</script></p>
            <ol start="3"><li><p>First</p></li><li>Second</li></ol>
            <pre><code>line 1
  line 2</code></pre>
        "#,
            ),
            None,
            &BTreeMap::new(),
        );
        let lines = text.lines(&crate::theme::Theme::default().palette());
        let visible = lines
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n");
        assert!(visible.contains("Review & verify\n\n@Maya Chen please verify the guide."));
        assert!(visible.contains("3. First\n4. Second"));
        assert!(visible.contains("  line 1\n    line 2"));
        assert!(!visible.contains("hidden"));
        assert_eq!(
            text.links,
            vec![Link {
                label: "guide".into(),
                target: "https://example.test/a".into()
            }]
        );
        assert!(lines
            .iter()
            .flat_map(|line| &line.spans)
            .any(|span| span.content == "verify"
                && span
                    .style
                    .add_modifier
                    .contains(Modifier::BOLD | Modifier::ITALIC)));
    }
}
