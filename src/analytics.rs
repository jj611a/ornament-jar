//! Analytics events. Offline: events go to a sink (the log, by default) and
//! the last few hundred are kept in memory for an uploader to send later;
//! nothing here touches the network or blocks the game.

use std::collections::VecDeque;

#[derive(Debug, Clone, PartialEq)]
pub enum AnalyticsEvent {
    RunStart,
    /// `reason` is "overflow", "restart" or "home".
    RunEnd { score: u64, max_level: u8, duration: f32, reason: &'static str },
    ReviveShown,
    ReviveUsed,
}

impl AnalyticsEvent {
    pub fn name(&self) -> &'static str {
        match self {
            AnalyticsEvent::RunStart => "run_start",
            AnalyticsEvent::RunEnd { .. } => "run_end",
            AnalyticsEvent::ReviveShown => "revive_shown",
            AnalyticsEvent::ReviveUsed => "revive_used",
        }
    }

    /// One line, `name key=value ...`, for logs.
    pub fn to_line(&self) -> String {
        match self {
            AnalyticsEvent::RunEnd { score, max_level, duration, reason } => format!(
                "run_end score={score} max_level={max_level} duration={duration:.1} reason={reason}"
            ),
            other => other.name().to_owned(),
        }
    }
}

pub trait AnalyticsSink {
    fn send(&mut self, event: &AnalyticsEvent);
}

/// Discards events (tests, or when the player opts out).
pub struct NullSink;

impl AnalyticsSink for NullSink {
    fn send(&mut self, _event: &AnalyticsEvent) {}
}

pub struct Analytics {
    sink: Box<dyn AnalyticsSink>,
    recent: VecDeque<AnalyticsEvent>,
    capacity: usize,
}

impl Analytics {
    pub fn new(sink: Box<dyn AnalyticsSink>) -> Self {
        Self { sink, recent: VecDeque::new(), capacity: 256 }
    }

    pub fn track(&mut self, event: AnalyticsEvent) {
        self.sink.send(&event);
        if self.recent.len() == self.capacity {
            self.recent.pop_front();
        }
        self.recent.push_back(event);
    }

    pub fn recent(&self) -> impl Iterator<Item = &AnalyticsEvent> {
        self.recent.iter()
    }
}
