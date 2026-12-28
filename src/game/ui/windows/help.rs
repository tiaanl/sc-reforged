use glam::{IVec2, UVec2};

use crate::{
    engine::assets::AssetError,
    game::{
        config::help_window_defs::HelpDef,
        ui::{
            dragable::Dragable,
            rect::Rect,
            render::window_renderer::{Font, WindowRenderItems},
            u32_to_color,
            widgets::{
                list_box::{ListBoxItem, ListBoxWidget},
                text_button::TextButtonBehavior,
                widget::Widget,
            },
            windows::window::{Window, WindowBehavior, WindowCommon},
        },
    },
};

pub struct HelpWindow {
    should_pause_game: bool,
}

impl WindowBehavior for HelpWindow {}

/// One line of help text. Blank lines occupy the same space as visible text.
struct HelpTextListBoxItem {
    text: String,
}

impl HelpTextListBoxItem {
    const FONT: Font = Font::TwelvePoint;
    const LINE_HEIGHT: i32 = 15;
}

impl ListBoxItem for HelpTextListBoxItem {
    /// Measure the line using the same font that draws it.
    fn desired_size(&self) -> IVec2 {
        IVec2::new(
            Self::FONT.measure_text_width(self.text.as_bytes()),
            Self::LINE_HEIGHT,
        )
    }

    /// Help text retains its green color regardless of selection.
    fn render(&self, rect: Rect, _selected: bool, items: &mut WindowRenderItems) {
        items.render_text(
            rect.position,
            self.text.as_bytes(),
            Self::FONT,
            Some(u32_to_color(0xff19ff19)),
        );
    }

    fn payload_factory(&self) -> Option<Box<dyn Dragable>> {
        None
    }
}

/// Creates a help window from the specified help definition.
pub fn new_help_window(help_def: &HelpDef, surface_size: UVec2) -> Result<Window, AssetError> {
    let size = help_def.dimensions.unwrap_or(IVec2::new(380, 180));
    let pos = help_def
        .position
        .unwrap_or(surface_size.as_ivec2() / 2 - size / 2);

    let should_pause_game = !help_def.do_not_pause_game;

    let mut common = WindowCommon::new(Rect::new(pos, size));
    common.modal = should_pause_game;
    common.always_on_top = true;

    // Clip the body inside the window margins, leaving room for the buttons.
    let mut list_box = ListBoxWidget::vertical();
    for line in help_def.body_lines.iter() {
        list_box.add_item(HelpTextListBoxItem { text: line.clone() });
    }
    let body = Rect::new(IVec2::splat(16), size - IVec2::new(32, 68));
    common.push_widget(Widget::new(body, list_box));

    if help_def.is_confirmation {
        let button_width = (size.x - 64) / 3;
        // TODO: The original confirmation buttons are not just visual.
        // Wire them up to the help-def action/callback data so Quit and
        // Cancel actually trigger the expected behavior.

        let rect = Rect::new(
            IVec2::new(button_width + 32, size.y - 36),
            IVec2::new(button_width, 20),
        );

        let button = Widget::new(
            rect,
            TextButtonBehavior {
                text: help_def
                    .confirmation_text_1
                    .as_ref()
                    .map(|t| t.as_bytes().to_vec())
                    .unwrap_or_default(),
                font: Font::TwelvePoint,
                custom_color: Some(u32_to_color(0xff19ff19)),
                ..Default::default()
            },
        );

        common.push_widget(button);

        let rect = Rect::new(
            IVec2::new(button_width * 2 + 48, size.y - 36),
            IVec2::new(button_width, 20),
        );

        let button = Widget::new(
            rect,
            TextButtonBehavior {
                text: help_def
                    .confirmation_text_2
                    .as_ref()
                    .map(|t| t.as_bytes().to_vec())
                    .unwrap_or_default(),
                font: Font::TwelvePoint,
                custom_color: Some(u32_to_color(0xff19ff19)),
                ..Default::default()
            },
        );

        common.push_widget(button);
    }

    Ok(Window::new(common, HelpWindow { should_pause_game }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Body lines keep their order and spacing, including empty lines.
    #[test]
    fn help_body_preserves_blank_rows() {
        let definition = HelpDef {
            body_lines: vec!["First".into(), String::new(), "Last".into()],
            ..Default::default()
        };
        let window = new_help_window(&definition, UVec2::new(800, 600)).unwrap();
        let list = window
            .common
            .widgets
            .iter()
            .find_map(|(_, widget)| widget.behavior::<ListBoxWidget>())
            .unwrap();
        for (index, line) in definition.body_lines.iter().enumerate() {
            let row = list.item::<HelpTextListBoxItem>(index).unwrap();
            assert_eq!(&row.text, line);
            assert!(row.payload_factory().is_none());
        }
        assert!(list.item::<HelpTextListBoxItem>(3).is_none());
    }
}
