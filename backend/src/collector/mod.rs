//! Le collecteur : un processus, un connecteur par service (ListenBrainz, Garmin, YouTube, Steam, GitHub,
//! Riot et VALORANT, chacun dans son module). Chacun a sa planification, son état, ses nouveaux essais, son
//! signal de vie et son token, et passe par l'API d'ingestion comme n'importe quelle source : il ne connaît
//! pas la base. La panne de l'un n'arrête jamais l'autre. Tourne à part de `serve` : lui seul a une sortie
//! réseau et les secrets.
//!
//! Ses logs ne donnent que des nombres et des motifs fixes. Jamais une erreur de reqwest affichée
//! telle quelle, qui citerait l'URL avec la clé et l'utilisateur.
//!
//! Ce module porte le commun : délais, état sur disque, rapport d'état.

pub mod garmin;
pub mod github;
pub mod listenbrainz;
pub mod riot;
pub mod steam;
pub mod valorant;
pub mod youtube;

use std::path::Path;
use std::time::Duration;

use anyhow::Context;
use chrono::{DateTime, SecondsFormat, Utc};
use serde::Serialize;
use serde_json::{Value, json};
use tracing::warn;

use crate::ingest_client::IngestClient;
pub use crate::ingest_client::install_tls;
use crate::source_status::SourceStatus;

/// Bien en dessous du seuil de silence de 6 h, pour qu'un retour du service se voie vite.
const MAX_BACKOFF: Duration = Duration::from_secs(1800);
const MAX_RATE_LIMIT_WAIT: Duration = Duration::from_secs(3600);

/// L'annulation d'un enregistrement d'une source par elle-même (Garmin, YouTube), sous une clé qui ne
/// dépend que de sa cible : la renvoyer ne fait qu'un `duplicate`.
pub fn cancel_record(source: &str, key: &str, now: DateTime<Utc>) -> Value {
    json!({
        "key": format!("cancel:{key}"),
        "kind": "record.cancel",
        "schema_version": 1,
        "occurred_at": now.to_rfc3339_opts(SecondsFormat::Secs, true),
        "payload": { "source": source, "key": key },
    })
}

/// 1, 2, 4… minutes jusqu'à 30, commun à tous les connecteurs.
pub fn backoff(failures: u32) -> Duration {
    Duration::from_secs(60u64 << failures.saturating_sub(1).min(5)).min(MAX_BACKOFF)
}

/// Une limitation de débit attend ce qu'on lui demande, bornée pour rester sous le seuil de silence.
pub fn rate_limit_wait(retry_after: Duration) -> Duration {
    retry_after.min(MAX_RATE_LIMIT_WAIT)
}

/// Rapporte l'état d'un connecteur, au mieux : un échec se note et n'arrête rien. `next_run_at` est
/// la prochaine passe prévue, sauf si le connecteur en donne une autre (le prochain export de YouTube).
pub(crate) async fn report_status(
    ingest: &IngestClient,
    mut status: SourceStatus,
    delay: Duration,
    connector: &'static str,
) {
    if status.next_run_at.is_none() {
        status.next_run_at = chrono::TimeDelta::from_std(delay)
            .ok()
            .and_then(|delay| Utc::now().checked_add_signed(delay));
    }
    if let Err(failure) = ingest.report_status(&status).await {
        warn!(
            connector,
            reason = failure.reason,
            status = failure.status,
            "status not reported"
        );
    }
}

/// L'état d'un connecteur, ou l'état vide s'il n'existe pas encore ou ne se lit plus.
pub(crate) fn load_state<T: Default + serde::de::DeserializeOwned>(
    dir: &Path,
    file: &str,
) -> anyhow::Result<T> {
    let path = dir.join(file);
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(T::default()),
        Err(err) => return Err(err).context("lecture de l'état du collecteur"),
    };
    Ok(serde_json::from_str(&text).unwrap_or_else(|_| {
        // Sans gravité : tout l'historique revient, en `duplicate`.
        warn!(file, "state unreadable, starting over");
        T::default()
    }))
}

/// Par renommage : un arrêt au milieu laisse l'ancien état, entier.
pub(crate) fn save_state<T: Serialize>(dir: &Path, name: &str, state: &T) -> std::io::Result<()> {
    write_state(dir, name, state, None)
}

/// Comme `save_state`, lisible par le seul propriétaire (0600) : un état qui porte un jeton.
pub(crate) fn save_private_state<T: Serialize>(
    dir: &Path,
    name: &str,
    state: &T,
) -> std::io::Result<()> {
    write_state(dir, name, state, Some(0o600))
}

fn write_state<T: Serialize>(
    dir: &Path,
    name: &str,
    state: &T,
    mode: Option<u32>,
) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    let temporary = dir.join(format!("{name}.tmp"));
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    if let Some(mode) = mode {
        options.mode(mode);
    }
    let mut file = options.open(&temporary)?;
    if let Some(mode) = mode {
        // Un fichier temporaire laissé par un arrêt garde ses droits : on les reprend.
        file.set_permissions(std::fs::Permissions::from_mode(mode))?;
    }
    file.write_all(&serde_json::to_vec(state)?)?;
    file.sync_all()?;
    std::fs::rename(&temporary, dir.join(name))
}
