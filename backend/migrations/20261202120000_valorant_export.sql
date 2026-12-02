-- L'historique de VALORANT, par l'export RGPD de Riot (reçu le 2 déc. 2026 ; voir le journal des
-- décisions de l'architecture). Un type brut à part plutôt qu'une réécriture en `valorant.match` : le
-- journal garde ce que dit l'export, tel quel. L'outil `import-valorant` l'envoie sous la source
-- `valorant`, avec la clé du connecteur HenrikDev (`valorant:<identifiant>`) : une partie déjà reçue
-- par HenrikDev revient en `duplicate`. Aucune métrique nouvelle : `game.play`, `game.known` et
-- `game.match`, comme `valorant.match`. Aucun secret ici.

INSERT INTO core.kinds (kind, current_schema_version, description) VALUES
  ('valorant.export_match', 1, 'Une partie de VALORANT de l''export RGPD de Riot, à son début : identifiant, début et fin en UTC, mode, type de partie, résultat (victoire ou défaite) et région ; ni carte, ni agent, ni rounds, que l''export ne donne pas');
