//! The keyboard of Neue Master Tool, the desktop builder, as data: ported from `core/input/DeskShortcuts.kt`.
//!
//! One table ([`ALL`]) and one pure resolve: a chord in a context ([`DeskContext`]) is the first row of the table
//! that would fire there ([`live`]) with that chord, or nothing. The command palette and the help page both render
//! the table, so neither can describe a binding that does not exist.
//!
//! Three of Kotlin's members are left out. `macLabels`, set once on a Mac before the first frame, and the
//! one-argument `kbd` that reads it, are state about the machine: [`kbd`] is told which keyboard it writes for.
//! `KeyChord.label` is the old tablet's.
//!
//! Parity lane: `desk-shortcuts`.

use crate::input::key_chord::KeyChord;

kotlin_enum! {
    /// `DeskAction`: everything a desk key can do. Each value's words are those of the first row that binds it,
    /// since every action has a row.
    pub enum DeskAction {
        /// Command palette.
        Palette = "PALETTE",
        /// Decks.
        GoDecks = "GO_DECKS",
        /// Builder.
        GoBuilder = "GO_BUILDER",
        /// Siding.
        GoSiding = "GO_SIDING",
        /// Format: webs of decks.
        GoFormat = "GO_FORMAT",
        /// Prep: an event and its practice.
        GoPrep = "GO_PREP",
        /// Settings.
        GoSettings = "GO_SETTINGS",
        /// Keyboard shortcuts.
        Help = "HELP",
        /// Close whatever is on top.
        Dismiss = "DISMISS",
        /// Save the deck.
        Save = "SAVE",
        /// Undo.
        Undo = "UNDO",
        /// Redo.
        Redo = "REDO",
        /// New deck.
        NewDeck = "NEW_DECK",
        /// Import a .ydk or .ydkx.
        Import = "IMPORT",
        /// Export the deck.
        Export = "EXPORT",
        /// Search the pool.
        FocusSearch = "FOCUS_SEARCH",
        /// Previous result, or the card above the selected one.
        PoolPrevious = "POOL_PREVIOUS",
        /// Next result, or the card below the selected one.
        PoolNext = "POOL_NEXT",
        /// Add the result to the deck.
        PoolAdd = "POOL_ADD",
        /// Add the result to the side deck.
        PoolAddToSide = "POOL_ADD_TO_SIDE",
        /// Remove the selected card.
        RemoveSelected = "REMOVE_SELECTED",
        /// Open the selected card large.
        ViewSelected = "VIEW_SELECTED",
        /// Show or hide the inspector.
        ToggleInspector = "TOGGLE_INSPECTOR",
        /// Show or hide the pool.
        TogglePool = "TOGGLE_POOL",
        /// Filters.
        ToggleFilters = "TOGGLE_FILTERS",
        /// Show or hide the groups.
        ToggleKeys = "TOGGLE_KEYS",
        /// Groups as is, fitted or separate.
        GroupArrangement = "GROUP_ARRANGEMENT",
        /// New group from a selection.
        NewGroup = "NEW_GROUP",
        /// Open the groups.
        Groups = "GROUPS",
        /// Legality: what the deck is checked against.
        Issues = "ISSUES",
        /// Larger interface.
        ZoomIn = "ZOOM_IN",
        /// Smaller interface.
        ZoomOut = "ZOOM_OUT",
        /// Interface at 100%.
        ZoomReset = "ZOOM_RESET",
        /// Switch paper and ink.
        ToggleTheme = "TOGGLE_THEME",
        /// Zen, now.
        Zen = "ZEN",
        /// Select the card to the left.
        SelectLeft = "SELECT_LEFT",
        /// Select the card to the right.
        SelectRight = "SELECT_RIGHT",
        /// Advanced search.
        AdvancedSearch = "ADVANCED_SEARCH",
        /// Put the card on the list, or take it off.
        ListCard = "LIST_CARD",
        /// Show the list in the pool, or every card.
        ShowList = "SHOW_LIST",
        /// Next artwork of the card being read.
        NextArt = "NEXT_ART",
        /// Previous artwork.
        PreviousArt = "PREVIOUS_ART",
        /// Immersive mode.
        Immersive = "IMMERSIVE",
        /// Screenshot of the deck.
        Screenshot = "SCREENSHOT",
        /// Previous deck in the web.
        WebPrevious = "WEB_PREVIOUS",
        /// Next deck in the web.
        WebNext = "WEB_NEXT",
        /// Open or close the assistant.
        AiPanel = "AI_PANEL",
        /// Speak to the assistant.
        AiVoice = "AI_VOICE",
        /// Talk mode: a conversation out loud.
        AiTalk = "AI_TALK",
        /// Record a seminar, or stop and keep it.
        SeminarRecord = "SEMINAR_RECORD",
        /// Mark this moment in the seminar.
        SeminarMark = "SEMINAR_MARK",
        /// Present: deck profiles as slides.
        GoPresent = "GO_PRESENT",
        /// Present from the first slide.
        PresentStart = "PRESENT_START",
        /// Present from this slide.
        PresentFromHere = "PRESENT_FROM_HERE",
        /// New slide.
        SlideNew = "SLIDE_NEW",
        /// Duplicate the selection or the slide.
        PresentDuplicate = "PRESENT_DUPLICATE",
        /// Copy.
        PresentCopy = "PRESENT_COPY",
        /// Cut.
        PresentCut = "PRESENT_CUT",
        /// Paste elements, slides or a picture.
        PresentPaste = "PRESENT_PASTE",
        /// Select everything on the slide.
        PresentSelectAll = "PRESENT_SELECT_ALL",
        /// Group the selection.
        PresentGroup = "PRESENT_GROUP",
        /// Ungroup.
        PresentUngroup = "PRESENT_UNGROUP",
        /// Bring forward.
        BringForward = "BRING_FORWARD",
        /// Send backward.
        SendBackward = "SEND_BACKWARD",
        /// Bring to front.
        BringToFront = "BRING_TO_FRONT",
        /// Send to back.
        SendToBack = "SEND_TO_BACK",
        /// Nudge left, or the slide before.
        NudgeLeft = "NUDGE_LEFT",
        /// Nudge right, or the slide after.
        NudgeRight = "NUDGE_RIGHT",
        /// Nudge up, or the slide before.
        NudgeUp = "NUDGE_UP",
        /// Nudge down, or the slide after.
        NudgeDown = "NUDGE_DOWN",
        /// Nudge ten left.
        NudgeLeftFar = "NUDGE_LEFT_FAR",
        /// Nudge ten right.
        NudgeRightFar = "NUDGE_RIGHT_FAR",
        /// Nudge ten up.
        NudgeUpFar = "NUDGE_UP_FAR",
        /// Nudge ten down.
        NudgeDownFar = "NUDGE_DOWN_FAR",
        /// Bold.
        TextBold = "TEXT_BOLD",
        /// Italic.
        TextItalic = "TEXT_ITALIC",
        /// Underline.
        TextUnderline = "TEXT_UNDERLINE",
        /// Zoom into the slide.
        PresentZoomIn = "PRESENT_ZOOM_IN",
        /// Zoom out of the slide.
        PresentZoomOut = "PRESENT_ZOOM_OUT",
        /// The whole slide in the window.
        PresentZoomFit = "PRESENT_ZOOM_FIT",
        /// Next.
        PresentNext = "PRESENT_NEXT",
        /// Back.
        PresentPrevious = "PRESENT_PREVIOUS",
        /// First slide.
        PresentFirst = "PRESENT_FIRST",
        /// Last slide.
        PresentLast = "PRESENT_LAST",
        /// The whole deck, or back to the slide.
        PresentDeck = "PRESENT_DECK",
        /// Black screen.
        PresentBlack = "PRESENT_BLACK",
        /// White screen.
        PresentWhite = "PRESENT_WHITE",
        /// Laser pointer.
        PresentLaser = "PRESENT_LASER",
        /// Draw on the slide.
        PresentPen = "PRESENT_PEN",
        /// Clear the drawing.
        PresentClearInk = "PRESENT_CLEAR_INK",
        /// Speaker notes.
        PresentNotes = "PRESENT_NOTES",
        /// Record a take; again pauses, again carries on.
        PresentRecord = "PRESENT_RECORD",
        /// Stop recording and keep the take.
        PresentRecordStop = "PRESENT_RECORD_STOP",
        /// Mark a chapter here while recording.
        PresentMark = "PRESENT_MARK",
        /// The takes recorded: render, play, chapters.
        PresentTakes = "PRESENT_TAKES",
        /// Suggest on the player's guide (Editor Suggestions).
        GuideEditor = "GUIDE_EDITOR",
        /// Duel: the duel simulator.
        GoDuel = "GO_DUEL",
        /// New duel.
        DuelNew = "DUEL_NEW",
        /// Draw a card.
        DuelDraw = "DUEL_DRAW",
        /// Shuffle the deck.
        DuelShuffle = "DUEL_SHUFFLE",
        /// Next phase.
        DuelNextPhase = "DUEL_NEXT_PHASE",
        /// End the turn.
        DuelEndTurn = "DUEL_END_TURN",
        /// Change life points.
        DuelLp = "DUEL_LP",
        /// I'm thinking, or ready again.
        DuelThink = "DUEL_THINK",
        /// Command mode: type a move, or ask (any letter that is no key opens it too).
        DuelCommand = "DUEL_COMMAND",
        /// Chat (Enter too, when nothing is focused).
        DuelChat = "DUEL_CHAT",
        /// Answer the assistant: No response, Over to you, Done, Don't wait or Your move.
        DuelAiAnswer = "DUEL_AI_ANSWER",
        /// The assistant catches up: reads what you did, moves nothing.
        DuelAiCatchUp = "DUEL_AI_CATCH_UP",
        /// One player's table or two.
        DuelSides = "DUEL_SIDES",
        /// Sit at the other seat.
        DuelSwap = "DUEL_SWAP",
        /// Their cards face them, or face you.
        DuelFacing = "DUEL_FACING",
        /// Resolve the newest chain link.
        DuelResolve = "DUEL_RESOLVE",
        /// Resolve the whole chain, newest link first.
        DuelResolveAll = "DUEL_RESOLVE_ALL",
        /// No response: pass while a chain stands.
        DuelPass = "DUEL_PASS",
        /// Select the focused card too, or let it go: then one verb moves them all.
        DuelSelect = "DUEL_SELECT",
        /// Ordering cards onto the Deck: the chosen card one place nearer the top.
        DuelOrderEarlier = "DUEL_ORDER_EARLIER",
        /// Ordering cards onto the Deck: the chosen card one place further down.
        DuelOrderLater = "DUEL_ORDER_LATER",
        /// The default action for the card under the pointer.
        DuelDefault = "DUEL_DEFAULT",
        /// Activate it.
        DuelActivate = "DUEL_ACTIVATE",
        /// Summon it, or Flip Summon it.
        DuelSummon = "DUEL_SUMMON",
        /// Special Summon it.
        DuelSpecial = "DUEL_SPECIAL",
        /// Set it.
        DuelSet = "DUEL_SET",
        /// Attack or Defense Position.
        DuelPosition = "DUEL_POSITION",
        /// Turn it face-up or face-down.
        DuelFlip = "DUEL_FLIP",
        /// Send it to the GY.
        DuelGrave = "DUEL_GRAVE",
        /// Banish it.
        DuelBanish = "DUEL_BANISH",
        /// Banish it face-down.
        DuelBanishDown = "DUEL_BANISH_DOWN",
        /// Return it to the hand.
        DuelHand = "DUEL_HAND",
        /// Put it on top of the deck.
        DuelDeckTop = "DUEL_DECK_TOP",
        /// Put it on the bottom of the deck.
        DuelDeckBottom = "DUEL_DECK_BOTTOM",
        /// Shuffle it into the deck.
        DuelDeckShuffle = "DUEL_DECK_SHUFFLE",
        /// Return it to the Extra Deck.
        DuelExtra = "DUEL_EXTRA",
        /// Attach it as material: then click the card it goes under.
        DuelAttach = "DUEL_ATTACH",
        /// Reveal it.
        DuelReveal = "DUEL_REVEAL",
        /// Put a counter on it.
        DuelCounterUp = "DUEL_COUNTER_UP",
        /// Take a counter off it.
        DuelCounterDown = "DUEL_COUNTER_DOWN",
        /// Target it, or take the arrow back.
        DuelTarget = "DUEL_TARGET",
        /// Attack with it: then click their monster, or their life points for a direct attack.
        DuelAttack = "DUEL_ATTACK",
        /// Shortcut: its written effect does the moves, asking you each choice.
        DuelShortcut = "DUEL_SHORTCUT",
        /// Confirm: the cards picked, the zone focused, the row chosen, or Yes.
        ShortcutConfirm = "SHORTCUT_CONFIRM",
        /// Pick the focused card or let it go; turn the position; Use or Skip a trigger.
        ShortcutToggle = "SHORTCUT_TOGGLE",
        /// The card or zone before, among the lit ones.
        ShortcutLeft = "SHORTCUT_LEFT",
        /// The card or zone after, among the lit ones.
        ShortcutRight = "SHORTCUT_RIGHT",
        /// The row above.
        ShortcutUp = "SHORTCUT_UP",
        /// The row below.
        ShortcutDown = "SHORTCUT_DOWN",
        /// The next place in the picking strip.
        ShortcutNextPlace = "SHORTCUT_NEXT_PLACE",
        /// Move the chosen trigger earlier on the chain.
        ShortcutEarlier = "SHORTCUT_EARLIER",
        /// Move the chosen trigger later on the chain.
        ShortcutLater = "SHORTCUT_LATER",
        /// The first card or row, or Monster Zone 1.
        Shortcut1 = "SHORTCUT_1",
        /// The second, or Monster Zone 2.
        Shortcut2 = "SHORTCUT_2",
        /// The third, or Monster Zone 3.
        Shortcut3 = "SHORTCUT_3",
        /// The fourth, or Monster Zone 4.
        Shortcut4 = "SHORTCUT_4",
        /// The fifth, or Monster Zone 5.
        Shortcut5 = "SHORTCUT_5",
        /// The sixth, or the left Extra Monster Zone.
        Shortcut6 = "SHORTCUT_6",
        /// The seventh, or the right Extra Monster Zone.
        Shortcut7 = "SHORTCUT_7",
        /// The eighth card or row.
        Shortcut8 = "SHORTCUT_8",
        /// The ninth card or row.
        Shortcut9 = "SHORTCUT_9",
        /// The Field Zone, or Level 10.
        Shortcut0 = "SHORTCUT_0",
        /// Spell & Trap Zone 1.
        ShortcutS1 = "SHORTCUT_S1",
        /// Spell & Trap Zone 2.
        ShortcutS2 = "SHORTCUT_S2",
        /// Spell & Trap Zone 3.
        ShortcutS3 = "SHORTCUT_S3",
        /// Spell & Trap Zone 4.
        ShortcutS4 = "SHORTCUT_S4",
        /// Spell & Trap Zone 5.
        ShortcutS5 = "SHORTCUT_S5",
        /// Attack Position; while picking, types an a.
        ShortcutAttack = "SHORTCUT_ATTACK",
        /// Defense Position; while picking, types a d.
        ShortcutDefense = "SHORTCUT_DEFENSE",
        /// Set, face-down; while picking, types an e.
        ShortcutSet = "SHORTCUT_SET",
        /// Yes, or Use.
        ShortcutYes = "SHORTCUT_YES",
        /// No, or Skip.
        ShortcutNo = "SHORTCUT_NO",
        /// Type the answer: a coordinate, a label or a name (any other letter types too).
        ShortcutType = "SHORTCUT_TYPE",
        /// Hold to speak a command; let go to send.
        DuelVoice = "DUEL_VOICE",
        /// The card just placed to Monster Zone 1, or Spell & Trap Zone 1.
        DuelZone1 = "DUEL_ZONE_1",
        /// To zone 2.
        DuelZone2 = "DUEL_ZONE_2",
        /// To zone 3.
        DuelZone3 = "DUEL_ZONE_3",
        /// To zone 4.
        DuelZone4 = "DUEL_ZONE_4",
        /// To zone 5.
        DuelZone5 = "DUEL_ZONE_5",
        /// To Spell & Trap Zone 1.
        DuelZoneS1 = "DUEL_ZONE_S1",
        /// To Spell & Trap Zone 2.
        DuelZoneS2 = "DUEL_ZONE_S2",
        /// To Spell & Trap Zone 3.
        DuelZoneS3 = "DUEL_ZONE_S3",
        /// To Spell & Trap Zone 4.
        DuelZoneS4 = "DUEL_ZONE_S4",
        /// To Spell & Trap Zone 5.
        DuelZoneS5 = "DUEL_ZONE_S5",
        /// To the left Extra Monster Zone.
        DuelZoneEmzLeft = "DUEL_ZONE_EMZ_LEFT",
        /// To the right Extra Monster Zone.
        DuelZoneEmzRight = "DUEL_ZONE_EMZ_RIGHT",
        /// To the Field Zone.
        DuelZoneField = "DUEL_ZONE_FIELD",
        /// Walk the table: the place above, or the verb above in the menu.
        DuelFocusUp = "DUEL_FOCUS_UP",
        /// Walk the table: the place below, or the verb below in the menu.
        DuelFocusDown = "DUEL_FOCUS_DOWN",
        /// Walk the table: the place to the left.
        DuelFocusLeft = "DUEL_FOCUS_LEFT",
        /// Walk the table: the place to the right.
        DuelFocusRight = "DUEL_FOCUS_RIGHT",
        /// The row's first place.
        DuelFocusRowStart = "DUEL_FOCUS_ROW_START",
        /// The row's last place.
        DuelFocusRowEnd = "DUEL_FOCUS_ROW_END",
        /// Act on the focus: the card's verbs, the pile opened, the picked card put down; with nothing focused, chat.
        DuelFocusAct = "DUEL_FOCUS_ACT",
        /// Pick up the focused card: then Enter where it goes.
        DuelPick = "DUEL_PICK",
        /// Coordinates on every place, or none.
        DuelCoordinates = "DUEL_COORDINATES",
        /// Before turn 1: throw your dice for who goes first.
        DuelRoll = "DUEL_ROLL",
        /// Put your die and coin back beside your Extra Deck.
        DuelStow = "DUEL_STOW",
        /// Solve this turn: the best line the written effects allow, as the turn player sees the table.
        DuelSolve = "DUEL_SOLVE",
        /// A step back.
        ReplayBack = "REPLAY_BACK",
        /// A step on.
        ReplayForward = "REPLAY_FORWARD",
        /// A phase back.
        ReplayBackPhase = "REPLAY_BACK_PHASE",
        /// A phase on.
        ReplayForwardPhase = "REPLAY_FORWARD_PHASE",
        /// A turn back.
        ReplayBackTurn = "REPLAY_BACK_TURN",
        /// A turn on.
        ReplayForwardTurn = "REPLAY_FORWARD_TURN",
        /// The start.
        ReplayStart = "REPLAY_START",
        /// The end.
        ReplayEnd = "REPLAY_END",
        /// Play or pause.
        ReplayPlay = "REPLAY_PLAY",
        /// Take out the step just played.
        ReplayDelete = "REPLAY_DELETE",
        /// What if: play on from here.
        ReplayBranch = "REPLAY_BRANCH",
        /// Ai World: Ai's own computer, watched.
        GoWorld = "GO_WORLD",
        /// Run the file in the editor.
        WorldRun = "WORLD_RUN",
        /// Stop the run.
        WorldStop = "WORLD_STOP",
        /// Follow Ai to the window it works in, or stay put.
        WorldFollow = "WORLD_FOLLOW",
        /// A new world.
        WorldNew = "WORLD_NEW",
        /// Files: open, bring forward, or minimise.
        WorldAppFiles = "WORLD_APP_FILES",
        /// Editor.
        WorldAppEditor = "WORLD_APP_EDITOR",
        /// Terminal.
        WorldAppTerminal = "WORLD_APP_TERMINAL",
        /// Browser.
        WorldAppBrowser = "WORLD_APP_BROWSER",
        /// Thoughts.
        WorldAppThoughts = "WORLD_APP_THOUGHTS",
        /// Instruments.
        WorldAppInstruments = "WORLD_APP_INSTRUMENTS",
        /// Library: everything Ai knows.
        WorldAppLibrary = "WORLD_APP_LIBRARY",
        /// Effects: the written effects, and asking for more.
        WorldAppEffects = "WORLD_APP_EFFECTS",
        /// The launcher: apps and worlds.
        WorldLauncher = "WORLD_LAUNCHER",
        /// The next window; held, every open window.
        WorldNextWindow = "WORLD_NEXT_WINDOW",
        /// The previous window.
        WorldPreviousWindow = "WORLD_PREVIOUS_WINDOW",
        /// Close the tab in the Browser, else the window.
        WorldClose = "WORLD_CLOSE",
        /// Minimise the window.
        WorldMinimise = "WORLD_MINIMISE",
        /// Maximise the window, or restore it.
        WorldSnapUp = "WORLD_SNAP_UP",
        /// Snap the window to the left half.
        WorldSnapLeft = "WORLD_SNAP_LEFT",
        /// Snap the window to the right half.
        WorldSnapRight = "WORLD_SNAP_RIGHT",
        /// Restore the window, then minimise it.
        WorldSnapDown = "WORLD_SNAP_DOWN",
        /// A new tab in the Browser.
        WorldTabNew = "WORLD_TAB_NEW",
        /// The Browser's address.
        WorldTabAddress = "WORLD_TAB_ADDRESS",
        /// The next tab.
        WorldTabNext = "WORLD_TAB_NEXT",
        /// The previous tab.
        WorldTabPrevious = "WORLD_TAB_PREVIOUS",
        /// Back, in the Browser.
        WorldTabBack = "WORLD_TAB_BACK",
        /// Forward, in the Browser.
        WorldTabForward = "WORLD_TAB_FORWARD",
        /// The Browser's first tab.
        WorldTab1 = "WORLD_TAB_1",
        /// Its second tab.
        WorldTab2 = "WORLD_TAB_2",
        /// Its third tab.
        WorldTab3 = "WORLD_TAB_3",
        /// Its fourth tab.
        WorldTab4 = "WORLD_TAB_4",
        /// Its fifth tab.
        WorldTab5 = "WORLD_TAB_5",
        /// Its sixth tab.
        WorldTab6 = "WORLD_TAB_6",
        /// Its seventh tab.
        WorldTab7 = "WORLD_TAB_7",
        /// Its eighth tab.
        WorldTab8 = "WORLD_TAB_8",
        /// Its last tab.
        WorldTab9 = "WORLD_TAB_9",
        /// Skip ahead: Ai's typing and travel finish at once.
        WorldSkip = "WORLD_SKIP",
        /// Shootout: hands judged, cards rated.
        GoShootout = "GO_SHOOTOUT",
        /// Clear win, or the hand plays through.
        ShootoutAnswer1 = "SHOOTOUT_ANSWER_1",
        /// Lean win.
        ShootoutAnswer2 = "SHOOTOUT_ANSWER_2",
        /// Coin flip.
        ShootoutAnswer3 = "SHOOTOUT_ANSWER_3",
        /// Lean loss.
        ShootoutAnswer4 = "SHOOTOUT_ANSWER_4",
        /// Clear loss, or the hand bricks.
        ShootoutAnswer5 = "SHOOTOUT_ANSWER_5",
        /// The hand on the left.
        ShootoutLeft = "SHOOTOUT_LEFT",
        /// The hand on the right.
        ShootoutRight = "SHOOTOUT_RIGHT",
        /// Begin a session, or carry on.
        ShootoutStart = "SHOOTOUT_START",
        /// Stop the session, every answer kept.
        ShootoutStop = "SHOOTOUT_STOP",
        /// The results, or back to the trials.
        ShootoutResults = "SHOOTOUT_RESULTS",
        /// Supervised: take Ai's answer as yours.
        ShootoutAccept = "SHOOTOUT_ACCEPT",
        /// How far Ai is trusted on this matchup.
        ShootoutTrust = "SHOOTOUT_TRUST",
        /// Draw a card off your deck, for an effect that draws.
        ShootoutDrawMine = "SHOOTOUT_DRAW_MINE",
        /// Draw a card off their deck.
        ShootoutDrawTheirs = "SHOOTOUT_DRAW_THEIRS",
        /// Why: your hand bricked.
        ShootoutTagBricked = "SHOOTOUT_TAG_BRICKED",
        /// Why: you were interrupted.
        ShootoutTagInterrupted = "SHOOTOUT_TAG_INTERRUPTED",
        /// Why: you were out-resourced.
        ShootoutTagOutResourced = "SHOOTOUT_TAG_OUT_RESOURCED",
        /// Why: they bricked.
        ShootoutTagTheyBricked = "SHOOTOUT_TAG_THEY_BRICKED",
        /// The card that decided it: the next one of your hand.
        ShootoutDeciding = "SHOOTOUT_DECIDING",
        /// Gameplay Mapper: the end boards a deck can make.
        GoMapper = "GO_MAPPER",
        /// The library of end boards.
        MapperLibrary = "MAPPER_LIBRARY",
        /// The starter table.
        MapperStarters = "MAPPER_STARTERS",
        /// Going first, or going second.
        MapperSide = "MAPPER_SIDE",
        /// The board above.
        MapperPrev = "MAPPER_PREV",
        /// The board below.
        MapperNext = "MAPPER_NEXT",
        /// Play the board's cheapest line on the Duel page.
        MapperReplay = "MAPPER_REPLAY",
        /// Deal hands and map them.
        MapperRun = "MAPPER_RUN",
        /// Map the starter table.
        MapperRunStarters = "MAPPER_RUN_STARTERS",
        /// Stop the run, what it mapped kept.
        MapperStop = "MAPPER_STOP",
        /// More boards to a screen: cards, rows, the overview.
        MapperDenser = "MAPPER_DENSER",
        /// Fewer boards, each drawn larger.
        MapperLooser = "MAPPER_LOOSER",
        /// Order the boards: what you asked, most often, shortest line.
        MapperOrder = "MAPPER_ORDER",
        /// The weights and filters, shown or folded away.
        MapperTune = "MAPPER_TUNE",
        /// Compare with a change or another deck, on the same hands.
        MapperCompare = "MAPPER_COMPARE",
        /// Stress tests: what the boards keep through interruptions.
        MapperStress = "MAPPER_STRESS",
        /// Puzzles: positions saved with a goal, solved by search.
        MapperPuzzles = "MAPPER_PUZZLES",
        /// Training: the network that orders the search, on this computer.
        MapperTraining = "MAPPER_TRAINING",
        /// The microphone off while a take goes on, and on again.
        PresentMute = "PRESENT_MUTE",
    }
}

impl DeskAction {
    /// `AI`: the assistant's own actions, live only while it is on, and never run by it (`run_action`).
    pub const AI: &'static [Self] =
        &[Self::AiPanel, Self::AiVoice, Self::AiTalk, Self::DuelAiAnswer, Self::DuelAiCatchUp];

    /// `HELD`: actions that are held, not pressed. A press starts them and letting go ends them, so Ai never runs
    /// them: a press with no hand to let go would leave the microphone open. Unlike [`DeskAction::AI`], they live
    /// whether Ai is on or off.
    pub const HELD: &'static [Self] = &[Self::DuelVoice];

    /// `WITHOUT_AI`: actions live only while Ai is off. Each shares a chord with an [`DeskAction::AI`] action, which
    /// wins while it lives.
    pub const WITHOUT_AI: &'static [Self] = &[Self::DuelPass];

    /// The actions `PERSON_ONLY` names one by one. The Shortcut window's keys join them by their names' prefix.
    const PERSON_ONLY_LISTED: &'static [Self] = &[
        Self::ShootoutStart,
        Self::ShootoutAnswer1,
        Self::ShootoutAnswer2,
        Self::ShootoutAnswer3,
        Self::ShootoutAnswer4,
        Self::ShootoutAnswer5,
        Self::ShootoutLeft,
        Self::ShootoutRight,
        Self::ShootoutAccept,
        Self::ShootoutDrawMine,
        Self::ShootoutDrawTheirs,
        Self::ShootoutTagBricked,
        Self::ShootoutTagInterrupted,
        Self::ShootoutTagOutResourced,
        Self::ShootoutTagTheyBricked,
        Self::ShootoutDeciding,
        Self::DuelDraw,
        Self::DuelShuffle,
        Self::DuelNextPhase,
        Self::DuelEndTurn,
        Self::DuelThink,
        Self::DuelChat,
        Self::DuelResolve,
        Self::DuelResolveAll,
        Self::DuelPass,
        Self::DuelOrderEarlier,
        Self::DuelOrderLater,
        Self::SeminarRecord,
        Self::SeminarMark,
        Self::PresentRecord,
        Self::PresentMute,
        Self::DuelDefault,
        Self::DuelActivate,
        Self::DuelSummon,
        Self::DuelSpecial,
        Self::DuelSet,
        Self::DuelPosition,
        Self::DuelFlip,
        Self::DuelGrave,
        Self::DuelBanish,
        Self::DuelBanishDown,
        Self::DuelHand,
        Self::DuelDeckTop,
        Self::DuelDeckBottom,
        Self::DuelDeckShuffle,
        Self::DuelExtra,
        Self::DuelAttach,
        Self::DuelReveal,
        Self::DuelCounterUp,
        Self::DuelCounterDown,
        Self::DuelTarget,
        Self::DuelAttack,
        Self::DuelShortcut,
        Self::DuelZone1,
        Self::DuelZone2,
        Self::DuelZone3,
        Self::DuelZone4,
        Self::DuelZone5,
        Self::DuelZoneS1,
        Self::DuelZoneS2,
        Self::DuelZoneS3,
        Self::DuelZoneS4,
        Self::DuelZoneS5,
        Self::DuelZoneEmzLeft,
        Self::DuelZoneEmzRight,
        Self::DuelZoneField,
        Self::DuelFocusAct,
        Self::DuelPick,
        Self::DuelRoll,
        Self::DuelStow,
        Self::WorldRun,
    ];

    /// `PERSON_ONLY`: actions that act as the person, so Ai never runs them. A Shootout hand answered, marked or
    /// drawn on, the duel table's moves for the person's seat, the World editor's run, a seminar recorded, and every
    /// key of the Shortcut window, which answers the person's choices.
    ///
    /// Kotlin's set in its order: the actions named, then every `SHORTCUT_` action in declared order.
    #[must_use]
    pub fn person_only() -> Vec<Self> {
        let mut set = Vec::new();
        for action in Self::PERSON_ONLY_LISTED.iter().chain(Self::ENTRIES.iter().filter(|a| a.is_shortcut_key())) {
            if !set.contains(action) {
                set.push(*action);
            }
        }
        set
    }

    /// Whether this is one of the Shortcut window's keys, which `PERSON_ONLY` takes by the prefix of their names.
    fn is_shortcut_key(self) -> bool {
        self.name().starts_with("SHORTCUT_")
    }

    /// `action in PERSON_ONLY`, without making the set.
    fn is_person_only(self) -> bool {
        Self::PERSON_ONLY_LISTED.contains(&self) || self.is_shortcut_key()
    }

    /// `aiMayRun`: whether Ai may run this action (`run_action`). Never its own ([`DeskAction::AI`]), a held one
    /// ([`DeskAction::HELD`]) or the person's ([`DeskAction::person_only`]).
    #[must_use]
    pub fn ai_may_run(self) -> bool {
        !Self::AI.contains(&self) && !Self::HELD.contains(&self) && !self.is_person_only()
    }
}

kotlin_enum! {
    /// `DeskScope`: where a desk shortcut applies. Declaration order is the help page's order.
    pub enum DeskScope {
        /// Always, over a drawer, a dialog or the palette too.
        Anywhere = "ANYWHERE",
        /// Whenever nothing covers the window and nothing is being presented.
        App = "APP",
        /// On the builder page, with nothing covering it.
        Builder = "BUILDER",
        /// The pool's own keys, live while typing in the search field and nowhere else typed into: type a name, press
        /// down twice, press Enter.
        Pool = "POOL",
        /// On Present, making slides, with nothing covering it and nothing being presented.
        PresentEdit = "PRESENT_EDIT",
        /// While a presentation is playing.
        Presenting = "PRESENTING",
        /// On Duel, with nothing covering it. Verbs act on the card under the pointer.
        Duel = "DUEL",
        /// A replay open on the Duel page.
        Replay = "REPLAY",
        /// The Shortcut window open on the Duel page: its keys stand in for the duel's while a Shortcut asks.
        ShortcutWindow = "SHORTCUT_WINDOW",
        /// On Ai World, with nothing covering it.
        World = "WORLD",
        /// On Ai World with its Browser in front: the tabs by number.
        WorldBrowser = "WORLD_BROWSER",
        /// On Shootout, with nothing covering it.
        Shootout = "SHOOTOUT",
        /// On Gameplay Mapper, with nothing covering it.
        Mapper = "MAPPER",
    }
}

impl DeskScope {
    /// `heading`: what the help page lists the scope's rows under.
    #[must_use]
    pub fn heading(self) -> &'static str {
        match self {
            Self::Anywhere => "Anywhere",
            Self::App => "Pages and files",
            Self::Builder => "Building a deck",
            Self::Pool => "The card pool",
            Self::PresentEdit => "Making slides",
            Self::Presenting => "Presenting",
            Self::Duel => "Duelling",
            Self::Replay => "Watching a replay",
            Self::ShortcutWindow => "Choosing for a Shortcut",
            Self::World => "In Ai World",
            Self::WorldBrowser => "In Ai World's Browser",
            Self::Shootout => "In a Shootout",
            Self::Mapper => "In Gameplay Mapper",
        }
    }
}

/// `DeskContext`: what is on screen, which decides which desk shortcuts are live.
///
/// Its default is Kotlin's: the builder on screen and Ai on, everything else off.
#[allow(clippy::struct_excessive_bools)] // Kotlin's data class: fourteen facts about the window, each read alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeskContext {
    /// Any text field has focus.
    pub text_input_focused: bool,
    /// The focused text field is the pool's search field.
    pub search_focused: bool,
    /// A drawer, dialog, menu or the palette is covering the window.
    pub overlay_open: bool,
    /// The builder is the page on screen.
    pub on_builder: bool,
    /// Ai is on. Off, every trace of it is gone, its keys included.
    pub ai: bool,
    /// Present is the page on screen.
    pub on_present: bool,
    /// A presentation is playing: the page's keys give way to the presenter's.
    pub presenting: bool,
    /// Duel is the page on screen.
    pub on_duel: bool,
    /// A replay is open on it: its keys stand in for the duel's.
    pub replaying: bool,
    /// The Shortcut window is open on it: its keys stand in for the duel's.
    pub choosing: bool,
    /// Ai World is the page on screen.
    pub on_world: bool,
    /// Shootout is the page on screen.
    pub on_shootout: bool,
    /// Gameplay Mapper is the page on screen.
    pub on_mapper: bool,
    /// On Ai World, the Browser is the window in front: `Ctrl 1` to `Ctrl 9` are its tabs, and the pages' own give
    /// way ([`DeskShortcut::yields_to_tabs`]).
    pub browser_in_front: bool,
}

impl Default for DeskContext {
    fn default() -> Self {
        Self {
            text_input_focused: false,
            search_focused: false,
            overlay_open: false,
            on_builder: true,
            ai: true,
            on_present: false,
            presenting: false,
            on_duel: false,
            replaying: false,
            choosing: false,
            on_world: false,
            on_shootout: false,
            on_mapper: false,
            browser_in_front: false,
        }
    }
}

/// `DeskShortcut`: one row of the table, a chord bound to an action in a scope.
#[allow(clippy::struct_excessive_bools)] // Kotlin's data class: four flags of a row, each read alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeskShortcut {
    /// The chord.
    pub chord: KeyChord<'static>,
    /// What it does.
    pub action: DeskAction,
    /// Where it is live.
    pub scope: DeskScope,
    /// What the help page and the palette say it does.
    pub description: &'static str,
    /// `allowedInTextInput`: live while a text field has focus. Unmodified keys stay dead while typing, or "side" in
    /// the deck name would open things on the way past.
    pub allowed_in_text_input: bool,
    /// Holding the key keeps firing: stepping actions only, never anything that opens or closes.
    pub repeatable: bool,
    /// Held, not pressed: the key going down starts the action and the same key coming up ends it. Only
    /// [`DeskAction::HELD`] actions, never [`DeskShortcut::repeatable`].
    pub hold: bool,
    /// `yieldsToTabs`: a page's `Ctrl` digit, dead while Ai World's Browser is in front, whose tabs the same keys
    /// number.
    pub yields_to_tabs: bool,
}

impl DeskShortcut {
    /// [`DeskShortcut::allowed_in_text_input`] set.
    const fn typing(mut self) -> Self {
        self.allowed_in_text_input = true;
        self
    }

    /// [`DeskShortcut::repeatable`] set.
    const fn repeats(mut self) -> Self {
        self.repeatable = true;
        self
    }

    /// [`DeskShortcut::hold`] set.
    const fn held(mut self) -> Self {
        self.hold = true;
        self
    }

    /// [`DeskShortcut::yields_to_tabs`] set.
    const fn yields(mut self) -> Self {
        self.yields_to_tabs = true;
        self
    }
}

/// A row with every flag off, as Kotlin's defaults leave them.
const fn row(
    chord: KeyChord<'static>,
    action: DeskAction,
    scope: DeskScope,
    description: &'static str,
) -> DeskShortcut {
    DeskShortcut {
        chord,
        action,
        scope,
        description,
        allowed_in_text_input: false,
        repeatable: false,
        hold: false,
        yields_to_tabs: false,
    }
}

/// `KeyChord(key)`: the key alone.
const fn key(key: &'static str) -> KeyChord<'static> {
    KeyChord { key, ctrl: false, shift: false, alt: false }
}

/// `ctrl(key)`: the key with Ctrl.
const fn ctrl(key: &'static str) -> KeyChord<'static> {
    KeyChord { key, ctrl: true, shift: false, alt: false }
}

/// `ctrl(key, shift = true)`.
const fn ctrl_shift(key: &'static str) -> KeyChord<'static> {
    KeyChord { key, ctrl: true, shift: true, alt: false }
}

/// `KeyChord(key, shift = true)`.
const fn shift(key: &'static str) -> KeyChord<'static> {
    KeyChord { key, ctrl: false, shift: true, alt: false }
}

/// `KeyChord(key, alt = true)`.
const fn alt(key: &'static str) -> KeyChord<'static> {
    KeyChord { key, ctrl: false, shift: false, alt: true }
}

/// `KeyChord(key, ctrl = true, alt = true)`.
const fn ctrl_alt(key: &'static str) -> KeyChord<'static> {
    KeyChord { key, ctrl: true, shift: false, alt: true }
}

/// `KeyChord(key, alt = true, shift = true)`.
const fn alt_shift(key: &'static str) -> KeyChord<'static> {
    KeyChord { key, ctrl: false, shift: true, alt: true }
}

/// `DeskShortcuts.all`: the table, row for row in Kotlin's order, which is the order a chord is resolved in.
pub static ALL: &[DeskShortcut] = &[
    row(key("escape"), DeskAction::Dismiss, DeskScope::Anywhere, "Close whatever is on top").typing(),
    row(ctrl("k"), DeskAction::Palette, DeskScope::Anywhere, "Command palette").typing(),
    // The reader is over the window (a top layer), so its one key is live anywhere; it does nothing with no guide open.
    row(
        ctrl_shift("e"),
        DeskAction::GuideEditor,
        DeskScope::Anywhere,
        "Suggest on the player's guide (Editor Suggestions)",
    ),
    row(ctrl("1"), DeskAction::GoBuilder, DeskScope::App, "Builder").typing().yields(),
    row(ctrl("2"), DeskAction::GoDecks, DeskScope::App, "Decks").typing().yields(),
    row(ctrl("3"), DeskAction::GoSiding, DeskScope::App, "Siding").typing().yields(),
    row(ctrl("4"), DeskAction::GoFormat, DeskScope::App, "Format: webs of decks").typing().yields(),
    row(ctrl("5"), DeskAction::GoPrep, DeskScope::App, "Prep: an event and its practice").typing().yields(),
    row(ctrl("6"), DeskAction::GoPresent, DeskScope::App, "Present: deck profiles as slides").typing().yields(),
    row(ctrl("7"), DeskAction::GoDuel, DeskScope::App, "Duel: the duel simulator").typing().yields(),
    row(ctrl("8"), DeskAction::GoWorld, DeskScope::App, "Ai World: Ai's own computer, watched").typing().yields(),
    row(ctrl("9"), DeskAction::GoShootout, DeskScope::App, "Shootout: hands judged, cards rated").typing().yields(),
    row(ctrl_shift("m"), DeskAction::GoMapper, DeskScope::App, "Gameplay Mapper: the end boards a deck can make")
        .typing(),
    row(ctrl("comma"), DeskAction::GoSettings, DeskScope::App, "Settings").typing(),
    row(key("f1"), DeskAction::Help, DeskScope::App, "Keyboard shortcuts").typing(),
    row(ctrl("s"), DeskAction::Save, DeskScope::App, "Save the deck").typing(),
    row(ctrl("n"), DeskAction::NewDeck, DeskScope::App, "New deck").typing(),
    row(ctrl("o"), DeskAction::Import, DeskScope::App, "Import a .ydk or .ydkx").typing(),
    row(ctrl("e"), DeskAction::Export, DeskScope::App, "Export the deck").typing(),
    row(ctrl("equals"), DeskAction::ZoomIn, DeskScope::App, "Larger interface").typing(),
    row(ctrl("minus"), DeskAction::ZoomOut, DeskScope::App, "Smaller interface").typing(),
    row(ctrl("0"), DeskAction::ZoomReset, DeskScope::App, "Interface at 100%").typing(),
    row(ctrl_shift("i"), DeskAction::ToggleTheme, DeskScope::App, "Switch paper and ink").typing(),
    row(ctrl("i"), DeskAction::AiPanel, DeskScope::App, "Open or close the assistant").typing(),
    row(ctrl_shift("space"), DeskAction::AiVoice, DeskScope::App, "Speak to the assistant").typing(),
    row(ctrl_shift("t"), DeskAction::AiTalk, DeskScope::App, "Talk mode: a conversation out loud").typing(),
    row(ctrl_shift("period"), DeskAction::SeminarRecord, DeskScope::App, "Record a seminar, or stop and keep it")
        .typing(),
    row(ctrl_shift("b"), DeskAction::SeminarMark, DeskScope::App, "Mark this moment in the seminar").typing(),
    row(key("f11"), DeskAction::Immersive, DeskScope::App, "Immersive mode").typing(),
    row(ctrl_shift("s"), DeskAction::Screenshot, DeskScope::App, "Screenshot of the deck").typing(),
    row(ctrl("z"), DeskAction::Undo, DeskScope::Builder, "Undo").repeats(),
    row(ctrl_shift("z"), DeskAction::Redo, DeskScope::Builder, "Redo").repeats(),
    row(ctrl("y"), DeskAction::Redo, DeskScope::Builder, "Redo").repeats(),
    row(ctrl("f"), DeskAction::FocusSearch, DeskScope::Builder, "Search the pool").typing(),
    row(key("slash"), DeskAction::FocusSearch, DeskScope::Builder, "Search the pool"),
    row(ctrl("j"), DeskAction::ToggleInspector, DeskScope::Builder, "Show or hide the inspector").typing(),
    row(ctrl("b"), DeskAction::TogglePool, DeskScope::Builder, "Show or hide the pool").typing(),
    row(ctrl_shift("f"), DeskAction::AdvancedSearch, DeskScope::Builder, "Advanced search").typing(),
    row(key("f"), DeskAction::ToggleFilters, DeskScope::Builder, "Filters"),
    row(key("l"), DeskAction::ListCard, DeskScope::Builder, "Put the card on the list, or take it off"),
    row(shift("l"), DeskAction::ShowList, DeskScope::Builder, "Show the list in the pool, or every card"),
    row(key("delete"), DeskAction::RemoveSelected, DeskScope::Builder, "Remove the selected card").repeats(),
    row(key("backspace"), DeskAction::RemoveSelected, DeskScope::Builder, "Remove the selected card").repeats(),
    row(key("space"), DeskAction::ViewSelected, DeskScope::Builder, "Open the selected card large"),
    row(key("k"), DeskAction::ToggleKeys, DeskScope::Builder, "Show or hide the groups"),
    row(shift("k"), DeskAction::GroupArrangement, DeskScope::Builder, "Groups as is, fitted or separate"),
    row(key("n"), DeskAction::NewGroup, DeskScope::Builder, "New group from a selection"),
    row(key("g"), DeskAction::Groups, DeskScope::Builder, "Open the groups"),
    row(key("z"), DeskAction::Zen, DeskScope::Builder, "Zen, now"),
    row(key("left"), DeskAction::SelectLeft, DeskScope::Builder, "Select the card to the left").repeats(),
    row(key("right"), DeskAction::SelectRight, DeskScope::Builder, "Select the card to the right").repeats(),
    row(key("a"), DeskAction::NextArt, DeskScope::Builder, "Next artwork of the card being read"),
    row(shift("a"), DeskAction::PreviousArt, DeskScope::Builder, "Previous artwork"),
    row(key("i"), DeskAction::Issues, DeskScope::Builder, "Legality: what the deck is checked against"),
    row(alt("left"), DeskAction::WebPrevious, DeskScope::Builder, "Previous deck in the web"),
    row(alt("right"), DeskAction::WebNext, DeskScope::Builder, "Next deck in the web"),
    row(key("f5"), DeskAction::PresentStart, DeskScope::PresentEdit, "Present from the first slide").typing(),
    row(shift("f5"), DeskAction::PresentFromHere, DeskScope::PresentEdit, "Present from this slide").typing(),
    row(ctrl("m"), DeskAction::SlideNew, DeskScope::PresentEdit, "New slide").typing(),
    row(ctrl("d"), DeskAction::PresentDuplicate, DeskScope::PresentEdit, "Duplicate the selection or the slide"),
    row(ctrl("c"), DeskAction::PresentCopy, DeskScope::PresentEdit, "Copy"),
    row(ctrl("x"), DeskAction::PresentCut, DeskScope::PresentEdit, "Cut"),
    row(ctrl("v"), DeskAction::PresentPaste, DeskScope::PresentEdit, "Paste elements, slides or a picture"),
    row(ctrl("a"), DeskAction::PresentSelectAll, DeskScope::PresentEdit, "Select everything on the slide"),
    row(ctrl("g"), DeskAction::PresentGroup, DeskScope::PresentEdit, "Group the selection"),
    row(ctrl_shift("g"), DeskAction::PresentUngroup, DeskScope::PresentEdit, "Ungroup"),
    row(ctrl("bracketright"), DeskAction::BringForward, DeskScope::PresentEdit, "Bring forward"),
    row(ctrl("bracketleft"), DeskAction::SendBackward, DeskScope::PresentEdit, "Send backward"),
    row(ctrl_shift("bracketright"), DeskAction::BringToFront, DeskScope::PresentEdit, "Bring to front"),
    row(ctrl_shift("bracketleft"), DeskAction::SendToBack, DeskScope::PresentEdit, "Send to back"),
    row(ctrl("z"), DeskAction::Undo, DeskScope::PresentEdit, "Undo").repeats(),
    row(ctrl_shift("z"), DeskAction::Redo, DeskScope::PresentEdit, "Redo").repeats(),
    row(ctrl("y"), DeskAction::Redo, DeskScope::PresentEdit, "Redo").repeats(),
    row(
        key("delete"),
        DeskAction::RemoveSelected,
        DeskScope::PresentEdit,
        "Delete the selection, or the slides picked in the list",
    ),
    row(
        key("backspace"),
        DeskAction::RemoveSelected,
        DeskScope::PresentEdit,
        "Delete the selection, or the slides picked in the list",
    ),
    row(key("left"), DeskAction::NudgeLeft, DeskScope::PresentEdit, "Nudge left, or the slide before").repeats(),
    row(key("right"), DeskAction::NudgeRight, DeskScope::PresentEdit, "Nudge right, or the slide after").repeats(),
    row(key("up"), DeskAction::NudgeUp, DeskScope::PresentEdit, "Nudge up, or the slide before").repeats(),
    row(key("down"), DeskAction::NudgeDown, DeskScope::PresentEdit, "Nudge down, or the slide after").repeats(),
    row(shift("left"), DeskAction::NudgeLeftFar, DeskScope::PresentEdit, "Nudge ten left").repeats(),
    row(shift("right"), DeskAction::NudgeRightFar, DeskScope::PresentEdit, "Nudge ten right").repeats(),
    row(shift("up"), DeskAction::NudgeUpFar, DeskScope::PresentEdit, "Nudge ten up").repeats(),
    row(shift("down"), DeskAction::NudgeDownFar, DeskScope::PresentEdit, "Nudge ten down").repeats(),
    row(ctrl("b"), DeskAction::TextBold, DeskScope::PresentEdit, "Bold").typing(),
    row(ctrl_alt("i"), DeskAction::TextItalic, DeskScope::PresentEdit, "Italic").typing(),
    row(ctrl("u"), DeskAction::TextUnderline, DeskScope::PresentEdit, "Underline").typing(),
    row(ctrl_alt("equals"), DeskAction::PresentZoomIn, DeskScope::PresentEdit, "Zoom into the slide").repeats(),
    row(ctrl_alt("minus"), DeskAction::PresentZoomOut, DeskScope::PresentEdit, "Zoom out of the slide").repeats(),
    row(ctrl_alt("0"), DeskAction::PresentZoomFit, DeskScope::PresentEdit, "The whole slide in the window"),
    row(key("right"), DeskAction::PresentNext, DeskScope::Presenting, "Next").repeats(),
    row(key("space"), DeskAction::PresentNext, DeskScope::Presenting, "Next"),
    row(key("pagedown"), DeskAction::PresentNext, DeskScope::Presenting, "Next, from a clicker"),
    row(key("enter"), DeskAction::PresentNext, DeskScope::Presenting, "Next"),
    row(key("down"), DeskAction::PresentNext, DeskScope::Presenting, "Next").repeats(),
    row(key("n"), DeskAction::PresentNext, DeskScope::Presenting, "Next"),
    row(key("left"), DeskAction::PresentPrevious, DeskScope::Presenting, "Back").repeats(),
    row(key("pageup"), DeskAction::PresentPrevious, DeskScope::Presenting, "Back, from a clicker"),
    row(key("backspace"), DeskAction::PresentPrevious, DeskScope::Presenting, "Back"),
    row(key("up"), DeskAction::PresentPrevious, DeskScope::Presenting, "Back").repeats(),
    row(key("p"), DeskAction::PresentPrevious, DeskScope::Presenting, "Back"),
    row(key("home"), DeskAction::PresentFirst, DeskScope::Presenting, "First slide"),
    row(key("end"), DeskAction::PresentLast, DeskScope::Presenting, "Last slide"),
    row(key("d"), DeskAction::PresentDeck, DeskScope::Presenting, "The whole deck, or back to the slide"),
    row(key("b"), DeskAction::PresentBlack, DeskScope::Presenting, "Black screen"),
    row(key("w"), DeskAction::PresentWhite, DeskScope::Presenting, "White screen"),
    row(key("l"), DeskAction::PresentLaser, DeskScope::Presenting, "Laser pointer"),
    row(key("e"), DeskAction::PresentPen, DeskScope::Presenting, "Draw on the slide"),
    row(shift("e"), DeskAction::PresentClearInk, DeskScope::Presenting, "Clear the drawing"),
    row(key("s"), DeskAction::PresentNotes, DeskScope::Presenting, "Speaker notes"),
    row(key("r"), DeskAction::PresentRecord, DeskScope::Presenting, "Record a take; again pauses, again carries on"),
    row(shift("r"), DeskAction::PresentRecordStop, DeskScope::Presenting, "Stop recording and keep the take"),
    row(key("m"), DeskAction::PresentMark, DeskScope::Presenting, "Mark a chapter here while recording"),
    row(ctrl_shift("r"), DeskAction::PresentRecord, DeskScope::PresentEdit, "Record a take from this slide").typing(),
    row(ctrl_alt("r"), DeskAction::PresentTakes, DeskScope::PresentEdit, "The takes recorded: render, play, chapters")
        .typing(),
    row(ctrl_shift("n"), DeskAction::DuelNew, DeskScope::Duel, "New duel").typing(),
    row(ctrl("z"), DeskAction::Undo, DeskScope::Duel, "Undo").repeats(),
    row(ctrl_shift("z"), DeskAction::Redo, DeskScope::Duel, "Redo").repeats(),
    row(ctrl("y"), DeskAction::Redo, DeskScope::Duel, "Redo").repeats(),
    row(key("d"), DeskAction::DuelDraw, DeskScope::Duel, "Draw a card").repeats(),
    row(shift("d"), DeskAction::DuelShuffle, DeskScope::Duel, "Shuffle the deck"),
    row(key("n"), DeskAction::DuelNextPhase, DeskScope::Duel, "Next phase"),
    row(shift("n"), DeskAction::DuelEndTurn, DeskScope::Duel, "End the turn"),
    row(key("l"), DeskAction::DuelLp, DeskScope::Duel, "Change life points"),
    row(key("w"), DeskAction::DuelThink, DeskScope::Duel, "I'm thinking, or ready again"),
    row(
        key("slash"),
        DeskAction::DuelCommand,
        DeskScope::Duel,
        "Command mode: type a move, or ask (any letter that is no key opens it too)",
    ),
    row(ctrl("l"), DeskAction::DuelCommand, DeskScope::Duel, "Command mode, from anywhere on the duel").typing(),
    row(ctrl("enter"), DeskAction::DuelChat, DeskScope::Duel, "Chat (Enter too, when nothing is focused)"),
    row(
        key("y"),
        DeskAction::DuelAiAnswer,
        DeskScope::Duel,
        "Answer the assistant: No response, Over to you, Done, Don't wait or Your move",
    ),
    row(
        shift("y"),
        DeskAction::DuelAiCatchUp,
        DeskScope::Duel,
        "The assistant catches up: reads what you did, moves nothing",
    ),
    row(key("v"), DeskAction::DuelSides, DeskScope::Duel, "One player's table or two"),
    row(key("tab"), DeskAction::DuelSwap, DeskScope::Duel, "Sit at the other seat"),
    row(shift("f"), DeskAction::DuelFacing, DeskScope::Duel, "Their cards face them, or face you"),
    row(key("q"), DeskAction::DuelResolve, DeskScope::Duel, "Resolve the newest chain link"),
    row(shift("q"), DeskAction::DuelResolveAll, DeskScope::Duel, "Resolve the whole chain, newest link first"),
    row(key("y"), DeskAction::DuelPass, DeskScope::Duel, "No response: pass while a chain stands"),
    row(
        shift("space"),
        DeskAction::DuelSelect,
        DeskScope::Duel,
        "Select the focused card too, or let it go: then one verb moves them all",
    ),
    row(
        alt("left"),
        DeskAction::DuelOrderEarlier,
        DeskScope::Duel,
        "Ordering cards onto the Deck: the chosen card one place nearer the top",
    )
    .repeats(),
    row(
        alt("right"),
        DeskAction::DuelOrderLater,
        DeskScope::Duel,
        "Ordering cards onto the Deck: the chosen card one place further down",
    )
    .repeats(),
    row(key("space"), DeskAction::DuelDefault, DeskScope::Duel, "The default action for the card under the pointer"),
    row(key("a"), DeskAction::DuelActivate, DeskScope::Duel, "Activate it"),
    row(key("s"), DeskAction::DuelSummon, DeskScope::Duel, "Summon it, or Flip Summon it"),
    row(shift("s"), DeskAction::DuelSpecial, DeskScope::Duel, "Special Summon it"),
    row(key("e"), DeskAction::DuelSet, DeskScope::Duel, "Set it"),
    row(key("p"), DeskAction::DuelPosition, DeskScope::Duel, "Attack or Defense Position"),
    row(key("f"), DeskAction::DuelFlip, DeskScope::Duel, "Turn it face-up or face-down"),
    row(key("g"), DeskAction::DuelGrave, DeskScope::Duel, "Send it to the GY"),
    row(key("b"), DeskAction::DuelBanish, DeskScope::Duel, "Banish it"),
    row(shift("b"), DeskAction::DuelBanishDown, DeskScope::Duel, "Banish it face-down"),
    row(key("h"), DeskAction::DuelHand, DeskScope::Duel, "Return it to the hand"),
    row(key("k"), DeskAction::DuelDeckTop, DeskScope::Duel, "Put it on top of the deck"),
    row(shift("k"), DeskAction::DuelDeckBottom, DeskScope::Duel, "Put it on the bottom of the deck"),
    row(alt("k"), DeskAction::DuelDeckShuffle, DeskScope::Duel, "Shuffle it into the deck"),
    row(key("x"), DeskAction::DuelExtra, DeskScope::Duel, "Return it to the Extra Deck"),
    row(key("o"), DeskAction::DuelAttach, DeskScope::Duel, "Attach it as material: then click the card it goes under"),
    row(key("r"), DeskAction::DuelReveal, DeskScope::Duel, "Reveal it"),
    row(key("c"), DeskAction::DuelCounterUp, DeskScope::Duel, "Put a counter on it").repeats(),
    row(shift("c"), DeskAction::DuelCounterDown, DeskScope::Duel, "Take a counter off it").repeats(),
    row(key("t"), DeskAction::DuelTarget, DeskScope::Duel, "Target it, or take the arrow back"),
    row(
        shift("a"),
        DeskAction::DuelAttack,
        DeskScope::Duel,
        "Attack with it: then click their monster, or their life points for a direct attack",
    ),
    row(
        key("u"),
        DeskAction::DuelShortcut,
        DeskScope::Duel,
        "Shortcut: its written effect does the moves, asking you each choice",
    ),
    // Hold to speak (1.0.87). While typing in the command line M types an m ("m3"), so Alt M is the same key there.
    row(key("m"), DeskAction::DuelVoice, DeskScope::Duel, "Hold to speak a command; let go to send").held(),
    row(alt("m"), DeskAction::DuelVoice, DeskScope::Duel, "Hold to speak a command, also while typing").typing().held(),
    row(
        key("1"),
        DeskAction::DuelZone1,
        DeskScope::Duel,
        "The card just placed to Monster Zone 1, or Spell & Trap Zone 1",
    ),
    row(key("2"), DeskAction::DuelZone2, DeskScope::Duel, "To zone 2"),
    row(key("3"), DeskAction::DuelZone3, DeskScope::Duel, "To zone 3"),
    row(key("4"), DeskAction::DuelZone4, DeskScope::Duel, "To zone 4"),
    row(key("5"), DeskAction::DuelZone5, DeskScope::Duel, "To zone 5"),
    row(shift("1"), DeskAction::DuelZoneS1, DeskScope::Duel, "To Spell & Trap Zone 1"),
    row(shift("2"), DeskAction::DuelZoneS2, DeskScope::Duel, "To Spell & Trap Zone 2"),
    row(shift("3"), DeskAction::DuelZoneS3, DeskScope::Duel, "To Spell & Trap Zone 3"),
    row(shift("4"), DeskAction::DuelZoneS4, DeskScope::Duel, "To Spell & Trap Zone 4"),
    row(shift("5"), DeskAction::DuelZoneS5, DeskScope::Duel, "To Spell & Trap Zone 5"),
    row(key("6"), DeskAction::DuelZoneEmzLeft, DeskScope::Duel, "To the left Extra Monster Zone"),
    row(key("7"), DeskAction::DuelZoneEmzRight, DeskScope::Duel, "To the right Extra Monster Zone"),
    row(key("0"), DeskAction::DuelZoneField, DeskScope::Duel, "To the Field Zone"),
    row(
        key("up"),
        DeskAction::DuelFocusUp,
        DeskScope::Duel,
        "Walk the table: the place above, or the verb above in the menu",
    )
    .repeats(),
    row(
        key("down"),
        DeskAction::DuelFocusDown,
        DeskScope::Duel,
        "Walk the table: the place below, or the verb below in the menu",
    )
    .repeats(),
    row(key("left"), DeskAction::DuelFocusLeft, DeskScope::Duel, "Walk the table: the place to the left").repeats(),
    row(key("right"), DeskAction::DuelFocusRight, DeskScope::Duel, "Walk the table: the place to the right").repeats(),
    row(shift("left"), DeskAction::DuelFocusRowStart, DeskScope::Duel, "The row's first place"),
    row(shift("right"), DeskAction::DuelFocusRowEnd, DeskScope::Duel, "The row's last place"),
    row(
        key("enter"),
        DeskAction::DuelFocusAct,
        DeskScope::Duel,
        "Act on the focus: the card's verbs, the pile opened, the picked card put down; with nothing focused, chat",
    ),
    row(shift("enter"), DeskAction::DuelPick, DeskScope::Duel, "Pick up the focused card: then Enter where it goes"),
    row(key("i"), DeskAction::DuelCoordinates, DeskScope::Duel, "Coordinates on every place, or none"),
    row(shift("r"), DeskAction::DuelRoll, DeskScope::Duel, "Before turn 1: throw your dice for who goes first"),
    row(alt("r"), DeskAction::DuelStow, DeskScope::Duel, "Put your die and coin back beside your Extra Deck"),
    row(
        alt("s"),
        DeskAction::DuelSolve,
        DeskScope::Duel,
        "Solve this turn: the best line the written effects allow, as the turn player sees the table",
    ),
    // The Shortcut window (Phase D §5¾.10): while a Shortcut asks, its keys stand in for the duel's.
    row(
        key("enter"),
        DeskAction::ShortcutConfirm,
        DeskScope::ShortcutWindow,
        "Confirm: the cards picked, the zone focused, the row chosen, or Yes",
    ),
    row(
        key("space"),
        DeskAction::ShortcutToggle,
        DeskScope::ShortcutWindow,
        "Pick the focused card or let it go; turn the position; Use or Skip a trigger",
    ),
    row(
        key("left"),
        DeskAction::ShortcutLeft,
        DeskScope::ShortcutWindow,
        "The card or zone before, among the lit ones",
    )
    .repeats(),
    row(
        key("right"),
        DeskAction::ShortcutRight,
        DeskScope::ShortcutWindow,
        "The card or zone after, among the lit ones",
    )
    .repeats(),
    row(key("up"), DeskAction::ShortcutUp, DeskScope::ShortcutWindow, "The row above").repeats(),
    row(key("down"), DeskAction::ShortcutDown, DeskScope::ShortcutWindow, "The row below").repeats(),
    row(key("tab"), DeskAction::ShortcutNextPlace, DeskScope::ShortcutWindow, "The next place in the picking strip"),
    row(
        alt("up"),
        DeskAction::ShortcutEarlier,
        DeskScope::ShortcutWindow,
        "Move the chosen trigger earlier on the chain",
    )
    .repeats(),
    row(
        alt("down"),
        DeskAction::ShortcutLater,
        DeskScope::ShortcutWindow,
        "Move the chosen trigger later on the chain",
    )
    .repeats(),
    row(key("1"), DeskAction::Shortcut1, DeskScope::ShortcutWindow, "The first card or row, or Monster Zone 1"),
    row(key("2"), DeskAction::Shortcut2, DeskScope::ShortcutWindow, "The second, or Monster Zone 2"),
    row(key("3"), DeskAction::Shortcut3, DeskScope::ShortcutWindow, "The third, or Monster Zone 3"),
    row(key("4"), DeskAction::Shortcut4, DeskScope::ShortcutWindow, "The fourth, or Monster Zone 4"),
    row(key("5"), DeskAction::Shortcut5, DeskScope::ShortcutWindow, "The fifth, or Monster Zone 5"),
    row(key("6"), DeskAction::Shortcut6, DeskScope::ShortcutWindow, "The sixth, or the left Extra Monster Zone"),
    row(key("7"), DeskAction::Shortcut7, DeskScope::ShortcutWindow, "The seventh, or the right Extra Monster Zone"),
    row(key("8"), DeskAction::Shortcut8, DeskScope::ShortcutWindow, "The eighth card or row"),
    row(key("9"), DeskAction::Shortcut9, DeskScope::ShortcutWindow, "The ninth card or row"),
    row(key("0"), DeskAction::Shortcut0, DeskScope::ShortcutWindow, "The Field Zone, or Level 10"),
    row(shift("1"), DeskAction::ShortcutS1, DeskScope::ShortcutWindow, "Spell & Trap Zone 1"),
    row(shift("2"), DeskAction::ShortcutS2, DeskScope::ShortcutWindow, "Spell & Trap Zone 2"),
    row(shift("3"), DeskAction::ShortcutS3, DeskScope::ShortcutWindow, "Spell & Trap Zone 3"),
    row(shift("4"), DeskAction::ShortcutS4, DeskScope::ShortcutWindow, "Spell & Trap Zone 4"),
    row(shift("5"), DeskAction::ShortcutS5, DeskScope::ShortcutWindow, "Spell & Trap Zone 5"),
    row(key("a"), DeskAction::ShortcutAttack, DeskScope::ShortcutWindow, "Attack Position; while picking, types an a"),
    row(key("d"), DeskAction::ShortcutDefense, DeskScope::ShortcutWindow, "Defense Position; while picking, types a d"),
    row(key("e"), DeskAction::ShortcutSet, DeskScope::ShortcutWindow, "Set, face-down; while picking, types an e"),
    row(key("y"), DeskAction::ShortcutYes, DeskScope::ShortcutWindow, "Yes, or Use"),
    row(key("n"), DeskAction::ShortcutNo, DeskScope::ShortcutWindow, "No, or Skip"),
    row(
        key("slash"),
        DeskAction::ShortcutType,
        DeskScope::ShortcutWindow,
        "Type the answer: a coordinate, a label or a name (any other letter types too)",
    ),
    row(ctrl("z"), DeskAction::Undo, DeskScope::ShortcutWindow, "Back one choice, as Esc").repeats(),
    row(key("left"), DeskAction::ReplayBack, DeskScope::Replay, "A step back").repeats(),
    row(key("right"), DeskAction::ReplayForward, DeskScope::Replay, "A step on").repeats(),
    row(shift("left"), DeskAction::ReplayBackPhase, DeskScope::Replay, "A phase back").repeats(),
    row(shift("right"), DeskAction::ReplayForwardPhase, DeskScope::Replay, "A phase on").repeats(),
    row(ctrl("left"), DeskAction::ReplayBackTurn, DeskScope::Replay, "A turn back").repeats(),
    row(ctrl("right"), DeskAction::ReplayForwardTurn, DeskScope::Replay, "A turn on").repeats(),
    row(key("home"), DeskAction::ReplayStart, DeskScope::Replay, "The start"),
    row(key("end"), DeskAction::ReplayEnd, DeskScope::Replay, "The end"),
    row(key("space"), DeskAction::ReplayPlay, DeskScope::Replay, "Play or pause"),
    row(key("delete"), DeskAction::ReplayDelete, DeskScope::Replay, "Take out the step just played"),
    row(key("enter"), DeskAction::ReplayBranch, DeskScope::Replay, "What if: play on from here"),
    row(
        alt("s"),
        DeskAction::DuelSolve,
        DeskScope::Replay,
        "Solve from here: the best turn for the seat whose turn it is at this step",
    ),
    row(ctrl("z"), DeskAction::Undo, DeskScope::Replay, "A step back").repeats(),
    row(ctrl_shift("z"), DeskAction::Redo, DeskScope::Replay, "A step on").repeats(),
    row(key("up"), DeskAction::PoolPrevious, DeskScope::Pool, "Previous result, or the card above the selected one")
        .typing()
        .repeats(),
    row(key("down"), DeskAction::PoolNext, DeskScope::Pool, "Next result, or the card below the selected one")
        .typing()
        .repeats(),
    row(key("enter"), DeskAction::PoolAdd, DeskScope::Pool, "Add the result to the deck").typing().repeats(),
    row(shift("enter"), DeskAction::PoolAddToSide, DeskScope::Pool, "Add the result to the side deck")
        .typing()
        .repeats(),
    // Ai World (1.0.97).
    row(ctrl("enter"), DeskAction::WorldRun, DeskScope::World, "Run the file in the editor").typing(),
    row(ctrl("period"), DeskAction::WorldStop, DeskScope::World, "Stop the run").typing(),
    row(key("f"), DeskAction::WorldFollow, DeskScope::World, "Follow Ai to the window it works in, or stay put"),
    row(shift("f"), DeskAction::WorldSkip, DeskScope::World, "Skip ahead: Ai's typing and travel finish at once"),
    row(alt("n"), DeskAction::WorldNew, DeskScope::World, "A new world"),
    // Ai World as a desktop (1.1.x, `docs/world/DESKTOP.md` §9.1).
    row(alt("1"), DeskAction::WorldAppFiles, DeskScope::World, "Files: open, bring forward, or minimise").typing(),
    row(alt("2"), DeskAction::WorldAppEditor, DeskScope::World, "Editor").typing(),
    row(alt("3"), DeskAction::WorldAppTerminal, DeskScope::World, "Terminal").typing(),
    row(alt("4"), DeskAction::WorldAppBrowser, DeskScope::World, "Browser").typing(),
    row(alt("5"), DeskAction::WorldAppThoughts, DeskScope::World, "Thoughts").typing(),
    row(alt("6"), DeskAction::WorldAppInstruments, DeskScope::World, "Instruments").typing(),
    row(alt("7"), DeskAction::WorldAppLibrary, DeskScope::World, "Library: everything Ai knows").typing(),
    row(alt("8"), DeskAction::WorldAppEffects, DeskScope::World, "Effects: the written effects, and asking for more")
        .typing(),
    row(alt("0"), DeskAction::WorldLauncher, DeskScope::World, "The launcher: apps and worlds").typing(),
    row(ctrl("backquote"), DeskAction::WorldNextWindow, DeskScope::World, "The next window; held, every open window")
        .typing(),
    row(ctrl_shift("backquote"), DeskAction::WorldPreviousWindow, DeskScope::World, "The previous window").typing(),
    row(ctrl("w"), DeskAction::WorldClose, DeskScope::World, "Close the tab in the Browser, else the window").typing(),
    row(ctrl("m"), DeskAction::WorldMinimise, DeskScope::World, "Minimise the window").typing(),
    row(alt_shift("up"), DeskAction::WorldSnapUp, DeskScope::World, "Maximise the window, or restore it"),
    row(alt_shift("left"), DeskAction::WorldSnapLeft, DeskScope::World, "Snap the window to the left half"),
    row(alt_shift("right"), DeskAction::WorldSnapRight, DeskScope::World, "Snap the window to the right half"),
    row(alt_shift("down"), DeskAction::WorldSnapDown, DeskScope::World, "Restore the window, then minimise it"),
    row(ctrl("t"), DeskAction::WorldTabNew, DeskScope::World, "A new tab in the Browser").typing(),
    row(ctrl("l"), DeskAction::WorldTabAddress, DeskScope::World, "The Browser's address").typing(),
    row(ctrl("tab"), DeskAction::WorldTabNext, DeskScope::World, "The next tab").typing(),
    row(ctrl_shift("tab"), DeskAction::WorldTabPrevious, DeskScope::World, "The previous tab").typing(),
    row(alt("left"), DeskAction::WorldTabBack, DeskScope::World, "Back, in the Browser"),
    row(alt("right"), DeskAction::WorldTabForward, DeskScope::World, "Forward, in the Browser"),
    row(ctrl("1"), DeskAction::WorldTab1, DeskScope::WorldBrowser, "The Browser's first tab").typing(),
    row(ctrl("2"), DeskAction::WorldTab2, DeskScope::WorldBrowser, "Its second tab").typing(),
    row(ctrl("3"), DeskAction::WorldTab3, DeskScope::WorldBrowser, "Its third tab").typing(),
    row(ctrl("4"), DeskAction::WorldTab4, DeskScope::WorldBrowser, "Its fourth tab").typing(),
    row(ctrl("5"), DeskAction::WorldTab5, DeskScope::WorldBrowser, "Its fifth tab").typing(),
    row(ctrl("6"), DeskAction::WorldTab6, DeskScope::WorldBrowser, "Its sixth tab").typing(),
    row(ctrl("7"), DeskAction::WorldTab7, DeskScope::WorldBrowser, "Its seventh tab").typing(),
    row(ctrl("8"), DeskAction::WorldTab8, DeskScope::WorldBrowser, "Its eighth tab").typing(),
    row(ctrl("9"), DeskAction::WorldTab9, DeskScope::WorldBrowser, "Its last tab").typing(),
    // Shootout (1.1.2): one key per answer, so a trial is a glance and a press.
    row(key("1"), DeskAction::ShootoutAnswer1, DeskScope::Shootout, "Clear win, or the hand plays through"),
    row(key("2"), DeskAction::ShootoutAnswer2, DeskScope::Shootout, "Lean win"),
    row(key("3"), DeskAction::ShootoutAnswer3, DeskScope::Shootout, "Coin flip"),
    row(key("4"), DeskAction::ShootoutAnswer4, DeskScope::Shootout, "Lean loss"),
    row(key("5"), DeskAction::ShootoutAnswer5, DeskScope::Shootout, "Clear loss, or the hand bricks"),
    row(key("left"), DeskAction::ShootoutLeft, DeskScope::Shootout, "The hand on the left"),
    row(key("right"), DeskAction::ShootoutRight, DeskScope::Shootout, "The hand on the right"),
    row(key("enter"), DeskAction::ShootoutStart, DeskScope::Shootout, "Begin a session, or carry on"),
    row(ctrl("period"), DeskAction::ShootoutStop, DeskScope::Shootout, "Stop the session, every answer kept").typing(),
    row(key("r"), DeskAction::ShootoutResults, DeskScope::Shootout, "The results, or back to the trials"),
    row(key("space"), DeskAction::ShootoutAccept, DeskScope::Shootout, "Supervised: take Ai's answer as yours"),
    row(key("t"), DeskAction::ShootoutTrust, DeskScope::Shootout, "How far Ai is trusted on this matchup"),
    row(
        key("d"),
        DeskAction::ShootoutDrawMine,
        DeskScope::Shootout,
        "Draw a card off your deck, for an effect that draws",
    ),
    row(shift("d"), DeskAction::ShootoutDrawTheirs, DeskScope::Shootout, "Draw a card off their deck"),
    row(key("b"), DeskAction::ShootoutTagBricked, DeskScope::Shootout, "Why: your hand bricked"),
    row(key("i"), DeskAction::ShootoutTagInterrupted, DeskScope::Shootout, "Why: you were interrupted"),
    row(key("o"), DeskAction::ShootoutTagOutResourced, DeskScope::Shootout, "Why: you were out-resourced"),
    row(shift("b"), DeskAction::ShootoutTagTheyBricked, DeskScope::Shootout, "Why: they bricked"),
    row(
        key("c"),
        DeskAction::ShootoutDeciding,
        DeskScope::Shootout,
        "The card that decided it: the next one of your hand",
    ),
    // Gameplay Mapper (Phase M step M1): walk the boards, play a line, map more.
    row(key("l"), DeskAction::MapperLibrary, DeskScope::Mapper, "The library of end boards"),
    row(key("s"), DeskAction::MapperStarters, DeskScope::Mapper, "The starter table"),
    row(key("g"), DeskAction::MapperSide, DeskScope::Mapper, "Going first, or going second"),
    row(key("up"), DeskAction::MapperPrev, DeskScope::Mapper, "The board above"),
    row(key("down"), DeskAction::MapperNext, DeskScope::Mapper, "The board below"),
    row(key("enter"), DeskAction::MapperReplay, DeskScope::Mapper, "Play the board's cheapest line on the Duel page"),
    row(key("r"), DeskAction::MapperRun, DeskScope::Mapper, "Deal hands and map them"),
    row(shift("r"), DeskAction::MapperRunStarters, DeskScope::Mapper, "Map the starter table"),
    row(ctrl("period"), DeskAction::MapperStop, DeskScope::Mapper, "Stop the run, what it mapped kept").typing(),
    row(
        key("minus"),
        DeskAction::MapperDenser,
        DeskScope::Mapper,
        "More boards to a screen: cards, rows, the overview",
    ),
    row(key("equals"), DeskAction::MapperLooser, DeskScope::Mapper, "Fewer boards, each drawn larger"),
    row(
        key("o"),
        DeskAction::MapperOrder,
        DeskScope::Mapper,
        "Order the boards: what you asked, most often, shortest line",
    ),
    row(key("w"), DeskAction::MapperTune, DeskScope::Mapper, "The weights and filters, shown or folded away"),
    row(
        key("c"),
        DeskAction::MapperCompare,
        DeskScope::Mapper,
        "Compare with a change or another deck, on the same hands",
    ),
    row(
        key("t"),
        DeskAction::MapperStress,
        DeskScope::Mapper,
        "Stress tests: what the boards keep through interruptions",
    ),
    row(
        key("p"),
        DeskAction::MapperPuzzles,
        DeskScope::Mapper,
        "Puzzles: positions saved with a goal, solved by search",
    ),
    row(
        key("n"),
        DeskAction::MapperTraining,
        DeskScope::Mapper,
        "Training: the network that orders the search, on this computer",
    ),
    row(
        shift("m"),
        DeskAction::PresentMute,
        DeskScope::Presenting,
        "Mute the microphone while a take records, or unmute it",
    ),
];

/// A key of this app's own, which Kotlin's has not ([`OURS`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OwnKey {
    /// The chord.
    pub chord: KeyChord<'static>,
    /// Where it is live: never in a field but where its words say so.
    pub scope: DeskScope,
    /// What the help page says it does.
    pub description: &'static str,
}

/// The keys Kotlin's app has not: what a pointer alone could do there. They stand beside [`ALL`] and not in it, so no action, no row and
/// no answer of the parity lanes is another for them: the one departure of `desk-shortcuts` said here, and the page of the scope does
/// each itself. None may be a live chord of its scope in [`ALL`], which a test holds.
pub static OURS: &[OwnKey] = &[
    // A group being drawn up (B1611).
    OwnKey {
        chord: shift("space"),
        scope: DeskScope::Builder,
        description: "While a group is drawn up: put the selected card in it, or take it out",
    },
    OwnKey { chord: key("down"), scope: DeskScope::Builder, description: "While a new group is named: on to the deck" },
    // What stands on a slide (B1614).
    OwnKey {
        chord: key("bracketright"),
        scope: DeskScope::PresentEdit,
        description: "Select the next thing on the slide",
    },
    OwnKey { chord: key("bracketleft"), scope: DeskScope::PresentEdit, description: "Select the thing before it" },
    OwnKey { chord: key("enter"), scope: DeskScope::PresentEdit, description: "Write in the words selected" },
];

/// `resolve`: what `chord` does in `context`, if anything.
#[must_use]
pub fn resolve(chord: &KeyChord<'_>, context: &DeskContext) -> Option<DeskAction> {
    resolve_shortcut(chord, context).map(|row| row.action)
}

/// `resolveShortcut`: the row `chord` fires in `context`: the first of [`live`] with that chord. A row of [`ALL`].
#[must_use]
pub fn resolve_shortcut(chord: &KeyChord<'_>, context: &DeskContext) -> Option<&'static DeskShortcut> {
    ALL.iter().find(|row| row.chord == *chord && fires(row, context))
}

/// `live`: every row that would fire in `context`, in table order.
#[must_use]
pub fn live(context: &DeskContext) -> Vec<&'static DeskShortcut> {
    ALL.iter().filter(|row| fires(row, context)).collect()
}

/// Whether `row` is one of [`live`]'s in `context`. Typing kills a row not allowed in text input; a page's `Ctrl`
/// digit gives way to the Browser's tabs; Ai's own rows die with Ai, and a [`DeskAction::WITHOUT_AI`] row lives
/// only without it.
fn fires(row: &DeskShortcut, context: &DeskContext) -> bool {
    let browser_tabs = context.on_world && context.browser_in_front && !context.overlay_open && !context.on_builder;
    (!context.text_input_focused || row.allowed_in_text_input)
        && is_active(row.scope, context)
        && !(row.yields_to_tabs && browser_tabs)
        && (context.ai || !DeskAction::AI.contains(&row.action))
        && !(context.ai && DeskAction::WITHOUT_AI.contains(&row.action))
}

/// Whether `scope` applies in `context`.
fn is_active(scope: DeskScope, context: &DeskContext) -> bool {
    let c = context;
    match scope {
        DeskScope::Anywhere => true,
        DeskScope::App => !c.overlay_open && !c.presenting,
        DeskScope::Builder => !c.overlay_open && c.on_builder,
        // Typing anywhere but the search field (the deck name) must not add cards.
        DeskScope::Pool => !c.overlay_open && c.on_builder && (c.search_focused || !c.text_input_focused),
        DeskScope::PresentEdit => !c.overlay_open && c.on_present && !c.presenting && !c.on_builder,
        DeskScope::Presenting => !c.overlay_open && c.presenting,
        DeskScope::Duel => !c.overlay_open && c.on_duel && !c.on_builder && !c.replaying && !c.choosing,
        DeskScope::Replay => !c.overlay_open && c.on_duel && !c.on_builder && c.replaying,
        DeskScope::ShortcutWindow => !c.overlay_open && c.on_duel && !c.on_builder && !c.replaying && c.choosing,
        DeskScope::World => !c.overlay_open && c.on_world && !c.on_builder,
        DeskScope::WorldBrowser => !c.overlay_open && c.on_world && !c.on_builder && c.browser_in_front,
        DeskScope::Shootout => !c.overlay_open && c.on_shootout && !c.on_builder,
        DeskScope::Mapper => !c.overlay_open && c.on_mapper && !c.on_builder,
    }
}

/// `chordFor`: the first chord bound to `action`, for a hint beside a menu item or in a tooltip.
#[must_use]
pub fn chord_for(action: DeskAction) -> Option<KeyChord<'static>> {
    ALL.iter().find(|row| row.action == action).map(|row| row.chord)
}

/// `MAC_COMMAND`: the Mac's Command, which is Ctrl in the table.
pub const MAC_COMMAND: &str = "\u{2318}";

/// `MAC_SHIFT`: the Mac's Shift.
pub const MAC_SHIFT: &str = "\u{21e7}";

/// `MAC_OPTION`: the Mac's Option, which is Alt in the table.
pub const MAC_OPTION: &str = "\u{2325}";

/// `kbd(chord, mac)`: how a chord is written beside a menu item or in the help: `Ctrl K`, `Shift Enter`, `Esc`,
/// space-separated and never with a plus.
///
/// On a Mac (`mac`) it is written as the Mac writes it, because that is the keyboard in front of the reader: `⌘K`,
/// `⇧⌘F`, the modifiers in Apple's order (Option, Shift, Command) and run together, and Enter, Delete and
/// Backspace by their glyphs.
#[must_use]
pub fn kbd(chord: &KeyChord<'_>, mac: bool) -> String {
    if !mac {
        let mut words: Vec<String> = Vec::new();
        if chord.ctrl {
            words.push("Ctrl".to_string());
        }
        if chord.alt {
            words.push("Alt".to_string());
        }
        if chord.shift {
            words.push("Shift".to_string());
        }
        words.push(key_name(chord.key));
        return words.join(" ");
    }
    let mut written = String::new();
    if chord.alt {
        written.push_str(MAC_OPTION);
    }
    if chord.shift {
        written.push_str(MAC_SHIFT);
    }
    if chord.ctrl {
        written.push_str(MAC_COMMAND);
    }
    written.push_str(&mac_key_name(chord.key));
    written
}

/// `macKeyName`: a key as a Mac writes it, its glyph where it has one.
fn mac_key_name(key: &str) -> String {
    match key {
        "enter" => "\u{21a9}".to_string(),
        "delete" => "\u{2326}".to_string(),
        "backspace" => "\u{232b}".to_string(),
        _ => key_name(key),
    }
}

/// `keyName`: a key as the help writes it. A key with no name of its own is written in capitals. Kotlin names
/// `period` nowhere and wrote `PERIOD`; it is written as the other signs are (LATER 66).
///
/// Kotlin's capitals are `uppercase()`, the full mapping with no locale, as Rust's [`str::to_uppercase`] is: the two
/// can differ only on characters whose case Unicode set after the JDK's version 15.0. A key's name is ASCII, and
/// the lane asks ASCII names alone.
fn key_name(key: &str) -> String {
    let name = match key {
        "escape" => "Esc",
        "slash" => "/",
        "comma" => ",",
        "period" => ".",
        "equals" => "=",
        "minus" => "-",
        "up" => "\u{2191}",
        "down" => "\u{2193}",
        "left" => "\u{2190}",
        "right" => "\u{2192}",
        "enter" => "Enter",
        "delete" => "Del",
        "backspace" => "Backspace",
        "space" => "Space",
        "f1" => "F1",
        "f11" => "F11",
        "f5" => "F5",
        "pageup" => "Page Up",
        "pagedown" => "Page Down",
        "home" => "Home",
        "end" => "End",
        "tab" => "Tab",
        "bracketleft" => "[",
        "bracketright" => "]",
        "backquote" => "`",
        _ => return key.to_uppercase(),
    };
    name.to_string()
}
