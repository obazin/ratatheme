//! A sync running in the background, so the editor keeps answering keys
//! while the targets write files and reload apps.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use super::{Status, StatusKind};
use crate::config::Config;
use crate::targets::{self, System, TargetReport};
use crate::theme::Theme;

pub struct SyncJob {
    theme_name: String,
    receiver: Receiver<Vec<TargetReport>>,
}

impl SyncJob {
    /// Starts syncing `theme` to the configured targets on another thread.
    pub fn start(theme: Theme, config: &Config, system: Arc<dyn System>) -> Self {
        let theme_name = theme.name.clone();
        let paths = config.paths.clone();
        let targets = config.targets.clone();
        let (sender, receiver) = channel();
        std::thread::spawn(move || {
            // The receiver is gone only when the application has quit.
            let _ = sender.send(targets::sync(&theme, &paths, &targets, system.as_ref()));
        });
        Self {
            theme_name,
            receiver,
        }
    }

    pub fn theme_name(&self) -> &str {
        &self.theme_name
    }

    /// The status to show once the sync has finished; `None` while it runs.
    pub fn finished(&self) -> Option<Status> {
        match self.receiver.try_recv() {
            Ok(reports) => Some(self.summary(&reports)),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Status {
                kind: StatusKind::Error,
                text: "The sync stopped without a report".to_owned(),
            }),
        }
    }

    fn summary(&self, reports: &[TargetReport]) -> Status {
        let failed = reports.iter().any(|report| report.outcome.is_err());
        let targets = reports
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(" · ");
        Status {
            kind: if failed {
                StatusKind::Error
            } else {
                StatusKind::Success
            },
            text: format!("Synced {}. {targets}", self.theme_name),
        }
    }
}
