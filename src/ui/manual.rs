//! Dialog with the user manual. It is the same text that can be read in the docs directory, which
//! only has titles and paragraphs, so that it can be shown here as it is.

use iced::widget::{button, column, container, operation, row, text};
use iced::{Element, Fill, Task};

use super::components::{dialog, push_button, scroll};
use super::theme;
use crate::language::tr;

const SPANISH: &str = include_str!("../../docs/manual.es.md");
const ENGLISH: &str = include_str!("../../docs/manual.md");

const HEIGHT: f32 = 440.0;
/// Id of the text, to go back to the top when the chapter changes
const TEXT: &str = "manual-text";

#[derive(Debug, Clone, Copy)]
pub enum Message {
    /// The position of the chapter
    ChapterChosen(usize),
    Close,
}

struct Chapter {
    title: &'static str,
    paragraphs: Vec<&'static str>,
}

fn chapters() -> Vec<Chapter> {
    // Before the first chapter there is only the title of the document
    let chapters = tr(SPANISH, ENGLISH).split("\n## ").skip(1);
    let read = |chapter: &'static str| {
        let mut lines = chapter.lines().filter(|line| !line.is_empty());
        Chapter {
            title: lines.next().unwrap_or_default(),
            paragraphs: lines.collect(),
        }
    };
    chapters.map(read).collect()
}

pub fn scroll_to_top<M: Send + 'static>() -> Task<M> {
    operation::snap_to(TEXT, iced::widget::scrollable::RelativeOffset::START)
}

pub fn view<'a>(chosen: usize) -> Element<'a, Message> {
    let mut titles = column![];
    let mut paragraphs = column![].spacing(10).padding(10).width(Fill);
    for (index, chapter) in chapters().into_iter().enumerate() {
        let title = button(text(chapter.title))
            .width(Fill)
            .padding([4, 6])
            .style(theme::menu_item(index == chosen))
            .on_press(Message::ChapterChosen(index));
        titles = titles.push(title);
        if index == chosen {
            for paragraph in chapter.paragraphs {
                paragraphs = paragraphs.push(text(paragraph));
            }
        }
    }
    let titles = container(titles)
        .width(220)
        .height(HEIGHT)
        .padding(1)
        .style(theme::list);
    let chapter = container(scroll(paragraphs).id(TEXT))
        .width(Fill)
        .height(HEIGHT)
        .padding(1)
        .style(theme::list);

    let close = push_button(tr("Cerrar", "Close")).on_press(Message::Close);
    dialog(
        tr("Manual de Pallas", "Pallas manual"),
        780.0,
        row![titles, chapter].spacing(6),
        close,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_has_titles_and_paragraphs() {
        for manual in [SPANISH, ENGLISH] {
            for line in manual.lines().skip(1) {
                let has_format =
                    line.contains(['*', '`', '[', '|']) || line.starts_with(['-', '>']);
                assert!(!has_format, "{line}");
                assert!(!line.starts_with('#') || line.starts_with("## "), "{line}");
            }
        }
        let count = |manual: &str| manual.matches("\n## ").count();
        assert_eq!(count(SPANISH), count(ENGLISH));
    }

    /// The names between quotes are those of the menus and the forms.
    #[test]
    fn names_what_is_on_the_screen() {
        let sources = [
            include_str!("menu.rs"),
            include_str!("start_form.rs"),
            include_str!("tournament_form.rs"),
        ]
        .concat();
        for manual in [SPANISH, ENGLISH] {
            for name in manual.split('"').skip(1).step_by(2) {
                assert!(sources.contains(&format!("\"{name}\"")), "{name}");
            }
        }
    }
}
