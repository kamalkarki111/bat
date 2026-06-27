//! Machine-readable JSON line output (`--json-output`, requires `--plain`).

use serde_json::{json, Value};
use syntect::easy::HighlightLines;
use syntect::highlighting::{FontStyle, Style as SyntectStyle, Theme};
use syntect::parsing::SyntaxSet;

use crate::assets::{HighlightingAssets, SyntaxReferenceInSet};
use crate::config::Config;
use crate::error::*;
use crate::input::OpenedInput;
use crate::line_range::MaxBufferedLineNumber;
use crate::output::OutputHandle;
use crate::printer::Printer;

/// One highlighted span within a line.
fn token_value(style: SyntectStyle, text: &str) -> Value {
    let fg = style.foreground;
    let bg = style.background;
    json!({
        "text": text,
        "fg": format!("#{:02x}{:02x}{:02x}", fg.r, fg.g, fg.b),
        "bg": format!("#{:02x}{:02x}{:02x}", bg.r, bg.g, bg.b),
        "bold": style.font_style.contains(FontStyle::BOLD),
        "italic": style.font_style.contains(FontStyle::ITALIC),
        "underline": style.font_style.contains(FontStyle::UNDERLINE),
    })
}

struct HighlighterFromSet<'a> {
    highlighter: HighlightLines<'a>,
    syntax_set: &'a SyntaxSet,
}

impl<'a> HighlighterFromSet<'a> {
    fn new(syntax_in_set: SyntaxReferenceInSet<'a>, theme: &'a Theme) -> Self {
        Self {
            highlighter: HighlightLines::new(syntax_in_set.syntax, theme),
            syntax_set: syntax_in_set.syntax_set,
        }
    }
}

/// Collects lines and emits a single JSON array when the file footer is printed.
pub(crate) struct JsonPrinter<'a> {
    config: &'a Config<'a>,
    highlighter_from_set: Option<HighlighterFromSet<'a>>,
    lines: Vec<Value>,
}

impl<'a> JsonPrinter<'a> {
    pub(crate) fn new(
        config: &'a Config<'a>,
        assets: &'a HighlightingAssets,
        input: &mut OpenedInput,
    ) -> Result<Self> {
        let theme = assets.get_theme(&config.theme);
        const PLAIN_TEXT_SYNTAX: &str = "Plain Text";

        let highlighter_from_set = match assets.get_syntax(
            config.language,
            config.fallback_syntax,
            input,
            &config.syntax_mapping,
        ) {
            Ok(syntax_in_set) => Some(HighlighterFromSet::new(syntax_in_set, theme)),
            Err(Error::UndetectedSyntax(_)) => assets
                .find_syntax_by_name(PLAIN_TEXT_SYNTAX)?
                .map(|s| HighlighterFromSet::new(s, theme)),
            Err(e) => return Err(e),
        };

        Ok(Self {
            config,
            highlighter_from_set,
            lines: Vec::new(),
        })
    }

    fn highlight_line(&mut self, line: &str) -> Result<Vec<(SyntectStyle, String)>> {
        let Some(ref mut h) = self.highlighter_from_set else {
            return Ok(vec![(SyntectStyle::default(), line.to_string())]);
        };

        let too_long = line.len() > 1024 * 16;
        let for_highlighting: &str = if too_long { "\n" } else { line };
        let regions = h
            .highlighter
            .highlight_line(for_highlighting, h.syntax_set)?;

        if too_long {
            return Ok(vec![(
                regions
                    .first()
                    .map(|(s, _)| *s)
                    .unwrap_or_default(),
                line.to_string(),
            )]);
        }

        Ok(regions
            .into_iter()
            .map(|(style, text)| (style, text.to_string()))
            .collect())
    }
}

impl Printer for JsonPrinter<'_> {
    fn print_header(
        &mut self,
        _handle: &mut OutputHandle,
        _input: &OpenedInput,
        _add_header_padding: bool,
    ) -> Result<()> {
        Ok(())
    }

    fn print_footer(&mut self, handle: &mut OutputHandle, _input: &OpenedInput) -> Result<()> {
        let payload = Value::Array(std::mem::take(&mut self.lines));
        let encoded = serde_json::to_string_pretty(&payload)
            .map_err(|e| Error::Msg(format!("failed to serialize JSON output: {e}")))?;
        writeln!(handle, "{encoded}")?;
        Ok(())
    }

    fn print_snip(&mut self, _handle: &mut OutputHandle) -> Result<()> {
        Ok(())
    }

    fn print_line(
        &mut self,
        out_of_range: bool,
        _handle: &mut OutputHandle,
        line_number: usize,
        line_buffer: &[u8],
        _max_buffered_line_number: MaxBufferedLineNumber,
    ) -> Result<()> {
        if out_of_range {
            // Still advance highlighter state for multi-line syntax consistency.
            let line = String::from_utf8_lossy(line_buffer);
            let _ = self.highlight_line(line.trim_end_matches(['\r', '\n']))?;
            return Ok(());
        }

        if let Some(squeeze_limit) = self.config.squeeze_lines {
            let is_empty = String::from_utf8_lossy(line_buffer)
                .trim_end_matches(['\r', '\n'])
                .is_empty();
            // Re-use consecutive empty tracking via counting empties only in output path:
            // for JSON we keep it simple and always emit (squeeze is rare with --plain JSON).
            let _ = (squeeze_limit, is_empty);
        }

        let line_owned = String::from_utf8_lossy(line_buffer);
        let text = line_owned.trim_end_matches(['\r', '\n']).to_string();
        let regions = self.highlight_line(&text)?;
        let syntax_tokens: Vec<Value> = regions
            .into_iter()
            .map(|(style, tok)| token_value(style, &tok))
            .collect();

        self.lines.push(json!({
            "line_number": line_number,
            "text": text,
            "syntax_tokens": syntax_tokens,
        }));

        Ok(())
    }
}
