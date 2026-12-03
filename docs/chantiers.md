# Life tracker — Chantiers après le POC

Nov 4, 2026 · @C

Le [POC](poc.md) est validé depuis le 4 nov. 2026. Chaque chantier a sa section, avec ses choix, son avancement et ses critères « Terminé quand » ; un chantier n'est fini que lorsque tous ses critères sont remplis. Les idées qui attendent sont dans [l'architecture](architecture.md) (idées de trackers, fonctionnalités futures) et les reprises dans [`TODO.md`](../TODO.md) : rien ne devient un chantier sans ma demande.

| Chantier | État |
| --- | --- |
| Garmin Connect | Fait le 5 nov. 2026 (v0.4.0) |
| Page d'état des trackers | Construite le 5 nov. 2026 (PR #13), mise en service à vérifier |
| Page Sources | Construite le 6 nov. 2026 (PR #20), sans action sur le NAS |
| YouTube | En production depuis le 5 nov. 2026, vérifié le 6 nov. ; reste le renouvellement de l'accord Google à l'expiration du jeton (vers le 12 nov.) |
| Twitch | En production depuis le 6 nov. 2026 (#17, #19), extension signée et installée, vérifiée le 7 nov. ; restent le rattrapage hors ligne, le silence de la page d'état et l'affichage sur les vrais appareils |
| Steam | En production depuis le 7 nov. 2026 (v0.12.0, corrigé en v0.12.1) ; restent une vraie partie (prévue le 14-15 nov.), les totaux, les succès au bon jour, minuit et l'affichage sur les vrais appareils |
| Déplacements (iPhone, Overland) | Backend et web app construits le 7 nov. 2026 (branche `feat/position-iphone`) ; restent la mise en service et une vraie journée |
| GitHub | En production depuis le 8 nov. 2026 (v0.15.0), vérifié le même jour ; restent la carte d'état avec un token refusé et un commit poussé tard |
| Riot (LoL, TFT, VALORANT) | Backend construit le 12 nov. 2026 (branche `feat/riot`) ; restent la web app et le MCP, puis la mise en service |
| ListenBrainz (musique, à la place de Last.fm) | Construit le 3 déc. 2026 (branche `feat/listenbrainz`) ; restent la mise en service et les vérifications en production |
| Twitch : import de l'historique (export RGPD) | À faire, quand je le demanderai (l'export est demandé à Twitch) |
| Ouvrir la web app sur Internet | À faire, quand je le demanderai |

## Garmin Connect

Fait le 5 nov. 2026, par ma décision, tous les critères vérifiés sur le vrai NAS (voir ci-dessous).

Premier tracker après le POC : mes pas, mon sommeil, mes séances de course et mes calories brûlées, par jour. Les choix du 4 nov. 2026 sont au journal des décisions de [l'architecture](architecture.md).

**Accès.** L'API personnelle officielle de Garmin (ouverte le 21 oct. 2026) : une clé que je crée moi-même dans Garmin Connect (Paramètres, Personal API Key, un an au plus), échangée contre un jeton de 24 h. Lecture seule, en tirage, sans mot de passe, sans MFA et sans rien d'exposé sur Internet. Un connecteur du collecteur, sur le modèle de Last.fm, avec sa propre source et son propre token.

**Historique.** Par l'API seule : elle sert tout mon historique (voir l'essai ci-dessous).

**Courses.** Un résumé par séance : distance, durée, allure, fréquence cardiaque moyenne et maximale, calories. Pas de fichier FIT tant qu'il n'y a pas de stockage de fichiers.

**Essai sur le vrai compte, le 4 nov. 2026** (structure seulement, jamais les valeurs ; clé retirée du Mac ensuite, à révoquer et recréer pour le NAS) :

- **Historique :** mes données commencent en juin 2026 et l'API les sert toutes. L'import de l'export Garmin est donc inutile.
- **Pas et calories :** `/usersummary-service/v2/dailysummaries` donne en un appel, par jour (`calendarDate`), `movement.steps.value` et `calories.burnedActive`, `burnedResting` et `burnedTotal`. Il accepte 90 jours par appel mais refuse 400 (lu à tort comme un succès lors de l'essai, corrigé le même soir : tranches de 31 jours).
- **Sommeil :** `/sleep-service/sleep/dailySleepSummariesByDate` (32 jours au plus) donne la durée (`sleepTimeSeconds`), les phases (profond, léger, paradoxal, éveil), le début et la fin en UTC. Pas de score de sommeil : ma montre n'en calcule pas. Des nuits manquent (montre pas portée) : ce sont des jours sans données, pas des nuits sans sommeil.
- **Courses :** `/activitylist-service/activities/search/activities` donne `activityType.typeKey` (`running` surtout, aussi `walking` et `cycling`), `startTimeGMT`, `distance`, `duration`, `movingDuration`, `averageSpeed`, `averageHR`, `maxHR` et `calories`. La réponse contient aussi des coordonnées GPS et mon nom : la liste blanche écarte le nom ; le GPS et le lieu des séances sont gardés depuis (voir ci-dessous).
- **Plages :** `stats/steps/daily` plafonne à 28 jours, le sommeil entre 32 et 90. Aucun en-tête de limite de débit.

**Tranché le 4 nov. 2026** (voir le journal des décisions de [l'architecture](architecture.md)) : chaque version des totaux de Garmin est un fait, sous une clé qui dépend de son contenu, et une nouvelle version part avec l'annulation de la précédente ; le sommeil est une mesure en minutes, pas une durée ; le collecteur devient « un collecteur, plusieurs connecteurs ». Ajoutés le même jour à ma demande : le GPS et le lieu des séances, leur trace tirée du fichier FIT et une carte OpenStreetMap sur la page du jour, et le lieu comme élément (« dans combien de villes ai-je couru ») ; le MCP voit les lieux, jamais les coordonnées.

**Construit le 4 nov. 2026**, sur la branche `feat/garmin-connect` : migration, interprètes, connecteur (contre un Garmin simulé, fichier FIT fabriqué par le test), routes de la carte Activité, MCP, web (carte Activité et calendrier à six métriques, captures à 390 et 1280 px en clair et en sombre). Le même jour, sur ma décision, le MCP voit aussi les détails, les coordonnées et les parcours, à travers des zones de confidentialité que je règle sur le NAS ; et l'ordre des métriques du calendrier devient cafés, écoutes, pas, séances, sommeil, calories. Reste à déployer et à vérifier sur le NAS avec une clé neuve (voir [le runbook](deploiement.md), « Mise à jour : Garmin Connect ») : les critères ci-dessous qui demandent la vraie journée, le vrai historique et l'iPhone.

**Vérifié en production le 4 nov. 2026** (v0.3.1) : premier passage de 119 appels, 400 enregistrements acceptés, 0 rejeté ; la carte de la page du jour montre le tracé, donc la CSP d'OpenStreetMap fonctionne ; `admin rebuild` donne 0 différence. J'ai décidé de **ne pas configurer de zone de confidentialité** : le MCP ne reçoit donc aucune coordonnée ni aucun parcours (le comportement sûr par défaut), et la web app n'en est pas touchée.

**Fréquence cardiaque de la nuit, ajoutée le 4 nov. 2026** à ma demande, sur la branche `feat/garmin-fc-sommeil` : pour chaque nuit, la fréquence cardiaque la plus basse et la moyenne pendant le sommeil, que le résumé de sommeil de Garmin ne donne pas (`avgHeartRate` y est vide). Essai sur le vrai compte le même jour (structure seulement) : `/wellness-service/wellness/dailyHeartRate?date=AAAA-MM-JJ` rend la série d'un jour, un échantillon toutes les deux minutes (720 par jour) du minuit au minuit de Paris, avec des vides ; un jour par appel. Une nuit chevauche deux séries : celle de la veille du réveil et celle du jour. Le connecteur garde dans la nuit les échantillons compris entre son début et sa fin ; l'interprète en tire la plus basse et la moyenne, que voient la carte Activité (« FC la plus basse 48 bpm · moyenne 55 bpm ») et le MCP. Le premier passage après le déploiement relit une fois tout le sommeil de l'historique avec sa fréquence cardiaque et annule l'ancienne version de chaque nuit (voir le journal des décisions de [l'architecture](architecture.md)).


**Fréquence cardiaque de la nuit vérifiée en production le 5 nov. 2026** (v0.4.0) : relecture unique de l'historique du sommeil passée, minimum et moyenne affichés dans la web app, `admin rebuild` à 0 différence.
**Terminé quand**

- Les pas, les calories, le sommeil et les courses d'une journée réelle correspondent à Garmin Connect, dans le calendrier comme par le MCP.
- Une révision de Garmin (synchro tardive) corrige la journée sans double compte, et `admin rebuild` donne 0 différence.
- La clé n'apparaît ni dans le dépôt ni dans les logs ; le connecteur n'a pas accès à la base.
- Tout l'historique (depuis juin 2026) est collecté, sans doublon à la relecture.
- L'affichage est vérifié à la largeur d'un iPhone et sur Mac, en clair et en sombre.

## Page d'état des trackers

Ouvert le 5 nov. 2026, à ma demande, avant YouTube : une page de la web app qui dit, tracker par tracker, s'il fonctionne et ce qu'il attend de moi. YouTube viendra s'y brancher avec son bouton « Renouveler ».

**Base existante.** `/v1/sources/health` donne déjà, par source, le dernier contact et le seuil de silence, et par métrique la fraîcheur et la couverture de chaque source (le bandeau de silence de la musique s'en sert).

**Ajout.** Chaque connecteur rapporte son état avec son heartbeat : bon, action requise ou erreur, une raison codée (jamais de donnée personnelle), une échéance éventuelle et une action éventuelle. Le backend garde le dernier état rapporté par source, hors du journal. La page montre une carte par tracker :

- **Garmin Connect :** dernière passe réussie, échéance de la clé personnelle (un an au plus ; donnée par Garmin si l'échange de la clé la renvoie, à vérifier, sinon la date que je donne à la création), et un refus `401` signalé « clé expirée ou révoquée », avec la marche à suivre. La page affiche et rappelle, sans recevoir de clé : la nouvelle se met sur le NAS comme aujourd'hui.
- **Musique (Apple Music par le scrobbler, Last.fm) :** le scrobbler est sur mon téléphone, la page ne le pilote pas ; elle montre le dernier scrobble reçu, la dernière passe du connecteur Last.fm, et alerte quand rien n'arrive plus (scrobbler arrêté).
- **Raccourci café :** le dernier contact.

**Conception, le 5 nov. 2026** (à reporter au journal des décisions de [l'architecture](architecture.md) à la construction) :

- **Deux signaux distincts.** Le dernier contact (`last_seen_at`) garde son sens : le service a bien été interrogé. Un connecteur en panne n'envoie pas de heartbeat, et le seuil de silence continue d'alerter. L'état, lui, passe par une route à part, `PUT /v1/sources/me/status`, authentifiée par le token de la source mais **sans toucher au dernier contact**. Sinon, un connecteur qui dirait « clé refusée » paraîtrait vivant.
- **Un vocabulaire fermé, aucun texte libre.** Le corps contient seulement :
  - `state` : `ok`, `action_required` ou `error` ;
  - `reason` : un code connu, par exemple `key_rejected`, `consent_expired`, `rate_limited`, `service_unavailable`, `ingest_failed` ;
  - `expires_at` (facultatif) : l'échéance de la clé ou du jeton ;
  - `next_run_at` (facultatif) ;
  - `last_collected_at` (facultatif, ajouté avec YouTube) : la dernière collecte réussie.

  Le backend refuse tout autre champ ou code. Aucun message d'erreur, aucune donnée personnelle ni aucun secret ne peut donc s'y glisser. C'est la web app qui traduit chaque code en phrase et en marche à suivre.
- **Le stockage.** Deux colonnes sur `core.sources`, par une nouvelle migration : `status jsonb` et `status_reported_at timestamptz`, avec le droit `UPDATE` sur elles seules pour `tracker_app`. Un seul état par source, le dernier, hors du journal comme le dernier contact. Une colonne `label` donne en plus le nom affiché (« Garmin Connect »), fixé par `admin create-source --label` ou `admin set-label <source> <libellé>`. Sans libellé, la page montre le nom.
- **Les connecteurs.** Last.fm et Garmin rapportent leur état à la fin de chaque passe, qu'elle réussisse ou non. Un rapport qui échoue ne fait pas échouer la passe.
  - Garmin ne connaît pas l'échéance de sa clé : le jeton échangé dure 24 h, la clé jusqu'à un an. On lui donne cette échéance par `GARMIN_KEY_EXPIRES_ON` (la date affichée par Garmin à la création de la clé), et il la rapporte. La carte prévient 14 jours avant.
- **La lecture.** `GET /v1/sources/status`, sous session, réunit par source :
  - le libellé, le dernier contact et le seuil de silence ;
  - l'état rapporté et sa date ;
  - pour chaque métrique que la source alimente, sa dernière donnée (déjà calculée pour `/v1/sources/health`).

  La page montre les sources qui ont un seuil de silence ou un état. L'import Apple, ponctuel, et la source `webapp` n'apparaissent pas.
- **La page.** Une rubrique « État » dans le menu, à côté du calendrier, avec un point quand une carte demande une action. Chaque carte montre :
  - le nom et un état en un mot (Fonctionne, À faire, En panne, Silencieux) ;
  - les dernières données, par exemple « dernier scrobble il y a 2 h » ou « dernière passe Garmin il y a 10 min » ;
  - l'échéance éventuelle ;
  - quand il le faut, la marche à suivre.

  Les cartes du jour : Garmin Connect, Musique (le scrobbler par Last.fm) et Raccourci café.

**Terminé quand**

- Chaque tracker en service a sa carte, avec un état juste : je le vérifie en coupant un connecteur sur le NAS et en le voyant passer en alerte, puis revenir.
- Un état rapporté ne contient ni secret ni donnée personnelle, et n'entre pas au journal.
- La page exige la session, comme toute route.
- La règle est écrite : tout nouveau tracker a sa carte dans cette page (principe 12 de l'architecture, `CLAUDE.md`).
- L'affichage est vérifié à la largeur d'un iPhone et sur Mac, en clair et en sombre.

**Construit le 5 nov. 2026, backend** : migration `20261105120000_source_status.sql`, `PUT /v1/sources/me/status`, `GET /v1/sources/status`, `admin create-source --label` et `admin set-label`, rapports d'état de Last.fm et de Garmin, `GARMIN_KEY_EXPIRES_ON` (voir le journal des décisions de [l'architecture](architecture.md), 5 nov. 2026). Écart : un libellé suffit aussi à faire paraître une source, pour le raccourci café, sans seuil de silence.

**Construit le 5 nov. 2026, web app** : rubrique « État » (`/etat`) dans le menu, une carte par source avec son état en un mot (Fonctionne, À faire, En panne, Silencieux), ses dernières données, l'échéance de la clé et, au besoin, « Que faire ». Un point dans le menu pour À faire et En panne, pas pour Silencieux. Une erreur rapportée avant un contact réussi plus récent est ignorée. Écart : un connecteur Last.fm silencieux veut dire que le collecteur n'atteint plus Last.fm, pas que le scrobbler s'est arrêté ; ce dernier cas est une simple note sur la carte Musique quand la dernière écoute dépasse 3 jours. Captures Playwright à 390 et 1280 px, en clair et en sombre. Reste la mise en service (`docs/deploiement.md`, « Mise à jour : page d'état des trackers »).

## Page Sources

Construite le 6 nov. 2026, à ma demande (PR #20 ; choix au journal des décisions de [l'architecture](architecture.md)). Rubrique « Sources » (`/sources`) : une fiche par tracker (comment ses données arrivent, ses clés, l'état de sa source) et « Autres clés à gérer » (MCP, web app, base, ghcr.io, déploiement, AMO). Pour chaque clé : son nom et son échéance (vivante quand le serveur la connaît, pour la clé Garmin et l'accès Google, en orange 14 jours avant, 2 jours pour Google, en rouge une fois passée) ; ni où elle vit ni comment la remplacer, à ma demande. Aucune valeur secrète. Testée par `web/src/sources.test.ts` (variables vérifiées contre le dépôt) et `web/e2e/sources.spec.ts` (aucun token de l'environnement de test dans la page). Rien à faire sur le NAS : aucun changement du backend. Désormais, tout nouveau tracker et toute nouvelle clé y ont leur fiche.

## YouTube

Ouvert le 5 nov. 2026, à ma demande. Ce que je regarde sur YouTube : les vidéos classiques vues, sans les Shorts, par chaîne et par vidéo (tops et découvertes, comme la musique), et le temps de visionnage.

**Accès.** L'API YouTube Data v3 ne donne plus l'historique de visionnage. Le scraper (Maxun ou autre) est écarté pour les raisons qui ont écarté l'accès non officiel à Garmin : il faudrait les cookies du compte Google sur le NAS, ce serait fragile et contraire aux conditions de Google. On passe par l'API Google Data Portability (`dataportability.myactivity.youtube`), dans un connecteur du collecteur avec sa source `youtube` : au plus un export toutes les 24 h. Mon client OAuth reste en mode Testing (passer en production demanderait la vérification de Google et un audit de sécurité) : le jeton expire au bout de 7 jours et je redonne mon accord chaque semaine. Un oubli ne perd rien, l'export suivant reprend depuis la dernière donnée.

**Renouveler l'accord depuis la web app** (ajouté le 5 nov. 2026, à ma demande). Quand le jeton expire, la web app affiche un bouton « Renouveler » qui ouvre la page de consentement de Google. Google renvoie sur la web app, et le collecteur reprend seul.
- Le collecteur prépare la demande (état aléatoire et vérificateur PKCE, qu'il garde) et confie seulement l'URL au backend, avec le token de sa source.
- Google renvoie un code d'usage unique sur une route de la web app, sous session. Le backend le garde quelques minutes, en mémoire, et le collecteur vient le chercher puis l'échange lui-même.
- Le jeton et le secret client ne vivent que dans le collecteur ; le code seul ne sert à rien sans le vérificateur PKCE. Rien n'entre au journal, et le collecteur ne touche pas la base.
- Le client OAuth est de type « Application Web », avec l'adresse de retour `https://<nas>.<tailnet>.ts.net:8443/autorisation` : Google l'accepte (essai du 5 nov.).
- Le cookie de session est `SameSite=Strict` : la navigation qui revient de Google arrive sans lui. Le retour atterrit donc sur une page de la web app, `/autorisation`, qui transmet ensuite le code au backend, cette fois avec la session.
- Data Portability refuse un nouvel accord tant que le précédent est actif (« Incremental auth is not allowed for the requested scopes »). Avant de redemander, le connecteur annule l'ancien par `authorization:reset` si son jeton fonctionne encore.

**Historique.** Par l'API seule : son premier export rend tout mon historique (voir l'essai ci-dessous). L'import Google Takeout, d'abord prévu, est donc retiré.

**Temps de visionnage.** Google ne donne pas le temps réellement regardé. On compte la durée de chaque vidéo, tirée de l'API Data v3 (clé publique) et entrée au journal comme enrichissement, sur le modèle de la durée des morceaux. L'interface dit que c'est la durée des vidéos. Une vidéo sans durée connue est comptée à part, jamais à zéro.

**Écartés et comptés par motif :** les publicités, les recherches, les posts consultés, les abonnements, les réactions (« Liked », « Disliked »…), les écoutes YouTube Music (déjà couvertes par la musique ; aucune dans mon historique), les Shorts et les vidéos supprimées ou privées (leur nature ne se sait plus).

**Essai sur le vrai compte, le 5 nov. 2026** (structure seulement, jamais les valeurs ; jeton et archives restés hors du dépôt) :

- **Consentement :** le scope restreint est accepté pour mon client « Desktop » non vérifié en mode Testing, une fois mon adresse ajoutée aux utilisateurs de test (sans elle : `403 access_denied`). Accès choisi : 180 jours ; Google rend quand même `refresh_token_expires_in = 604799`, soit 7 jours.
- **Export :** `portabilityArchive:initiate` sur `myactivity.youtube`, puis `archiveJobs/<id>/portabilityArchiveState` : terminé en 11 minutes environ. Deux zips sur `storage.googleapis.com`, sans redirection : `Portability/My Activity/YouTube/MyActivity.json` et un `archive_browser.json` sans intérêt.
- **Format :** une liste d'entrées au format de Takeout (`header`, `title`, `titleUrl`, `subtitles[{name, url}]`, `time`, `products`, `details`, `activityControls`, `description`). `time` en UTC ISO, à la milliseconde le plus souvent. Libellés en anglais (« Watched », « From Google Ads ») quand Takeout est en français : on reconnaît une vidéo à `titleUrl` en `/watch?v=` (id de 11 caractères, seul paramètre) et une publicité à `details`, jamais au texte. Le fichier mêle vidéos vues, recherches, posts et abonnements.
- **Historique :** 24 558 vidéos vues depuis sept. 2023, autant que Takeout (24 594). Environ 19 % des entrées sont des publicités. 2 039 vidéos vues n'ont plus de chaîne (supprimées ou privées ; leur titre est l'URL) : on garde l'id seul.
- **Stabilité :** deux exports du même jour (Takeout et Data Portability) ont 24 318 visionnages communs et diffèrent d'environ 1 % de chaque côté, sans décalage d'heure. Aucun doublon sur la paire (vidéo, instant).
- **Fréquence :** un second export dans les 24 h est refusé en `429 RESOURCE_EXHAUSTED_TIME_BASED`, avec l'heure de la prochaine autorisation (`timestamp_after_24hrs`).
- **Data v3 :** `videos.list?part=contentDetails,snippet` rend 42 vidéos sur 42 encore en ligne, aucune des 5 supprimées ; durées ISO 8601 (`PT9M9S`, `PT9S` pour les Shorts, `PT1H2M3S`). 1 unité de quota par lot de 50, sur 10 000 par jour.
- **Client Web :** un premier client Web supprimé donne `deleted_client`. Avec le client Desktop encore autorisé, le client Web reçoit « Incremental auth is not allowed » ; après `authorization:reset`, Google accepte l'adresse de retour en `ts.net` et passe à l'avertissement d'app non validée.
- **Restent à voir, par le connecteur lui-même :** le filtre `startTime` (le jeton d'essai est annulé ; les clés évitent de toute façon les doublons) et l'expiration effective du jeton au bout de 7 jours.

**Terminé quand**

- Une journée réelle correspond à mon historique YouTube, sans ses Shorts, dans le calendrier comme par le MCP.
- Tout l'historique est collecté, sans doublon à la relecture, et `admin rebuild` donne 0 différence.
- Après l'expiration du jeton, je renouvelle l'accord depuis la web app (iPhone comme Mac), et l'export suivant reprend sans trou.
- Ni clé, ni jeton, ni donnée personnelle dans le dépôt ou les logs ; le connecteur n'a pas accès à la base.
- YouTube a sa carte dans la page d'état : échéance du jeton, dernier export, prochain export permis, bouton « Renouveler ».
- L'affichage est vérifié à la largeur d'un iPhone et sur Mac, en clair et en sombre, et la durée y est présentée comme celle des vidéos.

**Construit le 5 nov. 2026, backend** : migrations `20261105130000_youtube.sql` (types `youtube.watch` et `youtube.video_info`, métriques `video.watch` et `video.duration`) et `20261105130100_item_display_search.sql` (recherche par le nom affiché), lecture en flux de l'export (`backend/src/youtube.rs`), connecteur `collector::youtube` (export de Data Portability toutes les 24 h au plus, fiches par Data v3, renouvellement anticipé par `authorization:reset`, date du dernier export reçu rapportée en `last_collected_at` et `error`/`service_unavailable` sans export depuis 48 h), `GET /v1/days/{date}/video`, le relais de l'accord en mémoire (`PUT /v1/sources/me/authorization`, `GET /v1/sources/me/authorization/code`, `POST /v1/authorizations/callback`, `authorization_url` dans `GET /v1/sources/status`) et le motif `consent_required` (voir le journal des décisions de [l'architecture](architecture.md), 5 nov. 2026). Écarts : la recherche lit aussi les noms affichés, car les clés de YouTube sont des identifiants ; le collecteur passe à 128 Mo. Reste la mise en service (`docs/deploiement.md`, « Mise à jour : YouTube »).

**Construit le 5 nov. 2026, web app** : carte YouTube du jour (vidéos, durée des vidéos dite « pas le temps regardé », vidéos sans durée à part, « Vidéo indisponible » sans lien ni chaîne, chaîne du jour, nouvelles chaînes, liens simples vers YouTube sans intégration, chacun précédé de la miniature de la vidéo, que le navigateur demande à `i.ytimg.com` sans Referer (seul ajout à la CSP) ; une journée après la dernière vue reçue dit « pas encore de données », l'export étant quotidien), carte de la page d'état (« Accès Google » à l'heure près, en couleur deux jours avant sans rendre la carte « À faire », « Prochain export », « Dernier export » (et la marche à suivre quand aucun export n'aboutit depuis 2 jours), bouton « Donner l'accord » ou « Renouveler l'accord » tiré de `authorization_url` quelle que soit la source, ouvert dans l'onglet même), page `/autorisation` (transmet `{state, code}` ou `{state, error}` une seule fois, retire le code de l'adresse, garde l'issue dans l'historique ; sans session, la connexion y ramène avec la requête), couleur `video.watch` du calendrier, Playwright `web/e2e/youtube.spec.ts`. Écart : le libellé d'une métrique garde sa majuscule de nom propre dans les phrases du calendrier (« 3 vidéos YouTube »).

**Retiré le 6 nov. 2026**, à ma demande : la section « Nouvelles chaînes » de la carte YouTube (comme pour Twitch ; la route les renvoie toujours, pour le MCP).

**Corrigé le 5 nov. 2026** : l'export de production contient aussi les réactions (« Liked » ou « Disliked https://… », 7 entrées dans l'export du 6 nov.), en `/watch?v=` comme une vue ; elles étaient entrées comme vidéos vues. Une vue exige désormais un préfixe de vue connu, une réaction est écartée et la fausse vue d'avant annulée par `record.cancel` ; un export sans aucune vue reconnue n'est pas lu (voir le journal des décisions de [l'architecture](architecture.md), 5 nov. 2026, et `docs/deploiement.md`, « Correctif : les réactions YouTube »).

**Corrigé le 5 nov. 2026** : seules les vidéos classiques entrent. Le premier export a fait entrer 24 555 vues, dont ≈85 % de Shorts d'après un échantillon. Data v3 classe chaque vidéo : un Short dure 3 min au plus et son lecteur est au moins aussi haut que large ; une vidéo absente de la réponse est supprimée ou privée, écartée aussi. Les vues en attente de classement restent dans l'état du connecteur ; celles d'avant sont annulées une fois par `record.cancel` (voir le journal des décisions de [l'architecture](architecture.md), 5 nov. 2026, « vidéos classiques seulement », et `docs/deploiement.md`, même section).

**Vérifié le 6 nov. 2026, sur le NAS (v0.7.0)** : l'export complet de 21 h 53 (prêt en 54 minutes environ) a relu 24 609 vues : 10 nouvelles, 1 091 doublons sans effet, 3 629 Shorts, 398 vidéos indisponibles et 7 réactions écartées, ainsi que 5 700 publicités, 583 recherches, 158 posts, 98 abonnements et 8 entrées d'autre nature ; aucun refus de l'API. Les corrections faites (« youtube journal corrections done »), `video.watch` compte 5 463 vues depuis le 17 sept. 2023 (24 555 avant) ; la fausse vue « Disliked » du 5 mai 2023 a disparu. Le 4 nov. 2026 montre ses 3 vidéos classiques, avec chaîne, titre et durée, par le MCP comme dans le calendrier (iPhone). `admin rebuild` : 0 différence. Critères remplis : journée réelle, historique sans doublon et rebuild, ni secret ni donnée personnelle dans les logs consultés (des compteurs seulement), carte de la page d'état, affichage iPhone et Mac. Reste : renouveler l'accord depuis la web app à l'expiration du jeton (vers le 12 nov.), puis vérifier que l'export suivant reprend sans trou.

## Twitch

Ouvert le 6 nov. 2026, à ma demande. Voir dans le calendrier, dès le lendemain matin, ma journée Twitch : le temps total et le temps par chaîne (les nouvelles chaînes, d'abord prévues, retirées de la carte : sans intérêt pour Twitch) ; et pouvoir demander à Claude « combien d'heures sur X ce mois-ci ». Les choix sont au journal des décisions de [l'architecture](architecture.md), 6 nov. 2026.

**Accès.** L'API Twitch (Helix) ne donne pas l'historique de visionnage d'un spectateur. Je regarde uniquement dans Firefox sur le Mac : une extension Firefox personnelle mesure la lecture en direct et l'envoie à l'API d'ingestion, avec le token de sa source `twitch`. Le téléphone et la TV sont hors champ.

**Ce qui compte.** Un live, une rediffusion ou un clip, pendant qu'il est en lecture, dans un onglet visible ou en arrière-plan, avec ou sans le son ; les publicités aussi. Une vidéo en pause ou en chargement ne compte pas. Deux streams en même temps : chaque chaîne reçoit son temps, et le total du jour est l'union des intervalles, pas leur somme.

**Mes choix** (à corriger si besoin) : seuil de silence de 3 jours (un week-end sans Firefox affichera « en attente ») ; jusqu'à l'import RGPD, presque toutes les chaînes apparaîtront comme « nouvelles » les premières semaines, sans bouton dédié ; pas de popup dans la barre d'outils en v1 ni de mise à jour automatique de l'extension (chaque version est signée puis réinstallée) ; la catégorie reste dans les détails.

**Étapes** (le backend dans sa propre PR, fusionné d'abord pour essayer l'extension contre le NAS ; l'extension et la web app ensemble, un commit chacune) :

1. **Backend** (fusionné le 6 nov. 2026, #17) : migration `20261106120000_twitch.sql` (type `twitch.watch`, métrique `stream.watch`, première de forme `duration`), interprète `twitch_watch`, sens générique de la forme `duration` (union des intervalles par jour de Paris) dans `/v1/durations`, `/v1/top` (classé par minutes) et le calendrier, `GET /v1/days/{date}/stream`, textes des outils MCP.
2. **Extension Firefox** (construite le 6 nov. 2026, `extension/`, sans release) : segments de 60 s au plus, file dans `storage.local`, heartbeat et état, page d'options ; signée par `web-ext sign` sur le Mac seulement (`extension/sign.sh`). Testée par `extension/test.sh` (page, segmenteur, file avec un faux `fetch`, lot validé contre le contrat, `web-ext lint`), puis essayée sur le vrai Twitch (ci-dessous) sans correction des sélecteurs du DOM (`SELECTORS` de `extension/src/lib/page.ts`).
3. **Web app** (construite le 6 nov. 2026) : carte Twitch du jour (temps total et temps à deux streams, chaînes par temps avec leurs contenus et leurs heures, chaîne inconnue, texte d'une journée vide), couleur fuchsia du calendrier, carte de la page d'état (dernier signal de Firefox, dernier envoi, dernier visionnage, consignes de silence et d'échec d'envoi propres à l'extension). Testée par `web/e2e/twitch.spec.ts` sur des chaînes fictives.

**Essai sur le vrai Twitch** (étape 0, fait le 6 nov. 2026 avec moi, extension temporaire chargée par about:debugging contre le NAS, source `twitch` créée après la v0.8.0). Sans aucune correction de `SELECTORS` :

- le battement passe : écriture depuis l'arrière-plan sans CORS, `Cross-Origin-Resource-Policy` de `web` sans effet, permission d'hôte sans port acceptée ;
- live : chaîne depuis l'URL, catégorie lue, segments de 60 s, la pause ferme le segment ;
- rediffusion (`/videos/<id>`) : chaîne lue dans la page, `vod` ;
- clip : chaîne et catégorie, `clip` ;
- mini-lecteur et onglet en arrière-plan : le live d'un autre onglet continue de compter sur sa chaîne pendant qu'un autre stream joue ; le total du jour en fait l'union ;
- changement de chaîne : un nouveau segment ;
- délai d'arrivée au NAS d'une à deux minutes (segment fermé au plus tard à 60 s, puis la file), l'heure enregistrée restant celle du début réel.

Non essayés : popout, clips.twitch.tv, page d'une chaîne hors ligne qui lit une rediffusion. À reprendre seulement si un écart apparaît.

**Vérifié le 7 nov. 2026**, sur le NAS : extension signée et installée dans Firefox ; une vraie soirée juste dans le calendrier et par le MCP ; deux streams en même temps (union au total, temps entier pour chacun) ; une session à cheval sur minuit et un Mac fermé en cours de stream ; `admin rebuild` sans différence. Restent le rattrapage hors ligne sans doublon, le silence de la page d'état quand l'extension est désactivée, et l'affichage sur l'iPhone et le Mac, en clair et en sombre.

**Terminé quand**

- La source est créée sur le NAS, et l'extension est signée et installée dans Firefox.
- Une vraie soirée correspond à ce que j'ai regardé, dans le calendrier comme par le MCP (`cumulative_duration` sur une chaîne).
- Deux streams en même temps donnent l'union dans le total, et chacun son temps entier.
- Une session à cheval sur minuit, et un Mac fermé en cours de stream, sont bien comptés.
- Des envois faits hors ligne rattrapent sans doublon.
- `admin rebuild` donne 0 différence.
- La carte de la page d'état passe en « silence » quand l'extension est désactivée, et revient.
- Ni token ni donnée personnelle dans le dépôt ou les logs.
- L'affichage est vérifié à la largeur d'un iPhone et sur Mac, en clair et en sombre.

## Steam

Ouvert le 6 nov. 2026, à ma demande. Suivre Steam : les heures jouées par jeu, le temps joué chaque jour sur chaque jeu, et les succès ; et pouvoir demander à Claude « combien d'heures sur X ce mois-ci ». Les choix sont au journal des décisions de [l'architecture](architecture.md), 6 nov. 2026, et dans la fiche Steam.

**Accès.** L'API Web de Steam, avec une clé personnelle (steamcommunity.com/dev/apikey) et mon identifiant Steam 64 bits, dans un connecteur du collecteur avec sa source `steam`, toutes les 15 min. `IPlayerService/GetOwnedGames` donne pour chaque jeu son `appid`, son nom, `playtime_forever` (minutes depuis toujours) et `rtime_last_played` ; `ISteamUserStats/GetPlayerAchievements` donne, jeu par jeu, chaque succès avec sa date de déblocage. Une clé Steam n'expire pas.

**Historique.** Il n'y en a pas, jour par jour : Steam ne donne que des compteurs cumulés. Le temps d'un jour se déduit de l'écart entre deux relevés successifs ; avant la mise en service, on n'aura que le total par jeu. Les succès, eux, arrivent avec leurs vraies dates, tout l'historique compris.

**Ce qui compte.** Le temps que Steam compte pour chaque jeu, hors ligne compris une fois synchronisé. L'écart entre deux relevés est placé juste avant la fin de la partie (`rtime_last_played` s'il tombe entre les deux relevés, sinon l'heure du relevé), en tranches d'une heure au plus, donc à quelques minutes près ; une partie à cheval sur minuit se répartit entre les deux jours. Les succès débloqués seulement, sans leur description.

**Mes choix** (à corriger si besoin) : seuil de silence de 6 h, comme Last.fm (le collecteur passe toutes les 15 min, qu'il y ait une partie ou non) ; pas de seuil de fraîcheur sur les métriques (une semaine sans jouer est normale) ; pas de découverte de jeu (un jeu acheté n'est pas découvert le jour où il est joué), revu le 7 nov. 2026 : un jeu joué pour la première fois après la mise en service est une découverte, un jeu déjà joué avant ne l'est jamais ; profil et « Détails des jeux » publics, nécessaires aux succès seulement ; un jeu jamais joué n'apparaît pas.

**Étapes** :

0. **Essai, avant tout code** (en partie fait le 6 nov. 2026, quelques `curl` avec ma clé, jamais dans le dépôt ; structure seulement) :
   - `GetOwnedGames` rend la liste (`appid`, `name`, `playtime_forever` en minutes, `rtime_last_played` en secondes Unix, 0 pour jamais, `playtime_disconnected` pour le hors-ligne, et des champs écartés : icône, compteurs par système, `content_descriptorids`) **même avec un profil privé**, pour ma propre clé ;
   - `GetPlayerAchievements` (`l=french`) : profil privé, `{"playerstats": {"error": "Profile is not public", "success": false}}` (d'où la raison `profile_private`) ; jeu sans succès, `success` sans liste `achievements` ; jeu avec succès, chaque succès avec `apiname`, `achieved` (1 ou 0), `unlocktime`, `name` (traduit si le jeu l'est, en anglais sinon) et `description` (écartée) ;
   - **reste à faire** : une partie d'une demi-heure avec un relevé toutes les 5 min, pour savoir si le compteur avance pendant la partie ou seulement à la fin, et si `rtime_last_played` en marque le début ou la fin. Le placement ci-dessus en dépend ; le journal garde les valeurs brutes, un rejeu le corrigera s'il le faut.
1. **Backend**, sur la branche `feat/steam` : la migration, les interprètes, le connecteur, la route `/games`, les tests et les docs.
2. **Web et MCP** : la carte du jour, la page d'état (consigne pour un profil privé), la fiche Sources, les tests de bout en bout, les captures iPhone et Mac, en clair et en sombre.
3. **Une seule PR**, `feat: tracker Steam, temps de jeu et succès`, qui emporte aussi la piste Beeper et la carte YouTube sans « Nouvelles chaînes ». Elle demande des actions sur le NAS : `compose.yaml` à recopier avant la fusion, la source, la clé (`docs/deploiement.md`, « Mise à jour : Steam »).

**Construit le 6 nov. 2026, backend** : migration `20261107120000_steam.sql` (types `steam.playtime` et `steam.achievement` ; métriques `game.play`, de forme `duration`, sa référence `game.total_playtime` et `game.achievement`), interprètes `steam_playtime` et `steam_achievement`, connecteur `collector::steam` (`STEAM_API_KEY`, `STEAM_ID`, `STEAM_TOKEN`, état `steam-state.json`), la raison `profile_private` dans le vocabulaire de l'état (contrat et `source_status.rs`), `GET /v1/days/{date}/games` sur la partie générique de la carte Twitch (`stream::measured_day`), le contrôle de santé du collecteur et le runbook. Testé contre un Steam simulé par `backend/tests/steam.rs` (points de départ, partie de 40 min, minuit, écart de 3 h en tranches, jeu acheté entre deux passages, état perdu, succès, profil privé, 401, 429, logs du vrai binaire, contrat, rejeu). Écarts : pas de `STEAM_SOURCE`, puisque le connecteur n'annule rien ; un écart de plus de deux semaines entre deux relevés ne compte aucun temps (point de départ) ; une liste de jeux sans `games` donne aussi `profile_private`. Restent la web app et le MCP (étape 2), puis l'essai de l'étape 0 et la mise en service.

**Construit le 6 nov. 2026, web app** : carte Steam du jour (`SteamCard.tsx`, `steam.ts`, `useSteam.ts`, `fetchDayGames`), montrée si « Jeux » ou « Succès » est choisi (depuis le 7 nov. 2026, si « Jeux » l'est, les succès n'ayant plus de filtre) : le temps de jeu du jour (jamais un zéro pour un jour à succès seul), le nombre de succès, puis chaque jeu avec son temps du jour, ses heures, son total Steam à la fin du jour (« 151 h au total ») et ses succès du jour avec leur heure ; un jeu qui n'a qu'un succès est listé sans temps ; chaque ligne ouvre la page du jeu sur le magasin Steam. Journée vide dite comme pour Twitch (« Pas de données Steam à cette date », « Pas encore de données pour ce jour… », « Pas de jeu ce jour-là »), alerte si le collecteur se tait. Couleur `--steam`, le bleu de Steam (`#1769d6`, `#4ea1ff` en sombre ; d'abord un vert olive, changé à ma demande le 7 nov. 2026). Page d'état : « Dernière partie », « Dernier succès », la consigne du profil privé et celle de la clé refusée (`STEAM_API_KEY`). Fiche Sources : l'arrivée par le collecteur, la clé d'API Web (sans échéance) et le token de la source. MCP : aucun code, un cas de bout en bout (`cumulative_duration`, `top`, `occurrences`). Testé par `web/e2e/steam.spec.ts` et `mcp/test/e2e.test.ts`, captures iPhone et Mac, clair et sombre. Restent l'essai de l'étape 0 et la mise en service.

**Corrigé le 7 nov. 2026**, à la mise en service : `GetPlayerAchievements` répond 500 pour certains jeux, et le passage échouait en boucle ; les succès ne sont plus demandés que pour un jeu à statistiques, et un refus propre à un jeu n'arrête plus la tournée (abandon après trois refus). Après le déploiement de la v0.12.1, le premier passage complet a envoyé les 74 succès de l'historique, tous acceptés, sans aucun refus de Steam.

**Revu le 7 nov. 2026, à ma demande** : les succès sortent des filtres et du calendrier (`game.achievement` passe à l'agrégat `none` : ni case, ni pastille, ni place dans `day_summary` ; la carte Steam, montrée si « Jeux » est choisi, garde leur nombre et leur liste par jeu ; le MCP les lit toujours par `occurrences` et `top`). Les jeux joués pour la première fois deviennent des découvertes (`game.play` avec `discovery = true`) : une section « Découvertes » dans la carte Steam, absente un jour sans nouveau jeu (ni titre ni « aucune »), et `discoveries` dans `GET /v1/days/{date}/games`. Pour qu'un jeu déjà joué avant le suivi n'en soit pas une, l'interprète déclare « déjà joué » (`game.known`, forme `declaration`, comme `music.known`) tout point de départ qui a déjà du temps : premier relevé à plus de zéro, état perdu, écart de plus de deux semaines. Un jeu à zéro au premier passage, ou acheté ensuite, devient une découverte à sa première partie. `read::day_discoveries` exclut désormais toute déclaration qui s'applique à la métrique, comme `read::discoveries` le faisait déjà. Testé par `backend/tests/steam.rs` (jeu déjà joué, jeu à zéro puis joué, jeu acheté, état perdu), `web/e2e/steam.spec.ts` (un jour à découverte, un jour sans : pas de section) et `mcp/test/e2e.test.ts`.

**Vérifié le 7 nov. 2026**, sur le NAS : carte d'état verte ; collecteur relancé sans aucun doublon (`accepted: 0`) ; carte d'état en alerte avec une clé refusée, puis revenue ; `admin rebuild` sans différence ; logs sans clé ni nom de jeu (des nombres seulement). Restent une vraie partie (prévue le 14-15 nov. 2026, qui fixe le placement de l'étape 0), les totaux comparés à Steam, les succès au bon jour et un nouveau au passage suivant, une partie à cheval sur minuit, et l'affichage sur l'iPhone et le Mac, en clair et en sombre.

**Terminé quand**

- Après une vraie partie, le calendrier, la carte du jour et le MCP (`cumulative_duration`, `top`) montrent le bon temps sur le bon jeu, à quelques minutes près.
- Une partie à cheval sur minuit est répartie entre les deux jours.
- Le total d'heures de chaque jeu correspond à celui affiché par Steam.
- L'historique des succès est arrivé avec ses vraies dates, et un nouveau succès apparaît au passage suivant.
- Le NAS arrêté puis relancé ne crée aucun doublon.
- `admin rebuild` ne donne aucune différence.
- La carte d'état passe en alerte quand la clé est révoquée, puis revient.
- Aucune clé ni donnée personnelle dans le dépôt ou dans les logs.
- La carte est vérifiée aux largeurs iPhone et Mac, en clair et en sombre.

## Déplacements (iPhone, Overland)

Ouvert le 7 nov. 2026, à ma demande (l'idée « Déplacements via géolocalisation » de [l'architecture](architecture.md)). Ce que je veux voir : la trace du jour sur une carte et les lieux où je suis resté. Les choix sont au journal des décisions de l'architecture, 7 nov. 2026, et dans la fiche « Position (iPhone) ».

**Accès.** iOS ne laisse lire ni l'historique de position d'Apple ni les « Lieux importants » : il faut une app tierce. **Overland** (gratuite, open source, aaronpk/Overland-iOS) enregistre en arrière-plan, garde les points tant que le serveur ne répond pas, et envoie des lots `{"locations": [Feature GeoJSON…]}` en `POST` avec `Authorization: Bearer <token>`. Elle envoie aussi les visites détectées par iOS. L'iPhone joint l'API par Tailscale, comme l'extension Twitch ; hors réseau, Overland garde ses points, rien n'est perdu.

**Vérifié dans le code d'Overland** (`GLManager.m`, le 7 nov. 2026), avant d'écrire la route : la forme du lot, les noms des propriétés (`timestamp` à la seconde en UTC, `horizontal_accuracy`, `altitude`, `speed`, `motion` en liste, `wifi`, `battery_level`, `device_id`…), les visites (`action: "visit"`, `arrival_date` et `departure_date`, `null` quand iOS ne les connaît pas ; envoyées une fois à l'arrivée, une fois au départ), les trajets (`type: "trip"`, et `trip` au niveau du lot), la réponse attendue (`{"result":"ok"}`) et le token en `Bearer`. Reste à confirmer sur un vrai lot de l'iPhone.

**Mes choix** (à corriger si besoin) :

- une route d'adaptation, `POST /v1/locations/overland`, qui traduit le lot et suit le chemin de `POST /v1/records` ; elle répond `ok` dès que le lot est écrit, doublons et rejets compris ;
- deux types, `overland.location` (un point) et `overland.visit` (une visite complète, départ connu) ; Wi-Fi, batterie et identifiants de l'appareil n'entrent jamais ;
- deux métriques, `location.point` (hors du calendrier, lue par la seule carte du jour) et `place.visit` (« Déplacements », le nombre de lieux du jour) ; le MCP voit les lieux à travers les zones de confidentialité, jamais un point ;
- pas de nom de lieu ni de ville en v1 : le géocodage inverse (Nominatim) est un chantier suivant, à décider à part ;
- source `iphone`, en poussée seule comme Twitch, seuil de silence de 2 jours, pas de `PUT status` (Overland ne sait pas en envoyer).

**Étapes** :

1. **Backend, MCP et docs** (PR 1) : la migration, la route d'adaptation, les interprètes, la route du jour, l'inventaire du MCP, les tests et les docs.
2. **Web** (PR 2) : la carte Déplacements du jour (`RouteMap.tsx`, polyligne et cercles des lieux, heure et durée en liste), la carte de la page d'état (Tailscale actif sur l'iPhone, Overland en suivi, position sur « Toujours »), la fiche Sources (arrivée par Overland et Tailscale, clé `sourceToken('iphone')`, sans échéance), les tests de bout en bout, les captures iPhone et Mac, en clair et en sombre.
3. **Mise en service** sur le NAS (`docs/deploiement.md`, « Mise à jour : position de l'iPhone »), puis une vraie journée.

**Construit le 7 nov. 2026, backend** : migration `20261108120000_location.sql` (types `overland.location` et `overland.visit` ; métriques `location.point` et `place.visit`), la route `POST /v1/locations/overland` (`overland.rs`, dans `NO_SESSION_ROUTES` : le token seulement ; 1 Mo et 500 Features au plus ; un type non accordé laisse le lot sur l'iPhone par un 403), les interprètes `overland_location` et `overland_visit`, la route de session `GET /v1/days/{date}/locations` (`location.rs` : la trace en morceaux, simplifiée à 5 m par le Douglas–Peucker des traces Garmin, extrait dans `geo.rs` ; les lieux qui touchent le jour ; `covered`), l'outil `route` du MCP réservé aux métriques qu'une trace éclaire, les tests (`backend/tests/location.rs` sur un lot fictif `fixtures/overland/batch.json`, en mer ; le MCP de bout en bout, lieu masqué dans la zone).

**Construit le 7 nov. 2026, web** : la carte « Déplacements » du jour (`LocationCard.tsx`, `useLocations.ts`, `location.ts`), derrière le filtre « Déplacements » : le nombre de lieux par arrivée, comme la case du mois (« et 1 depuis la veille » à part), la longueur de la trace, la carte OpenStreetMap (`RouteMap.tsx`, généralisé : morceaux de trace, points isolés, épingles numérotées, deux lieux à moins de 50 m sous une même épingle « 1 · 4 »), puis la liste des lieux par arrivée (heures, durée, « Depuis la veille », « Jusqu'au lendemain »), sans nom de lieu. Un jour hors de `covered` dit « pas de données » selon le dernier envoi de l'iPhone, jamais « aucun déplacement ». Couleur vert d'eau `--location`. La carte de la page d'état (« Dernier envoi de l'iPhone », dernière position, dernier lieu ; silencieux : Tailscale, Overland, localisation « Toujours », token refusé) et la fiche Sources (Overland par Tailscale, token de la source `iphone`, sans échéance). Tests : `location.test.ts`, `status.test.ts`, `e2e/location.spec.ts` (lots fictifs par la vraie route d'Overland, en mer, renvoi sans doublon, Wi-Fi et appareil absents des logs), captures iPhone et Mac, clair et sombre. **Reste la mise en service et une vraie journée.**

**7 nov. 2026, après la mise en service** (branche `feat/cartes-zoom-allure-sejours`), backend : les séjours détectés dans les points, calculés à la lecture par `location.rs` (150 m, 15 min ; une visite iOS l'emporte sur un séjour qu'elle recouvre), et le séjour en cours (aujourd'hui, iPhone entendu depuis moins de 70 min ; un point seul au bout de 10 min) ; la réponse de la route du jour passe de `visits` à `places` (`origin`, `ongoing`). Les traces des séances Garmin gardent aussi un point toutes les 15 s, pour l'allure (nouvelles séances seulement). Tests : `backend/tests/location.rs` (séjours horaires et nuit de la veille, visite qui l'emporte, séjour en cours, iPhone silencieux, autre jour, point isolé, point seul en cours), `geo.rs`, connecteur Garmin.

**7 nov. 2026, web** (même branche) : la carte « Déplacements » lit `places`. Tous les lieux, visites iOS et séjours détectés sans distinction, avec leur durée (`HH:MM – HH:MM` et « 1 h 45 », ou « depuis 17:14 » et « en cours ») ; le chiffre « Lieux » compte cette liste, par arrivée, et peut dépasser la case du mois, qui ne compte que les visites iOS. Le lieu où je suis encore s'annonce en tête de carte, « Ici depuis 17 h 14 · 1 h 12 », le temps passé avançant à chaque minute d'horloge (`useMinute.ts`), et son épingle porte un halo fixe, comme sa pastille dans la liste. Tests : `location.test.ts`, `e2e/location.spec.ts` (séjours par points horaires, séjour recouvert par une visite iOS, séjour en cours aujourd'hui), captures `deplacements-sejours` et `deplacements-en-cours`.

**10 nov. 2026, première vraie journée** : après 18 000 points en attente sur l'iPhone (Tailscale déconnecté depuis la veille), la trace et les lieux du 9 nov. sont arrivés, mais la distance affichait 50,8 km pour un aller-retour d'environ 6 km : les sauts du GPS à l'arrêt. Correctif (branche `fix/distance-sans-sejours`) : la trace ne garde plus les points pris pendant un lieu (voir le journal des décisions de [l'architecture](architecture.md)). À revérifier sur le 9 nov. après le déploiement.

**10 nov. 2026, les séances Garmin** (à ma demande, branche `feat/deplacements-seances`) : la carte Déplacements montre aussi les séances du jour qui ont une trace, la montre faisant foi pendant la séance ; les lieux sont coupés autour d'elles, et la distance les compte avec leur détail (voir le journal des décisions de [l'architecture](architecture.md)). Tests : `backend/tests/location.rs` (séance pendant un séjour à la maison ; course avec le téléphone vers un lieu, puis retour en voiture), `location.test.ts`, `e2e/location.spec.ts`. À vérifier sur une vraie course, avec puis sans le téléphone.

**Terminé quand**

- Une journée réelle de déplacements apparaît sur la carte du jour, avec la trace et les visites.
- Un lot renvoyé ne crée aucun doublon, et un jour sans aucun point s'affiche comme sans données, pas comme sans déplacement.
- Pour le jeton de service, le MCP ne voit ni point ni visite dans la zone du domicile.
- La source a sa carte à la page d'état et sa fiche dans Sources.
- Après une journée réelle, la consommation de batterie est jugée acceptable.

## GitHub

Ouvert le 7 nov. 2026, à ma demande. Suivre mon activité GitHub jour par jour : commits, pull requests ouvertes et fusionnées, reviews, issues et commentaires, avec les lignes ajoutées et supprimées ; et pouvoir demander à Claude « combien de commits tel jour », « combien de lignes sur X cette semaine ». Les choix sont au journal des décisions de [l'architecture](architecture.md), 7 nov. 2026, et dans la fiche GitHub.

**Mes choix.** Toutes les activités ; tous les dépôts, privés et organisations compris ; de chaque fait, le dépôt, le titre (première ligne du message, titre de la PR ou de l'issue) et les lignes, jamais le corps d'un message ni d'un commentaire ; le MCP voit dépôts, comptes et lignes, pas les titres ; tout l'historique, depuis la création du compte.

**Accès.** L'API GraphQL de GitHub, dans un connecteur du collecteur avec sa source `github`, toutes les 15 min. Un token d'accès personnel classique, scopes `repo` et `read:org` : un token « fine-grained » n'a qu'un propriétaire, il en faudrait un par organisation, chacun approuvé par elle. Le scope `repo` permet aussi d'écrire ; le connecteur ne fait que des requêtes de lecture. Échéance d'un an au plus, donnée par `GITHUB_TOKEN_EXPIRES_ON` et rapportée à la page d'état, comme la clé Garmin.

**Essai sur le vrai compte, le 7 nov. 2026** (`gh` du Mac, mêmes scopes ; des comptes seulement, jamais un titre ni un nom de dépôt) :

- Compte créé en nov. 2017, contributions de 2019 à 2026, 5 organisations ; 1 point par requête simple, 5 000 par heure.
- **`contributionsCollection`, la source du graphe de contributions, est écarté :** il cache les contributions privées même avec `repo` (1 229 « restreintes » en 2026 ; life-tracker, privé, n'y figure pas ; 394 PR contre 822 par la recherche). Le graphe de GitHub ne sert donc pas de référence de vérification.
- **Dépôts :** `viewer.repositories` (propriétaire, collaborateur, membre d'organisation) en donne 72, dont 54 privés et 32 d'organisation, mais les organisations en ont 101 lisibles : la liste réunit `viewer.repositories`, les dépôts de chaque organisation et `repositoriesContributedTo` (dépôts publics des autres).
- **Commits :** l'historique de la branche par défaut de chaque dépôt, filtré sur mon compte, marche sur un dépôt privé, avec dates d'auteur et de commit et lignes ajoutées et supprimées. La recherche de commits ne voit pas les dépôts privés.
- **PR, reviews, issues :** la recherche voit le privé : 822 PR (428 privées, 742 fusionnées), 225 PR des autres relues, 218 issues. Elle plafonne à 1 000 résultats : tranches d'un an au premier passage. **Commentaires :** 216 sur des issues et des PR, aucun sur des commits.

**Construit le 7 nov. 2026, backend** : migration `20261109120000_github.sql` (cinq types `github.*` ; métriques `code.commit` et `code.pull_request` dans le calendrier, `code.pull_request_merged`, `code.review`, `code.issue` et `code.comment` sans valeur du jour), interprètes, connecteur `collector::github` (`GITHUB_API_TOKEN`, `GITHUB_INGEST_TOKEN`, `GITHUB_TOKEN_EXPIRES_ON`, état `github-state.json`), la raison `sso_required` (une organisation SAML refuse le token), `GET /v1/days/{date}/github`, le contrôle de santé du collecteur. Testé contre un GitHub simulé par `backend/tests/github.rs`. Écarts : la fusion d'une PR est une métrique à part, pour ne pas compter deux fois une PR dans le calendrier ; les forks ne sont pas lus pour les commits, comme sur GitHub ; la source s'appelle `GITHUB_INGEST_TOKEN` et non `GITHUB_TOKEN`, déjà pris par `gh` et GitHub Actions.

**Construit le 7 nov. 2026, web app et MCP** : carte GitHub du jour (`GithubCard.tsx`, `github.ts`, `useGithub.ts`, `fetchDayGithub`), montrée si la pastille « GitHub » est choisie : commits et lignes du jour (`+43 −3`, « Lignes inconnues pour 1 commit » plutôt qu'un zéro), une phrase pour PR, fusions, reviews, issues et commentaires, puis chaque dépôt avec ses lignes (icône, titre, heure, détail), chacune ouvrant l'objet sur github.com ; « Découvertes » seulement s'il y en a ; journées vides dites comme Steam. Couleur `--github`, un vert olive (`#5c7a00`, `#b5e048` en sombre) : le vert des contributions de GitHub est déjà celui des pas. Filtres : une seule pastille « GitHub », qui coche ensemble commits et pull requests (à ma demande, 8 nov. 2026, comme « Activité » pour Garmin) ; pluriels corrigés dans le calendrier. Page d'état : « Dernier commit », « Dernière activité », l'échéance du token (orange à 14 jours) et les consignes de `key_rejected`, `sso_required` et `rate_limited`. Fiche Sources : l'arrivée par le collecteur, le token d'accès personnel (échéance vivante) et le token de la source. MCP : aucun code, un cas de bout en bout (`occurrences` par jour et par dépôt, `top`, lignes sans titre, `day_summary`, `discoveries`). Testé par `web/e2e/github.spec.ts` et `mcp/test/e2e.test.ts`, captures iPhone et Mac, clair et sombre.

**Revu le 8 nov. 2026, à ma demande** : une seule pastille « GitHub » dans les filtres, qui coche ensemble commits et pull requests (`METRIC_GROUPS`, comme « Activité »), puisque la carte du jour montre tout.

**Vérifié le 8 nov. 2026**, sur le NAS (v0.15.0) :

- Token classique sans échéance, à mon choix : `GITHUB_TOKEN_EXPIRES_ON` est facultative, la page d'état n'affiche alors pas d'échéance.
- Premier passage complet en quelques minutes : 155 appels, 143 dépôts (94 lus, les forks écartés), 2 029 commits, 1 566 faits de PR (822 ouvertes et 742 fusionnées à l'essai, plus les deux du jour), 307 reviews, 218 issues, 216 commentaires ; 4 336 acceptés, 0 doublon, 0 rejet, 0 recherche tronquée, aucune organisation SAML refusée. Collecteur `healthy`. Logs : des nombres seulement.
- Une vraie semaine par le MCP (`occurrences` `daily` et `top` sur `code.commit`, du 1er au 8 nov.) : 41 commits, chaque jour égal à `git log` de life-tracker plus l'API GitHub pour l'autre dépôt privé, à l'heure de Paris.
- `admin rebuild` sans différence ; affichage vérifié sur l'iPhone et le Mac, en clair et en sombre.

Restent la carte d'état avec un token refusé, puis revenue, et un commit poussé tard (vérifie aussi que `history(since:)` filtre par date de commit).

**Terminé quand**

- Une journée réelle correspond à github.com (commits, PR, reviews, issues, commentaires), dans le calendrier, la carte du jour et par le MCP.
- Le MCP répond juste à « combien de commits (PR, reviews, issues, commentaires, lignes) tel jour, telle période, sur tel dépôt ».
- Tout l'historique est collecté, sans doublon à la relecture ; `admin rebuild` donne 0 différence.
- Un commit poussé tard sur la branche par défaut apparaît à son jour.
- La carte d'état passe en alerte avec un token révoqué, puis revient ; l'échéance du token s'affiche.
- Ni token, ni titre, ni nom de dépôt dans les logs ou le dépôt ; le connecteur n'a pas accès à la base.
- La carte est vérifiée aux largeurs iPhone et Mac, en clair et en sombre.

## Riot

Ouvert le 12 nov. 2026, à ma demande. Je joue souvent à League of Legends, Teamfight Tactics et VALORANT, qui ne passent pas par Steam : noter chaque partie (heure, durée, file, résultat, champion, agent ou place), pour que le calendrier, la carte du jour et le MCP répondent à « combien d'heures de LoL ce mois-ci » ou « mon taux de victoire en classée ». Les choix sont au journal des décisions de [l'architecture](architecture.md), 12 nov. 2026.

**Accès.** Deux sources, deux connecteurs du collecteur, toutes les 15 min :

- `riot` (« Riot Games (LoL, TFT) »), par l'API officielle de Riot, routage `europe` : `account-v1` donne le PUUID depuis le Riot ID, `match-v5` (LoL) et `tft-match-v1` (TFT) les listes et le détail des parties. Riot exige un produit personnel par jeu : deux clés (`RIOT_LOL_API_KEY`, `RIOT_TFT_API_KEY`, en-tête `X-Riot-Token`), et le PUUID est chiffré par clé. Une clé personnelle approuvée n'expire pas ; limite de 20 appels par seconde et 100 par 2 min.
- `valorant` (« Valorant (HenrikDev) »), par l'API **non officielle** HenrikDev (`api.henrikdev.xyz`, clé « VALORANT Basic », en-tête `Authorization`) : Riot ne donne pas l'historique de VALORANT à une clé personnelle. Limite de 30 unités par minute, une page pouvant en coûter une dizaine.

**Historique.** Deux ans chez Riot : 624 parties de LoL (depuis le 24 nov. 2024) et 293 de TFT (depuis le 22 nov. 2024), toutes reprises au premier passage. VALORANT : les 36 dernières parties seulement (depuis le 11 avr. 2025), la fenêtre de Riot ; une fois en service, rien ne se perd tant que le collecteur tourne (seule une panne de plus de ≈ 36 parties en perdrait, et la carte d'état alerte bien avant). L'export RGPD, demandé le 12 nov. 2026 et reçu le 2 déc., ne donne l'historique que de VALORANT (≈ 2 625 lignes depuis 2021 : identifiant, début et fin, mode, type, résultat ; ni carte, ni agent, ni rounds) ; LoL et TFT n'y ont que des journaux de discussion, et leur historique est redemandé à Riot. Le passé de VALORANT s'importe une fois par l'outil `import-valorant` (construit le 2 déc. 2026 ; choix au journal des décisions de [l'architecture](architecture.md), 2 déc. 2026) : un type brut `valorant.export_match`, sous la source `valorant` et avec la clé de HenrikDev, pour que les ≈ 36 parties déjà reçues reviennent en `duplicate` ; files nommées comme chez HenrikDev ; le stand de tir compte comme temps de jeu, sans partie ; les parties personnalisées gardent leur résultat. Testé par `backend/tests/valorant_import.rs` (fixture fictive) et les tests de l'interprète. Reste à le jouer sur le NAS (`docs/deploiement.md`, « Import de l'historique VALORANT »), une fois vérifié que les parties de `valorant-state.json` sont bien dans l'export.

**Ce qui compte.** Une partie, à son début, avec sa durée : toute la partie en LoL (un remake compte aussi), **mon temps jusqu'à mon élimination** en TFT (`time_eliminated`, pas la durée de la partie ; le début est `gameCreation`, `game_datetime` en est la fin), la durée de la partie en VALORANT (parties terminées seulement). Le temps entre dans `game.play`, comme Steam, sous les jeux « League of Legends », « Teamfight Tactics » et « VALORANT » ; une partie à cheval sur minuit se répartit entre les deux jours, mais la partie elle-même est rangée au jour de son début. Ma ligne seulement : jamais les pseudos ni les données des autres joueurs.

**Mes choix** (à corriger si besoin) : seuil de silence de 2 jours pour chaque source ; pas de seuil de fraîcheur (une semaine sans jouer est normale) ; ces trois jeux ne sont jamais des découvertes (joués depuis bien avant le suivi) ; les « stored matches » de HenrikDev (34 parties éparses, sans durée) sont écartés ; le résultat est la victoire, la défaite ou le remake en LoL, la place en TFT (sans victoire ni défaite), la victoire, la défaite ou le nul (rounds égaux) en VALORANT ; le nom des files vient d'une table figée (file inconnue : « File {id} »).

**Étapes** :

0. **Essai, avant tout code** (fait le 12 nov. 2026, quelques `curl` avec mes clés, jamais dans le dépôt ; structure seulement) :
   - `account-v1` : Riot ID → PUUID (78 caractères) ; une clé neuve est refusée (401 « Unknown apikey ») quelques dizaines de secondes ;
   - LoL : `gameStartTimestamp`, `gameEndTimestamp` (ms), `gameDuration` (s), `queueId`, `gameMode`, `endOfGameResult` ; ma ligne : `championName`, `win`, `teamPosition`, `gameEndedInEarlySurrender` (remake : 13 sur 624) ; files de mon historique : 420 (210), 440 (145), 450 (138), 400 (123), 900 (6), 1700 (1), 1750 (1, `CHERRY`, une variante d'Arena) ;
   - TFT : `gameCreation` (début), `game_datetime` (fin ; l'écart avec `game_length` va de 2 à 244 s, l'attente du lobby), `game_length`, `queue_id`, `tft_game_type`, `tft_set_number` ; ma ligne : `placement`, `time_eliminated`, `partner_group_id` ; files : 1100 (209), 1160 (42, Double Up), 6130 (30, « Ao Shin's Ascent »), 1130 (6, Hyper Roll), 1090 (6) ;
   - VALORANT (HenrikDev) : `v4/matches/eu/pc/{nom}/{tag}?start&size=10`, 36 parties ; `match_id`, `started_at`, `game_length_in_ms`, `queue`, `map`, `is_completed`, ma ligne (`agent`, `team_id`), `teams[]` (`won`, `rounds`) ; en-têtes `x-ratelimit-remaining` et `x-ratelimit-reset`, 429 au-delà ;
   - premier passage réel (917 détails et les listes) en ≈ 20 min à 1,25 s par appel, sans erreur.
1. **Docs** : cette section, le journal des décisions, le runbook, `CLAUDE.md`.
2. **Backend**, branche `feat/riot` : migration, interprètes, deux connecteurs, `/games`, tests.
3. **Web et MCP** : section « Parties » de la carte du jour, deux cartes d'état, deux fiches Sources, `web/e2e/riot.spec.ts`, un cas MCP de bout en bout, captures iPhone et Mac, en clair et en sombre.
4. **PR** `feat: tracker Riot, parties de LoL, TFT et Valorant`, avec les actions sur le NAS (`compose.yaml`, sources, clés : `docs/deploiement.md`, « Mise à jour : Riot »).

**Construit le 12 nov. 2026, backend** : migration `20261112120000_riot.sql` (types `riot.lol_match`, `riot.tft_match`, `valorant.match` ; métrique `game.match`, événement riche, niveaux `game` et `character`, sans valeur du jour depuis la révision ci-dessous ; description de `game.play` élargie), interprètes `riot_lol_match`, `riot_tft_match` et `valorant_match` (temps en tranches d'une heure au plus depuis le début, `game.known` à chaque partie, la partie avec ses détails), connecteurs `collector::riot` (`RIOT_LOL_API_KEY`, `RIOT_TFT_API_KEY`, `RIOT_ID`, `RIOT_TOKEN`, état `riot-state.json`) et `collector::valorant` (`HENRIK_API_KEY`, `VALORANT_RIOT_ID`, `VALORANT_TOKEN`, état `valorant-state.json`), les parties du jour dans `GET /v1/days/{date}/games` (champ `matches`), le contrôle de santé du collecteur et le runbook. Testé par `backend/tests/riot.rs` et `backend/tests/valorant.rs` contre une API de Riot et un HenrikDev simulés (premier passage paginé puis seulement les nouvelles parties, état perdu sans doublon, 429 puis reprise, clé refusée puis revenue, une clé de jeu refusée sans bloquer l'autre, TFT au temps d'élimination, remake, minuit, rejeu identique, contrat, logs du vrai binaire). Restent la web app et le MCP (étape 3), puis la mise en service.

**Construit le 12 nov. 2026, web app et MCP** : la carte Steam devient la carte « Jeux » de tous les jeux ; chaque partie se range sous la ligne de son jeu (heure, résultat en couleur : Victoire, Défaite, Remake, Égalité, ou la place en TFT, « 1re », « 4e » ; champion et poste, ou agent et carte, avec la file et les rounds dessous ; durée), le jeu dit le nombre de parties et le bilan du jour (« 4 V – 2 D · 1 remake », « Top 4 : 2 sur 3 » en TFT), au-delà de six parties les cinq premières puis « N autres parties ». Page d'état : cartes `riot` et `valorant` (« Dernière partie » une seule fois, celle de `game.match` ; marche à suivre pour la clé refusée, la limite et la panne, HenrikDev rappelé non officiel avec sa fenêtre de ≈ 36 parties). Page Sources : fiches « Riot Games (LoL, TFT) » et « Valorant (HenrikDev) ». MCP : `discovery` ne renvoie plus la liste des marques « déjà connu » (une par partie) mais `first_marked_at` et `marks`.

**Revu le 12 nov. 2026, à ma demande** : une seule carte « Jeux » et un seul filtre « Jeux ». `game.match` passe à l'agrégat `none`, comme les succès Steam (migration `20261112120000_riot.sql` modifiée, pas encore déployée) : ni case du calendrier, ni pastille, ni place dans `day_summary` ; le MCP lit toujours les parties par `occurrences` et `top`. La carte, montrée si « Jeux » est choisi, garde en tête le temps de jeu du jour, le nombre de parties (s'il y en a) et de succès, puis deux sections à intertitre : « Steam » (temps, heures, total, succès ; une découverte porte l'étiquette « Découverte » sur sa ligne, au lieu d'une liste à part qui la répétait) et « Riot » (LoL, TFT, VALORANT, leurs parties et leurs bilans). Une section vide ce jour-là ne s'affiche pas ; un jour sans rien du tout se dit pour toute la carte (« pas de données » ≠ « pas de jeu »), et le silence d'une source par l'alerte du haut. Bilans en espaces insécables (« 1 remake » ne se coupe plus). Fichiers renommés : `GamesCard.tsx`, `games.ts`, `useGames.ts`. Les sections « Steam » et « Riot » se plient et se déplient par leur intertitre (bouton à chevron, `aria-expanded`, `aria-controls`, clavier) ; ouvertes par défaut, une section pliée garde son résumé sur l'intertitre (« 5 h 49 · 12 parties », « 45 min · 1 jeu »), et le pli de chacune est gardé dans le navigateur (`games.folded`), pour tous les jours ; repli en hauteur par une transition de 220 ms, en simple fondu si le mouvement est réduit. Testé par `web/e2e/riot.spec.ts` (Steam et Riot le même soir, Riot seul, un jour sans partie, le mois sans « Parties », les cartes d'état en alerte, les fiches, captures iPhone et Mac en clair et en sombre), `web/e2e/steam.spec.ts`, des tests unitaires (`games.test.ts`, `status.test.ts`), `backend/tests/riot.rs` (pas de case pour les parties) et un cas de bout en bout du MCP (`cumulative_duration` sur `riot:lol` et `riot:tft`, `top` des personnages, `occurrences` de `game.match`, `discovery`). Reste la mise en service.

**Terminé quand**

- Le premier passage est complet : 624 parties de LoL, 293 de TFT et les 36 de VALORANT acceptées.
- Le collecteur relancé ne crée aucun doublon (`accepted: 0`).
- Une soirée de jeu apparaît au bon jour dans le calendrier, la carte du jour et le MCP (`cumulative_duration`, `occurrences`), au bon temps par jeu.
- Une partie de TFT compte mon temps jusqu'à mon élimination, depuis le début de la partie.
- La carte d'état de chaque source passe en alerte avec une clé refusée, puis revient.
- `admin rebuild` ne donne aucune différence.
- Aucune clé, aucun Riot ID, champion, agent ni nom de carte dans le dépôt ou dans les logs.
- La carte est vérifiée aux largeurs iPhone et Mac, en clair et en sombre.

## ListenBrainz

Ouvert le 3 déc. 2026, à ma demande. Depuis le 1er déc. 2026, Last.fm exige un abonnement Pro du propriétaire de la clé pour toute lecture par l'API (`403`, erreur `33` « Pro Required ») ; l'envoi des écoutes reste gratuit. Le connecteur Last.fm ne reçoit plus rien depuis le 1er déc. à 12 h 14 (heure de Paris). Les écoutes doivent continuer d'arriver dans le life tracker, sans abonnement : par ListenBrainz (MetaBrainz, gratuit, API publique), où FastScrobbler envoie mes écoutes en plus de Last.fm depuis le 3 déc. 2026. Rien ne change pour la lecture : mêmes écoutes `music.listen`, mêmes clés, mêmes découvertes, minutes d'écoute, calendrier et MCP.

**Mes choix.**

- ListenBrainz, alimenté par FastScrobbler (déjà mon scrobbler), qui envoie aussi à Last.fm : mon profil Last.fm continue de se remplir.
- **Last.fm est coupé** : variables `LASTFM_*` retirées de `collector.env`, source `lastfm` révoquée. Ses écoutes et ses durées restent au journal et dans les vues. Si je prends un jour le Pro, on recrée une source.
- Le trou du 1er au 3 déc. 2026 (sur Last.fm seulement) est hors de ce chantier : un nouvel export Apple le comblera, à décider à part.

**Essai, le 3 déc. 2026** (`curl` sur l'API publique, structure seulement) : `GET https://api.listenbrainz.org/1/user/{user}/listens?count=1` répond sans token. Une écoute : `listened_at` et `inserted_at` (secondes UTC), `recording_msid`, `user_name`, et `track_metadata` : `artist_name`, `track_name`, `release_name`, `additional_info` (`duration_ms`, `release_artist_name`, `submission_client` « FastScrobbler », `submission_client_version`). **FastScrobbler envoie la durée du titre**, donc aucun enrichissement à demander. **Une écoute arrive en retard** : jouée à 9 h 01, enregistrée à 9 h 52. Une écoute « en cours » (*playing now*) n'est pas dans cette liste.

**Accès.** Un connecteur `collector::listenbrainz` dans le collecteur, avec sa source `listenbrainz`, toutes les 5 min, comme Last.fm. `GET /1/user/{user}/listens`, `min_ts` et `max_ts` sur `listened_at`, plus récentes d'abord. Le token utilisateur de ListenBrainz (`Authorization: Token …`) est facultatif et n'élargit que les limites d'appels ; il n'expire pas. Limites annoncées par les en-têtes `X-RateLimit-Remaining` et `X-RateLimit-Reset-In`, `429` au-delà.

**Journal.** Un nouveau type `listenbrainz.listen` (v1), l'écoute telle que renvoyée, sans `user_name` ni `user_id` (mon choix : le compte est dans la configuration, pas dans chaque écoute). Clé : `<listened_at>:<recording_msid>`, l'identité d'une écoute chez ListenBrainz, donc `duplicate` à toute relecture, même après la perte de l'état. Date de l'enveloppe : `listened_at`.

**Interprète** `listenbrainz_listen`, sans mémoire :

- une écoute `music.listen` par `attributed_listen` (artiste `artist_name`, album `release_name`, titre `track_name`, sans `played_ms` : la durée du titre n'est pas le temps écouté), donc mêmes crédits et mêmes clés que Last.fm et l'export Apple ;
- si `additional_info.duration_ms` (ou `duration`, en secondes, que d'autres clients envoient) est un entier positif, une durée `music.track_duration` pour la clé du titre, comme `lastfm.track_info` : la vue des minutes prend déjà la plus récente par titre. Sans durée, celle déjà connue du titre (Last.fm, Apple) s'applique ;
- sans artiste ni titre lisible : erreur d'interprétation, comme Last.fm.

**Connecteur.** Premier passage : tout l'historique du compte (quelques écoutes). Ensuite, à chaque passage, la fenêtre depuis le curseur moins 48 h, pour rattraper les écoutes enregistrées en retard, page par page vers le passé (`max_ts` = la plus ancienne vue), envoyée par lots. État `listenbrainz-state.json` (le curseur). Signal de vie après un appel réussi ; `last_collected_at` au dernier passage réussi. Correspondance de l'état : utilisateur inconnu (`404`) ou token refusé (`401`) en `action_required`/`key_rejected` ; `429` en `rate_limited`, en respectant le délai ; le reste en `service_unavailable` ; ingestion en `ingest_failed`. Logs : des nombres seulement, jamais un nom d'utilisateur, un artiste ni un titre.

**Configuration.** Le connecteur s'active avec `LISTENBRAINZ_USER`, et demande `LISTENBRAINZ_INGEST_TOKEN` (le token de la source `listenbrainz` ; pas `LISTENBRAINZ_TOKEN`, qu'on confondrait avec celui de ListenBrainz). Facultatifs : `LISTENBRAINZ_API_TOKEN` (le token utilisateur), `LISTENBRAINZ_INTERVAL_SECONDS` (300) et, pour les tests, `LISTENBRAINZ_API_URL`. Contrôle de santé du collecteur : `listenbrainz-state.json` frais si `LISTENBRAINZ_USER` est fourni.

**Last.fm, côté code** (mon choix) : le connecteur `collector::lastfm`, ses variables et son contrôle de santé sont retirés ; les types `lastfm.*` et leurs interprètes restent, puisque le journal les garde et qu'un `rebuild` les relit. Le retour au Pro se ferait par l'historique git.

**Priorité.** ListenBrainz fait foi sur `music.listen` à partir de sa première écoute. Jusqu'au 3 déc. 2026, `admin set-precedence` effaçait toutes les plages de la métrique avant d'écrire la sienne, ouverte : il aurait effacé celle de Last.fm, qui cache les écoutes de l'export Apple sur sa période (doubles comptes, découvertes et minutes faussées) ; et sans rien faire, la plage ouverte de Last.fm cacherait toutes les écoutes de ListenBrainz. **`set-precedence` enchaîne donc désormais les plages** (mon choix) : la plage qui contient `--from` est fermée à cette date, les plages antérieures restent, la nouvelle commence là ; une plage qui commencerait après `--from` est refusée plutôt qu'écrasée. Sur le NAS : `admin set-precedence music.listen listenbrainz` (sans date : sa première écoute, le 3 déc.), d'où Last.fm jusqu'au 3 déc., puis ListenBrainz. Combler plus tard le trou du 1er au 3 déc. par un export Apple demandera d'y insérer une plage Apple : ce sera décidé avec ce comblement, pas ici.

**Web app.**

- Musique : la source en direct devient `listenbrainz`, et toute autre source compte comme un historique (mon choix, plutôt qu'une liste de noms) : un jour couvert par Last.fm ou l'export Apple est connu, le 1er au 3 déc. reste « pas de données ». Les textes d'un jour vide et l'alerte de la carte disent « ListenBrainz ».
- Page d'état : la carte de `listenbrainz` (« Dernière écoute », consignes de `key_rejected` et de `rate_limited`, et l'indice « aucune écoute depuis 3 jours : vérifie que FastScrobbler envoie à ListenBrainz ») ; la carte Last.fm disparaît avec la révocation.
- Page Sources : la fiche Musique dit l'arrivée par ListenBrainz et FastScrobbler, avec Last.fm jusqu'au 1er déc. 2026 et l'export Apple avant ; clés : le token utilisateur ListenBrainz (`LISTENBRAINZ_API_TOKEN`, sans échéance), le token de la source `listenbrainz` et celui de la source `apple`.
- Nom affiché de la source dans le calendrier : « ListenBrainz ».

**MCP** : aucun code, la musique est déjà générique ; un cas de bout en bout avec des écoutes `listenbrainz.listen` (`occurrences`, `cumulative_duration` avec la durée de l'écoute).

**Sur le NAS, à la mise en service** : recopier `compose.yaml` (contrôle de santé) ; `admin create-source listenbrainz --silence-threshold "6 hours" --label "ListenBrainz"`, puis `admin grant-kind listenbrainz listenbrainz.listen` ; dans `collector.env`, ajouter `LISTENBRAINZ_USER`, `LISTENBRAINZ_INGEST_TOKEN`, `LISTENBRAINZ_API_TOKEN` et retirer `LASTFM_API_KEY`, `LASTFM_USER`, `COLLECTOR_TOKEN` ; `admin revoke-source lastfm` ; après la première écoute reçue, `admin set-precedence music.listen listenbrainz`.

**Étapes** :

1. **Docs** : cette section, le journal des décisions et la musique dans l'architecture (source en direct, types, silence), le runbook de `docs/deploiement.md`, `CLAUDE.md`.
2. **Backend** : migration (type `listenbrainz.listen`), interprète, connecteur, retrait du connecteur Last.fm, `set-precedence` qui enchaîne les plages, tests contre un ListenBrainz simulé.
3. **Web et MCP** : musique, carte d'état, fiche Sources, nom de la source, un cas MCP de bout en bout, captures iPhone et Mac, en clair et en sombre.
4. **PR** `feat: écoutes par ListenBrainz, à la place de Last.fm`, avec les actions sur le NAS.

**Construit le 3 déc. 2026** (branche `feat/listenbrainz` ; choix au journal des décisions de [l'architecture](architecture.md), 3 déc. 2026) :

- **`set-precedence` enchaîne les plages** : dans une seule transaction, la plage qui contient `--from` est fermée à cette date, une plage qui commence exactement à `--from` est remplacée, les plages antérieures restent ; s'il existe une plage qui commence après `--from`, refus (« une priorité de music.listen commence après … : rien n'est changé ») et rien ne change. Testé par `backend/tests/apple.rs` (Apple, puis Last.fm, puis ListenBrainz : chacune visible sur sa seule plage).
- **Type et interprète** : migration `20261203120000_listenbrainz.sql` (type `listenbrainz.listen`, schéma 1, aucune métrique nouvelle), interprète `listenbrainz_listen` (v1) : une `music.listen` par `attributed_listen`, et une `music.track_duration` pour chaque écoute qui a sa durée (`duration_ms`, ou `duration` en secondes), la plus récente par titre faisant foi dans la vue des minutes.
- **Connecteur** `collector::listenbrainz` (`LISTENBRAINZ_USER`, `LISTENBRAINZ_INGEST_TOKEN`, `LISTENBRAINZ_API_TOKEN` facultatif, état `listenbrainz-state.json`), toutes les 5 min, pages de 100 vers le passé. **Le curseur n'avance qu'à la fin d'un passage complet** (page vide, ou borne du curseur moins 48 h franchie) : un passage interrompu (erreur, `429`, quota épuisé avec un `X-RateLimit-Reset-In` de 60 s ou plus) relit la même fenêtre au suivant, en `duplicate`. Une page qui ne recule pas sous la précédente `max_ts` arrête le passage en `service_unavailable` (motif `order`), plutôt qu'une boucle. Limite acceptée : des écoutes à la même seconde, coupées entre deux pages, peuvent manquer (rare). Une écoute sans `recording_msid` ou sans heure entière est ignorée et comptée. Testé par `backend/tests/listenbrainz.rs` contre un ListenBrainz simulé (premier passage paginé puis relecture en `duplicate`, écoute en retard rattrapée, token envoyé seulement s'il est donné, utilisateur inconnu ou token refusé puis revenu, `429`, quota épuisé, premier passage interrompu puis repris, API qui ne recule pas, écoute sans `recording_msid`, contrat, logs du vrai binaire).
- **Last.fm retiré du collecteur** : `collector::lastfm`, ses variables (`LASTFM_API_KEY`, `LASTFM_USER`, `COLLECTOR_TOKEN`, `COLLECT_INTERVAL_SECONDS`) et son contrôle de santé (`state.json`) ; les types `lastfm.*` et leurs interprètes restent. `compose.yaml` vérifie `listenbrainz-state.json`, `.env.example` et `.env.prod.example` donnent les variables de ListenBrainz.
- **Web app** : la source en direct de la musique est `listenbrainz`, toute autre (Last.fm, Apple) compte comme historique ; carte d'état de `listenbrainz` (utilisateur ou token refusés, limite d'appels, indice FastScrobbler) ; fiche Musique de la page Sources ; « ListenBrainz » dans le calendrier. Testé par `web/e2e/music.spec.ts` (minutes d'une écoute ListenBrainz, source muette, captures iPhone et Mac), `web/e2e/calendar.spec.ts` et les tests unitaires (`status.test.ts`, `sources.test.ts`, `calendar.test.ts`).
- **MCP** : aucun code ; un cas de bout en bout (`mcp/test/e2e.test.ts`) avec deux écoutes `listenbrainz.listen` (`occurrences`, `top`, `cumulative_duration` par leur durée).

Reste la mise en service (`docs/deploiement.md`, « Mise à jour : ListenBrainz ») ; aucun critère ci-dessous n'est encore vérifié, tous demandent la production.

**Terminé quand**

- Une écoute sur l'iPhone apparaît, au bon jour et à la bonne heure, dans le calendrier, la carte du jour et par le MCP, avec ses minutes d'écoute.
- Une écoute enregistrée en retard par ListenBrainz est rattrapée.
- Le collecteur relancé ne crée aucun doublon ; `admin rebuild` ne donne aucune différence.
- Les écoutes Last.fm d'avant le 1er déc. 2026 et l'export Apple restent visibles et comptés comme avant : après `set-precedence`, `admin coverage music.listen` et un mois passé donnent les mêmes nombres qu'avant.
- La carte d'état de `listenbrainz` passe en alerte avec un utilisateur inconnu, puis revient ; la carte Last.fm n'apparaît plus.
- Aucun token, nom d'utilisateur, artiste ni titre dans le dépôt ou les logs.
- La carte Musique et la page d'état sont vérifiées aux largeurs iPhone et Mac, en clair et en sombre.

## Twitch : import de l'historique (export RGPD)

À faire, seulement quand je le demanderai. L'extension ne voit que ce que je regarde à partir de son installation ; l'export de mes données que j'ai demandé à Twitch (RGPD) devrait contenir mon historique de visionnage. Quand il arrivera : relever sa structure (jamais les valeurs), décider de ce qu'il donne vraiment (durées ou seulement des débuts de lecture), et l'importer par l'API d'ingestion comme l'import Apple, avec la réconciliation qu'il faudra (`admin set-precedence`) là où il recouvre l'extension. Les découvertes se recalculeront d'elles-mêmes.

## Ouvrir la web app sur Internet

À terme, je veux accéder à la web app sans Tailscale, avec une authentification. Il faudra alors :

- un domaine et HTTPS ;
- limiter les tentatives de connexion ;
- décider d'un second facteur ou d'une passkey ;
- revoir tout ce qui devient exposé.

L'API d'ingestion et la base restent hors de ce périmètre tant qu'aucun besoin ne les concerne.
