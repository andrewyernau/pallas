//! Plain look of a desktop application, in black, white and gray.

use iced::widget::{button, checkbox, container, overlay, pick_list, scrollable, text, text_input};
use iced::{Border, Color, Theme, color};

const WINDOW: Color = color!(0xF0F0F0);
const WHITE: Color = color!(0xFFFFFF);
const BLACK: Color = color!(0x000000);
const DISABLED_TEXT: Color = color!(0x767676);
const LINE: Color = color!(0xD0D0D0);
const BORDER: Color = color!(0x8A8A8A);
const BUTTON: Color = color!(0xE1E1E1);
const HIGHLIGHT: Color = color!(0xCCCCCC);

pub const TEXT_SIZE: f32 = 14.0;

pub fn theme() -> Theme {
    Theme::custom(
        "Pallas",
        iced::theme::Palette {
            background: WINDOW,
            text: BLACK,
            primary: BLACK,
            success: BLACK,
            warning: BLACK,
            danger: BLACK,
        },
    )
}

fn border(color: Color) -> Border {
    Border {
        color,
        width: 1.0,
        radius: 0.0.into(),
    }
}

pub fn disabled(_: &Theme) -> text::Style {
    text::Style {
        color: Some(DISABLED_TEXT),
    }
}

pub fn line(_: &Theme) -> container::Style {
    container::Style::default().background(LINE)
}

/// White area with a border, for tables and lists.
pub fn list(_: &Theme) -> container::Style {
    container::Style::default()
        .background(WHITE)
        .border(border(BORDER))
}

pub fn table_header(_: &Theme) -> container::Style {
    container::Style::default().background(WINDOW)
}

pub fn table_row(is_selected: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style::default().background(if is_selected { HIGHLIGHT } else { WHITE })
}

/// Dialogs and open menus.
pub fn raised(_: &Theme) -> container::Style {
    container::Style::default()
        .background(WINDOW)
        .border(border(BORDER))
}

pub fn push_button(_: &Theme, status: button::Status) -> button::Style {
    let (background, text_color) = match status {
        button::Status::Active => (BUTTON, BLACK),
        button::Status::Hovered | button::Status::Pressed => (HIGHLIGHT, BLACK),
        button::Status::Disabled => (WINDOW, DISABLED_TEXT),
    };
    button::Style {
        background: Some(background.into()),
        text_color,
        border: border(BORDER),
        ..button::Style::default()
    }
}

/// Titles and entries of the menus.
pub fn menu_item(is_open: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let is_hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let is_disabled = matches!(status, button::Status::Disabled);
        button::Style {
            background: (is_open || is_hovered).then_some(HIGHLIGHT.into()),
            text_color: if is_disabled { DISABLED_TEXT } else { BLACK },
            ..button::Style::default()
        }
    }
}

pub fn input(_: &Theme, status: text_input::Status) -> text_input::Style {
    let is_focused = matches!(status, text_input::Status::Focused { .. });
    text_input::Style {
        background: WHITE.into(),
        border: border(if is_focused { BLACK } else { BORDER }),
        icon: BLACK,
        placeholder: DISABLED_TEXT,
        value: BLACK,
        selection: HIGHLIGHT,
    }
}

pub fn choice(_: &Theme, _: pick_list::Status) -> pick_list::Style {
    pick_list::Style {
        text_color: BLACK,
        placeholder_color: BLACK,
        handle_color: BLACK,
        background: WHITE.into(),
        border: border(BORDER),
    }
}

pub fn choice_menu(_: &Theme) -> overlay::menu::Style {
    overlay::menu::Style {
        background: WHITE.into(),
        border: border(BORDER),
        text_color: BLACK,
        selected_text_color: BLACK,
        selected_background: HIGHLIGHT.into(),
        shadow: iced::Shadow::default(),
    }
}

pub fn check(_: &Theme, _: checkbox::Status) -> checkbox::Style {
    checkbox::Style {
        background: WHITE.into(),
        icon_color: BLACK,
        border: border(BORDER),
        text_color: Some(BLACK),
    }
}

pub fn scroll(theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let mut style = scrollable::default(theme, status);
    style.vertical_rail.background = Some(WINDOW.into());
    style.vertical_rail.border = Border::default();
    style.vertical_rail.scroller.background = HIGHLIGHT.into();
    style.vertical_rail.scroller.border = border(BORDER);
    style
}
