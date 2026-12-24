//! One listing in A4 pages, ready to print and put on the wall.

use std::fmt;
use std::path::Path;

use krilla::Document;
use krilla::error::KrillaError;
use krilla::geom::{PathBuilder, Point};
use krilla::num::NormalizedF32;
use krilla::page::PageSettings;
use krilla::paint::Stroke;
use krilla::surface::Surface;
use krilla::text::TextDirection;
use skrifa::instance::{LocationRef, Size};
use skrifa::{FontRef, MetadataProvider};

use super::listings::{Listing, is_name_column};
use crate::language::tr;

// Liberation Sans has the letters of every European language
const REGULAR: &[u8] = include_bytes!("../../assets/fonts/LiberationSans-Regular.ttf");
const BOLD: &[u8] = include_bytes!("../../assets/fonts/LiberationSans-Bold.ttf");

// All the measures are in points, 72 for each inch
const SHORT_SIDE: f32 = 595.0;
const LONG_SIDE: f32 = 842.0;
const MARGIN: f32 = 40.0;
const NAME_SIZE: f32 = 15.0;
const TITLE_SIZE: f32 = 11.0;
const TEXT_SIZE: f32 = 9.5;
const ROW_HEIGHT: f32 = 16.0;
/// From the bottom of a row to the base of its text
const TEXT_BASE: f32 = 4.5;
const CELL_PADDING: f32 = 4.0;
/// The width that a name keeps at least
const CUT_NAME: f32 = 120.0;
/// From the top margin to the first row, with the titles and the header of the table
const TOP_HEIGHT: f32 = 64.0;
/// For the number of the page
const BOTTOM_HEIGHT: f32 = 20.0;

#[derive(Debug)]
pub enum PdfError {
    Document(KrillaError),
    File(std::io::Error),
}

impl fmt::Display for PdfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PdfError::Document(error) => write!(f, "{error:?}"),
            PdfError::File(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for PdfError {}

pub fn write_pdf(tournament_name: &str, listing: &Listing, file: &Path) -> Result<(), PdfError> {
    let fonts = Fonts {
        regular: Font::new(REGULAR),
        bold: Font::new(BOLD),
    };
    let table = Table::new(listing, &fonts);
    let page_height = if table.page_width == SHORT_SIDE {
        LONG_SIDE
    } else {
        table.page_width * SHORT_SIDE / LONG_SIDE
    };
    let rows_height = page_height - 2.0 * MARGIN - TOP_HEIGHT - BOTTOM_HEIGHT;
    let rows_per_page = (rows_height / ROW_HEIGHT) as usize;
    // A listing without rows still has a page with its header
    let pages = table.rows.len().div_ceil(rows_per_page).max(1);

    let mut document = Document::new();
    for number in 0..pages {
        let first = number * rows_per_page;
        let last = (first + rows_per_page).min(table.rows.len());
        let size = PageSettings::from_wh(table.page_width, page_height).expect("A4 is valid");
        let mut page = document.start_page_with(size);
        let mut surface = page.surface();

        let width = table.page_width - 2.0 * MARGIN;
        let name = fonts.bold.shorten(tournament_name, NAME_SIZE, width);
        fonts
            .bold
            .draw(&mut surface, &name, NAME_SIZE, MARGIN, MARGIN + 12.0);
        fonts.regular.draw(
            &mut surface,
            &listing.title,
            TITLE_SIZE,
            MARGIN,
            MARGIN + 30.0,
        );
        table.draw_row(
            &mut surface,
            &fonts.bold,
            &table.header,
            MARGIN + TOP_HEIGHT,
        );
        draw_line(&mut surface, table.page_width, MARGIN + TOP_HEIGHT, 1.0);
        for (index, row) in table.rows[first..last].iter().enumerate() {
            let bottom = MARGIN + TOP_HEIGHT + (index + 1) as f32 * ROW_HEIGHT;
            table.draw_row(&mut surface, &fonts.regular, row, bottom);
            draw_line(&mut surface, table.page_width, bottom, 0.25);
        }

        let text = tr(
            format!("Página {} de {pages}", number + 1),
            format!("Page {} of {pages}", number + 1),
        );
        let left = table.page_width - MARGIN - fonts.regular.width(&text, TEXT_SIZE);
        fonts
            .regular
            .draw(&mut surface, &text, TEXT_SIZE, left, page_height - MARGIN);
        surface.finish();
        page.finish();
    }
    let content = document.finish().map_err(PdfError::Document)?;
    std::fs::write(file, content).map_err(PdfError::File)
}

struct Fonts {
    regular: Font,
    bold: Font,
}

struct Font {
    font: krilla::text::Font,
    /// The same font, to measure the texts
    metrics: FontRef<'static>,
}

impl Font {
    fn new(data: &'static [u8]) -> Self {
        Font {
            font: krilla::text::Font::new(data.into(), 0).expect("the font is valid"),
            metrics: FontRef::new(data).expect("the font is valid"),
        }
    }

    fn width(&self, text: &str, size: f32) -> f32 {
        let letters = self.metrics.charmap();
        let glyphs = self
            .metrics
            .glyph_metrics(Size::new(size), LocationRef::default());
        text.chars()
            .map(|letter| letters.map(letter).unwrap_or_default())
            .map(|glyph| glyphs.advance_width(glyph).unwrap_or(0.0))
            .sum()
    }

    /// Cuts the text if it does not fit.
    fn shorten(&self, text: &str, size: f32, width: f32) -> String {
        if self.width(text, size) <= width {
            return text.to_string();
        }
        let mut letters: Vec<char> = text.chars().collect();
        loop {
            letters.pop();
            let shorter = format!("{}…", letters.iter().collect::<String>().trim_end());
            if letters.is_empty() || self.width(&shorter, size) <= width {
                return shorter;
            }
        }
    }

    fn draw(&self, surface: &mut Surface, text: &str, size: f32, left: f32, base: f32) {
        let start = Point::from_xy(left, base);
        surface.draw_text(
            start,
            self.font.clone(),
            size,
            text,
            false,
            TextDirection::Auto,
        );
    }
}

/// The texts of a listing and how they are placed in the page.
struct Table {
    header: Vec<String>,
    rows: Vec<Vec<String>>,
    /// The columns with names are aligned to the left and the others are centered
    is_name: Vec<bool>,
    widths: Vec<f32>,
    page_width: f32,
}

impl Table {
    fn new(listing: &Listing, fonts: &Fonts) -> Self {
        let header = listing.columns.clone();
        let rows: Vec<Vec<String>> = listing
            .rows
            .iter()
            .map(|row| row.iter().map(ToString::to_string).collect())
            .collect();
        let is_name: Vec<bool> = listing
            .columns
            .iter()
            .map(|column| is_name_column(column))
            .collect();

        // What each column needs for its longest text
        let mut widths: Vec<f32> = header
            .iter()
            .map(|text| fonts.bold.width(text, TEXT_SIZE))
            .collect();
        for row in &rows {
            for (width, text) in widths.iter_mut().zip(row) {
                *width = width.max(fonts.regular.width(text, TEXT_SIZE));
            }
        }
        for width in &mut widths {
            *width += 2.0 * CELL_PADDING;
        }

        // Landscape only when it does not fit in portrait. The names take the space that is left
        // or, if there is not enough, they are cut. A crosstable with many players needs a page
        // larger than A4, with the same shape so that it is reduced when it is printed.
        let needed: f32 = widths.iter().sum();
        let names = is_name.iter().filter(|&&is_name| is_name).count();
        let mut narrowest = 2.0 * MARGIN;
        for (width, is_name) in widths.iter().zip(&is_name) {
            narrowest += if *is_name {
                width.min(CUT_NAME)
            } else {
                *width
            };
        }
        let page_width = if needed <= SHORT_SIDE - 2.0 * MARGIN {
            SHORT_SIDE
        } else {
            LONG_SIDE.max(narrowest)
        };
        let change = (page_width - 2.0 * MARGIN - needed) / names as f32;
        for (width, is_name) in widths.iter_mut().zip(&is_name) {
            if *is_name {
                *width += change;
            }
        }
        Table {
            header,
            rows,
            is_name,
            widths,
            page_width,
        }
    }

    fn draw_row(&self, surface: &mut Surface, font: &Font, row: &[String], bottom: f32) {
        let mut left = MARGIN;
        for ((text, &width), &is_name) in row.iter().zip(&self.widths).zip(&self.is_name) {
            let text = font.shorten(text, TEXT_SIZE, width - 2.0 * CELL_PADDING + 0.01);
            let space = if is_name {
                CELL_PADDING
            } else {
                (width - font.width(&text, TEXT_SIZE)) / 2.0
            };
            font.draw(surface, &text, TEXT_SIZE, left + space, bottom - TEXT_BASE);
            left += width;
        }
    }
}

fn draw_line(surface: &mut Surface, page_width: f32, y: f32, thickness: f32) {
    let mut line = PathBuilder::new();
    line.move_to(MARGIN, y);
    line.line_to(page_width - MARGIN, y);
    surface.set_fill(None);
    surface.set_stroke(Some(Stroke {
        width: thickness,
        opacity: NormalizedF32::ONE,
        ..Stroke::default()
    }));
    if let Some(line) = line.finish() {
        surface.draw_path(&line);
    }
    surface.set_stroke(None);
}

#[cfg(test)]
mod tests {
    use super::super::listings::Cell;
    use super::*;

    #[test]
    fn long_names_are_cut_to_fit() {
        let font = Font::new(REGULAR);
        assert_eq!(
            font.shorten("Łuczak, Ñíguez", 10.0, 200.0),
            "Łuczak, Ñíguez"
        );
        let short = font.shorten("Fernández de la Fuente y Montalbán, Bartolomé", 10.0, 100.0);
        assert!(short.starts_with("Fernández de la") && short.ends_with('…'));
        assert!(font.width(&short, 10.0) <= 100.0);
    }

    #[test]
    fn a_wide_table_goes_in_landscape() {
        let mut listing = Listing {
            name: String::new(),
            title: String::new(),
            columns: vec!["Nombre".to_string(), "Elo".to_string()],
            rows: Vec::new(),
        };
        let fonts = Fonts {
            regular: Font::new(REGULAR),
            bold: Font::new(BOLD),
        };
        assert_eq!(Table::new(&listing, &fonts).page_width, SHORT_SIDE);

        let wide = std::iter::repeat_n("Rendimiento".to_string(), 9);
        listing.columns.extend(wide);
        let table = Table::new(&listing, &fonts);
        assert_eq!(table.page_width, LONG_SIDE);
        let width: f32 = table.widths.iter().sum();
        assert!((width - (LONG_SIDE - 2.0 * MARGIN)).abs() < 0.1);

        listing.columns.extend((1..=60).map(|n| n.to_string()));
        listing.rows = vec![vec![Cell::Text("Long name ".repeat(9))]];
        let table = Table::new(&listing, &fonts);
        assert!(table.page_width > LONG_SIDE);
        assert!((table.widths[0] - CUT_NAME).abs() < 0.1);
    }
}
