//! Controls shared by the whole window, so that the same thing always looks the same.

use std::borrow::Cow;
use std::fmt;

use iced::widget::{
    Button, PickList, Scrollable, TextInput, button, checkbox, column, container, mouse_area,
    opaque, operation, pick_list, row, scrollable, space, text, text_input,
};
use iced::{Center, Element, Fill, Length, Task};

use super::theme;

const CONTROL_PADDING: [f32; 2] = [4.0, 6.0];
const LABEL_WIDTH: f32 = 145.0;
const ROW_HEIGHT: f32 = 24.0;

/// Id of the table, there is only one on the screen
const TABLE: &str = "table";

/// A value of a drop-down list together with the text to show for it.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice<T> {
    pub value: T,
    pub label: String,
}

impl<T> Choice<T> {
    pub fn new(value: T, label: impl Into<String>) -> Self {
        Choice {
            value,
            label: label.into(),
        }
    }
}

impl<T> fmt::Display for Choice<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.label)
    }
}

pub fn push_button<'a, M: 'a>(label: &'a str) -> Button<'a, M> {
    button(text(label).width(Fill).align_x(Center))
        .width(96)
        .padding(CONTROL_PADDING)
        .style(theme::push_button)
}

/// The id is needed to move the focus to the input.
pub fn input<'a, M: Clone + 'a>(
    id: &'static str,
    value: &str,
    on_input: impl Fn(String) -> M + 'a,
) -> TextInput<'a, M> {
    text_input("", value)
        .id(id)
        .on_input(on_input)
        .padding(CONTROL_PADDING)
        .style(theme::input)
}

pub fn choice_list<'a, T: Clone + PartialEq + 'a, M: Clone + 'a>(
    options: Vec<Choice<T>>,
    selected: Option<&T>,
    on_select: impl Fn(T) -> M + 'a,
) -> PickList<'a, Choice<T>, Vec<Choice<T>>, Choice<T>, M> {
    let selected = options
        .iter()
        .find(|option| Some(&option.value) == selected)
        .cloned();
    pick_list(options, selected, move |choice| on_select(choice.value))
        .padding(CONTROL_PADDING)
        .style(theme::choice)
        .menu_style(theme::choice_menu)
}

pub fn check<'a, M: 'a>(
    label: &'a str,
    is_checked: bool,
    on_toggle: impl Fn(bool) -> M + 'a,
) -> Element<'a, M> {
    checkbox(is_checked)
        .label(label)
        .on_toggle(on_toggle)
        .style(theme::check)
        .into()
}

pub fn scroll<'a, M: 'a>(content: impl Into<Element<'a, M>>) -> Scrollable<'a, M> {
    let bar = scrollable::Scrollbar::new().width(14).scroller_width(14);
    scrollable(content)
        .direction(scrollable::Direction::Vertical(bar))
        .style(theme::scroll)
}

/// For content that is wider than the window. It fills the height that is left.
pub fn scroll_sideways<'a, M: 'a>(content: impl Into<Element<'a, M>>) -> Element<'a, M> {
    let bar = scrollable::Scrollbar::new().width(14).scroller_width(14);
    scrollable(content)
        .direction(scrollable::Direction::Horizontal(bar.spacing(4)))
        .width(Fill)
        .height(Fill)
        .style(theme::scroll)
        .into()
}

/// A control with its label on the left and, if there is one, the error below.
pub fn field<'a, M: 'a>(
    label: &'a str,
    control: impl Into<Element<'a, M>>,
    error: Option<&'a str>,
) -> Element<'a, M> {
    let control = column![control.into(), error.map(text)].spacing(2);
    row![
        text(label).width(LABEL_WIDTH).height(26).align_y(Center),
        control
    ]
    .into()
}

/// Box in front of the window. Nothing behind it can be used until it is closed.
pub fn dialog<'a, M: 'a>(
    title: &'a str,
    width: f32,
    content: impl Into<Element<'a, M>>,
    buttons: impl Into<Element<'a, M>>,
) -> Element<'a, M> {
    let content = column![
        container(text(title)).padding([6, 12]),
        horizontal_line(),
        container(content).padding(12),
        container(buttons)
            .padding(iced::padding::all(12).top(0))
            .align_right(Fill),
    ]
    .width(width);
    let window = container(content).padding(1).style(theme::raised);
    opaque(container(window).center(Fill))
}

pub fn horizontal_line<'a, M: 'a>() -> Element<'a, M> {
    container(space::horizontal())
        .width(Fill)
        .height(1)
        .style(theme::line)
        .into()
}

fn vertical_line<'a, M: 'a>() -> Element<'a, M> {
    container(space::vertical())
        .width(1)
        .height(Fill)
        .style(theme::line)
        .into()
}

pub struct Column {
    pub title: Cow<'static, str>,
    pub width: Length,
}

impl Column {
    pub const fn new(title: &'static str, width: Length) -> Self {
        Column {
            title: Cow::Borrowed(title),
            width,
        }
    }
}

pub struct TableRow<M> {
    /// One text for each column
    pub cells: Vec<String>,
    pub is_selected: bool,
    pub on_select: Option<M>,
    pub on_double_click: Option<M>,
}

/// Moves the table so that the row can be seen, with some of the previous ones above it.
pub fn scroll_to_row<M: Send + 'static>(row: usize) -> Task<M> {
    const ROWS_ABOVE: usize = 8;
    let line_height = 1.0;
    let y = row.saturating_sub(ROWS_ABOVE) as f32 * (ROW_HEIGHT + line_height);
    operation::scroll_to(TABLE, scrollable::AbsoluteOffset { x: 0.0, y })
}

/// Table with a fixed header that fills the space left.
pub fn table<'a, M: Clone + 'a>(
    columns: &[Column],
    rows: impl IntoIterator<Item = TableRow<M>>,
) -> Element<'a, M> {
    let titles = columns.iter().map(|column| column.title.to_string());
    let header = container(table_cells(columns, titles)).style(theme::table_header);

    let mut body = column![];
    for table_row in rows {
        let cells = container(table_cells(columns, table_row.cells))
            .style(theme::table_row(table_row.is_selected));
        let mut area = mouse_area(cells);
        if let Some(message) = table_row.on_select {
            area = area.on_press(message);
        }
        if let Some(message) = table_row.on_double_click {
            area = area.on_double_click(message);
        }
        body = body.push(area).push(horizontal_line());
    }

    container(column![header, horizontal_line(), scroll(body).id(TABLE)])
        .width(Fill)
        .height(Fill)
        .padding(1)
        .style(theme::list)
        .into()
}

fn table_cells<'a, M: 'a>(
    columns: &[Column],
    cells: impl IntoIterator<Item = String>,
) -> Element<'a, M> {
    let mut content = row![].height(ROW_HEIGHT);
    for (column, cell) in columns.iter().zip(cells) {
        let cell = container(text(cell).wrapping(text::Wrapping::None))
            .width(column.width)
            .padding([0, 6])
            .align_y(Center)
            .height(Fill)
            .clip(true);
        content = content.push(cell).push(vertical_line());
    }
    content.into()
}
