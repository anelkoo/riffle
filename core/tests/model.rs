use riffle_core::api::Track;
use riffle_core::config::Config;
use rspotify::model::FullTrack;
use serde_json::{Value, json};

const SAMPLE_TRACK_JSON: &str = r#"{
  "album": {
    "album_type": "album",
    "artists": [
      {
        "external_urls": { "spotify": "https://open.spotify.com/artist/0OdUWJ0sBjDrqHygGUXeCF" },
        "href": "https://api.spotify.com/v1/artists/0OdUWJ0sBjDrqHygGUXeCF",
        "id": "0OdUWJ0sBjDrqHygGUXeCF",
        "name": "Artist One",
        "type": "artist",
        "uri": "spotify:artist:0OdUWJ0sBjDrqHygGUXeCF"
      }
    ],
    "external_urls": { "spotify": "https://open.spotify.com/album/2up3OPMp9Tb4dAKM22WXQ8" },
    "href": "https://api.spotify.com/v1/albums/2up3OPMp9Tb4dAKM22WXQ8",
    "id": "2up3OPMp9Tb4dAKM22WXQ8",
    "images": [
      { "url": "https://example.com/640.jpg", "height": 640, "width": 640 },
      { "url": "https://example.com/300.jpg", "height": 300, "width": 300 },
      { "url": "https://example.com/64.jpg", "height": 64, "width": 64 }
    ],
    "name": "Test Album",
    "release_date": "2024-01-01",
    "release_date_precision": "day",
    "total_tracks": 10,
    "type": "album",
    "uri": "spotify:album:2up3OPMp9Tb4dAKM22WXQ8"
  },
  "artists": [
    {
      "external_urls": { "spotify": "https://open.spotify.com/artist/0OdUWJ0sBjDrqHygGUXeCF" },
      "href": "https://api.spotify.com/v1/artists/0OdUWJ0sBjDrqHygGUXeCF",
      "id": "0OdUWJ0sBjDrqHygGUXeCF",
      "name": "Artist One",
      "type": "artist",
      "uri": "spotify:artist:0OdUWJ0sBjDrqHygGUXeCF"
    },
    {
      "external_urls": { "spotify": "https://open.spotify.com/artist/1A2GTWGtFfWp7KSQTwWOyo" },
      "href": "https://api.spotify.com/v1/artists/1A2GTWGtFfWp7KSQTwWOyo",
      "id": "1A2GTWGtFfWp7KSQTwWOyo",
      "name": "Artist Two",
      "type": "artist",
      "uri": "spotify:artist:1A2GTWGtFfWp7KSQTwWOyo"
    }
  ],
  "disc_number": 1,
  "duration_ms": 215000,
  "explicit": false,
  "external_ids": { "isrc": "TEST00000001" },
  "external_urls": { "spotify": "https://open.spotify.com/track/4iV5W9uYEdYUVa79Axb7Rh" },
  "href": "https://api.spotify.com/v1/tracks/4iV5W9uYEdYUVa79Axb7Rh",
  "id": "4iV5W9uYEdYUVa79Axb7Rh",
  "is_local": false,
  "is_playable": true,
  "name": "Test Track",
  "preview_url": null,
  "track_number": 1,
  "type": "track",
  "uri": "spotify:track:4iV5W9uYEdYUVa79Axb7Rh"
}"#;

#[test]
fn track_from_full_track_maps_fields_and_picks_smallest_image_at_least_64px() {
    let full: FullTrack = serde_json::from_str(SAMPLE_TRACK_JSON).unwrap();
    let track = Track::from(full);

    assert_eq!(track.name, "Test Track");
    assert_eq!(track.uri, "spotify:track:4iV5W9uYEdYUVa79Axb7Rh");
    assert_eq!(track.artists, "Artist One, Artist Two");
    assert_eq!(track.album, "Test Album");
    assert_eq!(
        track.album_uri.as_deref(),
        Some("spotify:album:2up3OPMp9Tb4dAKM22WXQ8")
    );
    assert_eq!(track.duration_ms, 215_000);
    assert_eq!(track.image.as_deref(), Some("https://example.com/64.jpg"));

    // An image narrower than 64 px is skipped in favor of the next smallest >= 64 px.
    let mut val: Value = serde_json::from_str(SAMPLE_TRACK_JSON).unwrap();
    val["album"]["images"] = json!([
        { "url": "https://example.com/640.jpg", "height": 640, "width": 640 },
        { "url": "https://example.com/300.jpg", "height": 300, "width": 300 },
        { "url": "https://example.com/32.jpg", "height": 32, "width": 32 }
    ]);
    let full_small: FullTrack = serde_json::from_value(val).unwrap();
    assert_eq!(
        Track::from(full_small).image.as_deref(),
        Some("https://example.com/300.jpg")
    );
}

#[test]
fn track_without_images_or_id_uses_none_and_empty_uri() {
    let mut val: Value = serde_json::from_str(SAMPLE_TRACK_JSON).unwrap();
    val["id"] = Value::Null;
    val["href"] = Value::Null;
    val["album"]["images"] = json!([]);

    let full: FullTrack = serde_json::from_value(val).unwrap();
    let track = Track::from(full);

    assert_eq!(track.image, None);
    assert_eq!(track.uri, "");
}

#[test]
fn config_parses_optional_accent_and_round_trips_client_id() {
    let without_accent: Config = toml::from_str(r#"client_id = "test-client-id""#).unwrap();
    assert_eq!(without_accent.client_id, "test-client-id");
    assert_eq!(without_accent.accent, None);

    let with_accent: Config = toml::from_str(
        r##"
client_id = "test-client-id"
accent = "#ff8800"
"##,
    )
    .unwrap();
    assert_eq!(with_accent.client_id, "test-client-id");
    assert_eq!(with_accent.accent.as_deref(), Some("#ff8800"));

    for cfg in [without_accent, with_accent] {
        let encoded = toml::to_string(&cfg).unwrap();
        let decoded: Config = toml::from_str(&encoded).unwrap();
        assert_eq!(decoded.client_id, cfg.client_id);
        assert_eq!(decoded.accent, cfg.accent);
    }
}
