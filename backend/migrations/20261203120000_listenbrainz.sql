-- ListenBrainz, la source de la musique en direct à la place de Last.fm (voir le journal des décisions
-- de l'architecture). Le connecteur écrit chaque écoute telle que l'API la renvoie, sans le nom du
-- compte, sous la clé `<listened_at>:<recording_msid>`. Aucune métrique nouvelle : `music.listen` et
-- `music.track_duration`, comme `lastfm.scrobble` et `lastfm.track_info`. Aucun secret ici.

INSERT INTO core.kinds (kind, current_schema_version, description) VALUES
  ('listenbrainz.listen', 1, 'Une écoute telle que renvoyée par l''API de ListenBrainz, sans le nom du compte');
