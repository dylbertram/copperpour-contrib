//! The saved-file guard against a schematic KiCad holds without its
//! `.kicad_sch` lock: KiCad 11's `kicad-cli api-server` does (#1883).

use super::{ContextInternals, ToolContext, canonical_or_raw, cli::resolve_cli_executable};
use crate::kicad_install::{VERSION_TIMEOUT, ask_version};
use copperpour_ipc::ApiStatusError;
use copperpour_ipc::client::{UnreachableReason, unreachable_reason};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Duration;

/// How long one tool call waits for KiCad to name its schematics.
const ANSWER_LIMIT: Duration = Duration::from_secs(2);

/// What the reachable KiCads hold, asked at the first schematic write of a tool
/// call and kept for the rest of it.
pub struct OpenSchematics {
    ctx: Arc<ToolContext>,
    held: OnceLock<Held>,
    /// Files this call found missing, which it may write again once created.
    new: Mutex<HashSet<PathBuf>>,
}

#[derive(Default)]
struct Held {
    files: Vec<PathBuf>,
    /// Why a KiCad 11 named no files.
    unanswered: Option<String>,
}

tokio::task_local! {
    static OPEN_SCHEMATICS: Arc<OpenSchematics>;
}

/// Run one tool call with its saved-schematic writes guarded.
pub(crate) async fn scope<F: Future>(ctx: Arc<ToolContext>, call: F) -> F::Output {
    let open = OpenSchematics {
        ctx,
        held: OnceLock::new(),
        new: Mutex::default(),
    };
    OPEN_SCHEMATICS.scope(Arc::new(open), call).await
}

/// `spawn_blocking` for work that writes a saved schematic, which a plain one
/// would leave unguarded.
pub async fn spawn_blocking_write<T: Send + 'static>(
    write: impl FnOnce() -> T + Send + 'static,
) -> Result<T, tokio::task::JoinError> {
    let open = OPEN_SCHEMATICS.try_with(Arc::clone);
    tokio::task::spawn_blocking(move || match open {
        Ok(open) => OPEN_SCHEMATICS.sync_scope(open, write),
        Err(_) => write(),
    })
    .await
}

/// The writer's question: does a reachable KiCad hold `path`? `Err` when a
/// KiCad 11 did not say. A new file is held by none.
pub(super) fn open_in_kicad(path: &Path) -> Result<bool, String> {
    if path.extension().is_none_or(|kind| kind != "kicad_sch") {
        return Ok(false);
    }
    OPEN_SCHEMATICS
        .try_with(|open| {
            let mut new = open.new.lock().unwrap_or_else(PoisonError::into_inner);
            if !path.exists() {
                new.insert(path.to_path_buf());
            }
            if new.contains(path) {
                return Ok(false);
            }
            let held = open.held.get_or_init(|| ask(&open.ctx));
            if held.files.contains(&canonical_or_raw(path)) {
                return Ok(true);
            }
            held.unanswered.clone().map_or(Ok(false), Err)
        })
        .unwrap_or(Ok(false))
}

fn ask(ctx: &ToolContext) -> Held {
    // Each candidate is asked what it holds, so none has to be chosen.
    let addresses = if ctx.rediscovers_ipc() {
        ctx.ipc_candidates()
    } else {
        vec![ctx.config.ipc_address.clone()]
    };
    let mut held = Held::default();
    for address in addresses {
        match copperpour_ipc::KiCadIpcClient::new(address).open_schematic_files(ANSWER_LIMIT) {
            Ok(files) => held
                .files
                .extend(files.iter().map(|file| canonical_or_raw(file))),
            Err(error) => {
                // A frozen KiCad still accepts the connection.
                if matches!(
                    unreachable_reason(&error),
                    None | Some(UnreachableReason::HandshakeFailed)
                ) {
                    held.unanswered = Some(ApiStatusError::from_error(&error).map_or_else(
                        || format!("no usable reply within {} seconds", ANSWER_LIMIT.as_secs()),
                        ToString::to_string,
                    ));
                }
            }
        }
    }
    // KiCad 10 cannot hold a schematic without the lock, however busy it is.
    held.unanswered = held
        .unanswered
        .filter(|_| kicad_11_is_installed(&ctx.config.kicad_cli));
    held
}

/// `false` when kicad-cli does not say.
fn kicad_11_is_installed(kicad_cli: &str) -> bool {
    ask_version(&resolve_cli_executable(kicad_cli), VERSION_TIMEOUT)
        .is_some_and(|version| version >= (10, 99))
}
