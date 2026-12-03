# ListenBrainz (à la place de Last.fm) — plan d'implémentation

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** les écoutes arrivent par ListenBrainz (source `listenbrainz`, type `listenbrainz.listen`) au lieu de Last.fm, sans rien changer à la lecture de la musique.

**Architecture:** un connecteur `collector::listenbrainz` sur le modèle de `collector::steam` ; un interprète sans mémoire qui réutilise `attributed_listen` et la forme de `music.track_duration` ; `admin set-precedence` qui enchaîne les plages ; retrait du connecteur Last.fm (pas de ses interprètes) ; web app, MCP et docs suivent.

**Tech Stack:** Rust (axum, reqwest, sqlx, tokio), PostgreSQL 18, React/TypeScript (Vitest, Playwright), MCP en TypeScript (node --test).

**Spec:** `docs/chantiers.md`, section « ListenBrainz ». Le lire avant chaque tâche ; `CLAUDE.md` à la racine donne les règles et les commandes.

Dossier de travail : `/Users/clegirar/Developments/repos/github.com/clegirar/life-tracker-listenbrainz`, branche `feat/listenbrainz`.

## Global Constraints

- Documentation et commentaires en français ; code, noms de champs et API en anglais.
- Logs : des nombres et des motifs fixes seulement ; jamais un nom d'utilisateur, un token, un artiste ni un titre. L'affichage d'une erreur reqwest cite l'URL : passer par `network_reason`.
- Variables : `LISTENBRAINZ_USER` (active le connecteur), `LISTENBRAINZ_INGEST_TOKEN` (token de la source), `LISTENBRAINZ_API_TOKEN` (facultatif, en-tête `Authorization: Token <…>`), `LISTENBRAINZ_INTERVAL_SECONDS` (300), `LISTENBRAINZ_API_URL` (défaut `https://api.listenbrainz.org`). État : `listenbrainz-state.json`.
- Type brut `listenbrainz.listen`, schéma 1, interprète version 1. Clé : `<listened_at>:<recording_msid>`. Charge utile : l'écoute telle que renvoyée, sans `user_name` ni `user_id`.
- Fenêtre de relecture : 48 h avant le curseur (`OVERLAP_SECONDS`).
- Tests : pendant le travail, vérifications rapides (`cargo check`, un test, `npm run typecheck`, `npm test`). À la fin de chaque tâche, une seule fois, seulement les tests touchés (par exemple `backend/test.sh --test listenbrainz`, `web/test.sh e2e/music.spec.ts`). Les suites complètes sont le travail de la CI.
- Commits signés : `git commit -s`, Conventional Commits en français, avec `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>` en dernière ligne. Pas de push.
- Après un changement de requête SQL : `backend/test.sh --prepare`, et versionner `backend/.sqlx/`.

## Review Focus

1. `set-precedence` sur la base de production : Last.fm garde sa priorité sur l'export Apple après le passage à ListenBrainz (pas de doubles écoutes en novembre). Test : Tâche 1.
2. Écoute enregistrée en retard (jouée avant le curseur, `inserted_at` plus tard) : elle est rattrapée au passage suivant si elle a moins de 48 h. Test : Tâche 3.
3. Écoute sans `duration_ms` (autre client) : l'écoute compte, aucune durée inventée. Une `duration` en secondes est acceptée. Test : Tâche 2.
4. Utilisateur inconnu (404) : la carte d'état passe en `action_required`/`key_rejected`, sans signal de vie. Test : Tâche 3.
5. Journée du 1er au 3 déc. : elle n'est ni « Aucune écoute » ni couverte par l'historique quand aucune source n'a de données. Test : Tâche 5 (`musicEmptyText`).

---

### Task 1: `set-precedence` enchaîne les plages

**Files:**
- Modify: `backend/src/admin.rs` (`set_precedence`, l.~230)
- Modify: `backend/src/main.rs` (aide de `AdminCommand::SetPrecedence`, l.~257)
- Test: `backend/tests/apple.rs`

**Interfaces:**
- Produces: `admin::set_precedence(pool, metric, source, from: Option<DateTime<Utc>>) -> Result<DateTime<Utc>>`, même signature, nouvelle sémantique.

Sémantique, dans une transaction : (1) s'il existe une plage de la métrique dont la borne basse est strictement postérieure à `from`, refus `bail!("une priorité de {metric} commence après {from} : rien n'est changé")` ; (2) une plage de borne basse égale à `from` est supprimée ; (3) la plage qui contient `from` devient `tstzrange(lower, from, '[)')` ; (4) insertion de `[from, ∞)` pour la source (refus « source inconnue » inchangé). Le calcul de `from` sans date ne change pas.

- [ ] **Step 1: Tests qui échouent**, dans `backend/tests/apple.rs` :
  - `a_new_precedence_closes_the_previous_range` : Apple de janvier à mars, `lastfm` de février à avril, `set_precedence(lastfm, None)` puis `set_precedence(listenbrainz, None)` (écoutes `listenbrainz` à partir d'avril). Assertions : 2 lignes dans `core.source_precedence`, la première `[début lastfm, début listenbrainz)` ; dans `derived.live_events`, les écoutes Apple de février-mars restent cachées, celles de Last.fm de février-mars visibles, celles de Last.fm après le début de ListenBrainz cachées, celles de ListenBrainz visibles.
  - `a_precedence_never_overwrites_a_later_range` : une plage commence au 1er mars ; `set_precedence(.., Some(1er février))` échoue, et la table est inchangée.
  - Adapter `a_lone_old_scrobble_cannot_silently_take_over_the_whole_history` : après `set_precedence(.., Some(from))` puis `set_precedence(.., Some(later))` (même source, `later` > `from`), 2 lignes : `[from, later)` et `[later, ∞)` (et non plus 1 ligne remplacée).
- [ ] **Step 2:** `backend/test.sh --test apple` : les nouveaux tests échouent.
- [ ] **Step 3: Implémenter** la sémantique ci-dessus dans `set_precedence` ; mettre à jour le doc-commentaire et l'aide clap (« la source fait foi à partir de cette date ; la plage précédente s'arrête là »).
- [ ] **Step 4:** `backend/test.sh --prepare` si les requêtes ont changé, puis `backend/test.sh --test apple` : PASS. `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` dans `backend/`.
- [ ] **Step 5: Commit** `feat(backend): set-precedence enchaîne les plages au lieu de les remplacer`.

### Task 2: type `listenbrainz.listen` et son interprète

**Files:**
- Create: `backend/migrations/20261203120000_listenbrainz.sql`
- Modify: `backend/src/interpreters.rs` (registre `INTERPRETERS`, nouvel interprète)
- Test: `backend/src/interpreters.rs` (module `tests`), `backend/tests/interpretation.rs` (table des versions, l.~595-607)

**Interfaces:**
- Produces: `INSERT INTO core.kinds (kind, current_schema_version, description) VALUES ('listenbrainz.listen', 1, 'Une écoute telle que renvoyée par l''API de ListenBrainz, sans le nom du compte')`, avec un en-tête de commentaire comme `20261202120000_valorant_export.sql`. `Interpreter { kind: "listenbrainz.listen", version: 1, schema_version: 1, interpret: listenbrainz_listen }`.

`fn listenbrainz_listen(record: &Record) -> Result<Vec<Output>, InterpretError>` : lit `track_metadata.artist_name`, `track_name`, `release_name` (vide ou absent → pas d'album) ; manque d'artiste ou de titre → `InterpretError("listenbrainz.listen: missing artist")` / `("listenbrainz.listen: missing track")`. Sorties : `attributed_listen(record, artist, album, track, None)`, puis, si `additional_info.duration_ms` est un entier > 0 (texte ou nombre, comme `lastfm_duration_ms`) ou, à défaut, `additional_info.duration` en secondes > 0 (× 1000), un événement `music.track_duration` de même forme que `lastfm_track_info` (valeur `"s.mmm"`, détails `{track_key}`, élément `track`). Extraire la construction de cet événement dans une fonction partagée avec `lastfm_track_info` : `fn track_duration(record: &Record, artist: &str, track: &str, ms: u64) -> Event`.

- [ ] **Step 1: Tests qui échouent** (module `tests` d'`interpreters.rs`) :
  - `a_listenbrainz_listen_is_a_listen_with_its_duration` : charge utile de l'essai (`artist_name` « rob & JeanJass », `track_name` « Pas souvent », `release_name` « Pas souvent - Single », `additional_info.duration_ms` 150250) → deux sorties ; la première, `music.listen`, a les mêmes `details` et `items` que `lastfm_scrobble` pour le même artiste, album et titre (deux artistes crédités, rob et JeanJass) ; la seconde, `music.track_duration`, a la valeur `"150.250"` et `details.track_key == music::track_key("rob & JeanJass", "Pas souvent")`.
  - `a_listenbrainz_duration_in_seconds_is_accepted` : `additional_info.duration: 200` → valeur `"200.000"`.
  - `a_listenbrainz_listen_without_duration_is_still_a_listen` : sans `additional_info`, ou `duration_ms: 0` → une seule sortie, `music.listen`, sans `played_ms`.
  - `a_listenbrainz_listen_needs_an_artist_and_a_track` : artiste ou titre absent ou vide → `Err`.
  - Dans `backend/tests/interpretation.rs`, ajouter `"listenbrainz.listen": 1` à la table des versions attendue.
- [ ] **Step 2:** `backend/test.sh interpreters::` : FAIL.
- [ ] **Step 3: Implémenter** la migration, l'interprète et `track_duration`.
- [ ] **Step 4:** `backend/test.sh interpreters::` puis `backend/test.sh --test interpretation` : PASS ; fmt et clippy.
- [ ] **Step 5: Commit** `feat(backend): type listenbrainz.listen et son interprète`.

### Task 3: connecteur ListenBrainz

**Files:**
- Create: `backend/src/collector/listenbrainz.rs`
- Modify: `backend/src/collector/mod.rs` (`pub mod listenbrainz;`), `backend/src/main.rs` (arguments de `collect`, construction, lancement, message « aucun connecteur »), `compose.yaml` (contrôle de santé, commentaires), `.env.example`
- Create: `backend/tests/listenbrainz.rs`, `backend/tests/fixtures/listenbrainz/` (réponses fictives)

**Interfaces:**
- Consumes: Task 2 (le type existe, la source reçoit `listenbrainz.listen` dans les tests par `db.source("listenbrainz", &["listenbrainz.listen"])`). Helpers existants : `load_state`, `save_state`, `backoff`, `rate_limit_wait`, `report_status` (`collector/mod.rs`) ; `http_client`, `IngestClient::{new, send, heartbeat, report_status}`, `RecordOutcome` (`ingest_client.rs`) ; `SourceStatus`, `Reason`, `State` (`source_status.rs`) ; `network_reason` (encore dans `collector::lastfm` ; la Tâche 4 le déplace).
- Produces: `collector::listenbrainz::{Config, Collector, DEFAULT_LISTENBRAINZ_URL}`, `Collector::new(Config) -> anyhow::Result<Self>`, `tick`, `pass`, `run(self, watch::Receiver<bool>)`, même forme que `collector::steam`. `Config { ingest_url: String, token: String, user: String, api_token: Option<String>, url: String, interval: Duration, state_dir: PathBuf, pause: Duration }` (`pause` 250 ms en production, 0 en test).

Comportement :
- Appel : `GET {url}/1/user/{user}/listens?count=100[&max_ts=…]`, en-tête `Authorization: Token …` si `api_token`. Réponse : `payload.listens[]`.
- Un passage : pages du plus récent au plus ancien, `max_ts` = le plus petit `listened_at` de la page précédente (exclusif) ; arrêt sur une page vide, ou dès qu'une page contient une écoute antérieure à `cursor - 48 h` (sans curseur : tout l'historique). Les écoutes plus anciennes que cette borne ne sont pas envoyées. Envoi après chaque page (`send`), puis curseur = max(curseur, plus grand `listened_at` accepté ou en double), état enregistré. Une écoute sans `listened_at` entier ni `recording_msid` texte est comptée « ignorée », jamais envoyée.
- Enveloppe : `{key: "<listened_at>:<recording_msid>", kind: "listenbrainz.listen", schema_version: 1, occurred_at: <listened_at en RFC 3339 UTC>, payload: <écoute sans user_name ni user_id>}`.
- Signal de vie (`heartbeat`) après la première réponse réussie ; `last_pass_at` dans l'état, renvoyé en `last_collected_at` ; l'état est réécrit à chaque passage réussi (le contrôle de santé lit son heure).
- Erreurs : 401 ou 404 → `(ActionRequired, KeyRejected)` ; 429 → `(Error, RateLimited)`, délai `X-RateLimit-Reset-In` (secondes ; défaut 300 s, borné par `rate_limit_wait`) ; autre statut, coupure, réponse illisible → `(Error, ServiceUnavailable)` ; ingestion → `(Error, IngestFailed)` ; état non écrit → `(Error, ServiceUnavailable)`. Délai : `backoff`, sauf limitation. Si `X-RateLimit-Remaining` vaut 0, attendre `X-RateLimit-Reset-In` avant la page suivante (moins de 60 s), sinon finir le passage.
- Logs : `listenbrainz pass completed` avec les nombres (pages, accepted, duplicate, rejected, ignored).
- `main.rs` : arguments `listenbrainz_user` (`LISTENBRAINZ_USER`), `listenbrainz_ingest_token` (`LISTENBRAINZ_INGEST_TOKEN`), `listenbrainz_api_token` (`LISTENBRAINZ_API_TOKEN`), `listenbrainz_url` (`LISTENBRAINZ_API_URL`, défaut), `listenbrainz_interval_seconds` (`LISTENBRAINZ_INTERVAL_SECONDS`, 300), même forme que Steam ; utilisateur sans token d'ingestion ou l'inverse → `bail!("ListenBrainz demande LISTENBRAINZ_USER et LISTENBRAINZ_INGEST_TOKEN ensemble")` ; le jeton d'API seul ne suffit pas à activer. Ajouter `LISTENBRAINZ_USER (ListenBrainz)` à la liste « aucun connecteur ».
- `compose.yaml` : dans le contrôle de santé, ajouter `{ test -z \"$$LISTENBRAINZ_USER\" || fresh listenbrainz-state.json; } && ` (la ligne Last.fm part en Tâche 4) ; ajouter les variables à la liste en commentaire. `.env.example` : les trois variables, commentées.

- [ ] **Step 1: Tests qui échouent**, `backend/tests/listenbrainz.rs`, sur le modèle de `backend/tests/steam.rs` (un faux ListenBrainz axum sur `127.0.0.1:0`, `Bench` avec la vraie API d'ingestion) :
  - `the_first_pass_takes_the_whole_history` : 3 pages (100, 100, 20 écoutes) puis vide → 220 `listenbrainz.listen` au journal, clés `<ts>:<msid>`, aucune charge utile avec `user_name` ; les appels successifs ont `max_ts` décroissant.
  - `a_late_listen_is_caught_up` : premier passage (écoutes jusqu'à T) ; le faux ajoute une écoute à T − 2 h ; second passage → elle est au journal, les autres reviennent en `duplicate`, aucun appel ne remonte avant T − 48 h.
  - `the_api_token_is_sent_only_when_given` : en-tête `Authorization: Token x` présent avec `api_token`, absent sans.
  - `an_unknown_user_asks_for_action` : 404 → état `action_required`/`key_rejected`, `next_run_at` présent, `last_seen_at` inchangé.
  - `a_rate_limit_waits_what_it_is_told` : 429 avec `X-RateLimit-Reset-In: 30` → `rate_limited`, prochain passage dans 30 s environ.
  - `a_listen_without_msid_is_ignored` : écoute sans `recording_msid` → non envoyée, comptée « ignored ».
  - `the_process_logs_numbers_only` : le binaire `collect` (env vidée, `LISTENBRAINZ_*`), un utilisateur et un artiste sentinelles, `RUST_LOG=trace` → `listenbrainz pass completed`, aucune sentinelle dans les logs.
  - `what_the_connector_sends_respects_the_contract` : les enveloppes passent `validator(None)`.
- [ ] **Step 2:** `backend/test.sh --test listenbrainz` : FAIL.
- [ ] **Step 3: Implémenter** le connecteur, le câblage, `compose.yaml` et `.env.example`.
- [ ] **Step 4:** `backend/test.sh --test listenbrainz` : PASS ; fmt et clippy.
- [ ] **Step 5: Commit** `feat(backend): connecteur ListenBrainz`.

### Task 4: retrait du connecteur Last.fm

**Files:**
- Modify: `backend/src/ingest_client.rs` (y déplacer `pub fn network_reason`), `backend/src/collector/{garmin,github,riot,steam,valorant,youtube,listenbrainz}.rs` (import), `backend/src/collector/mod.rs`, `backend/src/main.rs`, `compose.yaml`, `.env.example`
- Delete: `backend/src/collector/lastfm.rs`, `backend/tests/collector.rs`, `backend/tests/fixtures/lastfm/`
- Test: un nouveau `backend/tests/collect.rs` (le test du binaire sauvé de `collector.rs`)

**Interfaces:**
- Consumes: Task 3.
- Produces: `crate::ingest_client::network_reason(&reqwest::Error) -> &'static str`.

Retirer de `collector/mod.rs` tout ce qui ne sert qu'à Last.fm (`Config`, `Collector`, `TickError`, `TickReport`, `State`, `STATE_FILE`, scrobbles, `track_info_*`, `KEY_REJECTED_CODES`, `DEFAULT_LASTFM_URL`, `ENRICHMENTS_BETWEEN_SAVES`, `retry_delay`, `failure_status`, `log_failure`, et leurs tests) ; garder `cancel_record`, `backoff`, `rate_limit_wait`, `report_status`, `load_state`, `save_state`, `save_private_state`, `write_state`, `install_tls`, `MAX_BACKOFF`, `MAX_RATE_LIMIT_WAIT`, et `OVERLAP_SECONDS` s'il sert à ListenBrainz (sinon il passe dans `listenbrainz.rs`). Mettre à jour le commentaire de tête du module. `main.rs` : retirer les arguments `LASTFM_*`, `COLLECTOR_TOKEN`, `COLLECT_INTERVAL_SECONDS`, `LASTFM_PAUSE` et le lancement. Garder `interpreters::lastfm_name` et les interprètes `lastfm.*`. `compose.yaml` : retirer `{ test -z \"$$LASTFM_API_KEY\" || fresh state.json; } && ` et les mentions de Last.fm en commentaire. Dans les tests `steam.rs`, `garmin.rs`, `github.rs`, `youtube.rs`, le message « Last.fm n'est pas configuré » devient « aucun autre connecteur n'écrit d'état ».

- [ ] **Step 1: Test du binaire**, `backend/tests/collect.rs` : `collect_never_receives_a_database_url_and_requires_a_connector`, repris de `collector.rs`, avec la liste `LISTENBRAINZ_USER, GARMIN_API_KEY, YOUTUBE_CLIENT_ID, STEAM_API_KEY, GITHUB_API_TOKEN, RIOT_LOL_API_KEY, HENRIK_API_KEY` et le cas incomplet `LISTENBRAINZ_USER` seul → message citant `LISTENBRAINZ_INGEST_TOKEN` ; `LASTFM_API_KEY` seul → « aucun connecteur ».
- [ ] **Step 2: Retirer** le connecteur et déplacer `network_reason`.
- [ ] **Step 3:** `cargo check --all-targets`, puis `backend/test.sh --test collect --test listenbrainz --test steam` : PASS ; fmt et clippy ; `grep -rn "LASTFM\|lastfm::" backend/src compose.yaml .env.example` ne trouve plus que les interprètes.
- [ ] **Step 4: Commit** `refactor(backend): retrait du connecteur Last.fm`.

### Task 5: web app

**Files:**
- Modify: `web/src/music.ts`, `web/src/status.ts`, `web/src/sources.ts`, `web/src/calendar.ts` et leurs `*.test.ts`
- Modify: `web/test.sh` (source `listenbrainz` créée et autorisée, `E2E_LISTENBRAINZ_TOKEN`), `web/e2e/helpers.ts` (`listen(date, minute, {artist, track, album, durationMs?})` envoyé avec ce token), `web/e2e/music.spec.ts`, `web/e2e/calendar.spec.ts`, `web/e2e/etat.spec.ts`, `web/e2e/sources.spec.ts`

**Interfaces:**
- Consumes: Task 2 (le type), Task 3 (nom de la source et des variables).

Textes (exacts) :
- `music.ts` : `isListenbrainz = /^listenbrainz\b/` remplace `isLastfm` ; une couverture compte comme historique si sa source n'est pas `listenbrainz` (Last.fm compris). « ListenBrainz ne répond plus. » ; « ListenBrainz n'est pas encore relié. » ; « Pas de données : ListenBrainz ne répond plus, cette journée peut être incomplète. » ; la première donnée de référence est celle de `listenbrainz`.
- `status.ts` : `isListenbrainz` remplace `isLastfm` ; `KEY_VARIABLE` : `[/^listenbrainz\b/, 'LISTENBRAINZ_USER']`, avec la consigne de `key_rejected` : « ListenBrainz ne reconnaît pas le compte ou refuse le token : vérifie `LISTENBRAINZ_USER` et `LISTENBRAINZ_API_TOKEN` (listenbrainz.org/settings) dans `secrets/collector.env`, puis relance le collecteur. » (à couler dans la forme des autres consignes) ; service « avec ListenBrainz » ; indice : « Aucune écoute depuis plus de 3 jours. Pause musicale, ou scrobbler arrêté ? Ouvre FastScrobbler sur le téléphone et vérifie que ListenBrainz reçoit tes écoutes. » ; `rate_limited` : branche ListenBrainz comme les autres (le collecteur attend seul).
- `sources.ts`, fiche `musique` : `source: /^listenbrainz\b/` ; arrivée : « FastScrobbler, sur l'iPhone, envoie chaque écoute d'Apple Music à ListenBrainz ; le collecteur du NAS l'interroge toutes les 5 min et relit les 48 dernières heures. Last.fm a servi jusqu'au 1er déc. 2026, avant que son API ne demande un abonnement Pro ; l'historique d'avant vient de l'export Apple Music, importé une fois à la main (`import-apple`). » ; clés : « Token utilisateur ListenBrainz (`LISTENBRAINZ_API_TOKEN`, facultatif) » sans échéance, `sourceToken('listenbrainz')`, `sourceToken('apple')`.
- `calendar.ts` : `SOURCE_NAMES` gagne `listenbrainz: 'ListenBrainz'` (garder `lastfm`).

- [ ] **Step 1: Tests unitaires qui échouent** : `music.test.ts` (couverture Last.fm du 20 nov. → « Aucune écoute ce jour-là. » ; 2 déc. sans couverture, ListenBrainz commencé le 3 → « Pas de données musicales à cette date. » ; `listenbrainz` muet → l'alerte et le texte ListenBrainz ; `listenbrainz-2` reconnu, `listenbrainzish` non), `status.test.ts` (variable, service, indice), `sources.test.ts` (la fiche choisit `listenbrainz`), `calendar.test.ts` (« en attente de ListenBrainz »).
- [ ] **Step 2:** `npm test` dans `web/` : FAIL.
- [ ] **Step 3: Implémenter** ; adapter les specs e2e : la source en direct des cas « muet », « en attente » et de la carte d'état devient `listenbrainz` (les écoutes d'historique peuvent rester des `lastfm.scrobble`) ; `music.spec.ts` gagne un cas « une écoute ListenBrainz avec sa durée donne ses minutes » ; les captures iPhone (390) et Mac (1280), clair et sombre, de la carte Musique, de la page d'état et de la fiche Sources sont produites dans `web/e2e-artifacts/` comme pour les autres specs.
- [ ] **Step 4:** `npm run lint && npm run typecheck && npm test` dans `web/`, puis une seule fois `web/test.sh e2e/music.spec.ts e2e/calendar.spec.ts e2e/etat.spec.ts e2e/sources.spec.ts` : PASS.
- [ ] **Step 5: Commit** `feat(web): la musique arrive par ListenBrainz`.

### Task 6: MCP

**Files:**
- Modify: `mcp/test.sh` (source `listenbrainz`, `grant-kind listenbrainz listenbrainz.listen`, `LT_MCP_TEST_LISTENBRAINZ_TOKEN` exporté et ajouté à la recherche de fuite), `mcp/test/e2e.test.ts`

**Interfaces:**
- Consumes: Task 2.

- [ ] **Step 1: Cas de bout en bout** : un helper `listen(at, artist, track, album, durationMs)` (enveloppe de la Tâche 3) ; dans `before()`, deux écoutes ListenBrainz d'un titre de 200 000 ms un jour sans autre écoute ; test `listenbrainz listens are ordinary listens` : `occurrences` les liste à leur heure de Paris, `cumulative_duration` du jour vaut 400 s (6 min 40), `top` artiste les compte. Mettre à jour les nombres d'événements attendus (`music.listen`, `music.track_duration`) et le décompte de `mcp/test.sh`.
- [ ] **Step 2:** `mcp/test.sh` : PASS (une seule fois).
- [ ] **Step 3: Commit** `test(mcp): écoutes ListenBrainz de bout en bout`.

### Task 7: documentation

**Files:**
- Modify: `docs/architecture.md` (paragraphe « Musique » l.~175 : source en direct ; tableau des types l.~142-143 : ajouter `listenbrainz.listen`, garder Last.fm comme historique ; tableau des silences l.~456 ; décision « Last.fm fait foi » l.~357 complétée ; « Collecte des API » l.~70 ; journal des décisions : une entrée datée du 3 déc. 2026 en tête, avec Last.fm Pro, le choix de ListenBrainz, le type, la clé, la durée, le retrait du connecteur, l'enchaînement des priorités), `docs/deploiement.md` (nouvelle section « Mise à jour : ListenBrainz » sur le modèle de « Mise à jour : Steam » : `compose.yaml` à recopier, création et autorisation de la source, variables à ajouter et à retirer, `revoke-source lastfm`, `set-precedence music.listen listenbrainz` après la première écoute puis `admin coverage music.listen` ; note sur la section Last.fm devenue historique ; tableau « Ce qui tourne »), `CLAUDE.md` (périmètre, Collecteur : ListenBrainz à la place de Last.fm, `listenbrainz-state.json` à la place de `state.json` ; `admin set-precedence` : enchaîne), `docs/chantiers.md` (avancement « Construit le 3 déc. 2026 » et tableau)

- [ ] **Step 1: Écrire** ces changements, en français, au style des sections voisines.
- [ ] **Step 2:** `grep -n "LASTFM_API_KEY\|COLLECTOR_TOKEN" CLAUDE.md docs/*.md` : ne reste que l'historique (section de l'étape 5 du déploiement, journal).
- [ ] **Step 3: Commit** `docs: chantier ListenBrainz`.
