use std::sync::Arc;

use glam::UVec2;
use rand::rngs::StdRng;

use crate::{
    engine::{
        assets::AssetError,
        input::{InputEvent, KeyCode},
        renderer::{RenderContext, RenderTarget, SurfaceDesc},
    },
    game::{
        data::{
            Database,
            campaign::{Campaign, Difficulty},
            data_action::DataAction,
            team_manager::{CampaignActionContext, TeamManager},
        },
        globals,
        ui::{
            render::window_renderer::WindowRenderer,
            ui_viewport::WindowLayoutMode,
            windows::{
                actions::WindowManagerAction,
                bottombar::new_bottombar_window,
                difficulty_selection::dificulty_selection_window_factory,
                main_menu::main_menu_factory,
                mission_equip::new_mission_equip_window,
                mission_hr::new_mission_hr_window,
                mission_planning::new_mission_planning_window,
                window::Window,
                window_manager::{WindowManager, WindowUpdateContext},
            },
        },
        world_layer::WorldLayer,
    },
};

/// A loaded campaign and its position in the ordered campaign definitions.
struct ActiveCampaign {
    index: usize,
    campaign: Campaign,
}

/// The main state of the game.
pub struct GameState {
    database: Arc<Database>,

    active_campaign: Option<ActiveCampaign>,

    /// The player's roster, funds and stock carry over between campaigns.
    team_manager: TeamManager,

    difficulty: Difficulty,

    /// Random numbers for campaign actions and other game rules.
    rng: StdRng,

    window_manager: WindowManager,
    window_renderer: WindowRenderer,

    surface_size: UVec2,
    surface_format: wgpu::TextureFormat,
    world_layer: Option<WorldLayer>,
}

impl GameState {
    /// Loads the game definitions and opens the main menu.
    pub fn new(surface_desc: &SurfaceDesc) -> Result<Self, AssetError> {
        let file_system = globals::file_system();

        let database = Arc::new(Database::new(file_system)?);

        let team_manager = {
            // TODO: Don't make all character available at start. This is just
            //       for testing.
            let mut team_manager = TeamManager::default();
            team_manager.make_all_characters_available(&database.character_profiles);
            team_manager
        };

        let mut window_manager =
            WindowManager::new(surface_desc.size.as_ivec2(), WindowLayoutMode::Fixed);
        let window_renderer = WindowRenderer::new(surface_desc);

        window_manager.create_window_with_base("main_menu", main_menu_factory)?;

        Ok(Self {
            database,
            active_campaign: None,
            team_manager,
            difficulty: Difficulty::default(),
            rng: rand::make_rng(),

            window_manager,
            window_renderer,

            surface_size: surface_desc.size,
            surface_format: surface_desc.format,
            world_layer: None,
        })
    }

    /// Updates the world and UI for the new framebuffer size.
    pub fn resize(&mut self, size: UVec2) {
        self.surface_size = size;
        if let Some(world_layer) = &mut self.world_layer {
            world_layer.resize(size);
        }

        self.window_manager.resize(size.as_ivec2());
    }

    /// Dispatches input to the UI and forwards unconsumed events to the world.
    pub fn input(&mut self, event: &InputEvent) {
        if handle_ui_zoom(&mut self.window_manager, event) {
            return;
        }

        let ui_consumed = self.window_manager.input(event);

        self.process_ui_actions();

        if !ui_consumed && let Some(world_layer) = &mut self.world_layer {
            world_layer.input(event);
        }
    }

    /// Advances the world and UI, then applies actions emitted during the update.
    pub fn update(&mut self, delta_time: f32) {
        if let Some(world_layer) = &mut self.world_layer {
            world_layer.update(delta_time);
        }
        let context = WindowUpdateContext {
            team_manager: &self.team_manager,
            campaign: self.active_campaign.as_ref().map(|active| &active.campaign),
        };
        self.window_manager.update(delta_time, &context);
        self.process_ui_actions();
    }

    /// Applies one batch in emission order, even if an earlier action fails.
    fn process_ui_actions(&mut self) {
        for action in self.window_manager.take_actions() {
            if let Err(err) = self.handle_ui_action(action) {
                tracing::error!("Failed to process UI action: {err}");
            }
        }
    }

    /// Applies a UI request directly so the game never queues its own follow-up actions.
    fn handle_ui_action(&mut self, action: WindowManagerAction) -> Result<(), AssetError> {
        use WindowManagerAction::*;

        match action {
            DataAction(action) => self.handle_data_action(action)?,
            Quit => tracing::info!("Quit game!"),
            StartWithDifficulty(difficulty) => self.start_with_difficulty(difficulty)?,
            StartCampaign(name) => self.start_campaign(&name)?,
            ShowDifficultySelectionWindow => self.show_difficulty_selection()?,
            ShowMissionPlanning => self.show_mission_planning()?,
            ShowMissionHr => self.show_mission_hr()?,
            ShowMissionEquip => self.show_mission_equip()?,
        }
        Ok(())
    }

    /// Applies a campaign or team change and refreshes HR when the team changes.
    fn handle_data_action(&mut self, action: DataAction) -> Result<(), AssetError> {
        match action {
            DataAction::AdjustCampaignStartTime(delta) => {
                let Some(active) = &mut self.active_campaign else {
                    tracing::warn!("AdjustCampaignStartTime without a campaign");
                    return Ok(());
                };

                active.campaign.starting_time.adjust(delta);
            }

            DataAction::HireCharacter(profile) => {
                let mut context = CampaignActionContext::single_player(
                    &self.database,
                    self.difficulty,
                    &mut self.rng,
                );
                if self.team_manager.hire_character(profile, &mut context) {
                    self.show_mission_hr()?;
                }
            }

            DataAction::DismissCharacter(profile) => {
                let mut context = CampaignActionContext::single_player(
                    &self.database,
                    self.difficulty,
                    &mut self.rng,
                );
                if self.team_manager.dismiss_character(profile, &mut context) {
                    self.show_mission_hr()?;
                }
            }
        }

        Ok(())
    }

    /// Advances to the next playable campaign, keeping the current one if none remains.
    fn next_campaign(&mut self) -> Result<(), AssetError> {
        let defs = &self.database.campaign_defs;
        let mut context =
            CampaignActionContext::single_player(&self.database, self.difficulty, &mut self.rng);

        let current_index = self.active_campaign.as_ref().map(|active| active.index);
        if let Some(index) = current_index {
            let campaign_def = &defs.campaign_defs[index];

            for action in campaign_def.post_actions.iter() {
                self.team_manager
                    .apply_campaign_action(action, &mut context);
            }
        }

        let Some(index) = defs.next_campaign_index(current_index) else {
            return Ok(());
        };

        let campaign_def = &defs.campaign_defs[index];

        for action in campaign_def.pre_actions.iter() {
            self.team_manager
                .apply_campaign_action(action, &mut context);
        }

        self.active_campaign = Some(ActiveCampaign {
            index,
            campaign: Campaign::new(campaign_def)?,
        });

        Ok(())
    }

    /// Opens planning once the campaign has its chosen difficulty.
    fn start_with_difficulty(&mut self, difficulty: Difficulty) -> Result<(), AssetError> {
        // Set before the campaign starts so its actions stock items for
        // the chosen difficulty.
        self.difficulty = difficulty;
        self.next_campaign()?;

        if self.active_campaign.is_some() {
            self.show_mission_planning()?;
        }
        Ok(())
    }

    /// Opens the difficulty dialog above the current screen.
    fn show_difficulty_selection(&mut self) -> Result<(), AssetError> {
        self.window_manager
            .create_window(dificulty_selection_window_factory)
    }

    /// Replaces the current stack only after the new screen has loaded.
    fn replace_screen(&mut self, window: Window) {
        self.window_manager.clear();
        self.window_manager.push(window);
    }

    /// Shows the active campaign's objectives and start time.
    fn show_mission_planning(&mut self) -> Result<(), AssetError> {
        let context = self.window_manager.layout_context();
        self.replace_screen(new_mission_planning_window(
            self.active_campaign.as_ref().map(|active| &active.campaign),
            &context,
        )?);
        Ok(())
    }

    /// Opens the team management screen.
    fn show_mission_hr(&mut self) -> Result<(), AssetError> {
        let context = self.window_manager.layout_context();
        self.replace_screen(new_mission_hr_window(
            &self.database,
            &self.team_manager,
            &context,
        )?);
        Ok(())
    }

    /// Opens the equipment screen.
    fn show_mission_equip(&mut self) -> Result<(), AssetError> {
        let context = self.window_manager.layout_context();
        self.replace_screen(new_mission_equip_window(&context)?);
        Ok(())
    }

    /// Draws the active world and the UI on top of it.
    pub fn render(&mut self, render_context: &mut RenderContext, render_target: &RenderTarget) {
        if let Some(world_layer) = &mut self.world_layer {
            world_layer.render(render_context, render_target);
        } else {
            clear_render_target(render_context, render_target);
        }

        self.window_manager
            .render(render_context, render_target, &mut self.window_renderer);
    }

    /// Advances campaign selection for a start request.
    fn start_campaign(&mut self, _name: &str) -> Result<(), AssetError> {
        self.next_campaign()?;

        /*
        tracing::info!("Starting campaign: {name}");

        let Some(campaign_def) = self
            .campaign_defs
            .campaign_defs
            .iter()
            .find(|c| c.base_name.eq_ignore_ascii_case(name))
        else {
            return Err(AssetError::Custom(
                PathBuf::new(),
                String::from("Campaign not found!"),
            ));
        };

        let sim = SimWorld::new(campaign_def)?;

        self.window_manager.clear();
        self.world_layer = Some(WorldLayer::new(self.surface_size, self.surface_format, sim));
        self.spawn_game_ui()?;
        */

        Ok(())
    }

    /// Mirrors the original engine's `Spawn_Game_UI` (`0x004dde00`), which the
    /// `Big_Switch` campaign-start events call right after constructing the
    /// terrain window. The original creates Window_Bottom_Bar,
    /// Window_Inventory_Bar, and Window_Command_Pad — only the first is wired
    /// up here so far.
    fn spawn_game_ui(&mut self) -> Result<(), AssetError> {
        self.window_manager
            .set_layout_mode(WindowLayoutMode::Dynamic);
        let bottom_bar_window =
            new_bottombar_window(self.window_manager.layout_context().screen_size)?;
        self.window_manager.push(bottom_bar_window);
        Ok(())
    }
}

/// Consumes UI zoom shortcuts, stepping in tenths to avoid cumulative rounding errors.
fn handle_ui_zoom(manager: &mut WindowManager, event: &InputEvent) -> bool {
    let step = match event {
        InputEvent::KeyDown(KeyCode::F9) => -1,
        InputEvent::KeyDown(KeyCode::F10) => 1,
        InputEvent::KeyUp(KeyCode::F9 | KeyCode::F10) => return true,
        _ => return false,
    };
    let tenths = (manager.scale() * 10.0).round() as i32;
    manager.set_scale((tenths + step).max(1) as f32 / 10.0);
    true
}

/// Clears the swapchain target when no native world layer is present.
fn clear_render_target(render_context: &mut RenderContext, render_target: &RenderTarget) {
    render_context
        .encoder
        .begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("game_state_surface_clear"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &render_target.view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Zoom changes once per press and always leaves a positive scale.
    #[test]
    fn ui_zoom_shortcuts_step_in_tenths() {
        let mut manager = WindowManager::default();
        let zoom_in = InputEvent::KeyDown(KeyCode::F9);
        let zoom_out = InputEvent::KeyDown(KeyCode::F10);
        assert!(handle_ui_zoom(&mut manager, &zoom_in));
        assert!(handle_ui_zoom(
            &mut manager,
            &InputEvent::KeyUp(KeyCode::F9)
        ));
        assert_eq!(manager.scale(), 1.1);
        assert!(handle_ui_zoom(&mut manager, &zoom_out));
        assert_eq!(manager.scale(), 1.0);
        for _ in 0..12 {
            handle_ui_zoom(&mut manager, &zoom_out);
        }
        assert_eq!(manager.scale(), 0.1);
        assert!(!handle_ui_zoom(
            &mut manager,
            &InputEvent::KeyDown(KeyCode::Escape)
        ));
    }
}
