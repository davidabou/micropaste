//! The year in review as one picture to share, drawn as an SVG. It is meant to be shown around:
//! nothing of what was copied is on it, but the colors.

use std::fmt::Write;

use gpui::{Hsla, Rgba, rgba};
use state::Wrapped;

use super::eye_shapes::EyeShape;
use super::rig::{CORNER, DESIGN, EYE_RADIUS, EYE_X, EYE_Y};
use super::wrapped::{grouped, hour_label, kind_label};

const WIDTH: f32 = 1080.;
const HEIGHT: f32 = 1350.;
const MARGIN: f32 = 80.;
const COMPANION: f32 = 230.;
const COMPANION_TOP: f32 = 110.;
const TILE_GAP: f32 = 24.;
const TILE_HEIGHT: f32 = 180.;
const TILES_TOP: f32 = 770.;
const TILE_PADDING: f32 = 36.;
/// Longer, a value would run out of its tile.
const VALUE_CHARS: usize = 16;
const SWATCH_RADIUS: f32 = 28.;
const FOOTER_Y: f32 = 1254.;

pub fn svg(wrapped: &Wrapped, colors: &ui::Colors, glows: [u32; 2]) -> String {
    let centre = WIDTH / 2.;
    let [text, muted] = [colors.text, colors.text_muted].map(hex);
    let body = hex(colors.body);
    let mut svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{WIDTH}" height="{HEIGHT}" font-family="Outfit" fill="{text}">
<defs>
<radialGradient id="a"><stop offset="0" stop-color="#{:06x}" stop-opacity=".5"/><stop offset="1" stop-color="#{:06x}" stop-opacity="0"/></radialGradient>
<radialGradient id="b"><stop offset="0" stop-color="#{:06x}" stop-opacity=".4"/><stop offset="1" stop-color="#{:06x}" stop-opacity="0"/></radialGradient>
<linearGradient id="border" x2="1" y2="1"><stop stop-color="#fff" stop-opacity=".4"/><stop offset="1" stop-color="#fff" stop-opacity=".1"/></linearGradient>
</defs>
<rect width="{WIDTH}" height="{HEIGHT}" fill="{body}"/>
<circle cx="200" cy="160" r="700" fill="url(#a)"/>
<circle cx="960" cy="560" r="640" fill="url(#b)"/>
"##,
        glows[0], glows[0], glows[1], glows[1],
    );

    svg.push_str(&companion(
        [centre - COMPANION / 2., COMPANION_TOP],
        &body,
        &hex(colors.eye),
    ));
    let _ = write!(
        svg,
        r##"<g text-anchor="middle">
<text x="{centre}" y="440" font-size="44" font-weight="500" fill="{text}" fill-opacity=".7">In {}, I copied</text>
<text x="{centre}" y="622" font-size="200" font-weight="600">{}</text>
<text x="{centre}" y="694" font-size="44" font-weight="500" fill="{text}" fill-opacity=".7">{}</text>
</g>
"##,
        wrapped.year,
        grouped(wrapped.copies),
        if wrapped.copies == 1 {
            "thing"
        } else {
            "things"
        },
    );

    let day = |(day, copies): (jiff::civil::Date, usize)| {
        format!("{} · {}", day.strftime("%b %-d"), grouped(copies))
    };
    let tiles = [
        (
            "Mostly from",
            wrapped.apps.first().map(|app| app.name.clone()),
        ),
        (
            "Mostly",
            wrapped
                .kinds
                .first()
                .map(|(kind, _)| kind_label(*kind).to_owned()),
        ),
        ("Rush hour", wrapped.rush_hour().map(hour_label)),
        ("Busiest day", wrapped.busiest_day.map(day)),
    ];
    let tile_width = (WIDTH - 2. * MARGIN - TILE_GAP) / 2.;
    let tiles = tiles
        .into_iter()
        .filter_map(|(label, value)| Some((label, value?)));
    for (i, (label, value)) in tiles.enumerate() {
        let x = MARGIN + (i % 2) as f32 * (tile_width + TILE_GAP);
        let y = TILES_TOP + (i / 2) as f32 * (TILE_HEIGHT + TILE_GAP);
        let _ = write!(
            svg,
            r##"<rect x="{x}" y="{y}" width="{tile_width}" height="{TILE_HEIGHT}" rx="32" fill="#fff" fill-opacity=".07" stroke="#fff" stroke-opacity=".08" stroke-width="2"/>
<text x="{0}" y="{1}" font-size="30" font-weight="500" fill-opacity=".6">{label}</text>
<text x="{0}" y="{2}" font-size="46" font-weight="600">{3}</text>
"##,
            x + TILE_PADDING,
            y + 68.,
            y + 130.,
            escaped(&shortened(&value)),
        );
    }

    for (i, color) in wrapped.colors.iter().enumerate() {
        let x = MARGIN + SWATCH_RADIUS + i as f32 * SWATCH_RADIUS * 1.5;
        let _ = writeln!(
            svg,
            r##"<circle cx="{x}" cy="{FOOTER_Y}" r="{SWATCH_RADIUS}" fill="{}" stroke="{body}" stroke-width="6"/>"##,
            hex(rgba(*color).into()),
        );
    }
    let _ = write!(
        svg,
        r##"<text x="{}" y="{}" font-size="34" font-weight="600" text-anchor="end">Mimiq <tspan fill="{muted}" font-weight="500">Wrapped {}</tspan></text>
</svg>"##,
        WIDTH - MARGIN,
        FOOTER_Y + 12.,
        wrapped.year,
    );
    svg
}

/// The compact companion, smiling, its top left corner at `at`.
fn companion([left, top]: [f32; 2], body: &str, eye: &str) -> String {
    let unit = COMPANION / DESIGN;
    let mut svg = format!(
        r##"<rect x="{left}" y="{top}" width="{COMPANION}" height="{COMPANION}" rx="{}" fill="{body}" stroke="url(#border)" stroke-width="4"/>
"##,
        CORNER * unit,
    );
    for eye_x in EYE_X {
        let centre = [
            left + (DESIGN + eye_x) * unit,
            top + (DESIGN + EYE_Y) * unit,
        ];
        let points: Vec<_> = EyeShape::Arch
            .contour()
            .iter()
            .map(|[x, y]| {
                let radius = EYE_RADIUS * unit;
                format!(
                    "{:.2},{:.2}",
                    centre[0] + x * radius,
                    centre[1] + y * radius
                )
            })
            .collect();
        let _ = writeln!(
            svg,
            r##"<polygon points="{}" fill="{eye}"/>"##,
            points.join(" ")
        );
    }
    svg
}

fn hex(color: Hsla) -> String {
    let Rgba { r, g, b, .. } = color.into();
    let [r, g, b] = [r, g, b].map(|channel| (channel * 255.).round() as u8);
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn shortened(value: &str) -> String {
    if value.chars().count() <= VALUE_CHARS {
        return value.to_owned();
    }
    let short: String = value.chars().take(VALUE_CHARS - 1).collect();
    format!("{}…", short.trim_end())
}

fn escaped(value: &str) -> String {
    value
        .chars()
        .filter(|c| !c.is_control())
        .fold(String::new(), |mut escaped, c| {
            match c {
                '&' => escaped.push_str("&amp;"),
                '<' => escaped.push_str("&lt;"),
                '>' => escaped.push_str("&gt;"),
                c => escaped.push(c),
            }
            escaped
        })
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;
    use state::{Kind, WrappedApp};

    use super::*;

    #[test]
    fn the_card_is_drawn_whatever_the_apps_are_called() {
        let mut hours = [3; 24];
        hours[15] = 90;
        let wrapped = Wrapped {
            year: 2026,
            copies: 12_480,
            pastes: 312,
            ignored: 4,
            first_day: Some(date(2026, 3, 4)),
            per_day: 41,
            busiest_day: Some((date(2026, 10, 14), 212)),
            hours,
            kinds: vec![(Kind::Link, 9000), (Kind::Code, 3480)],
            apps: vec![WrappedApp {
                name: "R&D <Tools> Professional".into(),
                icon: None,
                copies: 5000,
            }],
            most_used: None,
            colors: vec![0xff4d6dff, 0x4dabf7ff, 0xffd43bff],
        };
        let svg = svg(&wrapped, &ui::Theme::dark().colors, [0x7c5cff, 0xff5c8a]);
        let png = state::draw_svg(&svg, &ui::OUTFIT).expect("a valid card");
        // To look at it: MIMIQ_CARD=card.png cargo test -p views card
        if let Ok(path) = std::env::var("MIMIQ_CARD") {
            std::fs::write(path, png).unwrap();
        }
    }
}
