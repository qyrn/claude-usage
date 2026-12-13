use crate::usage::{UsageLevel, usage_level_for};

const BASE_ICON_SIZE: f64 = 16.0;
const GRID_UNITS: u32 = 8;
const EMPTY_BAR_ALPHA: u8 = 90;
const UNKNOWN_COLOR: [u8; 3] = [0x9a, 0x96, 0x8e];

pub struct IconPixels {
    pub size: u32,
    pub rgba: Vec<u8>,
}

impl IconPixels {
    pub fn argb(&self) -> Vec<u8> {
        self.rgba
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|&[red, green, blue, alpha]| [alpha, red, green, blue])
            .collect()
    }
}

fn level_color(level: UsageLevel) -> [u8; 3] {
    match level {
        UsageLevel::Normal => [0xd9, 0x77, 0x57],
        UsageLevel::Warning => [0xf0, 0xb4, 0x29],
        UsageLevel::Critical => [0xef, 0x44, 0x44],
    }
}

fn glyph(character: char) -> Option<[&'static str; 5]> {
    Some(match character {
        '0' => ["###", "#.#", "#.#", "#.#", "###"],
        '1' => [".#.", "##.", ".#.", ".#.", "###"],
        '2' => ["###", "..#", "###", "#..", "###"],
        '3' => ["###", "..#", ".##", "..#", "###"],
        '4' => ["#.#", "#.#", "###", "..#", "..#"],
        '5' => ["###", "#..", "###", "..#", "###"],
        '6' => ["###", "#..", "###", "#.#", "###"],
        '7' => ["###", "..#", ".#.", ".#.", ".#."],
        '8' => ["###", "#.#", "###", "#.#", "###"],
        '9' => ["###", "#.#", "###", "..#", "###"],
        '-' => ["...", "...", "###", "...", "..."],
        '!' => [".#.", ".#.", ".#.", "...", ".#."],
        _ => return None,
    })
}

struct PixelCanvas {
    size: u32,
    rgba: Vec<u8>,
}

impl PixelCanvas {
    fn new(size: u32) -> Self {
        Self {
            size,
            rgba: vec![0; (size * size * 4) as usize],
        }
    }

    fn fill_rect(&mut self, x: u32, y: u32, width: u32, height: u32, color: [u8; 3], alpha: u8) {
        for row in y..(y + height).min(self.size) {
            for column in x..(x + width).min(self.size) {
                let offset = ((row * self.size + column) * 4) as usize;
                self.rgba[offset..offset + 4]
                    .copy_from_slice(&[color[0], color[1], color[2], alpha]);
            }
        }
    }
}

fn label_for(percent: Option<f64>) -> String {
    match percent {
        None => "--".into(),
        Some(value) if value >= 100.0 => "!!".into(),
        Some(value) => format!("{}", value.max(0.0).round() as u32),
    }
}

pub fn render_tray_icon(percent: Option<f64>, scale_factor: f64) -> IconPixels {
    let unit = ((BASE_ICON_SIZE * scale_factor) as u32 / GRID_UNITS).max(2);
    let mut canvas = PixelCanvas::new(unit * GRID_UNITS);
    let color = percent.map_or(UNKNOWN_COLOR, |value| level_color(usage_level_for(value)));
    let origin = unit / 2;

    let label = label_for(percent);
    let label_left = origin + if label.len() == 1 { 2 * unit } else { 0 };
    for (character_index, character) in label.chars().enumerate() {
        let glyph_left = label_left + character_index as u32 * 4 * unit;
        let Some(lines) = glyph(character) else {
            continue;
        };
        for (line_index, line) in lines.iter().enumerate() {
            for (cell_index, cell) in line.chars().enumerate() {
                if cell == '#' {
                    canvas.fill_rect(
                        glyph_left + cell_index as u32 * unit,
                        origin + line_index as u32 * unit,
                        unit,
                        unit,
                        color,
                        255,
                    );
                }
            }
        }
    }

    let bar_width = 7 * unit;
    let filled_width =
        (f64::from(bar_width) * percent.unwrap_or(0.0).clamp(0.0, 100.0) / 100.0).round() as u32;
    let bar_top = origin + 6 * unit;
    canvas.fill_rect(origin, bar_top, bar_width, unit, color, EMPTY_BAR_ALPHA);
    canvas.fill_rect(origin, bar_top, filled_width, unit, color, 255);

    IconPixels {
        size: canvas.size,
        rgba: canvas.rgba,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_square_icon_scaled_to_display() {
        let icon = render_tray_icon(Some(42.0), 2.0);
        assert_eq!(icon.size, 32);
        assert_eq!(icon.rgba.len(), 32 * 32 * 4);
        assert_eq!(icon.argb().len(), icon.rgba.len());
    }
}
