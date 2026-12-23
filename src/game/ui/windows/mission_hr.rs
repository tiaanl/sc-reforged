use std::sync::Arc;

use glam::IVec2;

use crate::{
    engine::{assets::AssetError, storage::Handle},
    game::{
        data::{CharacterProfile, Data, data_action::DataAction, team_manager::TeamManager},
        globals,
        ui::{
            dragable::Dragable,
            render::window_renderer::{Font, FontColor, WindowRenderItems},
            widgets::{
                button_widget::create_button_widget,
                list_box::{ListBoxItem, ListBoxWidget},
                text_display_widget::TextDisplayWidget,
                widget::{Widget, WidgetCommon},
            },
            windows::{
                actions::WindowManagerAction,
                window::{Window, WindowBehavior, WindowCommon},
                window_manager::{WindowLayoutContext, WindowUpdateContext},
            },
        },
    },
};

pub struct MissionHrWindow {
    /// Widget showing the cost of the current team.
    team_cost: Handle<Widget>,
}

impl WindowBehavior for MissionHrWindow {
    /// Hides the team cost when there are no hire costs to display.
    fn update(&mut self, window: &mut WindowCommon, delta: f32, context: &WindowUpdateContext<'_>) {
        window.update_widgets(delta);
        if let Some(widget) = window.widgets.get_mut(self.team_cost) {
            widget.common.visible = context.team_manager.team_cost != 0;
        }
    }
}

/// Builds the team management window using the current team and its profiles.
pub fn new_mission_hr_window(
    data: &Data,
    team_manager: &TeamManager,
    context: &WindowLayoutContext,
) -> Result<Window, AssetError> {
    let window_base = globals::window_bases().get("mission_hr")?;

    let rect = window_base.resolve_layout_rect(context);

    let mut common = WindowCommon::new(rect);
    common.set_window_base(Arc::clone(&window_base), context)?;

    common.push_widget(create_button_widget(
        &window_base,
        "b_goto_equip",
        Some(WindowManagerAction::ShowMissionEquip),
        context,
    ));

    common.push_widget(create_button_widget(
        &window_base,
        "b_goto_planning",
        Some(WindowManagerAction::ShowMissionPlanning),
        context,
    ));

    common.push_widget(create_button_widget(
        &window_base,
        "b_goto_campaign",
        None,
        context,
    ));

    common.push_widget(Widget::new(
        WidgetCommon::new(window_base.resolve_button_advice_rect("r_team_funds", context)),
        TextDisplayWidget::new(
            format!("{}", team_manager.available_funds).as_bytes(),
            Font::FifteenPoint,
            FontColor::Primary,
        ),
    ));

    let mut list_box = ListBoxWidget::vertical();
    list_box.set_items(
        team_manager
            .team
            .iter()
            .filter_map(|member| {
                let profile = data.character_profiles.get(member.profile)?;

                let handle = member.profile;
                let name = profile.display_name().to_owned();

                Some(
                    ListBoxItem::text(name.clone(), Font::TwelvePoint, None).with_drag_payload(
                        move || CharacterDrag {
                            profile: handle,
                            name: name.clone(),
                        },
                    ),
                )
            })
            .collect(),
    );
    list_box.on_item_drop = Some(Box::new(|request, _index, context| {
        if let Some(character) = request.take::<CharacterDrag>() {
            context.post_action(WindowManagerAction::DataAction(DataAction::HireCharacter(
                character.profile,
            )));
        }
    }));
    /*
    m_team->m_render_panel_background = false;
    m_team->Set_Selection_Changed_Callback(Team_Selection_Changed, this);
     */
    common.push_widget(Widget::new(
        WidgetCommon::new(window_base.resolve_button_advice_rect("r_team_display", context)),
        list_box,
    ));

    let team_cost = common.push_widget(Widget::new(
        WidgetCommon {
            rect: window_base.resolve_button_advice_rect("r_team_cost", context),
            visible: team_manager.team_cost != 0,
            ..Default::default()
        },
        TextDisplayWidget::new(
            format!("{}", team_manager.team_cost).as_bytes(),
            Font::FifteenPoint,
            FontColor::Primary,
        ),
    ));

    let mut list_box = ListBoxWidget::vertical();
    list_box.set_items(
        team_manager
            .available_characters
            .iter()
            .filter_map(|member| {
                let profile = data.character_profiles.get(member.profile)?;

                let handle = member.profile;
                let name = profile.display_name().to_owned();

                Some(
                    ListBoxItem::text(name.clone(), Font::TwelvePoint, None).with_drag_payload(
                        move || CharacterDrag {
                            profile: handle,
                            name: name.clone(),
                        },
                    ),
                )
            })
            .collect(),
    );
    list_box.on_item_drop = Some(Box::new(|request, _index, context| {
        if let Some(drag) = request.take::<CharacterDrag>() {
            context.post_action(WindowManagerAction::DataAction(
                DataAction::DismissCharacter(drag.profile),
            ));
        }
    }));

    /*
      m_roster->m_render_panel_background = false;
      m_roster->m_snap_scroll_to_item_extent = true;
      m_roster->Set_Selection_Changed_Callback(Roster_Selection_Changed, this);
    */
    common.push_widget(Widget::new(
        WidgetCommon::new(window_base.resolve_button_advice_rect("r_roster_display", context)),
        list_box,
    ));

    common.push_widget(create_button_widget(
        &window_base,
        "b_roster_up",
        None,
        context,
    ));

    common.push_widget(create_button_widget(
        &window_base,
        "b_roster_down",
        None,
        context,
    ));

    /*
      Sprite_Scroll_Bar_Widget* scroll = Create_Sprite_Scroll_Bar(window_base, "b_roster_scrl_bar");
      Add_Child_Widget(scroll);

      scroll->Set_Action_Target(m_roster);
      m_roster->m_scroll_bar_widget = scroll;

      m_window_base->Get_Button_Advice(Hash_String("r_merc_image"), &left, &top, &width, &height);
      Image_Display_Widget* portrait = new Image_Display_Widget(left, top, width, height);
      m_portrait = portrait;
      Add_Child_Widget(portrait);

      m_window_base->Get_Button_Advice(Hash_String("r_stats_box"), &left, &top, &width, &height);
      m_stats = new List_Box_Widget(left, top, width, height, false);
      m_stats->m_render_panel_background = false;
      Add_Child_Widget(m_stats);
    */

    common.push_widget(create_button_widget(
        &window_base,
        "b_show_skills",
        None,
        context,
    ));

    common.push_widget(create_button_widget(
        &window_base,
        "b_show_dossier",
        None,
        context,
    ));

    /*
      m_window_base->Get_Button_Advice(Hash_String("r_dossier_box"), &left, &top, &width, &height);
      m_dossier = new List_Box_Widget(left, top, width, height, false);
      m_dossier->m_render_panel_background = false;
      Add_Child_Widget(m_dossier);
    */

    common.push_widget(create_button_widget(
        &window_base,
        "b_dossier_up",
        None,
        context,
    ));

    common.push_widget(create_button_widget(
        &window_base,
        "b_dossier_down",
        None,
        context,
    ));

    /*
      scroll = Create_Sprite_Scroll_Bar(window_base, "b_dossier_scrl_bar");
      Add_Child_Widget(scroll);

      scroll->Set_Action_Target(m_dossier);
      m_dossier->m_scroll_bar_widget = scroll;

      Populate_Team();
      Populate_Roster();
    */

    Ok(Window::new(common, MissionHrWindow { team_cost }))
}

#[derive(Debug)]
struct CharacterDrag {
    profile: Handle<CharacterProfile>,
    name: String,
}

impl Dragable for CharacterDrag {
    fn measure(&self) -> IVec2 {
        Font::TwelvePoint.measure_text_size(self.name.as_bytes())
    }

    fn render(&self, items: &mut WindowRenderItems) {
        items.render_text(
            IVec2::ZERO,
            self.name.as_bytes(),
            Font::TwelvePoint,
            FontColor::Primary,
        );
    }
}
