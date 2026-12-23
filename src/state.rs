//! State machines: [`GameState`] for the run itself and [`Screen`] for the
//! app around it (Home, Playing, Paused, Game Over, Settings).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameState {
    Playing,
    GameOver,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StateEvent {
    Overflowed,
    Restart,
    /// A rewarded revive after a game over.
    Revive,
}

impl GameState {
    /// Returns the new state, or `None` if the event does not apply.
    pub fn on(self, ev: StateEvent) -> Option<GameState> {
        match (self, ev) {
            (GameState::Playing, StateEvent::Overflowed) => Some(GameState::GameOver),
            (GameState::GameOver, StateEvent::Restart | StateEvent::Revive) => Some(GameState::Playing),
            _ => None,
        }
    }

    pub fn accepts_input(self) -> bool {
        matches!(self, GameState::Playing)
    }
}

// ---- screens ------------------------------------------------------------------

/// Where Settings returns to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Back {
    Home,
    Paused,
}

/// The app's screens. The run itself keeps its own [`GameState`]; this is
/// what the player sees around it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Home,
    Playing,
    Paused,
    GameOver,
    Settings(Back),
    /// The ads consent question: on first launch (`None`, then Home) or
    /// from Settings (back there).
    Consent(Option<Back>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenEvent {
    /// Start a new run or continue the saved one.
    Play,
    Pause,
    /// The app went to the background (or the window was minimized).
    Background,
    Resume,
    Overflowed,
    Restart,
    OpenSettings,
    CloseSettings,
    GoHome,
    /// The rewarded ad was watched: play on.
    Revive,
    OpenConsent,
    ConsentDone,
}

impl Screen {
    /// Returns the new screen, or `None` if the event does not apply here.
    pub fn on(self, ev: ScreenEvent) -> Option<Screen> {
        use Screen as S;
        use ScreenEvent as E;
        match (self, ev) {
            (S::Home, E::Play) => Some(S::Playing),
            (S::Home, E::OpenSettings) => Some(S::Settings(Back::Home)),
            (S::Playing, E::Pause | E::Background) => Some(S::Paused),
            (S::Playing, E::Overflowed) => Some(S::GameOver),
            (S::Paused, E::Resume) => Some(S::Playing),
            (S::Paused, E::Restart) => Some(S::Playing),
            (S::Paused, E::OpenSettings) => Some(S::Settings(Back::Paused)),
            (S::Paused, E::GoHome) => Some(S::Home),
            (S::Settings(Back::Home), E::CloseSettings) => Some(S::Home),
            (S::Settings(Back::Paused), E::CloseSettings) => Some(S::Paused),
            (S::GameOver, E::Restart) => Some(S::Playing),
            (S::GameOver, E::GoHome) => Some(S::Home),
            (S::GameOver, E::Revive) => Some(S::Playing),
            (S::Settings(b), E::OpenConsent) => Some(S::Consent(Some(b))),
            (S::Consent(None), E::ConsentDone) => Some(S::Home),
            (S::Consent(Some(b)), E::ConsentDone) => Some(S::Settings(b)),
            _ => None,
        }
    }

    /// Whether the physics should advance on this screen.
    pub fn simulates(self) -> bool {
        matches!(self, Screen::Playing)
    }
}
