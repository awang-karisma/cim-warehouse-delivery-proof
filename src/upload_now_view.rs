//! What an upload pass hands to the views: the engine builder the workspaces
//! share and the event an [`Uploader`](crate::shell::Uploader) emits when a
//! pass ends. The "Unggah sekarang" button and the results live in the
//! shell's status bar.

use std::sync::Arc;

use warehouse_delivery_proof::upload_engine::{EngineError, UploadEngine, UploadPassReport};

/// Builds the engine for one pass (re-reading the settings each time).
pub type MakeEngine = Arc<dyn Fn() -> Result<UploadEngine, EngineError> + Send + Sync>;

/// Emitted when an upload pass ends, automatic or not, with its result.
pub struct UploadPassFinished(pub Result<UploadPassReport, EngineError>);
