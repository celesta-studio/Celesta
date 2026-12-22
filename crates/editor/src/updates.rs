//! Telling the user when a newer Celesta is out.
//!
//! Release packages (those built with `CELESTA_UPDATE_KIND`, see
//! `celesta-update`) check once the first window is open, at most once a
//! day, unless `updates.check` in `settings.json` is false. A newer version
//! is announced once, with a toast that links to its release page if that is
//! on github.com. Celesta → Check for Updates… checks whenever it is chosen
//! and always answers.

use crate::actions::CheckForUpdates;
use crate::toast::{Toast, ToastKind};
use crate::view::EditorView;
use celesta_plugin_host::{
    UpdateSettings, UserSettings, create_private_dir_all, user_settings_dir, user_settings_path,
};
use celesta_update::{
    CheckError, CheckState, InstallKind, Outcome, Release, STATE_FILE, Version, current_version,
    install_kind,
};
use gpui_kit::component::{Root, WindowExt as _};
use gpui_kit::prelude::*;
use gpui_kit::{App, WindowHandle};
use std::path::PathBuf;
use time::OffsetDateTime;

/// What started a check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Trigger {
    /// The editor on its own, after it opened: it speaks only of a version
    /// it has not announced yet.
    Launch,
    /// Celesta → Check for Updates…: it always answers.
    Menu,
}

/// What a check tells the user.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Notice {
    Available {
        release: Release,
        current: Version,
    },
    UpToDate {
        current: Version,
    },
    /// This build was not made as a release package.
    NotChecked,
    Failed(String),
}

impl Notice {
    fn title(&self) -> String {
        match self {
            Self::Available { release, .. } => {
                format!("Celesta {} is available", release.version)
            }
            Self::UpToDate { .. } => "Celesta is up to date".to_owned(),
            Self::NotChecked => "Updates are not checked in this build".to_owned(),
            Self::Failed(_) => "Could not check for updates".to_owned(),
        }
    }

    fn message(&self) -> String {
        match self {
            Self::Available { current, .. } | Self::UpToDate { current } => {
                format!("You have {current}.")
            }
            Self::NotChecked => "This Celesta was not installed from a release package. \
                Update it the way you installed it."
                .to_owned(),
            Self::Failed(reason) => reason.clone(),
        }
    }

    fn toast(&self) -> Toast {
        let kind = match self {
            Self::Available { .. } | Self::NotChecked => ToastKind::Info,
            Self::UpToDate { .. } => ToastKind::Success,
            Self::Failed(_) => ToastKind::Warning,
        };
        let toast = Toast::new(kind, self.title()).message(self.message());
        match self {
            Self::Available {
                release: Release {
                    page: Some(page), ..
                },
                ..
            } => {
                let page = page.clone();
                toast.action("View Release", move |_, _, cx| cx.open_url(&page))
            }
            _ => toast,
        }
    }
}

/// Whether the editor checks on its own at `now`: a release package, with
/// checks on, a day or more after the last one.
fn launch_check_wanted(
    kind: Option<InstallKind>,
    settings: &UpdateSettings,
    state: &CheckState,
    now: OffsetDateTime,
) -> bool {
    kind.is_some() && settings.check && state.is_due(now)
}

/// What to tell the user about `outcome`, if anything.
fn notice_for(
    outcome: &Result<Outcome, CheckError>,
    state: &CheckState,
    current: &Version,
    trigger: Trigger,
) -> Option<Notice> {
    match (outcome, trigger) {
        (Ok(Outcome::Available(release)), Trigger::Launch)
            if state.notified_version.as_ref() == Some(&release.version) =>
        {
            None
        }
        (Ok(Outcome::Available(release)), _) => Some(Notice::Available {
            release: release.clone(),
            current: current.clone(),
        }),
        (_, Trigger::Launch) => None,
        (Ok(Outcome::UpToDate), Trigger::Menu) => Some(Notice::UpToDate {
            current: current.clone(),
        }),
        (Err(error), Trigger::Menu) => Some(Notice::Failed(error.to_string())),
    }
}

/// Handles Celesta → Check for Updates… wherever the focus is.
pub(crate) fn init(cx: &mut App) {
    // Deferred, as About is: the action arrives through a window that is
    // being updated, and the answer is pushed into one.
    cx.on_action(|_: &CheckForUpdates, cx| cx.defer(|cx| start(Trigger::Menu, cx)));
}

/// The check the editor makes on its own once its first window is open.
pub(crate) fn check_on_launch(cx: &mut App) {
    start(Trigger::Launch, cx);
}

fn start(trigger: Trigger, cx: &mut App) {
    let Some(kind) = install_kind() else {
        if trigger == Trigger::Menu {
            show(&Notice::NotChecked, cx);
        }
        return;
    };
    let task = cx
        .background_executor()
        .spawn(async move { run(kind, trigger) });
    cx.spawn(async move |cx| {
        if let Some(notice) = task.await {
            cx.update(|cx| show(&notice, cx));
        }
    })
    .detach();
}

/// The check itself, off the main thread: reads the settings and the state,
/// asks GitHub if it should, and records the check.
fn run(kind: InstallKind, trigger: Trigger) -> Option<Notice> {
    let settings = user_settings_path()
        .and_then(|path| UserSettings::load(&path).ok())
        .unwrap_or_default()
        .updates;
    let state_path = state_path();
    let mut state = state_path
        .as_deref()
        .map(CheckState::load)
        .unwrap_or_default();
    let now = OffsetDateTime::now_utc();
    if trigger == Trigger::Launch && !launch_check_wanted(Some(kind), &settings, &state, now) {
        return None;
    }
    let outcome = celesta_update::check(settings.prerelease);
    let notice = notice_for(&outcome, &state, &current_version(), trigger);
    state.last_check = Some(now);
    if let Some(Notice::Available { release, .. }) = &notice {
        state.notified_version = Some(release.version.clone());
    }
    if let Some(path) = state_path {
        // The settings folder is private; make it so if this is first.
        let _ = path.parent().map(create_private_dir_all);
        // A state that cannot be written only means the next launch asks
        // again.
        let _ = state.save(&path);
    }
    notice
}

fn state_path() -> Option<PathBuf> {
    user_settings_dir().map(|folder| folder.join(STATE_FILE))
}

fn show(notice: &Notice, cx: &mut App) {
    let Some(window) = front_window(cx) else {
        return;
    };
    let toast = notice.toast();
    // Through the window, not its `Root`: pushing reads the `Root`.
    let _ = cx.update_window(window.into(), |_, window, cx| {
        let note = toast.build(cx);
        window.push_notification(note, cx);
    });
}

/// The window a notice goes to: the front window if it is an editor, else
/// the first editor window, else any window.
pub(crate) fn front_window(cx: &App) -> Option<WindowHandle<Root>> {
    let is_editor = |handle: &WindowHandle<Root>| {
        handle
            .read(cx)
            .is_ok_and(|root| root.view().clone().downcast::<EditorView>().is_ok())
    };
    let active = cx
        .active_window()
        .and_then(|window| window.downcast::<Root>());
    active
        .filter(is_editor)
        .or_else(|| {
            cx.windows()
                .into_iter()
                .filter_map(|window| window.downcast::<Root>())
                .find(is_editor)
        })
        .or(active)
        .or_else(|| {
            cx.windows()
                .into_iter()
                .find_map(|window| window.downcast::<Root>())
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use celesta_update::Asset;
    use gpui_kit::component::Root;
    use gpui_kit::{Context, TestAppContext, VisualTestContext, Window, px, size};
    use time::macros::datetime;

    const NOW: OffsetDateTime = datetime!(2026-12-06 12:00 UTC);

    fn version(text: &str) -> Version {
        text.parse().unwrap()
    }

    fn release(text: &str) -> Release {
        Release {
            version: version(text),
            page: Some(format!(
                "https://github.com/celesta-studio/Celesta/releases/tag/v{text}"
            )),
            prerelease: false,
            assets: Vec::<Asset>::new(),
        }
    }

    fn checked(at: OffsetDateTime, notified: Option<&str>) -> CheckState {
        CheckState {
            last_check: Some(at),
            notified_version: notified.map(version),
        }
    }

    #[test]
    fn no_kind_never_checks() {
        let settings = UpdateSettings::default();
        assert!(!launch_check_wanted(
            None,
            &settings,
            &CheckState::default(),
            NOW
        ));
    }

    #[test]
    fn turned_off_never_checks() {
        let settings = UpdateSettings {
            check: false,
            prerelease: false,
        };
        let kind = Some(InstallKind::Windows);
        assert!(!launch_check_wanted(
            kind,
            &settings,
            &CheckState::default(),
            NOW
        ));
    }

    #[test]
    fn checks_when_due() {
        let settings = UpdateSettings::default();
        let kind = Some(InstallKind::MacosApp);
        assert!(launch_check_wanted(
            kind,
            &settings,
            &CheckState::default(),
            NOW
        ));
        let recent = checked(NOW - time::Duration::hours(1), None);
        assert!(!launch_check_wanted(kind, &settings, &recent, NOW));
    }

    #[test]
    fn a_launch_announces_a_version_once() {
        let current = version("0.11.0");
        let available = Ok(Outcome::Available(release("0.12.0")));
        let never = CheckState::default();
        assert_eq!(
            notice_for(&available, &never, &current, Trigger::Launch),
            Some(Notice::Available {
                release: release("0.12.0"),
                current: current.clone()
            })
        );
        let told = checked(NOW, Some("0.12.0"));
        assert_eq!(
            notice_for(&available, &told, &current, Trigger::Launch),
            None
        );
        let older = checked(NOW, Some("0.11.5"));
        assert!(notice_for(&available, &older, &current, Trigger::Launch).is_some());
    }

    #[test]
    fn a_launch_says_nothing_when_up_to_date_or_failing() {
        let current = version("0.11.0");
        let never = CheckState::default();
        assert_eq!(
            notice_for(&Ok(Outcome::UpToDate), &never, &current, Trigger::Launch),
            None
        );
        let failed = Err(CheckError::Status(403));
        assert_eq!(notice_for(&failed, &never, &current, Trigger::Launch), None);
    }

    #[test]
    fn the_menu_always_answers() {
        let current = version("0.11.0");
        let told = checked(NOW, Some("0.12.0"));
        let available = Ok(Outcome::Available(release("0.12.0")));
        assert!(matches!(
            notice_for(&available, &told, &current, Trigger::Menu),
            Some(Notice::Available { .. })
        ));
        assert_eq!(
            notice_for(&Ok(Outcome::UpToDate), &told, &current, Trigger::Menu),
            Some(Notice::UpToDate {
                current: current.clone()
            })
        );
        assert_eq!(
            notice_for(
                &Err(CheckError::Status(403)),
                &told,
                &current,
                Trigger::Menu
            ),
            Some(Notice::Failed("GitHub answered 403".to_owned()))
        );
    }

    #[test]
    fn notices_read_as_written() {
        let current = version("0.11.0");
        let available = Notice::Available {
            release: release("0.12.0"),
            current: current.clone(),
        };
        assert_eq!(available.title(), "Celesta 0.12.0 is available");
        assert_eq!(available.message(), "You have 0.11.0.");
        let up_to_date = Notice::UpToDate { current };
        assert_eq!(up_to_date.title(), "Celesta is up to date");
        assert_eq!(up_to_date.message(), "You have 0.11.0.");
        assert_eq!(
            Notice::NotChecked.title(),
            "Updates are not checked in this build"
        );
        assert_eq!(
            Notice::NotChecked.message(),
            "This Celesta was not installed from a release package. Update it the way you installed it."
        );
        let failed = Notice::Failed("could not reach GitHub: timed out".to_owned());
        assert_eq!(failed.title(), "Could not check for updates");
        assert_eq!(failed.message(), "could not reach GitHub: timed out");
    }

    /// An empty window for toasts to show in.
    fn open_window(cx: &mut TestAppContext) -> VisualTestContext {
        struct Empty;
        impl Render for Empty {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                gpui_kit::div()
            }
        }
        cx.update(|cx| {
            gpui_kit::init(cx);
            celesta_editor_theme::init(cx);
            init(cx);
        });
        let handle = cx.open_window(size(px(1440.), px(900.)), |window, cx| {
            let view = cx.new(|_| Empty);
            Root::new(view, window, cx)
        });
        let cx = VisualTestContext::from_window(handle.into(), cx);
        cx.run_until_parked();
        cx
    }

    #[gpui_kit::test]
    fn a_release_without_a_page_is_announced_without_a_button(cx: &mut TestAppContext) {
        let mut cx = open_window(cx);
        let mut announce = |release| {
            let current = version("0.11.0");
            let toast = Notice::Available { release, current }.toast();
            cx.update(|window, cx| {
                let note = toast.build(cx);
                window.push_notification(note, cx);
            });
            cx.run_until_parked();
            assert!(cx.debug_bounds("toast-title").is_some(), "a toast shows");
            cx.debug_bounds("toast-action").is_some()
        };
        let without_page = Release {
            page: None,
            ..release("0.12.0")
        };
        assert!(!announce(without_page));
        assert!(announce(release("0.12.0")));
    }

    #[gpui_kit::test]
    fn the_menu_in_a_test_build_says_it_does_not_check(cx: &mut TestAppContext) {
        let mut cx = open_window(cx);
        assert!(cx.debug_bounds("toast-title").is_none());
        cx.update(|window, cx| window.dispatch_action(Box::new(CheckForUpdates), cx));
        cx.run_until_parked();
        assert!(cx.debug_bounds("toast-title").is_some(), "a toast answers");
    }
}
