//! The footer of a screen: which prompts the screen's footer shows besides its package's own (`prompts.rs`).

/// What the footer of a screen offers besides what its package name gives (`prompts.rs`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Footer {
    #[default]
    Standard,
    PauseMap,
    WorldMap {
        route: bool,
        target: bool,
        editor: Option<(&'static str, bool)>,
    },
    ControlsPages,
    ChallengeSeries {
        can_accept: bool,
        has_tutorial: bool,
    },
    ControlsCapture,
    /// EA Trax changes its navigation hints while reordering.
    Jukebox {
        reorder: bool,
        has_songs: bool,
    },
    MusicSource,
    ExtraSong,
    /// Only Back: the alias manager, Quick Race and profile list; also the Remastered career and safe house lists.
    BackOnly,
    /// Back then Accept: the original category, career and safe house carousels; the custom race's track list and
    /// the mode select of a mode with no tutorial.
    BackAccept,
    /// The one Continue button during the career rival introduction.
    RivalBioContinue,
    /// A loading screen a look draws itself: nothing, or Continue when it `waits` for the player.
    Loading {
        waits: bool,
    },
    /// The current rival is available from the reputation overview.
    RivalReady,
    /// The defeated rival's read-only result.
    RivalResult,
    /// Pick one of the reward cards, then continue.
    RewardCards {
        /// Whether the cards are up yet: no hints before that.
        shown: bool,
        vertical: bool,
        complete: bool,
    },
    RacePhoto {
        race: bool,
    },
    RaceResults {
        back: bool,
        page: u32,
    },
    /// Continue alone, or Accept alone: a theme's own list of what a chase paid, and of a bust's ticket.
    Continue,
    Ticket,
    /// Start goes on, Back leaves: the notice of a lost controller as a theme's own dialog.
    Unplugged,
    /// Continue, and the page the second button turns to: a pursuit's results as a theme's own list.
    PursuitResults {
        page: u32,
    },
    /// Back, Accept and `2 View Tutorial`: the mode select on a mode that has a tutorial movie.
    Tutorial,
    /// Back, Accept and `1 Defaults`: the custom race's options.
    Defaults,
    /// Back, Accept and `3 Showcase`: the custom race's car select.
    CarSelect,
    /// Back only, on the custom race's car select: the car shown is locked.
    CarSelectLocked,
    /// The lot where a career buys its first car: there is no way back from it, so
    /// Accept and Showcase, and nothing on a car that is not `offered`.
    FirstCar {
        offered: bool,
    },
    /// Owned career cars: only supported actions, with the selected car's release label.
    CareerCarSelect {
        accept: Option<u32>,
        marker: bool,
        showcase: bool,
        sell: bool,
        back: bool,
    },
    /// Back, `9 0 Zoom` and the arrows `View Car`: the Showcase.
    Orbit,
    /// Garage chrome remains visible while catalog or preview work is pending.
    GarageLoading,
    GarageManager {
        add: bool,
        /// A real selected/previewed car is available; the manager's Add tile has none.
        showcase: bool,
    },
    GarageMain {
        shop: bool,
    },
    GarageCategories {
        max_performance: bool,
    },
    GarageParts,
    GarageSelect,
    GarageCart {
        active: bool,
    },
    GarageTuning,
    /// The tuning page of a look that shows its help beside the sliders.
    GarageTuningPage,
    GarageTuningHelp,
    GarageNumbers,
    /// The SMS inbox (`SMS_MailBoxes.fng`): Back, and Read and Delete while the tab lists a message; nothing while a
    /// message opened from it stands over it.
    SmsInbox {
        has_messages: bool,
        reading: bool,
    },
    /// One text message (`SMS_Message.fng`, also over the game): Done, Delete and, for a story message, Re-Play.
    SmsMessage {
        replay: bool,
    },
}

impl Footer {
    pub fn is_garage(self) -> bool {
        matches!(
            self,
            Self::GarageLoading
                | Self::GarageManager { .. }
                | Self::GarageMain { .. }
                | Self::GarageCategories { .. }
                | Self::GarageParts
                | Self::GarageSelect
                | Self::GarageCart { .. }
                | Self::GarageTuning
                | Self::GarageTuningPage
                | Self::GarageTuningHelp
                | Self::GarageNumbers
        )
    }
    /// Whether the footer is one of the custom race's car select (`Car_Select.fng` also serves the career's car lot).
    pub fn is_custom_car_select(self) -> bool {
        matches!(self, Footer::CarSelect | Footer::CarSelectLocked)
    }
}
