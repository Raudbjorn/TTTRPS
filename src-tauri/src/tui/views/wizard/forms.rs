//! Per-step form state structs and the CycleField generic.

use tui_textarea::TextArea;

use crate::core::campaign::wizard::{
    ArcPhaseConfig, ArcStructureData, ArcTemplate, BasicsData, CampaignPacing, CharacterSummary,
    ExperienceLevel, InitialContentData, IntentData, LocationDraft, NarrativeStyle,
    NpcDraft, PartialCampaign, PlotHookDraft, PlotHookType, PlayersData, PartyCompositionData,
    ScopeData, StepData,
};
use crate::database::WizardStep;

// ============================================================================
// CycleField — generic enum cycler
// ============================================================================

/// A field that cycles through enum variants with h/l keys.
pub struct CycleField<T: Clone + PartialEq> {
    pub options: Vec<T>,
    pub index: usize,
}

impl<T: Clone + PartialEq> CycleField<T> {
    pub fn new(options: Vec<T>, current: Option<&T>) -> Self {
        let index = current
            .and_then(|c| options.iter().position(|o| o == c))
            .unwrap_or(0);
        Self { options, index }
    }

    pub fn value(&self) -> Option<&T> {
        self.options.get(self.index)
    }

    pub fn next(&mut self) {
        if !self.options.is_empty() {
            self.index = (self.index + 1) % self.options.len();
        }
    }

    pub fn prev(&mut self) {
        if !self.options.is_empty() {
            self.index = (self.index + self.options.len() - 1) % self.options.len();
        }
    }
}

// ============================================================================
// Display helpers for cycle field types
// ============================================================================

pub fn pacing_display(p: &CampaignPacing) -> &'static str {
    match p {
        CampaignPacing::Fast => "Fast",
        CampaignPacing::Balanced => "Balanced",
        CampaignPacing::Slow => "Slow",
        CampaignPacing::Sandbox => "Sandbox",
    }
}

pub fn experience_display(e: &ExperienceLevel) -> &'static str {
    match e {
        ExperienceLevel::Beginner => "Beginner",
        ExperienceLevel::Intermediate => "Intermediate",
        ExperienceLevel::Experienced => "Experienced",
        ExperienceLevel::Mixed => "Mixed",
    }
}

pub fn arc_template_display(t: &ArcTemplate) -> &'static str {
    match t {
        ArcTemplate::HerosJourney => "Hero's Journey",
        ArcTemplate::ThreeAct => "Three Act",
        ArcTemplate::FiveAct => "Five Act",
        ArcTemplate::Mystery => "Mystery",
        ArcTemplate::PoliticalIntrigue => "Political Intrigue",
        ArcTemplate::DungeonDelve => "Dungeon Delve",
        ArcTemplate::Sandbox => "Sandbox",
        ArcTemplate::Custom => "Custom",
    }
}

pub fn narrative_style_display(s: &NarrativeStyle) -> &'static str {
    match s {
        NarrativeStyle::Linear => "Linear",
        NarrativeStyle::Branching => "Branching",
        NarrativeStyle::Sandbox => "Sandbox",
        NarrativeStyle::Episodic => "Episodic",
    }
}

pub fn hook_type_display(t: &PlotHookType) -> &'static str {
    match t {
        PlotHookType::MainQuest => "Main Quest",
        PlotHookType::SideQuest => "Side Quest",
        PlotHookType::CharacterTie => "Character Tie",
        PlotHookType::WorldEvent => "World Event",
        PlotHookType::Mystery => "Mystery",
    }
}

pub fn party_role_display(r: &crate::core::campaign::wizard::PartyRole) -> &'static str {
    match r {
        crate::core::campaign::wizard::PartyRole::Tank => "Tank",
        crate::core::campaign::wizard::PartyRole::Healer => "Healer",
        crate::core::campaign::wizard::PartyRole::DamageDealer => "Damage Dealer",
        crate::core::campaign::wizard::PartyRole::Support => "Support",
        crate::core::campaign::wizard::PartyRole::Controller => "Controller",
        crate::core::campaign::wizard::PartyRole::Utility => "Utility",
        crate::core::campaign::wizard::PartyRole::Face => "Face",
        crate::core::campaign::wizard::PartyRole::Scout => "Scout",
    }
}

// ============================================================================
// WizardFormState — per-step form data
// ============================================================================

/// Holds the editable form data for the current wizard step.
pub enum WizardFormState {
    Empty,
    Basics(BasicsForm),
    Intent(IntentForm),
    Scope(ScopeForm),
    Players(PlayersForm),
    PartyComposition(PartyForm),
    ArcStructure(ArcForm),
    InitialContent(ContentForm),
    Review,
}

impl WizardFormState {
    /// Create form state from the current step and draft.
    pub fn from_step(step: &WizardStep, draft: &PartialCampaign) -> Self {
        match step {
            WizardStep::Basics => Self::Basics(BasicsForm::from_draft(draft)),
            WizardStep::Intent => Self::Intent(IntentForm::from_draft(draft)),
            WizardStep::Scope => Self::Scope(ScopeForm::from_draft(draft)),
            WizardStep::Players => Self::Players(PlayersForm::from_draft(draft)),
            WizardStep::PartyComposition => {
                Self::PartyComposition(PartyForm::from_draft(draft))
            }
            WizardStep::ArcStructure => Self::ArcStructure(ArcForm::from_draft(draft)),
            WizardStep::InitialContent => Self::InitialContent(ContentForm::from_draft(draft)),
            WizardStep::Review => Self::Review,
        }
    }

    /// Collect form data into a StepData variant.
    pub fn collect_step_data(&self) -> Result<StepData, String> {
        match self {
            Self::Empty => Err("No active form".to_string()),
            Self::Basics(f) => Ok(f.collect()),
            Self::Intent(f) => Ok(f.collect()),
            Self::Scope(f) => Ok(f.collect()),
            Self::Players(f) => Ok(f.collect()),
            Self::PartyComposition(f) => Ok(f.collect()),
            Self::ArcStructure(f) => Ok(f.collect()),
            Self::InitialContent(f) => Ok(f.collect()),
            Self::Review => Ok(StepData::Review),
        }
    }

    /// Number of focusable fields in the current step.
    pub fn field_count(&self) -> usize {
        match self {
            Self::Empty => 0,
            Self::Basics(_) => 3,   // name, system, description
            Self::Intent(_) => 4,   // fantasy, themes, tone_keywords, avoid
            Self::Scope(_) => 4,    // session_count, duration_hours, pacing, duration_months
            Self::Players(_) => 2,  // player_count, experience
            Self::PartyComposition(f) => 1 + f.characters.len(), // add button + each char
            Self::ArcStructure(_) => 3, // template, narrative_style, phases
            Self::InitialContent(_) => 4, // tab selector + 3 item areas
            Self::Review => 1,      // just the complete button
        }
    }
}

// ============================================================================
// Per-Step Form Structs
// ============================================================================

fn textarea_with(text: &str) -> TextArea<'static> {
    let mut ta = TextArea::from(text.lines().map(String::from).collect::<Vec<_>>());
    ta.set_cursor_line_style(ratatui::style::Style::default());
    ta
}

fn textarea_empty() -> TextArea<'static> {
    let mut ta = TextArea::default();
    ta.set_cursor_line_style(ratatui::style::Style::default());
    ta
}

/// Step 1: Basics
pub struct BasicsForm {
    pub name: TextArea<'static>,
    pub system: TextArea<'static>,
    pub description: TextArea<'static>,
}

impl BasicsForm {
    pub fn from_draft(draft: &PartialCampaign) -> Self {
        Self {
            name: textarea_with(draft.name.as_deref().unwrap_or("")),
            system: textarea_with(draft.system.as_deref().unwrap_or("")),
            description: textarea_with(draft.description.as_deref().unwrap_or("")),
        }
    }

    pub fn collect(&self) -> StepData {
        let name = self.name.lines().join("\n").trim().to_string();
        let system = self.system.lines().join("\n").trim().to_string();
        let desc = self.description.lines().join("\n").trim().to_string();
        StepData::Basics(BasicsData {
            name,
            system,
            description: if desc.is_empty() { None } else { Some(desc) },
        })
    }
}

/// Step 2: Intent
pub struct IntentForm {
    pub fantasy: TextArea<'static>,
    pub themes: Vec<String>,
    pub themes_input: TextArea<'static>,
    pub tone_keywords: Vec<String>,
    pub tone_input: TextArea<'static>,
    pub avoid: Vec<String>,
    pub avoid_input: TextArea<'static>,
    pub editing_list: Option<ListTarget>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListTarget {
    Themes,
    ToneKeywords,
    Avoid,
}

impl IntentForm {
    pub fn from_draft(draft: &PartialCampaign) -> Self {
        let intent = draft.intent.as_ref();
        Self {
            fantasy: textarea_with(
                intent.map(|i| i.fantasy.as_str()).unwrap_or(""),
            ),
            themes: intent.map(|i| i.themes.clone()).unwrap_or_default(),
            themes_input: textarea_empty(),
            tone_keywords: intent.map(|i| i.tone_keywords.clone()).unwrap_or_default(),
            tone_input: textarea_empty(),
            avoid: intent.map(|i| i.avoid.clone()).unwrap_or_default(),
            avoid_input: textarea_empty(),
            editing_list: None,
        }
    }

    pub fn collect(&self) -> StepData {
        StepData::Intent(IntentData {
            fantasy: self.fantasy.lines().join("\n").trim().to_string(),
            player_experiences: vec![],
            constraints: vec![],
            themes: self.themes.clone(),
            tone_keywords: self.tone_keywords.clone(),
            avoid: self.avoid.clone(),
        })
    }
}

/// Step 3: Scope
pub struct ScopeForm {
    pub session_count: TextArea<'static>,
    pub duration_hours: TextArea<'static>,
    pub pacing: CycleField<CampaignPacing>,
    pub duration_months: TextArea<'static>,
}

impl ScopeForm {
    pub fn from_draft(draft: &PartialCampaign) -> Self {
        let scope = draft.session_scope.as_ref();
        Self {
            session_count: textarea_with(
                &scope
                    .and_then(|s| s.session_count)
                    .map(|n| n.to_string())
                    .unwrap_or_default(),
            ),
            duration_hours: textarea_with(
                &scope
                    .and_then(|s| s.session_duration_hours)
                    .map(|n| format!("{:.1}", n))
                    .unwrap_or_default(),
            ),
            pacing: CycleField::new(
                vec![
                    CampaignPacing::Fast,
                    CampaignPacing::Balanced,
                    CampaignPacing::Slow,
                    CampaignPacing::Sandbox,
                ],
                scope.and_then(|s| s.pacing.as_ref()),
            ),
            duration_months: textarea_with(
                &scope
                    .and_then(|s| s.duration_months)
                    .map(|n| n.to_string())
                    .unwrap_or_default(),
            ),
        }
    }

    pub fn collect(&self) -> StepData {
        StepData::Scope(ScopeData {
            session_count: self.session_count.lines().join("").trim().parse().ok(),
            session_duration_hours: self.duration_hours.lines().join("").trim().parse().ok(),
            pacing: self.pacing.value().copied(),
            duration_months: self.duration_months.lines().join("").trim().parse().ok(),
        })
    }
}

/// Step 4: Players
pub struct PlayersForm {
    pub player_count: TextArea<'static>,
    pub experience: CycleField<ExperienceLevel>,
}

impl PlayersForm {
    pub fn from_draft(draft: &PartialCampaign) -> Self {
        Self {
            player_count: textarea_with(
                &draft
                    .player_count
                    .map(|n| n.to_string())
                    .unwrap_or_default(),
            ),
            experience: CycleField::new(
                vec![
                    ExperienceLevel::Beginner,
                    ExperienceLevel::Intermediate,
                    ExperienceLevel::Experienced,
                    ExperienceLevel::Mixed,
                ],
                draft.experience_level.as_ref(),
            ),
        }
    }

    pub fn collect(&self) -> StepData {
        let count: u8 = self.player_count.lines().join("").trim().parse().unwrap_or(4);
        StepData::Players(PlayersData {
            player_count: count,
            experience_level: self.experience.value().copied(),
        })
    }
}

/// Step 5: Party Composition
pub struct PartyForm {
    pub characters: Vec<CharacterForm>,
    pub selected_char: usize,
    pub editing_char: bool,
}

pub struct CharacterForm {
    pub id: String,
    pub name: TextArea<'static>,
    pub class: TextArea<'static>,
    pub level: TextArea<'static>,
    pub role: CycleField<crate::core::campaign::wizard::PartyRole>,
}

impl PartyForm {
    pub fn from_draft(draft: &PartialCampaign) -> Self {
        let chars = draft
            .party_composition
            .as_ref()
            .map(|p| &p.characters)
            .cloned()
            .unwrap_or_default();

        let forms = chars
            .iter()
            .map(|c| CharacterForm {
                id: c.id.clone(),
                name: textarea_with(c.name.as_deref().unwrap_or("")),
                class: textarea_with(c.class.as_deref().unwrap_or("")),
                level: textarea_with(&c.level.map(|l| l.to_string()).unwrap_or_default()),
                role: CycleField::new(
                    vec![
                        crate::core::campaign::wizard::PartyRole::Tank,
                        crate::core::campaign::wizard::PartyRole::Healer,
                        crate::core::campaign::wizard::PartyRole::DamageDealer,
                        crate::core::campaign::wizard::PartyRole::Support,
                        crate::core::campaign::wizard::PartyRole::Controller,
                        crate::core::campaign::wizard::PartyRole::Utility,
                        crate::core::campaign::wizard::PartyRole::Face,
                        crate::core::campaign::wizard::PartyRole::Scout,
                    ],
                    c.role.as_ref(),
                ),
            })
            .collect();

        Self {
            characters: forms,
            selected_char: 0,
            editing_char: false,
        }
    }

    pub fn add_character(&mut self) {
        self.characters.push(CharacterForm {
            id: uuid::Uuid::new_v4().to_string(),
            name: textarea_empty(),
            class: textarea_empty(),
            level: textarea_empty(),
            role: CycleField::new(
                vec![
                    crate::core::campaign::wizard::PartyRole::Tank,
                    crate::core::campaign::wizard::PartyRole::Healer,
                    crate::core::campaign::wizard::PartyRole::DamageDealer,
                    crate::core::campaign::wizard::PartyRole::Support,
                    crate::core::campaign::wizard::PartyRole::Controller,
                    crate::core::campaign::wizard::PartyRole::Utility,
                    crate::core::campaign::wizard::PartyRole::Face,
                    crate::core::campaign::wizard::PartyRole::Scout,
                ],
                None,
            ),
        });
        self.selected_char = self.characters.len() - 1;
    }

    pub fn delete_selected(&mut self) {
        if !self.characters.is_empty() {
            self.characters.remove(self.selected_char);
            if self.selected_char >= self.characters.len() && !self.characters.is_empty() {
                self.selected_char = self.characters.len() - 1;
            }
        }
    }

    pub fn collect(&self) -> StepData {
        let characters: Vec<CharacterSummary> = self
            .characters
            .iter()
            .map(|c| {
                let name_str = c.name.lines().join("").trim().to_string();
                let class_str = c.class.lines().join("").trim().to_string();
                CharacterSummary {
                    id: c.id.clone(),
                    name: if name_str.is_empty() { None } else { Some(name_str) },
                    class: if class_str.is_empty() { None } else { Some(class_str) },
                    subclass: None,
                    level: c.level.lines().join("").trim().parse().ok(),
                    role: c.role.value().copied(),
                }
            })
            .collect();

        StepData::PartyComposition(PartyCompositionData {
            characters,
            party_size: None,
            level_range: None,
        })
    }
}

/// Step 6: Arc Structure
pub struct ArcForm {
    pub template: CycleField<ArcTemplate>,
    pub narrative_style: CycleField<NarrativeStyle>,
    pub phases: Vec<PhaseForm>,
    pub selected_phase: usize,
}

pub struct PhaseForm {
    pub id: String,
    pub name: TextArea<'static>,
    pub description: TextArea<'static>,
    pub estimated_sessions: TextArea<'static>,
}

impl ArcForm {
    pub fn from_draft(draft: &PartialCampaign) -> Self {
        let arc = draft.arc_structure.as_ref();
        let phases = arc
            .map(|a| &a.phases)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .map(|p| PhaseForm {
                id: p.id,
                name: textarea_with(&p.name),
                description: textarea_with(p.description.as_deref().unwrap_or("")),
                estimated_sessions: textarea_with(
                    &p.estimated_sessions.map(|n| n.to_string()).unwrap_or_default(),
                ),
            })
            .collect();

        Self {
            template: CycleField::new(
                vec![
                    ArcTemplate::HerosJourney,
                    ArcTemplate::ThreeAct,
                    ArcTemplate::FiveAct,
                    ArcTemplate::Mystery,
                    ArcTemplate::PoliticalIntrigue,
                    ArcTemplate::DungeonDelve,
                    ArcTemplate::Sandbox,
                    ArcTemplate::Custom,
                ],
                arc.and_then(|a| a.template.as_ref()),
            ),
            narrative_style: CycleField::new(
                vec![
                    NarrativeStyle::Linear,
                    NarrativeStyle::Branching,
                    NarrativeStyle::Sandbox,
                    NarrativeStyle::Episodic,
                ],
                arc.and_then(|a| a.narrative_style.as_ref()),
            ),
            phases,
            selected_phase: 0,
        }
    }

    pub fn add_phase(&mut self) {
        self.phases.push(PhaseForm {
            id: uuid::Uuid::new_v4().to_string(),
            name: textarea_empty(),
            description: textarea_empty(),
            estimated_sessions: textarea_empty(),
        });
        self.selected_phase = self.phases.len() - 1;
    }

    pub fn delete_selected_phase(&mut self) {
        if !self.phases.is_empty() {
            self.phases.remove(self.selected_phase);
            if self.selected_phase >= self.phases.len() && !self.phases.is_empty() {
                self.selected_phase = self.phases.len() - 1;
            }
        }
    }

    pub fn collect(&self) -> StepData {
        let phases: Vec<ArcPhaseConfig> = self
            .phases
            .iter()
            .map(|p| {
                let desc = p.description.lines().join("\n").trim().to_string();
                ArcPhaseConfig {
                    id: p.id.clone(),
                    name: p.name.lines().join("").trim().to_string(),
                    description: if desc.is_empty() { None } else { Some(desc) },
                    estimated_sessions: p.estimated_sessions.lines().join("").trim().parse().ok(),
                }
            })
            .collect();

        StepData::ArcStructure(ArcStructureData {
            template: self.template.value().copied(),
            phases,
            narrative_style: self.narrative_style.value().copied(),
        })
    }
}

/// Step 7: Initial Content
pub struct ContentForm {
    pub active_tab: ContentTab,
    pub locations: Vec<LocationForm>,
    pub npcs: Vec<NpcFormData>,
    pub plot_hooks: Vec<PlotHookForm>,
    pub selected_item: usize,
    pub editing_item: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContentTab {
    Locations,
    Npcs,
    PlotHooks,
}

pub struct LocationForm {
    pub id: String,
    pub name: TextArea<'static>,
    pub location_type: TextArea<'static>,
    pub description: TextArea<'static>,
    pub is_starting: bool,
}

pub struct NpcFormData {
    pub id: String,
    pub name: TextArea<'static>,
    pub role: TextArea<'static>,
    pub description: TextArea<'static>,
    pub location: TextArea<'static>,
}

pub struct PlotHookForm {
    pub id: String,
    pub title: TextArea<'static>,
    pub description: TextArea<'static>,
    pub hook_type: CycleField<PlotHookType>,
}

impl ContentForm {
    pub fn from_draft(draft: &PartialCampaign) -> Self {
        let content = draft.initial_content.as_ref();

        let locations = content
            .map(|c| &c.locations)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .map(|l| LocationForm {
                id: l.id,
                name: textarea_with(&l.name),
                location_type: textarea_with(l.location_type.as_deref().unwrap_or("")),
                description: textarea_with(l.description.as_deref().unwrap_or("")),
                is_starting: l.is_starting_location,
            })
            .collect();

        let npcs = content
            .map(|c| &c.npcs)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .map(|n| NpcFormData {
                id: n.id,
                name: textarea_with(&n.name),
                role: textarea_with(n.role.as_deref().unwrap_or("")),
                description: textarea_with(n.description.as_deref().unwrap_or("")),
                location: textarea_with(n.location.as_deref().unwrap_or("")),
            })
            .collect();

        let plot_hooks = content
            .map(|c| &c.plot_hooks)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .map(|h| PlotHookForm {
                id: h.id,
                title: textarea_with(&h.title),
                description: textarea_with(h.description.as_deref().unwrap_or("")),
                hook_type: CycleField::new(
                    vec![
                        PlotHookType::MainQuest,
                        PlotHookType::SideQuest,
                        PlotHookType::CharacterTie,
                        PlotHookType::WorldEvent,
                        PlotHookType::Mystery,
                    ],
                    h.hook_type.as_ref(),
                ),
            })
            .collect();

        Self {
            active_tab: ContentTab::Locations,
            locations,
            npcs,
            plot_hooks,
            selected_item: 0,
            editing_item: false,
        }
    }

    pub fn collect(&self) -> StepData {
        let locations: Vec<LocationDraft> = self
            .locations
            .iter()
            .map(|l| {
                let lt = l.location_type.lines().join("").trim().to_string();
                let desc = l.description.lines().join("\n").trim().to_string();
                LocationDraft {
                    id: l.id.clone(),
                    name: l.name.lines().join("").trim().to_string(),
                    location_type: if lt.is_empty() { None } else { Some(lt) },
                    description: if desc.is_empty() { None } else { Some(desc) },
                    is_starting_location: l.is_starting,
                }
            })
            .collect();

        let npcs: Vec<NpcDraft> = self
            .npcs
            .iter()
            .map(|n| {
                let role = n.role.lines().join("").trim().to_string();
                let desc = n.description.lines().join("\n").trim().to_string();
                let loc = n.location.lines().join("").trim().to_string();
                NpcDraft {
                    id: n.id.clone(),
                    name: n.name.lines().join("").trim().to_string(),
                    role: if role.is_empty() { None } else { Some(role) },
                    description: if desc.is_empty() { None } else { Some(desc) },
                    location: if loc.is_empty() { None } else { Some(loc) },
                }
            })
            .collect();

        let plot_hooks: Vec<PlotHookDraft> = self
            .plot_hooks
            .iter()
            .map(|h| {
                let desc = h.description.lines().join("\n").trim().to_string();
                PlotHookDraft {
                    id: h.id.clone(),
                    title: h.title.lines().join("").trim().to_string(),
                    description: if desc.is_empty() { None } else { Some(desc) },
                    hook_type: h.hook_type.value().copied(),
                }
            })
            .collect();

        StepData::InitialContent(InitialContentData {
            locations,
            npcs,
            plot_hooks,
        })
    }

    pub fn add_location(&mut self) {
        self.locations.push(LocationForm {
            id: uuid::Uuid::new_v4().to_string(),
            name: textarea_empty(),
            location_type: textarea_empty(),
            description: textarea_empty(),
            is_starting: false,
        });
        self.selected_item = self.locations.len() - 1;
    }

    pub fn add_npc(&mut self) {
        self.npcs.push(NpcFormData {
            id: uuid::Uuid::new_v4().to_string(),
            name: textarea_empty(),
            role: textarea_empty(),
            description: textarea_empty(),
            location: textarea_empty(),
        });
        self.selected_item = self.npcs.len() - 1;
    }

    pub fn add_plot_hook(&mut self) {
        self.plot_hooks.push(PlotHookForm {
            id: uuid::Uuid::new_v4().to_string(),
            title: textarea_empty(),
            description: textarea_empty(),
            hook_type: CycleField::new(
                vec![
                    PlotHookType::MainQuest,
                    PlotHookType::SideQuest,
                    PlotHookType::CharacterTie,
                    PlotHookType::WorldEvent,
                    PlotHookType::Mystery,
                ],
                None,
            ),
        });
        self.selected_item = self.plot_hooks.len() - 1;
    }

    pub fn delete_selected(&mut self) {
        match self.active_tab {
            ContentTab::Locations => {
                if !self.locations.is_empty() {
                    self.locations.remove(self.selected_item.min(self.locations.len() - 1));
                    if self.selected_item >= self.locations.len() && !self.locations.is_empty() {
                        self.selected_item = self.locations.len() - 1;
                    }
                }
            }
            ContentTab::Npcs => {
                if !self.npcs.is_empty() {
                    self.npcs.remove(self.selected_item.min(self.npcs.len() - 1));
                    if self.selected_item >= self.npcs.len() && !self.npcs.is_empty() {
                        self.selected_item = self.npcs.len() - 1;
                    }
                }
            }
            ContentTab::PlotHooks => {
                if !self.plot_hooks.is_empty() {
                    self.plot_hooks.remove(self.selected_item.min(self.plot_hooks.len() - 1));
                    if self.selected_item >= self.plot_hooks.len() && !self.plot_hooks.is_empty() {
                        self.selected_item = self.plot_hooks.len() - 1;
                    }
                }
            }
        }
    }
}
