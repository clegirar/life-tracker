//! L'outil d'import de l'historique de VALORANT, depuis l'export RGPD de Riot
//! (`valorant_match_history_uc.json`, un tableau JSON d'une ligne par partie). Il envoie par l'API
//! d'ingestion, sous la source `valorant`, comme n'importe quelle source : il ne connaît pas la base.
//!
//! Une partie, un enregistrement `valorant.export_match`, de clé `valorant:<game_id>` : celle du
//! connecteur HenrikDev, pour qu'une partie déjà reçue par lui revienne en `duplicate`. La charge utile
//! ne reprend que les champs de `FIELDS`, en texte : un champ ajouté par Riot n'entre jamais au journal
//! par défaut. Rien de ce que l'outil affiche ne vient des lignes : des nombres, des motifs fixes et
//! l'empreinte du fichier.
//!
//! Les raisons de ces choix sont au journal des décisions de l'architecture (2 déc. 2026).

use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Result, anyhow};
use chrono::SecondsFormat;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use crate::import_upload::{MAX_BATCH_BYTES, Uploader};
use crate::ingest_client::{IngestClient, http_client};
use crate::interpreters::valorant_export_time;

pub const KIND: &str = "valorant.export_match";
pub const FILE_NAME: &str = "valorant_match_history_uc.json";

/// Les seuls champs recopiés d'une ligne de l'export, et seulement s'ils sont du texte.
const FIELDS: [&str; 7] = [
    "game_id",
    "game_start_time_utc",
    "game_end_time_utc",
    "game_mode",
    "game_type",
    "game_outcome",
    "realm_id",
];

/// Pourquoi une ligne n'est pas envoyée. Des motifs fixes, seuls à être affichés.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ignored {
    NotAnObject,
    NoGameId,
    NoGameMode,
    /// Début ou fin absent ou illisible : ni heure ni durée.
    UnreadableTime,
    TooLarge,
}

impl Ignored {
    pub fn name(self) -> &'static str {
        match self {
            Self::NotAnObject => "not_an_object",
            Self::NoGameId => "no_game_id",
            Self::NoGameMode => "no_game_mode",
            Self::UnreadableTime => "unreadable_time",
            Self::TooLarge => "too_large",
        }
    }
}

/// L'enveloppe d'une ligne et sa charge utile, la liste blanche seulement. L'heure de l'enveloppe est
/// le début, en UTC, décalage connu (`+00:00`) : l'export donne ses heures en UTC.
pub fn to_record(entry: &Value) -> Result<Value, Ignored> {
    let entry = entry.as_object().ok_or(Ignored::NotAnObject)?;
    let text = |field| {
        entry
            .get(field)
            .and_then(Value::as_str)
            .filter(|t| !t.trim().is_empty())
    };
    let id = text("game_id").ok_or(Ignored::NoGameId)?;
    text("game_mode").ok_or(Ignored::NoGameMode)?;
    let start = text("game_start_time_utc")
        .and_then(valorant_export_time)
        .ok_or(Ignored::UnreadableTime)?;
    text("game_end_time_utc")
        .and_then(valorant_export_time)
        .ok_or(Ignored::UnreadableTime)?;
    let payload: Map<String, Value> = FIELDS
        .iter()
        .filter_map(|field| Some(((*field).to_owned(), Value::from(text(field)?))))
        .collect();
    Ok(json!({
        "key": format!("valorant:{id}"),
        "kind": KIND,
        "schema_version": 1,
        "occurred_at": start.to_rfc3339_opts(SecondsFormat::Secs, false),
        "payload": payload,
    }))
}

pub struct Config {
    pub file: PathBuf,
    pub ingest_url: String,
    pub token: String,
    pub max_attempts: u32,
    pub retry_base: Duration,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub sha256: String,
    /// Les lignes du tableau.
    pub read: u64,
    pub accepted: u64,
    pub duplicate: u64,
    /// Par motif de l'API.
    pub rejected: BTreeMap<String, u64>,
    /// Par motif, seulement des lignes jamais envoyées.
    pub ignored: BTreeMap<&'static str, u64>,
}

/// Le fichier entier : quelques milliers de lignes, moins d'un mégaoctet.
fn read_file(file: &PathBuf) -> Result<Vec<u8>> {
    std::fs::read(file).map_err(|err| match err.kind() {
        ErrorKind::NotFound => anyhow!("fichier absent : {FILE_NAME} attendu"),
        ErrorKind::PermissionDenied => anyhow!("lecture refusée : {FILE_NAME}"),
        _ => anyhow!("lecture impossible : {FILE_NAME}"),
    })
}

/// Lit, envoie. Reprendre après une coupure, c'est relancer : le dédoublonnage du journal remplace tout
/// état local, et le fichier reste monté en lecture seule.
pub async fn run(config: Config) -> Result<Report> {
    let bytes = read_file(&config.file)?;
    let mut report = Report {
        sha256: hex::encode(Sha256::digest(&bytes)),
        ..Report::default()
    };
    // Jamais l'erreur de serde : elle pourrait citer un extrait du fichier.
    let entries: Vec<Value> = serde_json::from_slice(&bytes)
        .map_err(|_| anyhow!("fichier illisible : un tableau JSON est attendu"))?;
    let mut uploader = Uploader::new(
        IngestClient::new(
            http_client()?,
            &config.ingest_url,
            &config.token,
            concat!("valorant-import-", env!("CARGO_PKG_VERSION")),
        ),
        KIND,
        config.max_attempts,
        config.retry_base,
    );
    for entry in &entries {
        report.read += 1;
        let sent = to_record(entry).and_then(|record| {
            let size = record.to_string().len();
            if size > MAX_BATCH_BYTES {
                Err(Ignored::TooLarge)
            } else {
                Ok((record, size))
            }
        });
        match sent {
            Err(reason) => *report.ignored.entry(reason.name()).or_default() += 1,
            Ok((record, size)) => uploader.push(record, size).await?,
        }
    }
    uploader.flush().await?;
    report.accepted = uploader.sent.accepted;
    report.duplicate = uploader.sent.duplicate;
    report.rejected = uploader.sent.rejected;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry() -> Value {
        json!({
            "game_end_time_utc": "2021-06-11 15:17:49",
            "game_id": "5f0c2b9e-0000-4000-8000-000000000001",
            "game_mode": "Matchmaking", "game_outcome": "Loss",
            "game_start_time_utc": "2021-06-11 14:40:09", "game_type": "Unrated",
            "realm_id": "eu", "puuid": "SENSIBLE", "game_mode_id": 7,
        })
    }

    #[test]
    fn a_line_keeps_only_the_whitelist_under_the_key_of_henrikdev() {
        let record = to_record(&entry()).unwrap();
        assert_eq!(
            record,
            json!({
                "key": "valorant:5f0c2b9e-0000-4000-8000-000000000001",
                "kind": KIND, "schema_version": 1,
                "occurred_at": "2021-06-11T14:40:09+00:00",
                "payload": {
                    "game_end_time_utc": "2021-06-11 15:17:49",
                    "game_id": "5f0c2b9e-0000-4000-8000-000000000001",
                    "game_mode": "Matchmaking", "game_outcome": "Loss",
                    "game_start_time_utc": "2021-06-11 14:40:09", "game_type": "Unrated",
                    "realm_id": "eu",
                },
            })
        );
    }

    #[test]
    fn a_line_without_what_is_needed_is_ignored_with_a_fixed_reason() {
        let without = |field: &str, value: Value| {
            let mut entry = entry();
            entry[field] = value;
            to_record(&entry).unwrap_err()
        };
        assert_eq!(to_record(&json!([1])).unwrap_err(), Ignored::NotAnObject);
        assert_eq!(without("game_id", Value::Null), Ignored::NoGameId);
        assert_eq!(without("game_id", json!(" ")), Ignored::NoGameId);
        assert_eq!(without("game_mode", json!(3)), Ignored::NoGameMode);
        assert_eq!(
            without("game_start_time_utc", json!("11/06/2021")),
            Ignored::UnreadableTime
        );
        assert_eq!(
            without("game_end_time_utc", Value::Null),
            Ignored::UnreadableTime
        );
        // Un champ facultatif qui n'est pas du texte n'est pas recopié.
        let mut entry = entry();
        entry["game_outcome"] = json!({"x": 1});
        assert!(
            to_record(&entry).unwrap()["payload"]
                .get("game_outcome")
                .is_none()
        );
    }
}
