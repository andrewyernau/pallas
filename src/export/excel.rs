//! Workbook with one sheet for each listing.

use std::path::Path;

use rust_xlsxwriter::{Format, FormatAlign, FormatBorder, Workbook, Worksheet, XlsxError};

use super::listings::{Cell, Listing, NAME_COLUMNS, all_listings};
use crate::model::tournaments::Tournament;

/// The name of the tournament and the title of the listing go above the table, then a blank row.
const HEADER_ROW: u32 = 3;

pub fn write_excel(tournament: &Tournament, file: &Path) -> Result<(), XlsxError> {
    let mut workbook = Workbook::new();
    for listing in all_listings(tournament) {
        write_sheet(workbook.add_worksheet(), tournament.name(), &listing)?;
    }
    workbook.save(file)
}

fn write_sheet(
    sheet: &mut Worksheet,
    tournament_name: &str,
    listing: &Listing,
) -> Result<(), XlsxError> {
    let left = Format::new().set_align(FormatAlign::Left);
    let bold = left.clone().set_bold();
    let header = Format::new()
        .set_bold()
        .set_border_bottom(FormatBorder::Thin);
    let centered = Format::new().set_align(FormatAlign::Center);

    sheet.set_name(&listing.name)?;
    for (column, title) in listing.columns.iter().enumerate() {
        let column = column as u16;
        if NAME_COLUMNS.contains(&title.as_str()) {
            sheet.write_with_format(HEADER_ROW, column, title, &header)?;
        } else {
            sheet.set_column_format(column, &centered)?;
            let centered_header = header.clone().set_align(FormatAlign::Center);
            sheet.write_with_format(HEADER_ROW, column, title, &centered_header)?;
        }
    }
    for (index, row) in listing.rows.iter().enumerate() {
        let sheet_row = HEADER_ROW + 1 + index as u32;
        for (column, cell) in row.iter().enumerate() {
            let column = column as u16;
            match cell {
                Cell::Empty => {}
                Cell::Text(text) => {
                    sheet.write_string(sheet_row, column, text)?;
                }
                Cell::Number(number) => {
                    sheet.write_number(sheet_row, column, *number)?;
                }
                Cell::Points(points) => {
                    sheet.write_number(sheet_row, column, f64::from(*points) / 2.0)?;
                }
            }
        }
    }
    // Before the titles, which are long and would make the first column too wide
    sheet.autofit();
    sheet.write_with_format(0, 0, tournament_name, &bold)?;
    sheet.write_with_format(1, 0, &listing.title, &left)?;

    sheet.set_freeze_panes(HEADER_ROW + 1, 0)?;
    sheet.set_repeat_rows(HEADER_ROW, HEADER_ROW)?;
    sheet.set_paper_size(9); // A4
    sheet.set_print_fit_to_pages(1, 0);
    Ok(())
}
