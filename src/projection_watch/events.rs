//! Native notifications, classified before a new cohort is read.
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::mpsc::Sender,
};

use super::{
    diagnostic,
    git::{BeliefRef, RefFiles},
};
use crate::projection_types::WatchRefusal;
use notify::{
    Event, EventKind, INotifyWatcher, RecursiveMode, Watcher,
    event::{ModifyKind, RenameMode},
};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum Wake {
    None,
    Refs,
    Layout,
}

#[derive(Default)]
pub(super) struct WatchPaths {
    directories: BTreeMap<PathBuf, RecursiveMode>,
    refs: BTreeSet<PathBuf>,
    layout: BTreeSet<PathBuf>,
}

impl WatchPaths {
    pub(super) fn for_checkouts(sources: &[&BeliefRef; 3], locations: [&RefFiles; 3]) -> Self {
        let mut paths = Self::default();
        for (source, files) in sources.iter().zip(locations) {
            let checkout = source.root();
            paths.replaced(checkout);
            // Git uses this entry for either a metadata directory or a
            // worktree's pointer to it. Its replacement can change the layout.
            paths.layout.insert(checkout.join(".git"));
            paths.replaced(&files.git_directory);
            paths.replaced(&files.common_directory);
            paths.layout.insert(files.refs_directory.clone());
            paths.directory(&files.refs_directory, RecursiveMode::Recursive);
            paths
                .refs
                .extend([files.loose.clone(), files.packed.clone()]);
        }
        paths
    }

    fn replaced(&mut self, path: &Path) {
        self.layout.insert(path.to_owned());
        self.directory(path, RecursiveMode::NonRecursive);
        if let Some(parent) = path.parent() {
            self.directory(parent, RecursiveMode::NonRecursive);
        }
    }

    fn directory(&mut self, path: &Path, mode: RecursiveMode) {
        self.directories
            .entry(path.to_owned())
            .and_modify(|kept| {
                if mode == RecursiveMode::Recursive {
                    *kept = mode;
                }
            })
            .or_insert(mode);
    }

    pub(super) fn attach(
        &self,
        sender: Sender<notify::Result<Event>>,
    ) -> notify::Result<(INotifyWatcher, Vec<notify::Error>)> {
        let mut watcher = INotifyWatcher::new(
            move |notification| {
                let _ = sender.send(notification);
            },
            notify::Config::default(),
        )?;
        let mut failures = Vec::new();
        for (path, mode) in &self.directories {
            // A removed checkout can be watched again when its surviving
            // parent reports that the checkout name has returned.
            if path.is_dir()
                && let Err(error) = watcher.watch(path, *mode)
            {
                failures.push(error);
            }
        }
        Ok((watcher, failures))
    }

    /// Coalesce a queue's ready notifications before reading any Git refs.
    /// Report observer failures even when there is no ref change to process.
    pub(super) fn wake<Error>(
        &self,
        ready: impl IntoIterator<Item = notify::Result<Event>>,
        mut report: impl FnMut(WatchRefusal) -> Result<(), Error>,
    ) -> Result<Wake, Error> {
        let mut wake = Wake::None;
        for notice in ready {
            match notice {
                Ok(notice) => wake = wake.max(self.classify(&notice)),
                Err(error) => report(notification(error))?,
            }
        }
        Ok(wake)
    }

    fn classify(&self, notice: &Event) -> Wake {
        if notice.need_rescan() {
            return Wake::Layout;
        }
        // inotify emits the two primary halves first. Its additional
        // aggregate describes those same moves, even if separated by a
        // receiver wake. It is not a later notice for retry purposes.
        if matches!(
            notice.kind,
            EventKind::Modify(ModifyKind::Name(RenameMode::Both))
        ) {
            return Wake::None;
        }
        if !matches!(
            notice.kind,
            EventKind::Any | EventKind::Create(_) | EventKind::Modify(_) | EventKind::Remove(_)
        ) {
            return Wake::None;
        }
        if notice.paths.iter().any(|path| self.layout.contains(path)) {
            Wake::Layout
        } else if notice.paths.iter().any(|path| self.refs.contains(path)) {
            Wake::Refs
        } else {
            Wake::None
        }
    }
}

pub(super) fn notification(error: notify::Error) -> WatchRefusal {
    WatchRefusal::Notification(diagnostic(error))
}

#[cfg(test)]
mod tests {
    use std::{convert::Infallible, path::PathBuf};

    use notify::{
        Event, EventKind,
        event::{ModifyKind, RemoveKind, RenameMode},
    };

    use super::{Wake, WatchPaths, WatchRefusal};

    #[test]
    fn an_aggregate_rename_is_not_a_second_wake_even_in_a_later_batch() {
        let branch = PathBuf::from("refs/heads/main");
        let lock = PathBuf::from("refs/heads/main.lock");
        let paths = WatchPaths {
            refs: [branch.clone()].into_iter().collect(),
            ..WatchPaths::default()
        };
        let rename = |mode| Event::new(EventKind::Modify(ModifyKind::Name(mode))).set_tracker(7);
        let wakes = [
            (rename(RenameMode::From).add_path(lock.clone()), Wake::None),
            (rename(RenameMode::To).add_path(branch.clone()), Wake::Refs),
            (
                rename(RenameMode::Both).add_path(lock).add_path(branch),
                Wake::None,
            ),
        ];
        for (notice, expected) in wakes {
            assert_eq!(
                paths
                    .wake([Ok(notice)], |_| Ok::<_, Infallible>(()))
                    .unwrap(),
                expected
            );
        }
    }

    #[test]
    fn reports_a_notification_error_and_coalesces_the_ready_ref_events() {
        let root = PathBuf::from("checkout");
        let reference = root.join("branch");
        let paths = WatchPaths {
            layout: [root.clone()].into_iter().collect(),
            refs: [reference.clone()].into_iter().collect(),
            ..WatchPaths::default()
        };
        let deletion = Event::new(EventKind::Remove(RemoveKind::File)).add_path(reference);
        let mut errors = Vec::new();
        let wake = paths.wake(
            [
                Err(notify::Error::generic("observer overflow")),
                Ok(deletion.clone()),
                Ok(deletion),
            ],
            |problem| {
                errors.push(problem);
                Ok::<_, Infallible>(())
            },
        );
        assert_eq!(wake, Ok(Wake::Refs));
        assert!(matches!(&errors[..], [WatchRefusal::Notification(message)]
            if message.0.contains("observer overflow")));
        let removed = Event::new(EventKind::Remove(RemoveKind::Folder)).add_path(root);
        assert_eq!(paths.classify(&removed), Wake::Layout);
    }
}
