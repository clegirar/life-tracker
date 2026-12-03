# À reprendre

Notes pour plus tard, hors POC. On ne les traite que sur demande.

- [ ] **Carte Musique de la page du jour.** L'interface ne me plaît pas (noté le 4 nov. 2026, après la v0.2.0). Me demander ce qui gêne avant de proposer des pistes, en maquettes, comme pour l'affichage de plusieurs métriques.
- [ ] **Retour à une image plus ancienne après une migration.** `sqlx::migrate!()` refuse sans doute une base qui porte une migration qu'il ne connaît pas (`VersionMissing`) : l'ancien backend ne démarrerait plus. Les « Retour arrière » de `docs/deploiement.md` se contredisent : celui de l'étape 9 le dit, ceux de Garmin, YouTube, Twitch, etc. disent que l'ancienne version ignore les nouveaux registres. Ça concerne aussi la migration ListenBrainz (`20261203120000_listenbrainz.sql`). À vérifier par un essai, puis corriger la doc ou tolérer les migrations inconnues (`set_ignore_missing`). Noté le 3 déc. 2026, avant la PR #39.
