//! Main content with a listing that is only to be read, the same as the exported one.

use iced::Element;
use iced::Length::{Fill, Fixed};
use iced::widget::{column, text};

use super::components::{Column, TableRow, table};
use crate::export::{Listing, NAME_COLUMNS};

pub fn view<'a, M: Clone + 'a>(listing: &Listing, note: &'static str) -> Element<'a, M> {
    let columns: Vec<Column> = listing
        .columns
        .iter()
        .map(|title| Column {
            title: title.clone().into(),
            width: if NAME_COLUMNS.contains(&title.as_str()) {
                Fill
            } else if title.chars().count() <= 6 {
                Fixed(55.0)
            } else {
                Fixed(75.0)
            },
        })
        .collect();
    let rows = listing.rows.iter().map(|cells| TableRow {
        cells: cells.iter().map(ToString::to_string).collect(),
        is_selected: false,
        on_select: None,
        on_double_click: None,
    });
    column![
        text(listing.title.clone()),
        table(&columns, rows),
        text(note)
    ]
    .spacing(6)
    .into()
}
