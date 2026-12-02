//! L'envoi commun aux outils d'import (Apple, VALORANT) : des lots sous les limites de l'API, renvoyés
//! entiers après une coupure, avec des nouveaux essais espacés. Rien de ce qui est affiché ne vient des
//! enregistrements : des nombres et des motifs fixes.

use std::collections::BTreeMap;
use std::time::Duration;

use anyhow::{Result, bail};
use serde_json::Value;

use crate::ingest_client::{IngestClient, IngestFailure};

/// Marge sous la limite de l'API (1 Mo, 500 enregistrements).
pub const MAX_BATCH_BYTES: usize = 900_000;
pub const MAX_BATCH_RECORDS: usize = 500;

/// Ce que l'API a répondu, enregistrement par enregistrement.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Sent {
    pub accepted: u64,
    pub duplicate: u64,
    /// Par motif de l'API.
    pub rejected: BTreeMap<String, u64>,
}

/// Un refus d'authentification ou un droit manquant ne s'arrangera pas en réessayant.
fn is_final(failure: &IngestFailure) -> bool {
    failure.reason == "kind_not_declared" || matches!(failure.status, Some(400..=499))
}

fn describe(failure: &IngestFailure, kind: &str) -> String {
    match (failure.reason, failure.status) {
        ("kind_not_declared", _) => format!("le droit {kind} manque à cette source"),
        (_, Some(401)) => "token refusé".to_owned(),
        (_, Some(status)) => format!("réponse {status} de l'API d'ingestion"),
        (reason, None) => format!("API d'ingestion injoignable ({reason})"),
    }
}

pub struct Uploader {
    client: IngestClient,
    /// Le type envoyé, cité si le droit manque.
    kind: &'static str,
    max_attempts: u32,
    retry_base: Duration,
    batch: Vec<Value>,
    bytes: usize,
    pub sent: Sent,
}

impl Uploader {
    pub fn new(
        client: IngestClient,
        kind: &'static str,
        max_attempts: u32,
        retry_base: Duration,
    ) -> Self {
        Self {
            client,
            kind,
            max_attempts,
            retry_base,
            batch: Vec::with_capacity(MAX_BATCH_RECORDS),
            bytes: 0,
            sent: Sent::default(),
        }
    }

    /// Le lot est renvoyé entier après une coupure : ce qui était écrit revient en `duplicate`.
    pub async fn flush(&mut self) -> Result<()> {
        if self.batch.is_empty() {
            return Ok(());
        }
        let mut attempt = 0;
        let results = loop {
            attempt += 1;
            match self.client.send(&self.batch).await {
                Ok(results) => break results,
                Err(failure) if is_final(&failure) || attempt >= self.max_attempts => {
                    eprintln!(
                        "arrêt : {} accepted, {} duplicate",
                        self.sent.accepted, self.sent.duplicate
                    );
                    bail!(
                        "{} ; relancer l'import : ce qui est déjà passé reviendra en duplicate",
                        describe(&failure, self.kind)
                    );
                }
                Err(_) => {
                    tokio::time::sleep(self.retry_base * 2u32.pow(attempt.min(6) - 1)).await;
                }
            }
        };
        for result in results {
            match result.status.as_str() {
                "accepted" => self.sent.accepted += 1,
                "duplicate" => self.sent.duplicate += 1,
                _ => {
                    let reason = result.reason.unwrap_or_else(|| "unknown".to_owned());
                    *self.sent.rejected.entry(reason).or_default() += 1;
                }
            }
        }
        self.batch.clear();
        self.bytes = 0;
        Ok(())
    }

    /// `size` : la taille du JSON de l'enregistrement, déjà vérifiée sous `MAX_BATCH_BYTES`.
    pub async fn push(&mut self, record: Value, size: usize) -> Result<()> {
        if self.batch.len() == MAX_BATCH_RECORDS || self.bytes + size > MAX_BATCH_BYTES {
            self.flush().await?;
        }
        self.batch.push(record);
        self.bytes += size;
        Ok(())
    }
}
