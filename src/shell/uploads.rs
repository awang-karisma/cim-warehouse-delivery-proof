//! Automatic uploads: one [`Uploader`] per archive (Customer deliveries,
//! Supplier Receipts), alive as long as the app, window or not. Each watches
//! its folder, rescans it periodically and runs its upload passes one at a
//! time through its own [`PassScheduler`], so a Supplier failure never holds
//! up Customer uploads. "Upload now" goes through the same scheduler.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gpui_kit::{App, AppContext, Context, Entity, EventEmitter, Global};
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use warehouse_delivery_proof::auto_upload::{PassScheduler, QUIET_PERIOD, SettleTracker};
use warehouse_delivery_proof::clock::{Stopwatch, SystemStopwatch};
use warehouse_delivery_proof::notice::Notice;
use warehouse_delivery_proof::upload_engine::{
    EngineError, PassObserver, UploadEngine, UploadPassReport, UploadProgress,
};

use crate::upload_now_view::UploadPassFinished;

/// The safety-net rescan, for changes the watcher missed.
const RESCAN_INTERVAL: Duration = Duration::from_secs(300);
/// How often the schedulers are polled.
const TICK: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UploadKind {
    Customer,
    Supplier,
}

impl UploadKind {
    pub(crate) const ALL: [Self; 2] = [Self::Customer, Self::Supplier];

    pub(crate) fn index(self) -> usize {
        self as usize
    }
}

/// Builds the engine for one pass, re-reading the settings each time;
/// `Ok(None)` while there is nothing to upload to (setup not finished, no
/// Supplier archive configured).
type MakeEngine = Arc<dyn Fn() -> Result<Option<UploadEngine>, EngineError> + Send + Sync>;

/// The two uploaders, created at start-up.
struct Uploaders([Entity<Uploader>; 2]);

impl Global for Uploaders {}

/// The uploader of one archive.
pub(crate) fn uploader(kind: UploadKind, cx: &App) -> Entity<Uploader> {
    cx.global::<Uploaders>().0[kind.index()].clone()
}

/// Whether either archive is uploading, for the tray tooltip.
pub(super) fn any_running(cx: &App) -> bool {
    cx.try_global::<Uploaders>()
        .is_some_and(|uploaders| uploaders.0.iter().any(|u| u.read(cx).is_running()))
}

/// Creates both uploaders and starts polling them; the first pass of each
/// starts right away.
pub(super) fn start(cx: &mut App) {
    let customer: MakeEngine = Arc::new(|| {
        if crate::setup::needs_setup() {
            return Ok(None);
        }
        warehouse_delivery_proof::settings::upload_engine().map(Some)
    });
    let supplier: MakeEngine = Arc::new(|| {
        if crate::setup::needs_setup() {
            return Ok(None);
        }
        warehouse_delivery_proof::settings::supplier_upload_engine()
    });
    let uploaders = [
        cx.new(|_| Uploader::new(UploadKind::Customer, customer)),
        cx.new(|_| Uploader::new(UploadKind::Supplier, supplier)),
    ];
    cx.set_global(Uploaders(uploaders.clone()));
    cx.spawn(async move |cx| {
        loop {
            for uploader in &uploaders {
                uploader.update(cx, |uploader, cx| uploader.tick(cx));
            }
            cx.background_executor().timer(TICK).await;
        }
    })
    .detach();
}

pub(crate) struct Uploader {
    kind: UploadKind,
    make_engine: MakeEngine,
    stopwatch: Arc<dyn Stopwatch>,
    scheduler: PassScheduler,
    settle: Arc<Mutex<SettleTracker>>,
    /// Written by the running pass, read when rendering.
    progress: Arc<Mutex<Option<UploadProgress>>>,
    shown_progress: Option<UploadProgress>,
    /// Set by the watcher thread when the folder changes.
    changed: Arc<AtomicBool>,
    watcher: Option<(PathBuf, RecommendedWatcher)>,
    /// False once a pass found nothing to upload to (no Supplier archive set up).
    configured: bool,
    /// The line the last pass ended with, for the status bar.
    last_result: Option<Notice>,
    /// Per-photo problems of the last pass, for the status bar's tooltip.
    photo_errors: Vec<Notice>,
}

impl EventEmitter<UploadPassFinished> for Uploader {}

impl Uploader {
    fn new(kind: UploadKind, make_engine: MakeEngine) -> Self {
        let stopwatch: Arc<dyn Stopwatch> = Arc::new(SystemStopwatch);
        Self {
            kind,
            make_engine,
            scheduler: PassScheduler::new(RESCAN_INTERVAL, QUIET_PERIOD, stopwatch.now()),
            stopwatch,
            settle: Arc::new(Mutex::new(SettleTracker::new(QUIET_PERIOD))),
            progress: Arc::default(),
            shown_progress: None,
            changed: Arc::default(),
            watcher: None,
            configured: true,
            last_result: None,
            photo_errors: Vec::new(),
        }
    }

    /// Whether this archive can upload: Pengiriman once set up, Penerimaan
    /// Barang once a Supplier Folder and forum are configured. Known after
    /// the first pass.
    pub(crate) fn is_configured(&self) -> bool {
        self.configured
    }

    /// How the last pass ended; `None` before one has, or after a problem
    /// staff must fix (the banner shows that).
    pub(crate) fn last_result(&self) -> Option<&Notice> {
        self.last_result.as_ref()
    }

    pub(crate) fn photo_errors(&self) -> &[Notice] {
        &self.photo_errors
    }

    pub(crate) fn is_running(&self) -> bool {
        self.scheduler.is_running()
    }

    /// How far the running pass has got, once it has found photos to upload.
    pub(crate) fn progress(&self) -> Option<&UploadProgress> {
        self.shown_progress.as_ref()
    }

    /// "Upload now": a pass right away, or right after the running one.
    pub(crate) fn upload_now(&mut self, cx: &mut Context<Self>) {
        self.scheduler.request();
        self.tick(cx);
    }

    fn tick(&mut self, cx: &mut Context<Self>) {
        let now = self.stopwatch.now();
        if self.changed.swap(false, Ordering::Relaxed) {
            self.scheduler.folder_changed(now);
        }
        self.scheduler
            .settings_revision(crate::settings_view::revision(cx));
        let progress = lock(&self.progress).clone();
        if progress != self.shown_progress {
            self.shown_progress = progress;
            cx.notify();
        }
        if self.scheduler.poll(now) {
            self.start_pass(cx);
        }
    }

    fn start_pass(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        super::refresh_tray(cx);
        let make_engine = self.make_engine.clone();
        let settle = self.settle.clone();
        let progress = self.progress.clone();
        let stopwatch = self.stopwatch.clone();
        let changed = self.changed.clone();
        let watched = self.watcher.as_ref().map(|(folder, _)| folder.clone());
        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move {
                    let engine = match make_engine() {
                        Ok(Some(engine)) => engine,
                        Ok(None) => return None,
                        Err(error) => return Some((Err(error), None, None)),
                    };
                    let folder = engine.proof_folder().to_path_buf();
                    let watcher = (watched.as_ref() != Some(&folder))
                        .then(|| watch(&folder, changed).map(|w| (folder, w)))
                        .flatten();
                    let mut observer = Observer {
                        settle: &settle,
                        progress: &progress,
                        stopwatch: stopwatch.as_ref(),
                    };
                    let result = engine.upload_pass_observed(&mut observer);
                    *lock(&progress) = None;
                    let retry_at = lock(&settle).take_retry_at();
                    Some((result, retry_at, watcher))
                })
                .await;
            this.update(cx, |this, cx| this.pass_ended(outcome, cx))
                .ok();
        })
        .detach();
    }

    fn pass_ended(&mut self, outcome: Option<PassOutcome>, cx: &mut Context<Self>) {
        let now = self.stopwatch.now();
        self.shown_progress = None;
        let Some((result, retry_at, watcher)) = outcome else {
            // Not set up yet: try again at the next rescan.
            self.configured = false;
            self.scheduler.finished(now, None);
            cx.notify();
            super::refresh_tray(cx);
            return;
        };
        self.configured = true;
        self.scheduler.finished(now, retry_at);
        self.last_result = super::status_bar::result_notice(&result);
        self.photo_errors = result
            .as_ref()
            .map(|report| report.photo_errors.clone())
            .unwrap_or_default();
        if let Some(watcher) = watcher {
            log::info!("watching {} for new photos", watcher.0.display());
            self.watcher = Some(watcher);
        }
        let problem = match &result {
            Ok(_) => Some(None),
            Err(error) if error.needs_staff() => Some(Some(error.notice().clone())),
            Err(_) => None,
        };
        if let Some(problem) = problem {
            super::set_upload_problem(self.kind, problem, cx);
        }
        cx.emit(UploadPassFinished(result));
        cx.notify();
        super::refresh_tray(cx);
        self.tick(cx);
    }
}

/// What a pass that had an engine returns: its result, when a photo it
/// skipped will be settled, and a watcher if the folder changed.
type PassOutcome = (
    Result<UploadPassReport, EngineError>,
    Option<Instant>,
    Option<(PathBuf, RecommendedWatcher)>,
);

struct Observer<'a> {
    settle: &'a Mutex<SettleTracker>,
    progress: &'a Mutex<Option<UploadProgress>>,
    stopwatch: &'a dyn Stopwatch,
}

impl PassObserver for Observer<'_> {
    fn is_settled(&mut self, photo: &Path) -> bool {
        lock(self.settle).is_settled(photo, self.stopwatch.now())
    }

    fn progress(&mut self, progress: &UploadProgress) {
        *lock(self.progress) = Some(progress.clone());
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// Watches `folder` and everything in it; photos added, written or moved
/// set `changed`. `None` (logged) if the folder can't be watched: the
/// periodic rescan still finds new photos.
fn watch(folder: &Path, changed: Arc<AtomicBool>) -> Option<RecommendedWatcher> {
    let handler = move |event: notify::Result<notify::Event>| match event {
        Ok(event) if matches!(event.kind, EventKind::Create(_) | EventKind::Modify(_)) => {
            changed.store(true, Ordering::Relaxed)
        }
        Ok(_) => {}
        Err(error) => {
            log::warn!("folder watcher: {error}");
            changed.store(true, Ordering::Relaxed);
        }
    };
    let watched = notify::recommended_watcher(handler).and_then(|mut watcher| {
        watcher.watch(folder, RecursiveMode::Recursive)?;
        Ok(watcher)
    });
    match watched {
        Ok(watcher) => Some(watcher),
        Err(error) => {
            log::warn!("cannot watch {}: {error}", folder.display());
            None
        }
    }
}

/// The problem of one archive, kept apart from the other's.
pub(super) type UploadProblems = [Option<Notice>; 2];
