//! ListenBrainz de bout en bout, sans aucun réseau extérieur : le connecteur contre un ListenBrainz
//! simulé et la vraie API d'ingestion. Les réponses suivent la structure relevée sur l'API publique le
//! 3 déc. 2026 (voir `docs/chantiers.md`, « ListenBrainz ») ; l'utilisateur, les tokens, les artistes,
//! les titres et les identifiants sont fictifs.

mod common;
use axum::Router;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use chrono::{DateTime, Utc};
use common::*;
use life_tracker::collector::listenbrainz::{
    self, Collector, Config, ServiceError, TickError, TickReport,
};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const USER: &str = "utilisateur-sentinelle";
const API_TOKEN: &str = "jeton-listenbrainz-sentinelle";
const ARTIST: &str = "Artiste Sentinelle";
const HOUR: i64 = 3600;

/// L'écoute fictive de `tests/fixtures/listenbrainz/`, à l'heure et à l'identifiant donnés.
fn listen(listened_at: i64, msid: &str) -> Value {
    let mut listen = read_json(&repo_path(
        "backend/tests/fixtures/listenbrainz/listen.json",
    ));
    listen["listened_at"] = json!(listened_at);
    listen["inserted_at"] = json!(listened_at + 60);
    listen["recording_msid"] = json!(msid);
    listen
}

fn msid(n: usize) -> String {
    format!("00000000-0000-4000-8000-{n:012}")
}

/// `n` écoutes, de `newest` vers le passé, une toutes les `every` secondes.
fn history(newest: i64, n: usize, every: i64) -> Vec<Value> {
    (0..n)
        .map(|i| listen(newest - every * i as i64, &msid(i)))
        .collect()
}

// ─── Le ListenBrainz simulé ──────────────────────────────────────────────────

/// Un appel reçu : `max_ts` et l'en-tête `Authorization`.
#[derive(Clone, Debug)]
struct Call {
    max_ts: Option<i64>,
    authorization: Option<String>,
}

#[derive(Default)]
struct Data {
    listens: Vec<Value>,
    /// Statut des réponses : 200, ou une erreur.
    status: u16,
    /// `X-RateLimit-Remaining` et `X-RateLimit-Reset-In` de chaque réponse.
    remaining: Option<u32>,
    reset_in: Option<u64>,
    calls: Vec<Call>,
    /// À partir de cet appel (compté depuis 1), une erreur 500.
    fail_from_call: Option<usize>,
    /// Une API qui ne recule plus : `max_ts` sans effet.
    ignore_max_ts: bool,
}

#[derive(Clone)]
struct Fake {
    url: String,
    data: Arc<Mutex<Data>>,
}

async fn listens(
    State(fake): State<Fake>,
    Path(user): Path<String>,
    Query(query): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    assert_eq!(user, USER);
    assert_eq!(query["count"], "100");
    let max_ts = query.get("max_ts").map(|ts| ts.parse::<i64>().unwrap());
    let mut data = fake.data.lock().unwrap();
    data.calls.push(Call {
        max_ts,
        authorization: headers
            .get("authorization")
            .map(|v| v.to_str().unwrap().to_owned()),
    });
    let mut limits = Vec::new();
    if let Some(remaining) = data.remaining {
        limits.push(("x-ratelimit-remaining", remaining.to_string()));
    }
    if let Some(reset_in) = data.reset_in {
        limits.push(("x-ratelimit-reset-in", reset_in.to_string()));
    }
    let failing = data.fail_from_call.is_some_and(|n| data.calls.len() >= n);
    let max_ts = max_ts.filter(|_| !data.ignore_max_ts);
    let mut response = match if failing { 500 } else { data.status } {
        200 => {
            let mut page: Vec<Value> = data
                .listens
                .iter()
                // Une écoute sans heure entière n'est rendue qu'en première page.
                .filter(|l| match (max_ts, l["listened_at"].as_i64()) {
                    (Some(max), Some(at)) => at < max,
                    (Some(_), None) => false,
                    (None, _) => true,
                })
                .cloned()
                .collect();
            page.sort_by_key(|l| std::cmp::Reverse(l["listened_at"].as_i64()));
            page.truncate(100);
            axum::Json(json!({"payload": {
                "count": page.len(), "latest_listen_ts": 1, "oldest_listen_ts": 1,
                "user_id": USER, "listens": page,
            }}))
            .into_response()
        }
        404 => (
            StatusCode::NOT_FOUND,
            axum::Json(json!({"code": 404, "error": "Cannot find user"})),
        )
            .into_response(),
        other => (StatusCode::from_u16(other).unwrap(), "erreur").into_response(),
    };
    for (name, value) in limits {
        response.headers_mut().insert(name, value.parse().unwrap());
    }
    response
}

impl Fake {
    async fn start() -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let fake = Self {
            url: format!("http://{}", listener.local_addr().unwrap()),
            data: Arc::new(Mutex::new(Data {
                status: 200,
                ..Data::default()
            })),
        };
        let app = Router::new()
            .route("/1/user/{user}/listens", get(listens))
            .with_state(fake.clone());
        tokio::spawn(async move { axum::serve(listener, app).await });
        fake
    }

    fn with<T>(&self, change: impl FnOnce(&mut Data) -> T) -> T {
        change(&mut self.data.lock().unwrap())
    }

    /// Les appels reçus depuis le dernier appel.
    fn calls(&self) -> Vec<Call> {
        self.with(|d| std::mem::take(&mut d.calls))
    }
}

// ─── Le banc : base, API d'ingestion, connecteur ─────────────────────────────

struct Bench {
    db: TestDb,
    base: String,
    token: String,
    state_dir: PathBuf,
}

impl Drop for Bench {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.state_dir);
    }
}

impl Bench {
    async fn new() -> Self {
        let db = TestDb::new().await;
        let (_, token) = db.source("listenbrainz", &["listenbrainz.listen"]).await;
        let base = serve(db.app.clone()).await;
        let state_dir = std::env::temp_dir().join(unique_name());
        std::fs::create_dir_all(&state_dir).unwrap();
        Self {
            db,
            base,
            token,
            state_dir,
        }
    }

    fn config(&self, fake: &Fake, api_token: Option<&str>) -> Config {
        Config {
            ingest_url: self.base.clone(),
            token: self.token.clone(),
            user: USER.to_owned(),
            api_token: api_token.map(str::to_owned),
            url: fake.url.clone(),
            interval: Duration::from_secs(300),
            state_dir: self.state_dir.clone(),
            pause: Duration::ZERO,
        }
    }

    fn collector(&self, fake: &Fake) -> Collector {
        Collector::new(self.config(fake, None)).unwrap()
    }

    fn state_path(&self) -> PathBuf {
        self.state_dir.join("listenbrainz-state.json")
    }

    async fn journal(&self) -> i64 {
        self.db
            .count("SELECT count(*) FROM core.records WHERE kind = 'listenbrainz.listen'")
            .await
    }

    async fn keys(&self) -> Vec<String> {
        sqlx::query_scalar(
            "SELECT key FROM core.records WHERE kind = 'listenbrainz.listen' ORDER BY key",
        )
        .fetch_all(&self.db.app)
        .await
        .unwrap()
    }

    async fn last_seen(&self) -> Option<DateTime<Utc>> {
        sqlx::query_scalar("SELECT last_seen_at FROM core.sources WHERE name = 'listenbrainz'")
            .fetch_one(&self.db.app)
            .await
            .unwrap()
    }

    async fn status(&self) -> Option<Value> {
        let text: Option<String> =
            sqlx::query_scalar("SELECT status::text FROM core.sources WHERE name = 'listenbrainz'")
                .fetch_one(&self.db.app)
                .await
                .unwrap();
        text.map(|t| serde_json::from_str(&t).unwrap())
    }
}

#[tokio::test]
async fn the_first_pass_takes_the_whole_history() {
    let bench = Bench::new().await;
    let fake = Fake::start().await;
    let newest = Utc::now().timestamp() - HOUR;
    fake.with(|d| d.listens = history(newest, 220, 600));
    let mut collector = bench.collector(&fake);
    let report = collector.tick().await.unwrap();
    assert_eq!(
        (
            report.accepted,
            report.duplicate,
            report.rejected,
            report.ignored
        ),
        (220, 0, 0, 0)
    );
    assert_eq!(bench.journal().await, 220);
    let keys = bench.keys().await;
    assert!(keys.contains(&format!("{newest}:{}", msid(0))), "{keys:?}");
    assert!(keys.contains(&format!("{}:{}", newest - 600 * 219, msid(219))));

    let leaked = bench
        .db
        .count(
            "SELECT count(*) FROM core.records WHERE kind = 'listenbrainz.listen'
             AND (payload ? 'user_name' OR payload ? 'user_id')",
        )
        .await;
    assert_eq!(leaked, 0, "ni user_name ni user_id au journal");
    let occurred: DateTime<Utc> =
        sqlx::query_scalar("SELECT occurred_at FROM core.records WHERE key = $1")
            .bind(format!("{newest}:{}", msid(0)))
            .fetch_one(&bench.db.app)
            .await
            .unwrap();
    assert_eq!(occurred.timestamp(), newest);

    // Trois pages pleines ou non, puis une page vide : `max_ts` descend à chaque appel.
    let calls = fake.calls();
    assert_eq!(calls.len(), 4, "{calls:?}");
    assert_eq!(calls[0].max_ts, None);
    let bounds: Vec<i64> = calls[1..].iter().map(|c| c.max_ts.unwrap()).collect();
    assert_eq!(
        bounds,
        [newest - 600 * 99, newest - 600 * 199, newest - 600 * 219]
    );
    assert_eq!(collector.cursor(), Some(newest));
    assert!(collector.last_pass_at().is_some());
    assert!(bench.state_path().exists());
    assert!(bench.last_seen().await.is_some(), "un signal de vie");

    // Relancé, rien ne part en double.
    let report = collector.tick().await.unwrap();
    assert_eq!((report.accepted, report.rejected), (0, 0));
    assert_eq!(bench.journal().await, 220);
}

#[tokio::test]
async fn a_late_listen_is_caught_up() {
    let bench = Bench::new().await;
    let fake = Fake::start().await;
    let newest = Utc::now().timestamp() - HOUR;
    // 200 écoutes, une toutes les 20 min : un peu plus de 66 h.
    fake.with(|d| d.listens = history(newest, 200, 1200));
    let mut collector = bench.collector(&fake);
    collector.tick().await.unwrap();
    assert_eq!(bench.journal().await, 200);
    fake.calls();

    // Une écoute jouée deux heures avant la dernière, enregistrée en retard.
    let late = newest - 2 * HOUR + 30;
    fake.with(|d| d.listens.push(listen(late, &msid(9999))));
    let report = collector.tick().await.unwrap();
    assert_eq!(report.accepted, 1);
    assert_eq!(bench.journal().await, 201);
    assert!(
        bench
            .keys()
            .await
            .contains(&format!("{late}:{}", msid(9999)))
    );
    // Les écoutes des 48 h avant le curseur reviennent en `duplicate` ; les plus anciennes ne
    // partent pas.
    let window = (0..200)
        .filter(|i| newest - 1200 * i >= newest - 48 * HOUR)
        .count();
    assert_eq!(report.duplicate as usize, window);
    let calls = fake.calls();
    assert!(calls.len() >= 2, "{calls:?}");
    for call in &calls {
        if let Some(max_ts) = call.max_ts {
            assert!(max_ts >= newest - 48 * HOUR, "{calls:?}");
        }
    }
    assert_eq!(collector.cursor(), Some(newest));
}

#[tokio::test]
async fn the_api_token_is_sent_only_when_given() {
    let bench = Bench::new().await;
    let fake = Fake::start().await;
    fake.with(|d| d.listens = history(Utc::now().timestamp() - HOUR, 3, 600));
    Collector::new(bench.config(&fake, Some("x")))
        .unwrap()
        .tick()
        .await
        .unwrap();
    let calls = fake.calls();
    assert!(!calls.is_empty());
    for call in &calls {
        assert_eq!(call.authorization.as_deref(), Some("Token x"));
    }
    std::fs::remove_file(bench.state_path()).unwrap();
    bench.collector(&fake).tick().await.unwrap();
    let calls = fake.calls();
    assert!(!calls.is_empty());
    for call in &calls {
        assert_eq!(call.authorization, None);
    }
}

#[tokio::test]
async fn an_unknown_user_asks_for_action() {
    let bench = Bench::new().await;
    let fake = Fake::start().await;
    fake.with(|d| d.status = 404);
    let mut collector = bench.collector(&fake);
    assert_eq!(
        collector.tick().await.unwrap_err(),
        TickError::Service(ServiceError::KeyRejected { status: 404 })
    );
    let before = Utc::now();
    assert_eq!(collector.pass().await, Duration::from_secs(60));
    let state = bench.status().await.unwrap();
    assert_eq!(
        (&state["state"], &state["reason"]),
        (&json!("action_required"), &json!("key_rejected"))
    );
    let next: DateTime<Utc> = state["next_run_at"].as_str().unwrap().parse().unwrap();
    assert!(next > before);
    assert_eq!(state["last_collected_at"], Value::Null);
    assert_eq!(
        bench.last_seen().await,
        None,
        "le seuil de silence alertera"
    );

    // Un token refusé : de même.
    fake.with(|d| d.status = 401);
    assert_eq!(
        collector.tick().await.unwrap_err(),
        TickError::Service(ServiceError::KeyRejected { status: 401 })
    );

    // L'utilisateur corrigé : tout repart, et l'état revient à `ok`.
    fake.with(|d| {
        d.status = 200;
        d.listens = history(Utc::now().timestamp() - HOUR, 2, 600);
    });
    collector.pass().await;
    let state = bench.status().await.unwrap();
    assert_eq!(state["state"], "ok");
    assert!(state["last_collected_at"].is_string());
    assert!(bench.last_seen().await.is_some());
}

#[tokio::test]
async fn a_rate_limit_waits_what_it_is_told() {
    let bench = Bench::new().await;
    let fake = Fake::start().await;
    fake.with(|d| {
        d.status = 429;
        d.remaining = Some(0);
        d.reset_in = Some(30);
    });
    let mut collector = bench.collector(&fake);
    assert_eq!(
        collector.tick().await.unwrap_err(),
        TickError::Service(ServiceError::RateLimited {
            retry_after: Duration::from_secs(30)
        })
    );
    let before = Utc::now();
    assert_eq!(collector.pass().await, Duration::from_secs(30));
    let state = bench.status().await.unwrap();
    assert_eq!(
        (&state["state"], &state["reason"]),
        (&json!("error"), &json!("rate_limited"))
    );
    let next: DateTime<Utc> = state["next_run_at"].as_str().unwrap().parse().unwrap();
    let wait = (next - before).num_seconds();
    assert!((28..=32).contains(&wait), "{wait}");

    // Sans délai annoncé : 300 s.
    fake.with(|d| d.reset_in = None);
    assert_eq!(collector.pass().await, Duration::from_secs(300));
}

#[tokio::test]
async fn a_spent_quota_waits_briefly_or_ends_the_pass() {
    let bench = Bench::new().await;
    let fake = Fake::start().await;
    let newest = Utc::now().timestamp() - HOUR;
    fake.with(|d| {
        d.listens = history(newest, 150, 600);
        d.remaining = Some(0);
        d.reset_in = Some(1);
    });
    let mut collector = bench.collector(&fake);
    let started = Instant::now();
    let report = collector.tick().await.unwrap();
    assert_eq!(report.accepted, 150, "la page suivante après une seconde");
    assert!(started.elapsed() >= Duration::from_secs(1));

    assert!(!report.interrupted);

    // Une attente d'une minute ou plus : le passage s'arrête là, réussi, sans avancer le curseur.
    std::fs::remove_file(bench.state_path()).unwrap();
    fake.with(|d| d.reset_in = Some(120));
    fake.calls();
    let mut collector = Collector::new(bench.config(&fake, None)).unwrap();
    let report = collector.tick().await.unwrap();
    assert_eq!(fake.calls().len(), 1);
    assert_eq!((report.pages, report.duplicate), (1, 100));
    assert!(report.interrupted);
    assert_eq!(collector.cursor(), None);
    assert!(collector.last_pass_at().is_some());

    // Le quota rouvert : le passage suivant relit tout l'historique.
    fake.with(|d| d.remaining = None);
    let report = collector.tick().await.unwrap();
    assert_eq!((report.duplicate, report.interrupted), (150, false));
    assert_eq!(collector.cursor(), Some(newest));
}

#[tokio::test]
async fn an_interrupted_first_pass_takes_the_rest_next_time() {
    let bench = Bench::new().await;
    let fake = Fake::start().await;
    let newest = Utc::now().timestamp() - HOUR;
    fake.with(|d| {
        d.listens = history(newest, 220, 600);
        d.fail_from_call = Some(2);
    });
    let mut collector = bench.collector(&fake);
    assert_eq!(
        collector.tick().await.unwrap_err(),
        TickError::Service(ServiceError::Failed { status: 500 })
    );
    assert_eq!(bench.journal().await, 100, "la première page est partie");
    assert_eq!(collector.cursor(), None, "le curseur n'a pas avancé");

    // Relancé (et même redémarré) : la suite de l'historique arrive.
    fake.with(|d| d.fail_from_call = None);
    let mut collector = bench.collector(&fake);
    assert_eq!(collector.cursor(), None);
    let report = collector.tick().await.unwrap();
    assert_eq!((report.accepted, report.duplicate), (120, 100));
    assert_eq!(bench.journal().await, 220);
    assert_eq!(collector.cursor(), Some(newest));

    // Interrompu au second passage aussi : le curseur reste où il était.
    fake.with(|d| {
        d.listens.push(listen(newest + 60, &msid(9999)));
        d.fail_from_call = Some(d.calls.len() + 2);
    });
    let mut wide = bench.collector(&fake);
    // Toute la fenêtre tient en trois pages : l'erreur tombe sur la deuxième.
    assert!(wide.tick().await.is_err());
    assert_eq!(wide.cursor(), Some(newest));
}

#[tokio::test]
async fn an_api_that_does_not_go_back_ends_the_pass() {
    let bench = Bench::new().await;
    let fake = Fake::start().await;
    fake.with(|d| {
        d.listens = history(Utc::now().timestamp() - HOUR, 150, 600);
        d.ignore_max_ts = true;
    });
    let mut collector = bench.collector(&fake);
    assert_eq!(
        collector.tick().await.unwrap_err(),
        TickError::Service(ServiceError::Unavailable { reason: "order" })
    );
    assert_eq!(fake.calls().len(), 2, "aucune boucle");
    assert_eq!(collector.cursor(), None);
    collector.pass().await;
    let state = bench.status().await.unwrap();
    assert_eq!(
        (&state["state"], &state["reason"]),
        (&json!("error"), &json!("service_unavailable"))
    );
}

#[tokio::test]
async fn a_listen_without_msid_is_ignored() {
    let bench = Bench::new().await;
    let fake = Fake::start().await;
    let newest = Utc::now().timestamp() - HOUR;
    let mut without = listen(newest - 60, "x");
    without.as_object_mut().unwrap().remove("recording_msid");
    let mut text_ts = listen(newest - 120, &msid(7));
    text_ts["listened_at"] = json!("1796286107");
    fake.with(|d| d.listens = vec![listen(newest, &msid(1)), without, text_ts]);
    let report = bench.collector(&fake).tick().await.unwrap();
    assert_eq!(
        report,
        TickReport {
            pages: 1,
            accepted: 1,
            duplicate: 0,
            rejected: 0,
            ignored: 2,
            interrupted: false,
        }
    );
    assert_eq!(bench.journal().await, 1);
}

// ─── Le vrai binaire : ce qui sort dans les logs ──────────────────────────────

fn collect_process(fake: &Fake, bench: &Bench) -> (std::process::Child, PathBuf) {
    let log = bench.state_dir.join("collector.log");
    let file = std::fs::File::create(&log).unwrap();
    let child = Command::new(env!("CARGO_BIN_EXE_life-tracker"))
        .arg("collect")
        .env_clear()
        .env("RUST_LOG", "trace")
        .env("LISTENBRAINZ_API_URL", &fake.url)
        .env("LISTENBRAINZ_USER", USER)
        .env("LISTENBRAINZ_API_TOKEN", API_TOKEN)
        .env("LISTENBRAINZ_INGEST_TOKEN", &bench.token)
        .env("INGEST_URL", &bench.base)
        .env("COLLECTOR_STATE_DIR", &bench.state_dir)
        .stdout(Stdio::from(file))
        .stderr(Stdio::inherit())
        .spawn()
        .unwrap();
    (child, log)
}

async fn logs_until(child: std::process::Child, log: &std::path::Path, line: &str) -> String {
    let mut child = child;
    let deadline = Instant::now() + Duration::from_secs(120);
    let logs = loop {
        let logs = std::fs::read_to_string(log).unwrap_or_default();
        if logs.contains(line) {
            break logs;
        }
        assert!(Instant::now() < deadline, "« {line} » absent : {logs}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    };
    Command::new("kill")
        .arg(child.id().to_string())
        .status()
        .unwrap();
    assert!(child.wait().unwrap().success());
    logs
}

#[tokio::test]
async fn the_process_logs_numbers_only() {
    let bench = Bench::new().await;
    let fake = Fake::start().await;
    fake.with(|d| d.listens = history(Utc::now().timestamp() - HOUR, 3, 600));
    let (child, log) = collect_process(&fake, &bench);
    let logs = logs_until(child, &log, "listenbrainz pass completed").await;
    assert!(logs.contains("\"accepted\":3"), "{logs}");
    for secret in [USER, API_TOKEN, &bench.token, ARTIST, "Titre Fictif"] {
        assert!(!logs.contains(secret), "fuite de {secret} : {logs}");
    }
    assert!(bench.state_path().exists());
    let state = std::fs::read_to_string(bench.state_path()).unwrap();
    assert!(!state.contains(USER) && !state.contains(API_TOKEN));

    fake.with(|d| d.status = 404);
    let (child, log) = collect_process(&fake, &bench);
    let logs = logs_until(child, &log, "listenbrainz user unknown or token refused").await;
    assert!(!logs.contains(USER) && !logs.contains(API_TOKEN), "{logs}");
}

#[test]
fn a_user_without_ingest_token_is_refused() {
    let output = Command::new(env!("CARGO_BIN_EXE_life-tracker"))
        .arg("collect")
        .env_clear()
        .env("LISTENBRAINZ_USER", USER)
        .env("INGEST_URL", "http://127.0.0.1:9")
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("ListenBrainz demande LISTENBRAINZ_USER et LISTENBRAINZ_INGEST_TOKEN"),
        "{stderr}"
    );
}

#[test]
fn what_the_connector_sends_respects_the_contract() {
    let schema = validator(None);
    let record = listenbrainz::listen_record(&listen(1_796_286_107, &msid(1))).unwrap();
    assert_eq!(record["key"], format!("1796286107:{}", msid(1)).as_str());
    assert_eq!(record["kind"], "listenbrainz.listen");
    assert_eq!(record["occurred_at"], "2026-12-03T08:21:47Z");
    assert!(record["payload"].get("user_name").is_none());
    assert_eq!(record["payload"]["track_metadata"]["artist_name"], ARTIST);
    let batch = json!({ "records": [record] });
    let errors: Vec<_> = schema.iter_errors(&batch).map(|e| e.to_string()).collect();
    assert!(errors.is_empty(), "{errors:?}");
}
