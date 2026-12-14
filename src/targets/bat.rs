//! A bat theme: Catppuccin's own `.tmTheme` (`templates/catppuccin.tmTheme`)
//! with each colour filled in from the palette.
//!
//! The template's placeholders are `{{name}}` for a palette colour,
//! `{{name/40}}` for one with an alpha byte, `{{mix first second 0.3}}` for a
//! blend, and `{{theme-name}}`, `{{appearance}}`, `{{slug}}` and `{{uuid}}`.

use anyhow::Result;

use super::{GeneratedFile, Outcome, System};
use crate::config::Paths;
use crate::palette::ColourName;
use crate::theme::Theme;

const TEMPLATE: &str = include_str!("../../templates/catppuccin.tmTheme");

pub fn files(theme: &Theme, paths: &Paths) -> Vec<GeneratedFile> {
    vec![GeneratedFile {
        path: paths.bat_themes.join(format!("{}.tmTheme", theme.name)),
        contents: render(theme),
    }]
}

/// Rebuilds bat's cache when the theme changed: bat reads themes only from it.
pub fn apply(changed: bool, system: &dyn System) -> Result<Outcome> {
    if !changed {
        return Ok(Outcome::Unchanged);
    }
    system.run("bat", &["cache".to_owned(), "--build".to_owned()])?;
    Ok(Outcome::Applied("cache rebuilt".to_owned()))
}

/// The theme file's contents.
pub fn render(theme: &Theme) -> String {
    let mut output = String::with_capacity(TEMPLATE.len());
    let mut rest = TEMPLATE;
    while let Some(start) = rest.find("{{") {
        output.push_str(&rest[..start]);
        let end = rest[start..]
            .find("}}")
            .expect("the template closes every placeholder")
            + start;
        output.push_str(&fill(&rest[start + 2..end], theme));
        rest = &rest[end + 2..];
    }
    output.push_str(rest);
    output
}

fn fill(placeholder: &str, theme: &Theme) -> String {
    let colour = |name: &str| {
        theme.palette
            [ColourName::from_name(name).unwrap_or_else(|| panic!("the template names `{name}`"))]
    };
    match placeholder {
        "theme-name" => escape(&theme.name),
        "appearance" => theme.appearance.as_str().to_owned(),
        "slug" => theme.slug(),
        "uuid" => uuid(&theme.slug()),
        _ if placeholder.starts_with("mix ") => {
            let words: Vec<&str> = placeholder.split_whitespace().collect();
            let [_, first, second, fraction] = words[..] else {
                panic!("`{placeholder}` is `mix first second fraction`");
            };
            let fraction: f64 = fraction.parse().expect("a mix fraction is a number");
            colour(first).mix(colour(second), fraction).to_hex()
        }
        _ => match placeholder.split_once('/') {
            Some((name, alpha)) => format!("{}{alpha}", colour(name)),
            None => colour(placeholder).to_hex(),
        },
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// A UUID-shaped identifier that stays the same for a theme across syncs and
/// Rust releases: two FNV-1a hashes of the slug.
fn uuid(slug: &str) -> String {
    let half = |salt: &str| {
        format!("{salt}{slug}")
            .bytes()
            .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
                (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
            })
    };
    let digits = format!(
        "{:016x}{:016x}",
        half("ratatheme high "),
        half("ratatheme low ")
    );
    format!(
        "{}-{}-{}-{}-{}",
        &digits[0..8],
        &digits[8..12],
        &digits[12..16],
        &digits[16..20],
        &digits[20..32]
    )
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;
    use crate::theme::tests::antarctic_night;

    #[test]
    fn fills_every_placeholder() {
        let theme = antarctic_night();
        let rendered = render(&theme);
        assert!(!rendered.contains("{{"));
        assert!(rendered.contains("<string>Antarctic Night</string>"));
        assert!(rendered.contains("<string>theme.dark.antarctic-night</string>"));
        assert!(rendered.contains("<key>background</key>\n          <string>#1d1f2e</string>"));
        assert!(
            rendered.contains("<string>#909bb240</string>"),
            "overlay2 with its alpha byte"
        );
        assert_eq!(
            render(&theme),
            rendered,
            "the same theme renders the same file"
        );
    }

    #[test]
    fn syntect_reads_the_rendered_theme() {
        let rendered = render(&antarctic_night());
        let theme =
            syntect::highlighting::ThemeSet::load_from_reader(&mut Cursor::new(rendered)).unwrap();
        let background = theme.settings.background.unwrap();
        assert_eq!(
            (background.r, background.g, background.b),
            (0x1d, 0x1f, 0x2e)
        );
        assert!(theme.scopes.len() > 50);
    }

    #[test]
    fn a_name_with_markup_is_escaped() {
        let mut theme = antarctic_night();
        theme.name = "Night & <Day>".to_owned();
        assert!(render(&theme).contains("<string>Night &amp; &lt;Day&gt;</string>"));
    }
}
