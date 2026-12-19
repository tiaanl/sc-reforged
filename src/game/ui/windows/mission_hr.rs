use std::sync::Arc;

use crate::{
    engine::assets::AssetError,
    game::{
        data::campaign::CampaignRef,
        globals,
        ui::{
            render::window_renderer::{Font, FontColor},
            widgets::{
                button_widget::create_button_widget,
                text_display_widget::TextDisplayWidget,
                widget::{Widget, WidgetCommon},
            },
            windows::{
                actions::WindowManagerAction,
                window::{Window, WindowBehavior, WindowCommon},
                window_manager::WindowLayoutContext,
            },
        },
    },
};

pub struct MissionHrWindow {
    campaign: CampaignRef,

    team_funds: i32,
}

impl WindowBehavior for MissionHrWindow {}

pub fn new_mission_hr_window(
    campaign: CampaignRef,
    context: &WindowLayoutContext,
) -> Result<Window, AssetError> {
    let team_funds = 0;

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

    if let Some(rect) = window_base
        .button_advice("r_team_funds")
        .and_then(|advice| advice.resolve_rect(&window_base, context))
    {
        common.push_widget(Widget::new(
            WidgetCommon::new(rect),
            TextDisplayWidget::new(
                format!("{}", team_funds).as_bytes(),
                Font::FifteenPoint,
                FontColor::Primary,
            ),
        ));
    }

    /*
      i32 left;
      i32 top;
      i32 width;
      i32 height;
      m_window_base->Get_Button_Advice(Hash_String("r_team_funds"), &left, &top, &width, &height);
      Add_Child_Widget(
          new Integer_Value_Widget(left, top, width, height, &g_team_manager.m_available_funds));

      m_window_base->Get_Button_Advice(Hash_String("r_team_display"), &left, &top, &width, &height);
      m_team = new List_Box_Widget(left, top, width, height, false);
      m_team->m_render_panel_background = false;
      m_team->Set_Selection_Changed_Callback(Team_Selection_Changed, this);
      Add_Child_Widget(m_team);

      m_window_base->Get_Button_Advice(Hash_String("r_team_cost"), &left, &top, &width, &height);
      Integer_Value_Widget* team_cost =
          new Integer_Value_Widget(left, top, width, height, &g_team_manager.m_team_cost);
      m_team_cost = team_cost;
      Add_Child_Widget(team_cost);
      if (g_team_manager.m_team_cost == 0) {
        m_team_cost->Set_Visible(false);
      }

      m_window_base->Get_Button_Advice(Hash_String("r_roster_display"), &left, &top, &width, &height);
      m_roster = new List_Box_Widget(left, top, width, height, false);
      m_roster->m_render_panel_background = false;
      m_roster->m_snap_scroll_to_item_extent = true;
      m_roster->Set_Selection_Changed_Callback(Roster_Selection_Changed, this);
      Add_Child_Widget(m_roster);
      Button_Widget* button = Create_Button(window_base, "b_roster_up", EVENT_CODE_NONE, NULL, NULL);
      button->Set_Repeat_Callback(Roster_Scroll_Up, this, 250);
      Add_Child_Widget(button);
      button = Create_Button(window_base, "b_roster_down", EVENT_CODE_NONE, NULL, NULL);
      button->Set_Repeat_Callback(Roster_Scroll_Down, this, 250);
      Add_Child_Widget(button);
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
      Add_Child_Widget(
          Create_Button(window_base, "b_show_skills", EVENT_CODE_NONE, Show_Skills_Click, this));
      Add_Child_Widget(
          Create_Button(window_base, "b_show_dossier", EVENT_CODE_NONE, Show_Dossier_Click, this));

      m_window_base->Get_Button_Advice(Hash_String("r_dossier_box"), &left, &top, &width, &height);
      m_dossier = new List_Box_Widget(left, top, width, height, false);
      m_dossier->m_render_panel_background = false;
      Add_Child_Widget(m_dossier);
      button = Create_Button(window_base, "b_dossier_up", EVENT_CODE_NONE, NULL, NULL);
      button->Set_Repeat_Callback(Dossier_Scroll_Up, this, 250);
      Add_Child_Widget(button);
      button = Create_Button(window_base, "b_dossier_down", EVENT_CODE_NONE, NULL, NULL);
      button->Set_Repeat_Callback(Dossier_Scroll_Down, this, 250);
      Add_Child_Widget(button);
      scroll = Create_Sprite_Scroll_Bar(window_base, "b_dossier_scrl_bar");
      Add_Child_Widget(scroll);
      scroll->Set_Action_Target(m_dossier);
      m_dossier->m_scroll_bar_widget = scroll;

      Populate_Team();
      Populate_Roster();
    */

    Ok(Window::new(
        common,
        MissionHrWindow {
            campaign,
            team_funds,
        },
    ))
}
