use glam::IVec2;

use crate::{
    engine::assets::AssetError,
    game::{
        data::campaign::Difficulty,
        ui::{
            rect::Rect,
            render::window_renderer::{Font, WindowRenderItems},
            u32_to_color,
            widgets::{text_button::TextButtonBehavior, widget::Widget},
            windows::{
                actions::WindowManagerAction,
                window::WindowBehavior,
                window_manager::{WindowLayoutContext, WindowManager},
            },
        },
    },
};

use super::window::WindowCommon;

pub struct DifficultySelectionWindowBehavior;

impl DifficultySelectionWindowBehavior {
    const SIZE: IVec2 = IVec2::new(360, 250);
}

impl WindowBehavior for DifficultySelectionWindowBehavior {
    fn render(&mut self, window: &mut WindowCommon, items: &mut WindowRenderItems) {
        let origin = window.rect.position;

        // let screen_size = context.window_renderer.ui_size().as_ivec2();
        let screen_size = WindowManager::UI_SIZE;

        let fullscreen_rect = Rect::new(IVec2::ZERO, screen_size);
        items.render_solid_rect(fullscreen_rect, u32_to_color(0x40000000));

        items.render_border(
            Rect::new(origin - IVec2::ONE, window.rect.size),
            1,
            u32_to_color(0xff333333),
        );
        items.render_solid_rect(window.rect, u32_to_color(0x80000000));

        items.render_text(
            origin + IVec2::new(8, 12),
            b"Select Difficulty Level:",
            Font::FifteenPoint,
            Some(u32_to_color(0xff19cc19)),
        );

        items.render_solid_rect(
            Rect::new(
                origin + IVec2::new(4, 30),
                IVec2::new(Self::SIZE.x - 4 * 2, 1),
            ),
            u32_to_color(0xff19cc19),
        );

        window.render_widgets(items);
    }
}

pub fn dificulty_selection_window_factory(
    window: &mut WindowCommon,
    layout_context: &WindowLayoutContext,
) -> Result<DifficultySelectionWindowBehavior, AssetError> {
    window.rect = Rect::new(
        (IVec2::new(layout_context.screen_dx, layout_context.screen_dy)
            - DifficultySelectionWindowBehavior::SIZE)
            / 2,
        DifficultySelectionWindowBehavior::SIZE,
    );

    window.modal = true;

    // TODO: Highlight on hover flag on buttons.

    let mut add_button = |rect: Rect, text: Vec<u8>, action: WindowManagerAction| {
        let button = Widget::new(
            rect,
            TextButtonBehavior {
                text,
                font: Font::FifteenPoint,
                custom_color: Some(u32_to_color(0xff19ff19)),
                action: Some(action),
                ..Default::default()
            },
        );

        window.push_widget(button);
    };

    add_button(
        Rect::new(IVec2::new(15, 60), IVec2::new(330, 32)),
        "Easy".into(),
        WindowManagerAction::StartWithDifficulty(Difficulty::Easy),
    );

    add_button(
        Rect::new(IVec2::new(15, 108), IVec2::new(330, 32)),
        "Normal".into(),
        WindowManagerAction::StartWithDifficulty(Difficulty::Normal),
    );

    add_button(
        Rect::new(IVec2::new(15, 156), IVec2::new(330, 32)),
        "Hard".into(),
        WindowManagerAction::StartWithDifficulty(Difficulty::Hard),
    );

    add_button(
        Rect::new(IVec2::new(15, 204), IVec2::new(330, 32)),
        "Sinister".into(),
        WindowManagerAction::StartWithDifficulty(Difficulty::Sinister),
    );

    Ok(DifficultySelectionWindowBehavior)
}

/*
1. Pauses the game.
2. Dims the whole screen with black at approximately 25% opacity (0x40000000).
3. Draws a dark-gray, one-pixel border around the centered 360 × 250 dialog.
4. Fills the dialog with black at approximately 50% opacity (0x80000000).
5. Draws the localized heading (0x20) in green, using FONT_15_PT.
6. Draws a green horizontal separator below the heading.
7. Renders four green difficulty buttons: Easy, Normal, Hard, Sinister, each with hover highlighting.
*/
