//! L'historique de VALORANT, de l'export RGPD de Riot à la carte « Jeux » du jour. La fixture
//! `tests/fixtures/valorant/match_history.json` est entièrement fictive : identifiants tirés au hasard,
//! dates inventées ; deux champs hors liste portent des sentinelles.

mod common;
use common::*;
use life_tracker::collector::valorant;
use life_tracker::interpreters::INTERPRETERS;
use life_tracker::valorant_import::{self, Report};
use life_tracker::{admin, api, engine};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;
use tokio::sync::watch;

const PASSWORD: &str = "un mot de passe assez long";
const RANKED: &str = "07a96378-f98e-433f-bbc5-8dc745f4509f";
const UNRATED: &str = "47ccd004-2d70-4d32-a606-e05ba5133883";
const RANGE: &str = "2c2d41fc-1436-43ad-9133-cc89c0601d5d";
const CUSTOM: &str = "b1b7b6a6-aa36-48a7-91cc-275892a9f2ea";
/// Les parties envoyées : toutes les lignes, moins les deux inutilisables.
const SENT: u64 = 14;
const NAME: &str = "Joueur Fictif";
const TAG: &str = "EUW";
const AGENT: &str = "AgentSentinelle";
const MAP: &str = "CarteSentinelle";

fn export() -> PathBuf {
    repo_path("backend/tests/fixtures/valorant/match_history.json")
}

struct Bench {
    db: TestDb,
    base: String,
    token: String,
    cookie: String,
    http: reqwest::Client,
    _stop: watch::Sender<bool>,
}

impl Bench {
    async fn new() -> Self {
        let db = TestDb::new().await;
        admin::set_password(&db.admin, "moi", PASSWORD)
            .await
            .unwrap();
        let token = admin::create_source(
            &db.admin,
            "valorant",
            Some("2 days"),
            Some("Valorant (HenrikDev)"),
        )
        .await
        .unwrap();
        for kind in ["valorant.match", valorant_import::KIND] {
            admin::grant_kind(&db.admin, "valorant", kind)
                .await
                .unwrap();
        }
        let (stop, stopped) = watch::channel(false);
        tokio::spawn(engine::run(
            db.app.clone(),
            INTERPRETERS,
            Duration::from_millis(20),
            stopped,
        ));
        let base = serve(db.app.clone()).await;
        let http = client();
        let login = http
            .post(format!("{base}/v1/auth/login"))
            .header(api::CSRF_HEADER, "1")
            .json(&json!({"username": "moi", "password": PASSWORD}))
            .send()
            .await
            .unwrap();
        assert_eq!(login.status(), 204);
        let cookie = login.headers()["set-cookie"]
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_owned();
        Self {
            db,
            base,
            token,
            cookie,
            http,
            _stop: stop,
        }
    }

    async fn import(&self, file: &Path) -> anyhow::Result<Report> {
        valorant_import::run(valorant_import::Config {
            file: file.to_owned(),
            ingest_url: self.base.clone(),
            token: self.token.clone(),
            max_attempts: 1,
            retry_base: Duration::ZERO,
        })
        .await
    }

    async fn settled(&self) {
        for _ in 0..3000 {
            let behind = self
                .db
                .count(
                    "SELECT count(*) FROM core.records r WHERE NOT EXISTS (
                       SELECT 1 FROM derived.cursors c JOIN derived.generations g
                         ON g.id = c.generation AND g.state = 'active'
                       WHERE c.kind = r.kind AND c.last_seq >= r.seq)",
                )
                .await;
            if behind == 0 {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("le worker n'a pas tout lu");
    }

    async fn games(&self, date: &str) -> Value {
        self.settled().await;
        let response = self
            .http
            .get(format!("{}/v1/days/{date}/games", self.base))
            .header("cookie", &self.cookie)
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 200);
        response.json().await.unwrap()
    }
}

fn counts(report: &Report) -> (u64, u64, u64) {
    (
        report.accepted,
        report.duplicate,
        report.rejected.values().sum(),
    )
}

/// Une partie telle que `v4/matches` de HenrikDev la rend, réduite à ce que lit le connecteur.
fn henrik_game(id: &str, started: &str, minutes: i64) -> Value {
    json!({
        "metadata": {
            "match_id": id, "map": {"id": "carte", "name": MAP},
            "game_length_in_ms": minutes * 60_000, "started_at": started, "is_completed": true,
            "queue": {"id": "competitive", "name": "Competitive", "mode_type": "Standard"},
        },
        "players": [
            {"puuid": "puuid-moi-fictif", "name": NAME, "tag": TAG, "team_id": "Red",
             "agent": {"id": "y", "name": AGENT}},
        ],
        "teams": [
            {"team_id": "Red", "won": true, "rounds": {"won": 13, "lost": 9}},
            {"team_id": "Blue", "won": false, "rounds": {"won": 9, "lost": 13}},
        ],
    })
}

/// Une partie de l'export, sur la carte du jour : sans agent, carte ni rounds.
fn exported(id: &str, time: &str, queue: &str, result: &str, minutes: i64) -> Value {
    json!({"key": format!("valorant:{id}"), "time": time, "game": "riot:valorant",
           "game_name": "VALORANT", "queue": queue, "result": result, "character": null,
           "position": null, "map": null, "placement": null, "rounds_won": null,
           "rounds_lost": null, "minutes": minutes})
}

#[tokio::test]
async fn the_import_counts_everything_and_keeps_only_the_whitelist() {
    let bench = Bench::new().await;
    let report = bench.import(&export()).await.unwrap();
    assert_eq!(counts(&report), (SENT, 0, 0));
    assert_eq!(report.read, 16);
    let ignored: Vec<_> = report.ignored.iter().map(|(k, v)| (*k, *v)).collect();
    assert_eq!(ignored, [("no_game_id", 1), ("unreadable_time", 1)]);
    assert_eq!(report.sha256.len(), 64);

    let fields: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT k FROM core.records r, jsonb_object_keys(r.payload) k
         WHERE r.kind = 'valorant.export_match' ORDER BY k",
    )
    .fetch_all(&bench.db.app)
    .await
    .unwrap();
    assert_eq!(
        fields,
        [
            "game_end_time_utc",
            "game_id",
            "game_mode",
            "game_outcome",
            "game_start_time_utc",
            "game_type",
            "realm_id",
        ]
    );
    let keys: Vec<String> = sqlx::query_scalar(
        "SELECT key FROM core.records WHERE payload->>'game_id' = $1 AND occurred_at = '2025-03-15T18:00:00Z'",
    )
    .bind(RANKED)
    .fetch_all(&bench.db.app)
    .await
    .unwrap();
    assert_eq!(keys, [format!("valorant:{RANKED}")]);
    bench.settled().await;
    assert_eq!(
        bench
            .db
            .count("SELECT count(*) FROM derived.interpretation_errors")
            .await,
        0
    );
}

#[tokio::test]
async fn reimporting_the_same_file_gives_only_duplicates() {
    let bench = Bench::new().await;
    assert_eq!(
        counts(&bench.import(&export()).await.unwrap()),
        (SENT, 0, 0)
    );
    assert_eq!(
        counts(&bench.import(&export()).await.unwrap()),
        (0, SENT, 0)
    );
    assert_eq!(
        bench.db.count("SELECT count(*) FROM core.records").await,
        SENT as i64,
        "aucun doublon au journal"
    );
}

/// Le jour de Paris : trois parties, et le temps du stand de tir sans partie.
#[tokio::test]
async fn the_day_card_shows_the_matches_and_the_shooting_range_only_as_time() {
    let bench = Bench::new().await;
    bench.import(&export()).await.unwrap();
    let card = bench.games("2025-03-15").await;
    // 10 min de stand de tir, 35, 40 et 15 de parties, sans chevauchement.
    assert_eq!(card["minutes"], 100, "{card}");
    assert_eq!(card["games"][0]["key"], "riot:valorant");
    assert_eq!(card["games"][0]["minutes"], 100);
    assert_eq!(card["discoveries"], json!([]), "VALORANT est déjà connu");
    assert_eq!(
        card["matches"],
        json!([
            exported(RANKED, "19:00", "Competitive", "win", 35),
            exported(UNRATED, "19:40", "Unrated", "loss", 40),
            exported(CUSTOM, "20:30", "Custom Game", "win", 15),
        ])
    );
    let range = format!("valorant:{RANGE}");
    assert!(!card.to_string().contains(&range));
}

/// Une partie déjà reçue par HenrikDev, sous la même source et la même clé, reste telle quelle (avec
/// son agent, sa carte et ses rounds) : la ligne de l'export revient en `duplicate`.
#[tokio::test]
async fn a_match_already_sent_by_henrikdev_stays_and_the_export_line_is_a_duplicate() {
    let bench = Bench::new().await;
    let record =
        valorant::match_record(&henrik_game(RANKED, "2025-03-15T18:00:00Z", 35), NAME, TAG)
            .unwrap();
    let response = bench
        .http
        .post(format!("{}/v1/records", bench.base))
        .bearer_auth(&bench.token)
        .json(&json!({ "records": [record] }))
        .send()
        .await
        .unwrap();
    let body: Value = response.json().await.unwrap();
    assert_eq!(body["results"][0]["status"], "accepted");

    let report = bench.import(&export()).await.unwrap();
    assert_eq!(counts(&report), (SENT - 1, 1, 0));
    let kind: String = sqlx::query_scalar("SELECT kind FROM core.records WHERE key = $1")
        .bind(format!("valorant:{RANKED}"))
        .fetch_one(&bench.db.app)
        .await
        .unwrap();
    assert_eq!(kind, "valorant.match");
    let card = bench.games("2025-03-15").await;
    assert_eq!(card["minutes"], 100, "{card}");
    let matches = card["matches"].as_array().unwrap();
    assert_eq!(matches.len(), 3);
    assert_eq!(
        matches[0],
        json!({"key": format!("valorant:{RANKED}"), "time": "19:00", "game": "riot:valorant",
               "game_name": "VALORANT", "queue": "Competitive", "result": "win",
               "character": AGENT, "position": null, "map": MAP, "placement": null,
               "rounds_won": 13, "rounds_lost": 9, "minutes": 35})
    );
}

#[tokio::test]
async fn a_source_without_the_right_stops_at_once_and_says_why() {
    let bench = Bench::new().await;
    admin::revoke_kind(&bench.db.admin, "valorant", valorant_import::KIND)
        .await
        .unwrap();
    let error = bench.import(&export()).await.unwrap_err().to_string();
    assert!(error.contains(valorant_import::KIND), "{error}");
    assert_eq!(bench.db.count("SELECT count(*) FROM core.records").await, 0);
}

#[tokio::test]
async fn a_missing_or_unreadable_file_is_named_without_citing_it() {
    let bench = Bench::new().await;
    let error = bench
        .import(Path::new("/nulle-part/absent.json"))
        .await
        .unwrap_err()
        .to_string();
    assert!(error.contains("fichier absent"), "{error}");
    let file = TempFile::with("{\"game_id\": \"SENSIBLE\"");
    let error = bench.import(&file.0).await.unwrap_err().to_string();
    assert!(
        error.contains("illisible") && !error.contains("SENSIBLE"),
        "{error}"
    );
}

/// Un fichier temporaire, effacé à la fin du test.
struct TempFile(PathBuf);

impl TempFile {
    fn with(content: &str) -> Self {
        let path = std::env::temp_dir().join(format!("lt-valorant-{}.json", unique_name()));
        std::fs::write(&path, content).unwrap();
        Self(path)
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn run_binary(base: &str, file: &Path, stdin: &str) -> (bool, String) {
    use std::io::Write;
    let mut child = Command::new(env!("CARGO_BIN_EXE_life-tracker"))
        .env_clear()
        .args(["import-valorant", "--file"])
        .arg(file)
        .env("INGEST_URL", base)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    let text =
        String::from_utf8(output.stdout).unwrap() + &String::from_utf8(output.stderr).unwrap();
    (output.status.success(), text)
}

/// Le vrai binaire : le token passe par l'entrée standard, jamais en argument, et rien de la sortie ne
/// vient des lignes. Un rejet le fait finir en erreur.
#[tokio::test(flavor = "multi_thread")]
async fn the_binary_reads_the_token_on_stdin_and_prints_only_counts() {
    let bench = Bench::new().await;
    let binary = |file: PathBuf, stdin: String| {
        let base = bench.base.clone();
        tokio::task::spawn_blocking(move || run_binary(&base, &file, &stdin))
    };
    let token = format!("{}\n", bench.token);
    let (ok, first) = binary(export(), token.clone()).await.unwrap();
    assert!(ok, "{first}");
    for line in [
        "parties lues : 16",
        "accepted : 14",
        "duplicate : 0",
        "rejected : 0",
        "no_game_id : 1",
        "unreadable_time : 1",
        "empreinte valorant_match_history_uc.json : ",
    ] {
        assert!(first.contains(line), "{line} : {first}");
    }
    let (ok, second) = binary(export(), token.clone()).await.unwrap();
    assert!(ok);
    assert!(
        second.contains("accepted : 0") && second.contains("duplicate : 14"),
        "{second}"
    );
    for text in [&first, &second] {
        for leak in [
            RANKED,
            "SENSIBLE",
            "Ranked",
            "Matchmaking",
            "2025-03-15",
            bench.token.as_str(),
        ] {
            assert!(!text.contains(leak), "{leak} dans la sortie");
        }
    }

    // Un identifiant trop long pour une clé : rejeté par l'API, compté, et l'outil finit en erreur.
    let long = json!([{"game_id": "a".repeat(600), "game_mode": "Matchmaking",
                       "game_start_time_utc": "2025-03-15 18:00:00",
                       "game_end_time_utc": "2025-03-15 18:30:00"}]);
    let file = TempFile::with(&long.to_string());
    let (ok, rejected) = binary(file.0.clone(), token).await.unwrap();
    assert!(!ok);
    assert!(
        rejected.contains("rejected : 1") && rejected.contains("rejetées"),
        "{rejected}"
    );

    let (ok, empty) = binary(export(), String::new()).await.unwrap();
    assert!(!ok);
    assert!(empty.contains("token vide"));
    let (ok, wrong) = binary(export(), "mauvais\n".to_owned()).await.unwrap();
    assert!(!ok);
    assert!(wrong.contains("token refusé") && !wrong.contains("mauvais"));

    let flag = Command::new(env!("CARGO_BIN_EXE_life-tracker"))
        .env_clear()
        .args(["import-valorant", "--ingest-url", "x", "--token", "secret"])
        .output()
        .unwrap();
    assert!(!flag.status.success(), "aucun argument pour le token");
}
