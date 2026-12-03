//! Le binaire `collect` : jamais d'URL de base, au moins un connecteur, des messages sans secret.

use std::process::Command;

#[test]
fn collect_never_receives_a_database_url_and_requires_a_connector() {
    let run = |envs: &[(&str, &str)]| {
        let output = Command::new(env!("CARGO_BIN_EXE_life-tracker"))
            .arg("collect")
            .env_clear()
            .env("DATABASE_URL", "postgres://ignored")
            .env("INGEST_URL", "http://127.0.0.1:9")
            .envs(envs.iter().copied())
            .output()
            .unwrap();
        assert!(!output.status.success());
        String::from_utf8_lossy(&output.stderr).into_owned()
    };
    let none = run(&[]);
    assert!(
        none.contains("LISTENBRAINZ_USER")
            && none.contains("GARMIN_API_KEY")
            && none.contains("YOUTUBE_CLIENT_ID")
            && none.contains("STEAM_API_KEY")
            && none.contains("GITHUB_API_TOKEN")
            && none.contains("RIOT_LOL_API_KEY")
            && none.contains("HENRIK_API_KEY"),
        "{none}"
    );
    let half = run(&[("RIOT_LOL_API_KEY", "cle-fictive"), ("RIOT_ID", "Nom#TAG")]);
    assert!(
        half.contains("RIOT_TFT_API_KEY") && half.contains("RIOT_TOKEN"),
        "{half}"
    );
    assert!(
        !half.contains("cle-fictive") && !half.contains("Nom#TAG"),
        "{half}"
    );
    let half = run(&[("HENRIK_API_KEY", "cle-fictive")]);
    assert!(half.contains("VALORANT_TOKEN"), "{half}");
    assert!(!half.contains("cle-fictive"), "{half}");
    let half = run(&[("GARMIN_API_KEY", "cle-fictive")]);
    assert!(half.contains("GARMIN_TOKEN"), "{half}");
    assert!(!half.contains("cle-fictive"), "{half}");
    let half = run(&[("LISTENBRAINZ_USER", "u")]);
    assert!(half.contains("LISTENBRAINZ_INGEST_TOKEN"), "{half}");
    let none = run(&[("LASTFM_API_KEY", "cle-fictive")]);
    assert!(none.contains("aucun connecteur"), "{none}");
    let half = run(&[
        ("STEAM_API_KEY", "cle-fictive"),
        ("STEAM_ID", "76500000000000001"),
    ]);
    assert!(half.contains("STEAM_TOKEN"), "{half}");
    assert!(
        !half.contains("cle-fictive") && !half.contains("76500000000000001"),
        "{half}"
    );
    let half = run(&[("GITHUB_API_TOKEN", "ghp_jetonfictif")]);
    assert!(half.contains("GITHUB_INGEST_TOKEN"), "{half}");
    assert!(!half.contains("ghp_jetonfictif"), "{half}");
    let unreadable = run(&[
        ("GITHUB_API_TOKEN", "ghp_jetonfictif"),
        ("GITHUB_INGEST_TOKEN", "token-fictif"),
        ("GITHUB_TOKEN_EXPIRES_ON", "dans un an"),
    ]);
    assert!(
        unreadable.contains("GITHUB_TOKEN_EXPIRES_ON"),
        "{unreadable}"
    );
    assert!(!unreadable.contains("ghp_jetonfictif"), "{unreadable}");
}
