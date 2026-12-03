//! Le connecteur ListenBrainz, la source de la musique en direct depuis le 3 déc. 2026, à la place de
//! Last.fm (voir `docs/chantiers.md`, « ListenBrainz »). FastScrobbler y envoie mes écoutes ; l'API
//! publique les rend sans token, le token utilisateur (facultatif, sans échéance) n'élargit que les
//! limites d'appels. Lecture seule, en tirage, toutes les 5 min.
//!
//! `GET /1/user/{user}/listens` rend les écoutes de la plus récente à la plus ancienne ; `max_ts`
//! (exclusif) fait reculer d'une page. Le premier passage lit tout l'historique ; les suivants,
//! jusqu'à 48 h avant le curseur, pour rattraper une écoute enregistrée en retard. Chaque écoute part
//! telle que renvoyée, sans le nom du compte, sous la clé `<listened_at>:<recording_msid>` : la
//! relire ne donne qu'un `duplicate`, même après la perte de l'état.
//!
//! Le nom d'utilisateur figure dans l'URL de chaque appel : jamais d'URL ni d'erreur de reqwest dans
//! les logs, ni d'artiste ou de titre. Seulement des nombres et des motifs fixes.

use std::path::PathBuf;
use std::time::Duration;

use chrono::{DateTime, SecondsFormat, Utc};
use reqwest::header::{ACCEPT, AUTHORIZATION, HeaderMap};
use reqwest::{Client, StatusCode, Url};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::sync::watch;
use tracing::{error, info, warn};

use super::{backoff, load_state, rate_limit_wait, report_status, save_state};
use crate::ingest_client::network_reason;
use crate::ingest_client::{IngestClient, IngestFailure, RecordOutcome, http_client};
use crate::source_status::{Reason, SourceStatus, State as Health};

pub const DEFAULT_LISTENBRAINZ_URL: &str = "https://api.listenbrainz.org";
const STATE_FILE: &str = "listenbrainz-state.json";
/// Écoutes par page : le maximum de l'API est plus haut, 100 reste un lot modeste.
const PAGE_SIZE: u32 = 100;
/// Chaque passage relit les 48 h avant le curseur : FastScrobbler enregistre parfois en retard.
const OVERLAP_SECONDS: i64 = 48 * 3600;
/// Sans `X-RateLimit-Reset-In` sur un 429 : ce qu'une limite met à retomber.
const DEFAULT_RATE_LIMIT_DELAY: Duration = Duration::from_secs(300);
/// Un quota épuisé qui se rouvre avant cette attente : la page suivante l'attend. Au-delà, le passage
/// s'arrête là, et le suivant reprendra.
const MAX_QUOTA_WAIT: Duration = Duration::from_secs(60);

pub struct Config {
    pub ingest_url: String,
    /// Le token de la source `listenbrainz`.
    pub token: String,
    /// Le nom du compte ListenBrainz.
    pub user: String,
    /// Le token utilisateur de ListenBrainz, facultatif.
    pub api_token: Option<String>,
    pub url: String,
    pub interval: Duration,
    pub state_dir: PathBuf,
    /// Entre deux pages.
    pub pause: Duration,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ServiceError {
    /// Utilisateur inconnu (404) ou token refusé (401) : il faut corriger la configuration.
    KeyRejected {
        status: u16,
    },
    RateLimited {
        retry_after: Duration,
    },
    /// Réponse d'erreur : son statut, jamais son corps.
    Failed {
        status: u16,
    },
    /// Rien d'exploitable : coupure, délai dépassé, réponse illisible.
    Unavailable {
        reason: &'static str,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub enum TickError {
    Service(ServiceError),
    /// L'API d'ingestion n'a pas accusé réception : le curseur n'avance pas.
    Ingest {
        reason: &'static str,
        status: Option<u16>,
    },
    State,
}

impl From<ServiceError> for TickError {
    fn from(err: ServiceError) -> Self {
        Self::Service(err)
    }
}

impl From<IngestFailure> for TickError {
    fn from(failure: IngestFailure) -> Self {
        Self::Ingest {
            reason: failure.reason,
            status: failure.status,
        }
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct TickReport {
    /// Pages non vides reçues.
    pub pages: u32,
    pub accepted: u32,
    pub duplicate: u32,
    pub rejected: u32,
    /// Écoutes sans `listened_at` entier ni `recording_msid` texte : jamais envoyées.
    pub ignored: u32,
    /// Le passage s'est arrêté avant la borne (quota épuisé pour longtemps, page sans heure
    /// lisible) : le curseur n'a pas avancé, le passage suivant relit la même fenêtre.
    pub interrupted: bool,
}

impl TickReport {
    fn count(&mut self, outcome: RecordOutcome) {
        match outcome {
            RecordOutcome::Accepted => self.accepted += 1,
            RecordOutcome::Duplicate => self.duplicate += 1,
            RecordOutcome::Rejected => {
                self.rejected += 1;
                warn!("listenbrainz listen rejected, set aside");
            }
        }
    }
}

// ─── L'enveloppe ─────────────────────────────────────────────────────────────

/// Une écoute prête à partir, avec son heure.
struct Listen {
    listened_at: i64,
    record: Value,
}

fn listen(raw: &Value) -> Option<Listen> {
    let listened_at = raw.get("listened_at")?.as_i64()?;
    let at = DateTime::from_timestamp(listened_at, 0)?;
    let msid = raw
        .get("recording_msid")?
        .as_str()
        .filter(|m| !m.is_empty())?;
    let mut payload = raw.as_object()?.clone();
    // Le compte est dans la configuration, pas dans chaque écoute.
    payload.remove("user_name");
    payload.remove("user_id");
    Some(Listen {
        listened_at,
        record: json!({
            "key": format!("{listened_at}:{msid}"),
            "kind": "listenbrainz.listen",
            "schema_version": 1,
            // `Z` : ListenBrainz ne donne que des secondes UTC.
            "occurred_at": at.to_rfc3339_opts(SecondsFormat::Secs, true),
            "payload": payload,
        }),
    })
}

/// L'enveloppe d'une écoute, `None` si elle est ignorée. Publique pour tester le contrat.
pub fn listen_record(raw: &Value) -> Option<Value> {
    listen(raw).map(|l| l.record)
}

// ─── Le client de ListenBrainz ───────────────────────────────────────────────

/// Une page d'écoutes, et ce que disent les en-têtes du quota.
struct Page {
    listens: Vec<Value>,
    remaining: Option<u64>,
    reset_in: Option<Duration>,
}

fn header_number(headers: &HeaderMap, name: &str) -> Option<u64> {
    headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.trim().parse().ok())
}

fn reset_in(headers: &HeaderMap) -> Option<Duration> {
    header_number(headers, "x-ratelimit-reset-in").map(Duration::from_secs)
}

struct ListenBrainz {
    http: Client,
    listens_url: Url,
    api_token: Option<String>,
}

impl ListenBrainz {
    fn new(http: Client, url: &str, user: &str, api_token: Option<String>) -> anyhow::Result<Self> {
        let mut listens_url = Url::parse(url.trim_end_matches('/'))
            .map_err(|_| anyhow::anyhow!("LISTENBRAINZ_API_URL illisible"))?;
        listens_url
            .path_segments_mut()
            .map_err(|()| anyhow::anyhow!("LISTENBRAINZ_API_URL illisible"))?
            .pop_if_empty()
            .extend(["1", "user", user, "listens"]);
        Ok(Self {
            http,
            listens_url,
            api_token,
        })
    }

    async fn page(&self, max_ts: Option<i64>) -> Result<Page, ServiceError> {
        let mut request = self
            .http
            .get(self.listens_url.clone())
            .query(&[("count", PAGE_SIZE.to_string())])
            .header(ACCEPT, "application/json");
        if let Some(max_ts) = max_ts {
            request = request.query(&[("max_ts", max_ts.to_string())]);
        }
        if let Some(token) = &self.api_token {
            request = request.header(AUTHORIZATION, format!("Token {token}"));
        }
        let response = request
            .send()
            .await
            .map_err(|err| ServiceError::Unavailable {
                reason: network_reason(&err),
            })?;
        let status = response.status();
        let headers = response.headers().clone();
        if status == StatusCode::TOO_MANY_REQUESTS {
            return Err(ServiceError::RateLimited {
                retry_after: reset_in(&headers).unwrap_or(DEFAULT_RATE_LIMIT_DELAY),
            });
        }
        if matches!(status, StatusCode::UNAUTHORIZED | StatusCode::NOT_FOUND) {
            return Err(ServiceError::KeyRejected {
                status: status.as_u16(),
            });
        }
        if !status.is_success() {
            return Err(ServiceError::Failed {
                status: status.as_u16(),
            });
        }
        let body: Value = response
            .json()
            .await
            .map_err(|_| ServiceError::Unavailable { reason: "body" })?;
        let listens = body
            .pointer("/payload/listens")
            .and_then(Value::as_array)
            .ok_or(ServiceError::Unavailable { reason: "shape" })?
            .clone();
        Ok(Page {
            listens,
            remaining: header_number(&headers, "x-ratelimit-remaining"),
            reset_in: reset_in(&headers),
        })
    }
}

// ─── Le connecteur ───────────────────────────────────────────────────────────

/// Ce qui survit à un redémarrage. Le perdre ne coûte qu'une relecture de l'historique, en
/// `duplicate`.
#[derive(Debug, Default, Deserialize, Serialize)]
struct State {
    /// La plus récente écoute reçue par l'API d'ingestion (`listened_at`, secondes UTC), à la fin
    /// d'un passage complet : tout ce qui est plus ancien a été reçu.
    cursor: Option<i64>,
    /// Le dernier passage réussi.
    last_pass_at: Option<DateTime<Utc>>,
}

/// L'état rapporté pour la page d'état après un passage en échec (`ok` sinon). Un utilisateur inconnu
/// ou un token refusé demandent une action ; le reste passe seul. Un état qui ne s'écrit plus sur
/// disque n'a pas de code à lui : `service_unavailable`, le connecteur est en panne.
pub fn failure_status(error: &TickError) -> SourceStatus {
    let (state, reason) = match error {
        TickError::Service(ServiceError::KeyRejected { .. }) => {
            (Health::ActionRequired, Reason::KeyRejected)
        }
        TickError::Service(ServiceError::RateLimited { .. }) => {
            (Health::Error, Reason::RateLimited)
        }
        TickError::Service(_) | TickError::State => (Health::Error, Reason::ServiceUnavailable),
        TickError::Ingest { .. } => (Health::Error, Reason::IngestFailed),
    };
    SourceStatus::failed(state, reason)
}

pub fn retry_delay(failures: u32, error: &TickError) -> Duration {
    match error {
        TickError::Service(ServiceError::RateLimited { retry_after }) => {
            rate_limit_wait(*retry_after)
        }
        _ => backoff(failures),
    }
}

/// Le motif de log d'un échec : jamais de secret ni de donnée.
fn log_failure(error: &TickError, failures: u32) {
    match error {
        TickError::Service(ServiceError::KeyRejected { status }) => {
            error!(
                status,
                failures, "listenbrainz user unknown or token refused"
            );
        }
        TickError::Service(ServiceError::RateLimited { retry_after }) => {
            info!(
                retry_after_s = retry_after.as_secs(),
                "listenbrainz rate limit, waiting"
            );
        }
        TickError::Service(ServiceError::Failed { status }) => {
            warn!(status, failures, "listenbrainz refused");
        }
        TickError::Service(ServiceError::Unavailable { reason }) => {
            warn!(reason, failures, "listenbrainz unavailable");
        }
        TickError::Ingest { reason, status } => {
            error!(
                reason,
                status, failures, "listenbrainz ingestion unavailable"
            );
        }
        TickError::State => error!(failures, "listenbrainz state not saved"),
    }
}

pub struct Collector {
    config: Config,
    listenbrainz: ListenBrainz,
    ingest: IngestClient,
    state: State,
    /// Passages en échec d'affilée, pour espacer les essais.
    failures: u32,
}

impl Collector {
    pub fn new(config: Config) -> anyhow::Result<Self> {
        let http = http_client()?;
        let state = load_state(&config.state_dir, STATE_FILE)?;
        let listenbrainz = ListenBrainz::new(
            http.clone(),
            &config.url,
            &config.user,
            config.api_token.clone(),
        )?;
        let ingest = IngestClient::new(
            http,
            &config.ingest_url,
            &config.token,
            concat!("collector-", env!("CARGO_PKG_VERSION")),
        );
        Ok(Self {
            config,
            listenbrainz,
            ingest,
            state,
            failures: 0,
        })
    }

    /// La plus récente écoute reçue.
    pub fn cursor(&self) -> Option<i64> {
        self.state.cursor
    }

    /// Le dernier passage réussi.
    pub fn last_pass_at(&self) -> Option<DateTime<Utc>> {
        self.state.last_pass_at
    }

    fn save(&self) -> Result<(), TickError> {
        save_state(&self.config.state_dir, STATE_FILE, &self.state).map_err(|_| TickError::State)
    }

    /// Envoie les écoutes d'une page qui ne sont pas plus anciennes que `bound` et enregistre l'état ;
    /// renvoie la plus récente reçue (acceptée ou en double).
    async fn store_page(
        &mut self,
        listens: &[Value],
        bound: Option<i64>,
        report: &mut TickReport,
    ) -> Result<Option<i64>, TickError> {
        let mut fresh = Vec::new();
        for raw in listens {
            match listen(raw) {
                None => report.ignored += 1,
                Some(l) if bound.is_some_and(|b| l.listened_at < b) => {}
                Some(l) => fresh.push(l),
            }
        }
        if fresh.is_empty() {
            return Ok(None);
        }
        let records: Vec<Value> = fresh.iter().map(|l| l.record.clone()).collect();
        let results = self.ingest.send(&records).await?;
        let mut newest = None;
        for (listen, result) in fresh.iter().zip(&results) {
            let outcome = RecordOutcome::of(result);
            report.count(outcome);
            if outcome != RecordOutcome::Rejected {
                newest = newest.max(Some(listen.listened_at));
            }
        }
        self.save()?;
        Ok(newest)
    }

    /// Un passage : de la page la plus récente vers le passé, jusqu'à une page vide ou une page qui
    /// passe sous la borne (le curseur moins 48 h ; sans curseur, tout l'historique). Le signal de vie
    /// part après la première réponse de ListenBrainz : un utilisateur inconnu n'en envoie aucun, et
    /// le seuil de silence de la source alerte.
    ///
    /// Le curseur n'avance qu'à la fin d'un passage complet (page vide ou borne franchie) : les pages
    /// vont vers le passé, un passage interrompu (erreur, quota épuisé pour longtemps) laisserait
    /// sinon un trou sous la nouvelle borne. Le suivant relit la même fenêtre, en `duplicate`. Une
    /// page dont la plus ancienne écoute n'est pas avant la précédente `max_ts` est une API qui ne
    /// recule plus : `service_unavailable`, plutôt qu'une boucle sans fin.
    pub async fn tick(&mut self) -> Result<TickReport, TickError> {
        let mut report = TickReport::default();
        let now = Utc::now();
        let bound = self.state.cursor.map(|c| c - OVERLAP_SECONDS);
        let mut newest = None;
        let mut max_ts = None;
        let mut wait = None;
        let complete = loop {
            if let Some(wait) = wait {
                tokio::time::sleep(wait).await;
            }
            let page = self.listenbrainz.page(max_ts).await?;
            if max_ts.is_none() {
                self.ingest.heartbeat().await?;
            }
            if page.listens.is_empty() {
                break true;
            }
            report.pages += 1;
            let oldest = page
                .listens
                .iter()
                .filter_map(|l| l.get("listened_at").and_then(Value::as_i64))
                .min();
            if let (Some(oldest), Some(max_ts)) = (oldest, max_ts)
                && oldest >= max_ts
            {
                return Err(ServiceError::Unavailable { reason: "order" }.into());
            }
            newest = newest.max(self.store_page(&page.listens, bound, &mut report).await?);
            // Sans heure lisible, la page suivante ne se désigne pas : le passage s'arrête là.
            let Some(oldest) = oldest else { break false };
            if bound.is_some_and(|b| oldest < b) {
                break true;
            }
            max_ts = Some(oldest);
            wait = Some(self.config.pause);
            if page.remaining == Some(0) {
                match page.reset_in.filter(|r| *r < MAX_QUOTA_WAIT) {
                    Some(reset_in) => wait = Some(reset_in.max(self.config.pause)),
                    None => break false,
                }
            }
        };
        if complete {
            self.state.cursor = self.state.cursor.max(newest);
        }
        report.interrupted = !complete;
        self.state.last_pass_at = Some(now);
        // Toujours réécrit : la date du fichier sert au contrôle de santé du conteneur.
        self.save()?;
        Ok(report)
    }

    /// Un passage, son journal et son état rapporté ; renvoie le délai avant le suivant. Le rapport
    /// d'état vient après le passage et n'en change ni le résultat ni le signal de vie.
    pub async fn pass(&mut self) -> Duration {
        let (delay, mut status) = match self.tick().await {
            Ok(report) => {
                self.failures = 0;
                info!(
                    pages = report.pages,
                    accepted = report.accepted,
                    duplicate = report.duplicate,
                    rejected = report.rejected,
                    ignored = report.ignored,
                    interrupted = report.interrupted,
                    "listenbrainz pass completed"
                );
                (self.config.interval, SourceStatus::ok())
            }
            Err(err) => {
                self.failures += 1;
                log_failure(&err, self.failures);
                (retry_delay(self.failures, &err), failure_status(&err))
            }
        };
        status.last_collected_at = self.state.last_pass_at;
        report_status(&self.ingest, status, delay, "listenbrainz").await;
        delay
    }

    /// Jusqu'à l'arrêt demandé, comme les autres connecteurs : aucune erreur ne l'arrête.
    pub async fn run(mut self, mut stop: watch::Receiver<bool>) {
        while !*stop.borrow() {
            let delay = self.pass().await;
            tokio::select! {
                _ = tokio::time::sleep(delay) => {}
                _ = stop.changed() => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_listen_keeps_its_payload_without_the_account() {
        let raw = json!({
            "listened_at": 1000, "inserted_at": 1060, "recording_msid": "m-1",
            "track_metadata": {"artist_name": "A", "track_name": "T"},
            "user_name": "u", "user_id": 7,
        });
        let record = listen_record(&raw).unwrap();
        assert_eq!(record["key"], "1000:m-1");
        assert_eq!(record["occurred_at"], "1970-01-01T00:16:40Z");
        let mut expected = raw.clone();
        expected.as_object_mut().unwrap().remove("user_name");
        expected.as_object_mut().unwrap().remove("user_id");
        assert_eq!(record["payload"], expected);
    }

    #[test]
    fn a_listen_without_time_or_msid_is_ignored() {
        for raw in [
            json!({"listened_at": "1000", "recording_msid": "m"}),
            json!({"recording_msid": "m"}),
            json!({"listened_at": 1000}),
            json!({"listened_at": 1000, "recording_msid": 5}),
            json!({"listened_at": 1000, "recording_msid": ""}),
        ] {
            assert_eq!(listen_record(&raw), None, "{raw}");
        }
    }

    #[test]
    fn statuses() {
        let status = |error| {
            let s = failure_status(&error);
            assert!(s.is_consistent());
            (s.state, s.reason.unwrap())
        };
        for code in [401, 404] {
            assert_eq!(
                status(TickError::Service(ServiceError::KeyRejected {
                    status: code
                })),
                (Health::ActionRequired, Reason::KeyRejected)
            );
        }
        assert_eq!(
            status(TickError::Service(ServiceError::RateLimited {
                retry_after: Duration::from_secs(1)
            })),
            (Health::Error, Reason::RateLimited)
        );
        for other in [
            TickError::Service(ServiceError::Failed { status: 500 }),
            TickError::Service(ServiceError::Unavailable { reason: "timeout" }),
            TickError::State,
        ] {
            assert_eq!(status(other), (Health::Error, Reason::ServiceUnavailable));
        }
        assert_eq!(
            status(TickError::Ingest {
                reason: "connect",
                status: None
            }),
            (Health::Error, Reason::IngestFailed)
        );
    }
}
