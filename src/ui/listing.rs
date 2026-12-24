//! Main content with a listing that is only to be read, the same as the exported one.

use iced::Element;
use iced::Length::{Fill, Fixed};
use iced::widget::{column, container, text};

use super::components::{Column, TableRow, scroll_sideways, table};
use crate::export::{Listing, NAME_COLUMNS};

const NAME_WIDTH: f32 = 160.0;
/// What fits in the smallest window
const WINDOW_WIDTH: f32 = 780.0;

pub fn view<'a, M: Clone + 'a>(listing: &Listing, note: &'static str) -> Element<'a, M> {
    let mut needed_width = 0.0;
    let mut columns = Vec::new();
    for title in &listing.columns {
        let is_name = NAME_COLUMNS.contains(&title.as_str());
        let width = if is_name {
            NAME_WIDTH
        } else if title.parse::<u16>().is_ok() {
            40.0 // an opponent in the crosstable
        } else if title.chars().count() <= 6 {
            55.0
        } else {
            75.0
        };
        needed_width += width;
        columns.push(Column {
            title: title.clone().into(),
            width: if is_name { Fill } else { Fixed(width) },
        });
    }
    let rows = listing.rows.iter().map(|cells| TableRow {
        cells: cells.iter().map(ToString::to_string).collect(),
        is_selected: false,
        on_select: None,
        on_double_click: None,
    });
    let mut content = table(&columns, rows);
    if needed_width > WINDOW_WIDTH {
        content = scroll_sideways(container(content).width(needed_width));
    }
    column![text(listing.title.clone()), content, text(note)]
        .spacing(6)
        .into()
}
