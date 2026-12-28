use std::sync::Arc;

use glam::IVec2;

use crate::{
    engine::{assets::AssetError, storage::Handle},
    game::{
        data::{CharacterProfile, Data, data_action::DataAction, team_manager::TeamManager},
        globals,
        ui::{
            dragable::Dragable,
            format_currency,
            rect::Rect,
            render::window_renderer::{Font, FontColor, WindowRenderItems},
            u32_to_color,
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

/// Double-clicking moves a character out of this list. Dropping moves one in.
fn character_list(
    data: &Data,
    profiles: impl Iterator<Item = (Handle<CharacterProfile>, i32)>,
    on_double_click: fn(Handle<CharacterProfile>) -> DataAction,
    on_drop: fn(Handle<CharacterProfile>) -> DataAction,
) -> ListBoxWidget {
    let mut list = ListBoxWidget::vertical();
    let mut rows = Vec::new();

    for (handle, cost) in profiles {
        let Some(profile) = data.character_profiles.get(handle) else {
            continue;
        };
        let name = profile.display_name().to_owned();
        rows.push(handle);
        list.add_item(CharacterListBoxItem::new(handle, &name, cost));
    }
    list.on_item_double_click = Some(Box::new(move |index, context| {
        context.post_action(WindowManagerAction::DataAction(on_double_click(
            rows[index],
        )));
    }));
    list.on_item_drop = Some(Box::new(move |request, _index, context| {
        if let Some(character) = request.take::<CharacterDrag>() {
            context.post_action(WindowManagerAction::DataAction(on_drop(character.profile)));
        }
    }));
    list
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

    let list_box = character_list(
        data,
        team_manager
            .team
            .iter()
            .map(|member| (member.profile, member.hire_cost)),
        DataAction::DismissCharacter,
        DataAction::HireCharacter,
    );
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

    let list_box = character_list(
        data,
        team_manager
            .available_characters
            .iter()
            .map(|member| (member.profile, member.hire_cost)),
        DataAction::HireCharacter,
        DataAction::DismissCharacter,
    );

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

pub struct CharacterListBoxItem {
    profile: Handle<CharacterProfile>,
    name: Vec<u8>,
    cost: Vec<u8>,
}

impl CharacterListBoxItem {
    pub fn new(profile: Handle<CharacterProfile>, name: &str, cost: i32) -> Self {
        Self {
            profile,
            name: name.as_bytes().to_vec(),
            cost: format_currency(cost).as_bytes().to_vec(),
        }
    }
}

impl CharacterListBoxItem {
    const FONT: Font = Font::TwelvePoint;
    const ITEM_HEIGHT: i32 = 22;
}

impl ListBoxItem for CharacterListBoxItem {
    fn desired_size(&self) -> IVec2 {
        let name_size = Self::FONT.measure_text_size(self.name.as_slice());
        let cost_size = Self::FONT.measure_text_size(self.cost.as_slice());
        IVec2::new(
            name_size.x + cost_size.x,
            name_size.y.max(cost_size.y).max(Self::ITEM_HEIGHT),
        )
    }

    fn render(&self, rect: Rect, selected: bool, render_items: &mut WindowRenderItems) {
        if selected {
            let rect = rect.offset(IVec2::splat(2)).grow(-IVec2::splat(2));
            render_items.render_solid_rect(rect, u32_to_color(0x80000000));
        }

        // TODO: Show characters from the other team in red.
        let color = if selected {
            FontColor::Secondary
        } else {
            FontColor::Primary
        };

        let cost_width = Self::FONT.measure_text_width(self.cost.as_slice());

        let origin = rect.position + IVec2::Y * 3;
        let name_pos = origin + IVec2::X * 2;
        let cost_pos = origin + IVec2::X * (rect.size.x - cost_width - 1);

        render_items.render_text(name_pos, self.name.as_slice(), Self::FONT, color);

        render_items.render_text(cost_pos, self.cost.as_slice(), Self::FONT, color);
    }

    fn payload_factory(&self) -> Option<Box<dyn Dragable>> {
        Some(Box::new(CharacterDrag {
            profile: self.profile,
            name: self.name.clone(),
        }))
    }
}

#[derive(Debug)]
struct CharacterDrag {
    profile: Handle<CharacterProfile>,
    name: Vec<u8>,
}

impl Dragable for CharacterDrag {
    fn measure(&self) -> IVec2 {
        Font::TwelvePoint.measure_text_size(self.name.as_slice())
    }

    fn render(&self, items: &mut WindowRenderItems) {
        items.render_text(
            IVec2::ZERO,
            self.name.as_slice(),
            Font::TwelvePoint,
            FontColor::Primary,
        );
    }
}
