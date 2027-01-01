//! The settings documents people have, field by field: the stored name, the field, its type and its default. A field is only ever
//! added, with a default: `cargo xtask kept <the last release's tag>` holds it to that.

#![allow(clippy::unreadable_literal, clippy::struct_excessive_bools, clippy::doc_markdown)]

use crate::kotlinx::{self, Map, Set};
use crate::{kotlinx_class, kotlinx_enum};

kotlinx_enum! {
    /// `com.kaiharimoto.mastertool.core.prefs.NeueTheme`.
    pub enum NeueTheme {
        /// `PAPER`.
        Paper = "PAPER",
        /// `INK`.
        Ink = "INK",
    }
}

kotlinx_enum! {
    /// `com.kaiharimoto.mastertool.core.duel.mapper.train.ModelTier`.
    pub enum ModelTier {
        /// `S`.
        S = "S",
        /// `M`.
        M = "M",
        /// `L`.
        L = "L",
    }
}

kotlinx_enum! {
    /// `com.kaiharimoto.mastertool.core.deck.SortMode`.
    pub enum SortMode {
        /// `MANUAL`.
        Manual = "MANUAL",
        /// `TYPE`.
        Type = "TYPE",
        /// `NAME`.
        Name = "NAME",
        /// `LEVEL`.
        Level = "LEVEL",
        /// `ATK`.
        Atk = "ATK",
        /// `BANLIST`.
        Banlist = "BANLIST",
    }
}

kotlinx_enum! {
    /// `com.kaiharimoto.mastertool.core.layout.PoolStop`.
    pub enum PoolStop {
        /// `PEEK`.
        Peek = "PEEK",
        /// `HALF`.
        Half = "HALF",
        /// `FULL`.
        Full = "FULL",
    }
}

kotlinx_enum! {
    /// `com.kaiharimoto.mastertool.core.prefs.ThemeMode`.
    pub enum ThemeMode {
        /// `SYSTEM`.
        System = "SYSTEM",
        /// `DARK`.
        Dark = "DARK",
        /// `LIGHT`.
        Light = "LIGHT",
    }
}

kotlinx_enum! {
    /// `com.kaiharimoto.mastertool.core.scene.Scene`.
    pub enum Scene {
        /// `MINIMAL`.
        Minimal = "MINIMAL",
        /// `DESK`.
        Desk = "DESK",
    }
}

kotlinx_enum! {
    /// `com.kaiharimoto.mastertool.core.scene.DeskLight`.
    pub enum DeskLight {
        /// `AUTO`.
        Auto = "AUTO",
        /// `DAY`.
        Day = "DAY",
        /// `NIGHT`.
        Night = "NIGHT",
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.prefs.NeuePreferences`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct NeuePreferences {
        /// `theme`.
        "theme" => pub theme: NeueTheme = NeueTheme::Paper,
        /// `scale`.
        "scale" => pub scale: f32 = 1.0_f32,
        /// `poolVisible`.
        "poolVisible" => pub pool_visible: bool = true,
        /// `inspectorVisible`.
        "inspectorVisible" => pub inspector_visible: bool = true,
        /// `poolWidth`.
        "poolWidth" => pub pool_width: f32 = 440.0_f32,
        /// `inspectorWidth`.
        "inspectorWidth" => pub inspector_width: f32 = 400.0_f32,
        /// `poolColumns`.
        "poolColumns" => pub pool_columns: i32 = 0,
        /// `filtersOpen`.
        "filtersOpen" => pub filters_open: bool = false,
        /// `foil`.
        "foil" => pub foil: String = String::from("holo"),
        /// `foilNames`.
        "foilNames" => pub foil_names: String = String::from("foil"),
        /// `sound`.
        "sound" => pub sound: bool = false,
        /// `railPinned`.
        "railPinned" => pub rail_pinned: bool = false,
        /// `hdArt`.
        "hdArt" => pub hd_art: bool = true,
        /// `lensKeys`.
        "lensKeys" => pub lens_keys: bool = true,
        /// `groupsPanel`.
        "groupsPanel" => pub groups_panel: bool = false,
        /// `inspectorFolded`.
        "inspectorFolded" => pub inspector_folded: Vec<String> = Vec::new(),
        /// `contrast`.
        "contrast" => pub contrast: String = String::from("standard"),
        /// `look`.
        "look" => pub look: Option<String> = None,
        /// `logo`.
        "logo" => pub logo: String = String::from("ai"),
        /// `material`.
        "material" => pub material: MaterialSettings = kotlinx::constant(r#"{"ambient":"weather","band":{"angle":0.0,"every":40.0,"strength":1.0,"width":0.4},"bandHue":0.0,"boldness":0.31,"cell":2.0,"character":1.0,"colourTime":"fixed","farScale":4.0,"ground":0.3,"inkA":{"chroma":0.02,"hue":147.0},"inkB":{"chroma":0.016,"hue":320.0},"intensity":1.0,"palette":"own","pixel":1.0,"quiet":0.62,"react":{"light":{"on":true,"r":400.0,"s":1.0},"part":{"on":true,"r":0.0,"s":1.0},"wake":{"on":true,"r":400.0,"s":0.6}},"round":5,"rule":"7","specks":0.055,"speed":2.2,"structure":"halftone","tint":0.0,"words":"none"}"#),
        /// `materialMotion`.
        "materialMotion" => pub material_motion: bool = true,
        /// `window`.
        "window" => pub window: Option<WindowBounds> = None,
        /// `defaultDeckId`.
        "defaultDeckId" => pub default_deck_id: Option<String> = None,
        /// `covers`.
        "covers" => pub covers: Map<String, Vec<i32>> = Map(Vec::new()),
        /// `arts`.
        "arts" => pub arts: Map<i32, i32> = Map(Vec::new()),
        /// `poolToSide`.
        "poolToSide" => pub pool_to_side: bool = false,
        /// `extraSideVisible`.
        "extraSideVisible" => pub extra_side_visible: bool = true,
        /// `extraVisible`.
        "extraVisible" => pub extra_visible: bool = true,
        /// `sideVisible`.
        "sideVisible" => pub side_visible: bool = true,
        /// `groupPalette`.
        "groupPalette" => pub group_palette: String = String::from("prism"),
        /// `deckZoom`.
        "deckZoom" => pub deck_zoom: f32 = 1.0_f32,
        /// `groupGap`.
        "groupGap" => pub group_gap: f32 = 1.0_f32,
        /// `groupArrangement`.
        "groupArrangement" => pub group_arrangement: String = String::from("FITTED"),
        /// `slidesAutoplay`.
        "slidesAutoplay" => pub slides_autoplay: bool = true,
        /// `autoSaveOn`.
        "autoSaveOn" => pub auto_save_on: bool = true,
        /// `shotStyle`.
        "shotStyle" => pub shot_style: String = String::from("picture"),
        /// `sidingView`.
        "sidingView" => pub siding_view: String = String::from("art"),
        /// `sidingExtra`.
        "sidingExtra" => pub siding_extra: bool = false,
        /// `sidingGroups`.
        "sidingGroups" => pub siding_groups: bool = false,
        /// `sidingArrangement`.
        "sidingArrangement" => pub siding_arrangement: String = String::from("FITTED"),
        /// `sidingTheirs`.
        "sidingTheirs" => pub siding_theirs: bool = false,
        /// `touchIntroSeen`.
        "touchIntroSeen" => pub touch_intro_seen: bool = false,
        /// `cardLists`.
        "cardLists" => pub card_lists: Vec<CardList> = Vec::new(),
        /// `poolList`.
        "poolList" => pub pool_list: Option<String> = None,
        /// `activeList`.
        "activeList" => pub active_list: Option<String> = None,
        /// `autoZen`.
        "autoZen" => pub auto_zen: bool = false,
        /// `zenLabels`.
        "zenLabels" => pub zen_labels: bool = true,
        /// `textScale`.
        "textScale" => pub text_scale: Option<f32> = None,
        /// `orientation`.
        "orientation" => pub orientation: Option<String> = None,
        /// `phoneDockStop`.
        "phoneDockStop" => pub phone_dock_stop: String = String::from("HALF"),
        /// `phoneCardSize`.
        "phoneCardSize" => pub phone_card_size: String = String::from("STANDARD"),
        /// `phoneOverview`.
        "phoneOverview" => pub phone_overview: bool = phone_card_size == "STANDARD",
        /// `foilTilt`.
        "foilTilt" => pub foil_tilt: bool = true,
        /// `ai`.
        "ai" => pub ai: AiPrefs = kotlinx::constant(r#"{"active":null,"alwaysAllow":false,"brainInsights":false,"brainRetrieval":false,"catMode":false,"chessyGifts":{},"codeProofs":true,"connections":[],"courseBrowser":"","courseCap":0,"effort":"","enabled":true,"factCheck":true,"heavySwarm":false,"introSeen":false,"name":"Ai","panelOpen":false,"panelWidth":400.0,"persona":"ai","petSound":true,"routeConnections":{},"routes":{"preset":"same","roles":{}},"seminar":{"keepAudio":true,"language":""},"showReasoning":"folded","sleep":{"connection":"","distils":true,"dollars":0.0,"effort":"medium","merges":true,"minutes":10},"sleepConnection":"","sleepCueCooling":false,"speakReplies":"talk","speechRate":1.0,"studyAsCrew":false,"swarmKeepAwake":false,"swarmLoginStart":false,"takeover":"none","takeoverSound":true,"tiers":{"destructive":"ask","outward":"allow","write":"allow"},"tuneIntensity":"standard","uses":0,"voiceModel":"base.en"}"#),
        /// `sync`.
        "sync" => pub sync: SyncPrefs = kotlinx::constant(r#"{"account":"","auto":true,"deviceName":"","folder":null,"service":"off","webdavUrl":"","webdavUser":""}"#),
        /// `start`.
        "start" => pub start: StartPrefs = kotlinx::constant(r#"{"done":[],"seen":""}"#),
        /// `present`.
        "present" => pub present: PresentPrefs = kotlinx::constant(r#"{"cardDetails":true,"creator":"","guideProfile":true,"open":null,"style":"SPOTLIGHT","theme":"arena","themeChosen":false,"webcam":false,"webcamPreset":"BOTTOM_RIGHT"}"#),
        /// `limitMarks`.
        "limitMarks" => pub limit_marks: bool = false,
        /// `duel`.
        "duel" => pub duel: DuelPrefs = kotlinx::constant(r#"{"aiBothSeats":false,"aiKnowledge":"self","aiPace":250,"aiPlayer":"model","aiPlays":false,"aiSeat":1,"aiStrength":"strong","aiThinking":false,"aiTriggers":true,"autoDraw":true,"autoEffects":false,"autoPass":0,"coordinates":false,"deckId":null,"facing":false,"keysShown":true,"knowledge":"all","logGames":true,"logShown":true,"names":["You","Opponent"],"openingRoll":true,"opponentDeckId":null,"speak":false,"twoSided":true,"voiceConfirm":true,"windows":"activations"}"#),
        /// `world`.
        "world" => pub world: WorldPrefs = kotlinx::constant(r#"{"avatar":true,"follow":true,"open":null,"pinned":["files","editor","terminal","browser","thoughts"],"python":false,"pythonPath":"","recede":true,"typing":600}"#),
        /// `legalAsOf`.
        "legalAsOf" => pub legal_as_of: String = String::new(),
        /// `genesys`.
        "genesys" => pub genesys: bool = false,
        /// `genesysCap`.
        "genesysCap" => pub genesys_cap: i32 = 100,
        /// `record`.
        "record" => pub record: RecordPrefs = kotlinx::constant(r#"{"camera":null,"chosen":false,"countdown":3,"fps":30,"liveCamera":true,"microphone":null,"muted":false}"#),
        /// `lounge`.
        "lounge" => pub lounge: LoungePrefs = kotlinx::constant(r#"{"address":"","aiDailyTokens":2000000,"lan":false,"nick":"kai","port":47380,"tunnel":true}"#),
        /// `mapperTrain`.
        "mapperTrain" => pub mapper_train: MapperTrainPrefs = kotlinx::constant(r#"{"on":false,"plan":null,"probe":null,"python":""}"#),
        /// `operator`.
        "operator" => pub operator: OperatorPrefs = kotlinx::constant(r#"{"door":false,"hostname":"","keepRunning":false,"on":false,"onlyClaude":true,"port":47617}"#),
        /// `renderer`.
        "renderer" => pub renderer: String = String::from("auto"),
        /// `lab`.
        "lab" => pub lab: LabPrefs = kotlinx::constant(r#"{"allowed":false,"dayCents":1000,"dayTokens":60000000,"runCents":200,"runTokens":8000000,"totalCents":2000}"#),
        /// `restGiveBack`.
        "restGiveBack" => pub rest_give_back: bool = true,
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.look.material.MaterialSettings`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct MaterialSettings {
        /// `round`.
        "round" => pub round: i32 = 5,
        /// `structure`.
        "structure" => pub structure: String = String::from("halftone"),
        /// `ambient`.
        "ambient" => pub ambient: String = String::from("weather"),
        /// `react`.
        "react" => pub react: MaterialSettingsReactions = kotlinx::constant(r#"{"light":{"on":true,"r":400.0,"s":1.0},"part":{"on":true,"r":0.0,"s":1.0},"wake":{"on":true,"r":400.0,"s":0.6}}"#),
        /// `character`.
        "character" => pub character: f64 = 1.0_f64,
        /// `palette`.
        "palette" => pub palette: String = String::from("own"),
        /// `colourTime`.
        "colourTime" => pub colour_time: String = String::from("fixed"),
        /// `tint`.
        "tint" => pub tint: f64 = 0.0_f64,
        /// `farScale`.
        "farScale" => pub far_scale: f64 = 4.0_f64,
        /// `boldness`.
        "boldness" => pub boldness: f64 = 0.31_f64,
        /// `cell`.
        "cell" => pub cell: f64 = 2.0_f64,
        /// `pixel`.
        "pixel" => pub pixel: f64 = 1.0_f64,
        /// `specks`.
        "specks" => pub specks: f64 = 0.055_f64,
        /// `intensity`.
        "intensity" => pub intensity: f64 = 1.0_f64,
        /// `speed`.
        "speed" => pub speed: f64 = 2.2_f64,
        /// `inkA`.
        "inkA" => pub ink_a: MaterialSettingsInk = kotlinx::constant(r#"{"chroma":0.02,"hue":147.0}"#),
        /// `inkB`.
        "inkB" => pub ink_b: MaterialSettingsInk = kotlinx::constant(r#"{"chroma":0.016,"hue":320.0}"#),
        /// `ground`.
        "ground" => pub ground: f64 = 0.3_f64,
        /// `bandHue`.
        "bandHue" => pub band_hue: f64 = 0.0_f64,
        /// `band`.
        "band" => pub band: MaterialSettingsBand = kotlinx::constant(r#"{"angle":0.0,"every":40.0,"strength":1.0,"width":0.4}"#),
        /// `words`.
        "words" => pub words: String = String::from("none"),
        /// `rule`.
        "rule" => pub rule: String = String::from("7"),
        /// `quiet`.
        "quiet" => pub quiet: f64 = 0.62_f64,
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.look.material.MaterialSettings.Reactions`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct MaterialSettingsReactions {
        /// `part`.
        "part" => pub part: MaterialSettingsReaction = kotlinx::constant(r#"{"on":true,"r":0.0,"s":1.0}"#),
        /// `wake`.
        "wake" => pub wake: MaterialSettingsReaction = kotlinx::constant(r#"{"on":true,"r":400.0,"s":0.6}"#),
        /// `light`.
        "light" => pub light: MaterialSettingsReaction = kotlinx::constant(r#"{"on":true,"r":400.0,"s":1.0}"#),
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.look.material.MaterialSettings.Reaction`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct MaterialSettingsReaction {
        /// `on`.
        "on" => pub on: bool = true,
        /// `s`.
        "s" => pub s: f64 = 1.0_f64,
        /// `r`.
        "r" => pub r: f64 = 0.0_f64,
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.look.material.MaterialSettings.Ink`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct MaterialSettingsInk {
        /// `hue`.
        "hue" => pub hue: f64 = 0.0_f64,
        /// `chroma`.
        "chroma" => pub chroma: f64 = 0.0_f64,
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.look.material.MaterialSettings.Band`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct MaterialSettingsBand {
        /// `every`.
        "every" => pub every: f64 = 40.0_f64,
        /// `width`.
        "width" => pub width: f64 = 0.4_f64,
        /// `angle`.
        "angle" => pub angle: f64 = 0.0_f64,
        /// `strength`.
        "strength" => pub strength: f64 = 1.0_f64,
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.prefs.WindowBounds`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct WindowBounds {
        /// `x`.
        "x" => pub x: f32,
        /// `y`.
        "y" => pub y: f32,
        /// `width`.
        "width" => pub width: f32,
        /// `height`.
        "height" => pub height: f32,
        /// `maximised`.
        "maximised" => pub maximised: bool = false,
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.prefs.CardList`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct CardList {
        /// `id`.
        "id" => pub id: String,
        /// `name`.
        "name" => pub name: String,
        /// `ids`.
        "ids" => pub ids: Vec<i32> = Vec::new(),
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.prefs.AiPrefs`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct AiPrefs {
        /// `enabled`.
        "enabled" => pub enabled: bool = true,
        /// `name`.
        "name" => pub name: String = String::from("Ai"),
        /// `connections`.
        "connections" => pub connections: Vec<AiConnection> = Vec::new(),
        /// `active`.
        "active" => pub active: Option<String> = None,
        /// `effort`.
        "effort" => pub effort: String = String::new(),
        /// `alwaysAllow`.
        "alwaysAllow" => pub always_allow: bool = false,
        /// `panelOpen`.
        "panelOpen" => pub panel_open: bool = false,
        /// `panelWidth`.
        "panelWidth" => pub panel_width: f32 = 400.0_f32,
        /// `introSeen`.
        "introSeen" => pub intro_seen: bool = false,
        /// `showReasoning`.
        "showReasoning" => pub show_reasoning: String = String::from("folded"),
        /// `tuneIntensity`.
        "tuneIntensity" => pub tune_intensity: String = String::from("standard"),
        /// `voiceModel`.
        "voiceModel" => pub voice_model: String = String::from("base.en"),
        /// `speakReplies`.
        "speakReplies" => pub speak_replies: String = String::from("talk"),
        /// `speechRate`.
        "speechRate" => pub speech_rate: f32 = 1.0_f32,
        /// `factCheck`.
        "factCheck" => pub fact_check: bool = true,
        /// `persona`.
        "persona" => pub persona: String = String::from("ai"),
        /// `uses`.
        "uses" => pub uses: i32 = 0,
        /// `takeover`.
        "takeover" => pub takeover: String = String::from("none"),
        /// `catMode`.
        "catMode" => pub cat_mode: bool = false,
        /// `takeoverSound`.
        "takeoverSound" => pub takeover_sound: bool = true,
        /// `petSound`.
        "petSound" => pub pet_sound: bool = true,
        /// `chessyGifts`.
        "chessyGifts" => pub chessy_gifts: Map<String, i32> = Map(Vec::new()),
        /// `courseBrowser`.
        "courseBrowser" => pub course_browser: String = String::new(),
        /// `courseCap`.
        "courseCap" => pub course_cap: i64 = 0,
        /// `tiers`.
        "tiers" => pub tiers: TierPrefs = kotlinx::constant(r#"{"destructive":"ask","outward":"allow","write":"allow"}"#),
        /// `routes`.
        "routes" => pub routes: RoutePrefs = kotlinx::constant(r#"{"preset":"same","roles":{}}"#),
        /// `codeProofs`.
        "codeProofs" => pub code_proofs: bool = true,
        /// `brainInsights`.
        "brainInsights" => pub brain_insights: bool = false,
        /// `brainRetrieval`.
        "brainRetrieval" => pub brain_retrieval: bool = false,
        /// `studyAsCrew`.
        "studyAsCrew" => pub study_as_crew: bool = false,
        /// `sleepCueCooling`.
        "sleepCueCooling" => pub sleep_cue_cooling: bool = false,
        /// `sleep`.
        "sleep" => pub sleep: SleepProfile = kotlinx::constant(r#"{"connection":"","distils":true,"dollars":0.0,"effort":"medium","merges":true,"minutes":10}"#),
        /// `seminar`.
        "seminar" => pub seminar: SeminarPrefs = kotlinx::constant(r#"{"keepAudio":true,"language":""}"#),
        /// `sleepConnection`.
        "sleepConnection" => pub sleep_connection: String = String::new(),
        /// `routeConnections`.
        "routeConnections" => pub route_connections: Map<String, String> = Map(Vec::new()),
        /// `heavySwarm`.
        "heavySwarm" => pub heavy_swarm: bool = false,
        /// `swarmKeepAwake`.
        "swarmKeepAwake" => pub swarm_keep_awake: bool = false,
        /// `swarmLoginStart`.
        "swarmLoginStart" => pub swarm_login_start: bool = false,
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.prefs.AiConnection`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct AiConnection {
        /// `id`.
        "id" => pub id: String,
        /// `provider`.
        "provider" => pub provider: String,
        /// `label`.
        "label" => pub label: String = String::new(),
        /// `model`.
        "model" => pub model: String = String::new(),
        /// `baseUrl`.
        "baseUrl" => pub base_url: Option<String> = None,
        /// `program`.
        "program" => pub program: Option<String> = None,
        /// `window`.
        "window" => pub window: Option<i32> = None,
        /// `ceiling`.
        "ceiling" => pub ceiling: TierCeiling = kotlinx::constant(r#"{"destructive":"allow","outward":"allow","write":"allow"}"#),
        /// `advisor`.
        "advisor" => pub advisor: String = String::new(),
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.prefs.TierCeiling`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct TierCeiling {
        /// `write`.
        "write" => pub write: String = String::from("allow"),
        /// `outward`.
        "outward" => pub outward: String = String::from("allow"),
        /// `destructive`.
        "destructive" => pub destructive: String = String::from("allow"),
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.prefs.TierPrefs`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct TierPrefs {
        /// `write`.
        "write" => pub write: String = String::from("allow"),
        /// `outward`.
        "outward" => pub outward: String = String::from("allow"),
        /// `destructive`.
        "destructive" => pub destructive: String = String::from("ask"),
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.ai.crew.RoutePrefs`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct RoutePrefs {
        /// `preset`.
        "preset" => pub preset: String = String::from("same"),
        /// `roles`.
        "roles" => pub roles: Map<String, Route> = Map(Vec::new()),
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.ai.crew.Route`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Route {
        /// `connection`.
        "connection" => pub connection: String = String::new(),
        /// `family`.
        "family" => pub family: String = String::new(),
        /// `model`.
        "model" => pub model: String = String::new(),
        /// `effort`.
        "effort" => pub effort: String = String::new(),
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepProfile`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct SleepProfile {
        /// `minutes`.
        "minutes" => pub minutes: i32 = 10,
        /// `dollars`.
        "dollars" => pub dollars: f64 = 0.0_f64,
        /// `connection`.
        "connection" => pub connection: String = String::new(),
        /// `effort`.
        "effort" => pub effort: String = String::from("medium"),
        /// `merges`.
        "merges" => pub merges: bool = true,
        /// `distils`.
        "distils" => pub distils: bool = true,
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.ai.seminar.SeminarPrefs`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct SeminarPrefs {
        /// `language`.
        "language" => pub language: String = String::new(),
        /// `keepAudio`.
        "keepAudio" => pub keep_audio: bool = true,
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.sync.SyncPrefs`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct SyncPrefs {
        /// `service`.
        "service" => pub service: String = String::from("off"),
        /// `folder`.
        "folder" => pub folder: Option<String> = None,
        /// `webdavUrl`.
        "webdavUrl" => pub webdav_url: String = String::new(),
        /// `webdavUser`.
        "webdavUser" => pub webdav_user: String = String::new(),
        /// `account`.
        "account" => pub account: String = String::new(),
        /// `deviceName`.
        "deviceName" => pub device_name: String = String::new(),
        /// `auto`.
        "auto" => pub auto: bool = true,
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.start.StartPrefs`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct StartPrefs {
        /// `seen`.
        "seen" => pub seen: String = String::new(),
        /// `done`.
        "done" => pub done: Vec<String> = Vec::new(),
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.present.PresentPrefs`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct PresentPrefs {
        /// `style`.
        "style" => pub style: String = String::from("SPOTLIGHT"),
        /// `theme`.
        "theme" => pub theme: String = String::from("arena"),
        /// `webcam`.
        "webcam" => pub webcam: bool = false,
        /// `webcamPreset`.
        "webcamPreset" => pub webcam_preset: String = String::from("BOTTOM_RIGHT"),
        /// `creator`.
        "creator" => pub creator: String = String::new(),
        /// `open`.
        "open" => pub open: Option<String> = None,
        /// `themeChosen`.
        "themeChosen" => pub theme_chosen: bool = false,
        /// `guideProfile`.
        "guideProfile" => pub guide_profile: bool = true,
        /// `cardDetails`.
        "cardDetails" => pub card_details: bool = true,
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.duel.DuelPrefs`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct DuelPrefs {
        /// `twoSided`.
        "twoSided" => pub two_sided: bool = true,
        /// `knowledge`.
        "knowledge" => pub knowledge: String = String::from("all"),
        /// `deckId`.
        "deckId" => pub deck_id: Option<String> = None,
        /// `opponentDeckId`.
        "opponentDeckId" => pub opponent_deck_id: Option<String> = None,
        /// `names`.
        "names" => pub names: Vec<String> = kotlinx::constant(r#"["You","Opponent"]"#),
        /// `logShown`.
        "logShown" => pub log_shown: bool = true,
        /// `aiKnowledge`.
        "aiKnowledge" => pub ai_knowledge: String = String::from("self"),
        /// `aiSeat`.
        "aiSeat" => pub ai_seat: i32 = 1,
        /// `aiPace`.
        "aiPace" => pub ai_pace: i32 = 250,
        /// `aiPlays`.
        "aiPlays" => pub ai_plays: bool = false,
        /// `windows`.
        "windows" => pub windows: String = String::from("activations"),
        /// `autoPass`.
        "autoPass" => pub auto_pass: i32 = 0,
        /// `facing`.
        "facing" => pub facing: bool = false,
        /// `keysShown`.
        "keysShown" => pub keys_shown: bool = true,
        /// `aiBothSeats`.
        "aiBothSeats" => pub ai_both_seats: bool = false,
        /// `aiThinking`.
        "aiThinking" => pub ai_thinking: bool = false,
        /// `logGames`.
        "logGames" => pub log_games: bool = true,
        /// `aiTriggers`.
        "aiTriggers" => pub ai_triggers: bool = true,
        /// `autoDraw`.
        "autoDraw" => pub auto_draw: bool = true,
        /// `coordinates`.
        "coordinates" => pub coordinates: bool = false,
        /// `speak`.
        "speak" => pub speak: bool = false,
        /// `voiceConfirm`.
        "voiceConfirm" => pub voice_confirm: bool = true,
        /// `openingRoll`.
        "openingRoll" => pub opening_roll: bool = true,
        /// `aiStrength`.
        "aiStrength" => pub ai_strength: String = String::from("strong"),
        /// `aiPlayer`.
        "aiPlayer" => pub ai_player: String = String::from("model"),
        /// `autoEffects`.
        "autoEffects" => pub auto_effects: bool = false,
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.world.WorldPrefs`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct WorldPrefs {
        /// `python`.
        "python" => pub python: bool = false,
        /// `pythonPath`.
        "pythonPath" => pub python_path: String = String::new(),
        /// `typing`.
        "typing" => pub typing: i32 = 600,
        /// `follow`.
        "follow" => pub follow: bool = true,
        /// `open`.
        "open" => pub open: Option<String> = None,
        /// `pinned`.
        "pinned" => pub pinned: Vec<String> = kotlinx::constant(r#"["files","editor","terminal","browser","thoughts"]"#),
        /// `avatar`.
        "avatar" => pub avatar: bool = true,
        /// `recede`.
        "recede" => pub recede: bool = true,
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.present.record.RecordPrefs`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct RecordPrefs {
        /// `camera`.
        "camera" => pub camera: Option<String> = None,
        /// `microphone`.
        "microphone" => pub microphone: Option<String> = None,
        /// `muted`.
        "muted" => pub muted: bool = false,
        /// `countdown`.
        "countdown" => pub countdown: i32 = 3,
        /// `liveCamera`.
        "liveCamera" => pub live_camera: bool = true,
        /// `fps`.
        "fps" => pub fps: i32 = 30,
        /// `chosen`.
        "chosen" => pub chosen: bool = false,
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.duel.lounge.LoungePrefs`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct LoungePrefs {
        /// `port`.
        "port" => pub port: i32 = 47380,
        /// `lan`.
        "lan" => pub lan: bool = false,
        /// `address`.
        "address" => pub address: String = String::new(),
        /// `tunnel`.
        "tunnel" => pub tunnel: bool = true,
        /// `nick`.
        "nick" => pub nick: String = String::from("kai"),
        /// `aiDailyTokens`.
        "aiDailyTokens" => pub ai_daily_tokens: i64 = 2000000,
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.duel.mapper.train.MapperTrainPrefs`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct MapperTrainPrefs {
        /// `on`.
        "on" => pub on: bool = false,
        /// `python`.
        "python" => pub python: String = String::new(),
        /// `plan`.
        "plan" => pub plan: Option<HardwarePlan> = None,
        /// `probe`.
        "probe" => pub probe: Option<HardwareProbe> = None,
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.duel.mapper.train.HardwarePlan`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct HardwarePlan {
        /// `tier`.
        "tier" => pub tier: ModelTier = ModelTier::S,
        /// `batch`.
        "batch" => pub batch: i32 = 128,
        /// `workers`.
        "workers" => pub workers: i32 = 1,
        /// `minutes`.
        "minutes" => pub minutes: i32 = 30,
        /// `mixed`.
        "mixed" => pub mixed: bool = false,
        /// `why`.
        "why" => pub why: String = String::new(),
        /// `personal`.
        "personal" => pub personal: bool = false,
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.duel.mapper.train.HardwareProbe`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct HardwareProbe {
        /// `device`.
        "device" => pub device: String = String::from("cpu"),
        /// `device_name`.
        "device_name" => pub device_name: String = String::new(),
        /// `memory_bytes`.
        "memory_bytes" => pub memory_bytes: i64 = 0,
        /// `cpu_cores`.
        "cpu_cores" => pub cpu_cores: i32 = 1,
        /// `torch`.
        "torch" => pub torch: String = String::new(),
        /// `steps_per_s`.
        "steps_per_s" => pub steps_per_s: f64 = 0.0_f64,
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.operator.OperatorPrefs`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct OperatorPrefs {
        /// `on`.
        "on" => pub on: bool = false,
        /// `door`.
        "door" => pub door: bool = false,
        /// `onlyClaude`.
        "onlyClaude" => pub only_claude: bool = true,
        /// `port`.
        "port" => pub port: i32 = 47617,
        /// `hostname`.
        "hostname" => pub hostname: String = String::new(),
        /// `keepRunning`.
        "keepRunning" => pub keep_running: bool = false,
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.ai.lab.LabPrefs`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct LabPrefs {
        /// `runTokens`.
        "runTokens" => pub run_tokens: i64 = 8000000,
        /// `runCents`.
        "runCents" => pub run_cents: i32 = 200,
        /// `dayTokens`.
        "dayTokens" => pub day_tokens: i64 = 60000000,
        /// `dayCents`.
        "dayCents" => pub day_cents: i32 = 1000,
        /// `allowed`.
        "allowed" => pub allowed: bool = false,
        /// `totalCents`.
        "totalCents" => pub total_cents: i32 = 2000,
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.web.WebLibrary`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct WebLibrary {
        /// `webs`.
        "webs" => pub webs: Vec<DeckWeb> = Vec::new(),
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.web.DeckWeb`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct DeckWeb {
        /// `id`.
        "id" => pub id: String,
        /// `name`.
        "name" => pub name: String,
        /// `notes`.
        "notes" => pub notes: String = String::new(),
        /// `entries`.
        "entries" => pub entries: Vec<WebEntry> = Vec::new(),
        /// `updatedAtEpochMs`.
        "updatedAtEpochMs" => pub updated_at_epoch_ms: i64 = 0,
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.web.WebEntry`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct WebEntry {
        /// `deckId`.
        "deckId" => pub deck_id: String,
        /// `mine`.
        "mine" => pub mine: bool = false,
        /// `share`.
        "share" => pub share: Option<i32> = None,
        /// `shareSource`.
        "shareSource" => pub share_source: Option<String> = None,
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.prep.PrepDoc`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct PrepDoc {
        /// `events`.
        "events" => pub events: Vec<PrepEvent> = Vec::new(),
        /// `games`.
        "games" => pub games: Vec<TestGame> = Vec::new(),
        /// `profile`.
        "profile" => pub profile: PrepProfile = kotlinx::constant(r#"{"cardGameId":"","country":"","name":""}"#),
        /// `drills`.
        "drills" => pub drills: Map<String, DrillStat> = Map(Vec::new()),
        /// `active`.
        "active" => pub active: Option<String> = None,
        /// `sources`.
        "sources" => pub sources: Vec<String> = Vec::new(),
        /// `earlier`.
        "earlier" => pub earlier: bool = true,
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.prep.PrepEvent`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct PrepEvent {
        /// `id`.
        "id" => pub id: String,
        /// `name`.
        "name" => pub name: String,
        /// `date`.
        "date" => pub date: String,
        /// `tier`.
        "tier" => pub tier: i32 = 1,
        /// `attendance`.
        "attendance" => pub attendance: i32 = 0,
        /// `webId`.
        "webId" => pub web_id: Option<String> = None,
        /// `deckId`.
        "deckId" => pub deck_id: Option<String> = None,
        /// `decklist`.
        "decklist" => pub decklist: String = String::from("PAPER"),
        /// `deadline`.
        "deadline" => pub deadline: Option<String> = None,
        /// `checkIn`.
        "checkIn" => pub check_in: Option<String> = None,
        /// `notes`.
        "notes" => pub notes: String = String::new(),
        /// `checked`.
        "checked" => pub checked: Vec<String> = Vec::new(),
        /// `otherShare`.
        "otherShare" => pub other_share: i32 = 0,
        /// `otherWin`.
        "otherWin" => pub other_win: i32 = 50,
        /// `countTime`.
        "countTime" => pub count_time: bool = false,
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.prep.TestGame`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct TestGame {
        /// `id`.
        "id" => pub id: String,
        /// `at`.
        "at" => pub at: i64,
        /// `deckId`.
        "deckId" => pub deck_id: Option<String>,
        /// `opponent`.
        "opponent" => pub opponent: String,
        /// `opponentName`.
        "opponentName" => pub opponent_name: String,
        /// `turn`.
        "turn" => pub turn: String,
        /// `game`.
        "game" => pub game: i32 = 1,
        /// `result`.
        "result" => pub result: String,
        /// `reason`.
        "reason" => pub reason: Option<String> = None,
        /// `keyCards`.
        "keyCards" => pub key_cards: Vec<i32> = Vec::new(),
        /// `minutes`.
        "minutes" => pub minutes: Option<i32> = None,
        /// `note`.
        "note" => pub note: String = String::new(),
        /// `eventId`.
        "eventId" => pub event_id: Option<String> = None,
        /// `round`.
        "round" => pub round: Option<i32> = None,
        /// `deckPrint`.
        "deckPrint" => pub deck_print: Option<String> = None,
        /// `source`.
        "source" => pub source: Option<String> = None,
        /// `opponentCards`.
        "opponentCards" => pub opponent_cards: Option<Vec<i32>> = None,
        /// `opening`.
        "opening" => pub opening: Option<Vec<i32>> = None,
        /// `by`.
        "by" => pub by: Option<String> = None,
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.prep.PrepProfile`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct PrepProfile {
        /// `name`.
        "name" => pub name: String = String::new(),
        /// `cardGameId`.
        "cardGameId" => pub card_game_id: String = String::new(),
        /// `country`.
        "country" => pub country: String = String::new(),
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.prep.DrillStat`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct DrillStat {
        /// `seen`.
        "seen" => pub seen: i32 = 0,
        /// `correct`.
        "correct" => pub correct: i32 = 0,
        /// `lastAt`.
        "lastAt" => pub last_at: i64 = 0,
        /// `box`.
        "box" => pub box_: i32 = 0,
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.prefs.UiPreferences`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct UiPreferences {
        /// `searchWeight`.
        "searchWeight" => pub search_weight: f32 = 0.36_f32,
        /// `searchColumns`.
        "searchColumns" => pub search_columns: i32 = 4,
        /// `searchVisible`.
        "searchVisible" => pub search_visible: bool = true,
        /// `tallSearchColumns`.
        "tallSearchColumns" => pub tall_search_columns: i32 = 3,
        /// `searchEffects`.
        "searchEffects" => pub search_effects: bool = true,
        /// `fitAll`.
        "fitAll" => pub fit_all: bool = true,
        /// `main`.
        "main" => pub main: SectionPreferences = kotlinx::constant(r#"{"autoFit":true,"collapsed":false,"columns":10,"sortMode":"MANUAL","weight":2.0}"#),
        /// `extra`.
        "extra" => pub extra: SectionPreferences = kotlinx::constant(r#"{"autoFit":true,"collapsed":false,"columns":15,"sortMode":"MANUAL","weight":1.0}"#),
        /// `side`.
        "side" => pub side: SectionPreferences = kotlinx::constant(r#"{"autoFit":true,"collapsed":false,"columns":15,"sortMode":"MANUAL","weight":1.0}"#),
        /// `stacked`.
        "stacked" => pub stacked: bool = false,
        /// `tallColumns`.
        "tallColumns" => pub tall_columns: i32 = 6,
        /// `poolStop`.
        "poolStop" => pub pool_stop: PoolStop = PoolStop::Half,
        /// `cardBackUrl`.
        "cardBackUrl" => pub card_back_url: String = String::new(),
        /// `prismaticCards`.
        "prismaticCards" => pub prismatic_cards: bool = true,
        /// `format`.
        "format" => pub format: crate::model::card::Format = crate::model::card::Format::Tcg,
        /// `themeMode`.
        "themeMode" => pub theme_mode: ThemeMode = ThemeMode::System,
        /// `scene`.
        "scene" => pub scene: Scene = Scene::Minimal,
        /// `deskLight`.
        "deskLight" => pub desk_light: DeskLight = DeskLight::Auto,
        /// `cameraTouch`.
        "cameraTouch" => pub camera_touch: bool = false,
        /// `headSway`.
        "headSway" => pub head_sway: bool = false,
        /// `feedbackEnabled`.
        "feedbackEnabled" => pub feedback_enabled: Option<bool> = None,
        /// `easterEggPool`.
        "easterEggPool" => pub easter_egg_pool: Vec<i32> = Vec::new(),
        /// `stageTuning`.
        "stageTuning" => pub stage_tuning: StageTuning = kotlinx::constant(r#"{"camera":{"clearance":0.9,"distance":1.33,"lens":1.0,"panX":0.0,"panY":0.0,"pitchDegrees":58.0,"shiftX":0.0,"shiftY":0.13,"yawDegrees":0.0},"cards":{"carryLift":0.55,"fanLiftRatio":0.79,"peekLift":1.36,"peekScale":1.88},"focus":{"depth":-1.0,"fNumber":2.0,"strength":0.0},"hand":{"leanDegrees":-32.0,"liftFactor":1.6,"liftRatio":2.18,"stepFraction":0.74},"room":{"deskDepth":0.05,"deskSpan":1.4,"lampAlong":0.12,"lampMast":2.94,"lampOut":-3.55,"lampScale":2.02,"wallBack":2.0,"windowAt":0.21,"windowHead":3.2,"windowSill":0.68,"windowSpan":6.35}}"#),
        /// `layoutVersion`.
        "layoutVersion" => pub layout_version: i32 = 0,
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.prefs.SectionPreferences`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct SectionPreferences {
        /// `weight`.
        "weight" => pub weight: f32,
        /// `columns`.
        "columns" => pub columns: i32,
        /// `autoFit`.
        "autoFit" => pub auto_fit: bool = true,
        /// `collapsed`.
        "collapsed" => pub collapsed: bool = false,
        /// `sortMode`.
        "sortMode" => pub sort_mode: SortMode = SortMode::Manual,
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.tune.StageTuning`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct StageTuning {
        /// `camera`.
        "camera" => pub camera: CameraTune = kotlinx::constant(r#"{"clearance":0.9,"distance":1.33,"lens":1.0,"panX":0.0,"panY":0.0,"pitchDegrees":58.0,"shiftX":0.0,"shiftY":0.13,"yawDegrees":0.0}"#),
        /// `hand`.
        "hand" => pub hand: HandTune = kotlinx::constant(r#"{"leanDegrees":-32.0,"liftFactor":1.6,"liftRatio":2.18,"stepFraction":0.74}"#),
        /// `cards`.
        "cards" => pub cards: CardTune = kotlinx::constant(r#"{"carryLift":0.55,"fanLiftRatio":0.79,"peekLift":1.36,"peekScale":1.88}"#),
        /// `focus`.
        "focus" => pub focus: FocusTune = kotlinx::constant(r#"{"depth":-1.0,"fNumber":2.0,"strength":0.0}"#),
        /// `room`.
        "room" => pub room: RoomTune = kotlinx::constant(r#"{"deskDepth":0.05,"deskSpan":1.4,"lampAlong":0.12,"lampMast":2.94,"lampOut":-3.55,"lampScale":2.02,"wallBack":2.0,"windowAt":0.21,"windowHead":3.2,"windowSill":0.68,"windowSpan":6.35}"#),
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.tune.CameraTune`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct CameraTune {
        /// `yawDegrees`.
        "yawDegrees" => pub yaw_degrees: f32 = 0.0_f32,
        /// `pitchDegrees`.
        "pitchDegrees" => pub pitch_degrees: f32 = 58.0_f32,
        /// `distance`.
        "distance" => pub distance: f32 = 1.33_f32,
        /// `lens`.
        "lens" => pub lens: f32 = 1.0_f32,
        /// `clearance`.
        "clearance" => pub clearance: f32 = 0.9_f32,
        /// `panX`.
        "panX" => pub pan_x: f32 = 0.0_f32,
        /// `panY`.
        "panY" => pub pan_y: f32 = 0.0_f32,
        /// `shiftX`.
        "shiftX" => pub shift_x: f32 = 0.0_f32,
        /// `shiftY`.
        "shiftY" => pub shift_y: f32 = 0.13_f32,
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.tune.HandTune`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct HandTune {
        /// `leanDegrees`.
        "leanDegrees" => pub lean_degrees: f32 = -32.0_f32,
        /// `liftFactor`.
        "liftFactor" => pub lift_factor: f32 = 1.6_f32,
        /// `stepFraction`.
        "stepFraction" => pub step_fraction: f32 = 0.74_f32,
        /// `liftRatio`.
        "liftRatio" => pub lift_ratio: f32 = 2.18_f32,
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.tune.CardTune`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct CardTune {
        /// `carryLift`.
        "carryLift" => pub carry_lift: f32 = 0.55_f32,
        /// `fanLiftRatio`.
        "fanLiftRatio" => pub fan_lift_ratio: f32 = 0.79_f32,
        /// `peekLift`.
        "peekLift" => pub peek_lift: f32 = 1.36_f32,
        /// `peekScale`.
        "peekScale" => pub peek_scale: f32 = 1.88_f32,
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.tune.FocusTune`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct FocusTune {
        /// `depth`.
        "depth" => pub depth: f32 = -1.0_f32,
        /// `fNumber`.
        "fNumber" => pub f_number: f32 = 2.0_f32,
        /// `strength`.
        "strength" => pub strength: f32 = 0.0_f32,
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.tune.RoomTune`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct RoomTune {
        /// `deskDepth`.
        "deskDepth" => pub desk_depth: f32 = 0.05_f32,
        /// `deskSpan`.
        "deskSpan" => pub desk_span: f32 = 1.4_f32,
        /// `wallBack`.
        "wallBack" => pub wall_back: f32 = 2.0_f32,
        /// `lampOut`.
        "lampOut" => pub lamp_out: f32 = -3.55_f32,
        /// `lampAlong`.
        "lampAlong" => pub lamp_along: f32 = 0.12_f32,
        /// `lampScale`.
        "lampScale" => pub lamp_scale: f32 = 2.02_f32,
        /// `lampMast`.
        "lampMast" => pub lamp_mast: f32 = 2.94_f32,
        /// `windowSpan`.
        "windowSpan" => pub window_span: f32 = 6.35_f32,
        /// `windowAt`.
        "windowAt" => pub window_at: f32 = 0.21_f32,
        /// `windowSill`.
        "windowSill" => pub window_sill: f32 = 0.68_f32,
        /// `windowHead`.
        "windowHead" => pub window_head: f32 = 3.2_f32,
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.cards.BanlistDoc`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct BanlistDoc {
        /// `version`.
        "version" => pub version: i32 = 1,
        /// `region`.
        "region" => pub region: crate::model::card::Format = crate::model::card::Format::Tcg,
        /// `lists`.
        "lists" => pub lists: Vec<LimitationList> = Vec::new(),
        /// `unreadable`.
        "unreadable" => pub unreadable: Map<String, String> = Map(Vec::new()),
        /// `fetched`.
        "fetched" => pub fetched: Map<String, i64> = Map(Vec::new()),
        /// `checked`.
        "checked" => pub checked: i64 = 0,
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.cards.LimitationList`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct LimitationList {
        /// `region`.
        "region" => pub region: crate::model::card::Format,
        /// `title`.
        "title" => pub title: String,
        /// `start`.
        "start" => pub start: String,
        /// `end`.
        "end" => pub end: Option<String> = None,
        /// `statuses`.
        "statuses" => pub statuses: Map<String, crate::model::card::BanStatus> = Map(Vec::new()),
        /// `prev`.
        "prev" => pub prev: Option<String> = None,
        /// `next`.
        "next" => pub next: Option<String> = None,
        /// `inferred`.
        "inferred" => pub inferred: Set<String> = Set(Vec::new()),
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.cards.RegionDoc`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct RegionDoc {
        /// `version`.
        "version" => pub version: i32 = 1,
        /// `checked`.
        "checked" => pub checked: i64 = 0,
        /// `tcg`.
        "tcg" => pub tcg: Vec<String> = Vec::new(),
        /// `ocg`.
        "ocg" => pub ocg: Vec<String> = Vec::new(),
    }
}

kotlinx_class! {
    /// `com.kaiharimoto.mastertool.core.data.PoolRecord`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct PoolRecord {
        /// `version`.
        "version" => pub version: Option<String> = None,
        /// `bytes`.
        "bytes" => pub bytes: i64 = 0,
        /// `misc`.
        "misc" => pub misc: bool = false,
    }
}

/// A class's defaults by its Kotlin name: `minimal`, the least it decodes, read and written again with every
/// default, as the `stored-schema` lane asks. None for a name no class here has.
#[must_use]
#[rustfmt::skip]
pub fn defaults_of(serial: &str, minimal: &str) -> Option<Result<String, kotlinx::Failure>> {
    let config = kotlinx::Config { encode_defaults: true, ..kotlinx::Config::DEFAULT };
    Some(match serial {
        "com.kaiharimoto.mastertool.core.prefs.NeuePreferences" => kotlinx::decode::<NeuePreferences>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.look.material.MaterialSettings" => kotlinx::decode::<MaterialSettings>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.look.material.MaterialSettings.Reactions" => kotlinx::decode::<MaterialSettingsReactions>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.look.material.MaterialSettings.Reaction" => kotlinx::decode::<MaterialSettingsReaction>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.look.material.MaterialSettings.Ink" => kotlinx::decode::<MaterialSettingsInk>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.look.material.MaterialSettings.Band" => kotlinx::decode::<MaterialSettingsBand>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.prefs.WindowBounds" => kotlinx::decode::<WindowBounds>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.prefs.CardList" => kotlinx::decode::<CardList>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.prefs.AiPrefs" => kotlinx::decode::<AiPrefs>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.prefs.AiConnection" => kotlinx::decode::<AiConnection>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.prefs.TierCeiling" => kotlinx::decode::<TierCeiling>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.prefs.TierPrefs" => kotlinx::decode::<TierPrefs>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.ai.crew.RoutePrefs" => kotlinx::decode::<RoutePrefs>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.ai.crew.Route" => kotlinx::decode::<Route>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepProfile" => kotlinx::decode::<SleepProfile>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.ai.seminar.SeminarPrefs" => kotlinx::decode::<SeminarPrefs>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.sync.SyncPrefs" => kotlinx::decode::<SyncPrefs>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.start.StartPrefs" => kotlinx::decode::<StartPrefs>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.present.PresentPrefs" => kotlinx::decode::<PresentPrefs>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.duel.DuelPrefs" => kotlinx::decode::<DuelPrefs>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.world.WorldPrefs" => kotlinx::decode::<WorldPrefs>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.present.record.RecordPrefs" => kotlinx::decode::<RecordPrefs>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.duel.lounge.LoungePrefs" => kotlinx::decode::<LoungePrefs>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.duel.mapper.train.MapperTrainPrefs" => kotlinx::decode::<MapperTrainPrefs>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.duel.mapper.train.HardwarePlan" => kotlinx::decode::<HardwarePlan>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.duel.mapper.train.HardwareProbe" => kotlinx::decode::<HardwareProbe>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.operator.OperatorPrefs" => kotlinx::decode::<OperatorPrefs>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.ai.lab.LabPrefs" => kotlinx::decode::<LabPrefs>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.web.WebLibrary" => kotlinx::decode::<WebLibrary>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.web.DeckWeb" => kotlinx::decode::<DeckWeb>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.web.WebEntry" => kotlinx::decode::<WebEntry>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.prep.PrepDoc" => kotlinx::decode::<PrepDoc>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.prep.PrepEvent" => kotlinx::decode::<PrepEvent>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.prep.TestGame" => kotlinx::decode::<TestGame>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.prep.PrepProfile" => kotlinx::decode::<PrepProfile>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.prep.DrillStat" => kotlinx::decode::<DrillStat>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.prefs.UiPreferences" => kotlinx::decode::<UiPreferences>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.prefs.SectionPreferences" => kotlinx::decode::<SectionPreferences>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.tune.StageTuning" => kotlinx::decode::<StageTuning>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.tune.CameraTune" => kotlinx::decode::<CameraTune>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.tune.HandTune" => kotlinx::decode::<HandTune>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.tune.CardTune" => kotlinx::decode::<CardTune>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.tune.FocusTune" => kotlinx::decode::<FocusTune>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.tune.RoomTune" => kotlinx::decode::<RoomTune>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.cards.BanlistDoc" => kotlinx::decode::<BanlistDoc>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.cards.LimitationList" => kotlinx::decode::<LimitationList>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.cards.RegionDoc" => kotlinx::decode::<RegionDoc>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        "com.kaiharimoto.mastertool.core.data.PoolRecord" => kotlinx::decode::<PoolRecord>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),
        _ => return None,
    })
}
