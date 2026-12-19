use chrono::{Duration, Utc};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
use sqlx::{Row, SqlitePool};
use std::f64::consts::PI;
use std::str::FromStr;

use crate::auth::hash_password;
use crate::storage::LocalStorage;

pub async fn init_pool(database_url: &str) -> Result<SqlitePool, sqlx::Error> {
    let options = SqliteConnectOptions::from_str(database_url)?
        .create_if_missing(true)
        .foreign_keys(true)
        .journal_mode(SqliteJournalMode::Wal);

    let pool = SqlitePoolOptions::new()
        .max_connections(10)
        .connect_with(options)
        .await?;

    run_migrations(&pool).await?;
    Ok(pool)
}

pub async fn run_migrations(pool: &SqlitePool) -> Result<(), sqlx::Error> {
    let schema = r#"
    CREATE TABLE IF NOT EXISTS users (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        username TEXT NOT NULL UNIQUE,
        email TEXT NOT NULL UNIQUE,
        password_hash TEXT NOT NULL,
        display_name TEXT,
        avatar_url TEXT,
        role TEXT NOT NULL DEFAULT 'USER',
        is_active INTEGER NOT NULL DEFAULT 1,
        created_at TEXT NOT NULL
    );

    CREATE TABLE IF NOT EXISTS artists (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        user_id INTEGER REFERENCES users(id) ON DELETE SET NULL,
        name TEXT NOT NULL UNIQUE,
        bio TEXT,
        image_url TEXT,
        created_at TEXT NOT NULL
    );

    CREATE TABLE IF NOT EXISTS albums (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        artist_id INTEGER NOT NULL REFERENCES artists(id) ON DELETE CASCADE,
        title TEXT NOT NULL,
        description TEXT,
        cover_url TEXT,
        release_date TEXT,
        year INTEGER,
        created_at TEXT NOT NULL
    );

    CREATE TABLE IF NOT EXISTS songs (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        artist_id INTEGER NOT NULL REFERENCES artists(id) ON DELETE CASCADE,
        album_id INTEGER REFERENCES albums(id) ON DELETE SET NULL,
        title TEXT NOT NULL,
        description TEXT,
        duration REAL NOT NULL DEFAULT 0.0,
        track_number INTEGER,
        disc_number INTEGER DEFAULT 1,
        audio_key TEXT NOT NULL,
        cover_url TEXT,
        genre TEXT,
        release_date TEXT,
        download_allowed INTEGER NOT NULL DEFAULT 1,
        codec TEXT,
        bitrate INTEGER,
        sample_rate INTEGER,
        channels INTEGER,
        bit_depth INTEGER,
        file_size_bytes INTEGER,
        created_at TEXT NOT NULL
    );

    CREATE TABLE IF NOT EXISTS playlists (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
        name TEXT NOT NULL,
        description TEXT,
        cover_url TEXT,
        is_public INTEGER NOT NULL DEFAULT 1,
        created_at TEXT NOT NULL,
        updated_at TEXT NOT NULL
    );

    CREATE TABLE IF NOT EXISTS playlist_songs (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        playlist_id INTEGER NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
        song_id INTEGER NOT NULL REFERENCES songs(id) ON DELETE CASCADE,
        position INTEGER NOT NULL DEFAULT 0
    );

    CREATE TABLE IF NOT EXISTS favorites (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
        song_id INTEGER NOT NULL REFERENCES songs(id) ON DELETE CASCADE,
        created_at TEXT NOT NULL,
        UNIQUE(user_id, song_id)
    );

    CREATE TABLE IF NOT EXISTS follows (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
        artist_id INTEGER NOT NULL REFERENCES artists(id) ON DELETE CASCADE,
        created_at TEXT NOT NULL,
        UNIQUE(user_id, artist_id)
    );

    CREATE TABLE IF NOT EXISTS listening_history (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
        song_id INTEGER NOT NULL REFERENCES songs(id) ON DELETE CASCADE,
        played_at TEXT NOT NULL,
        progress_seconds REAL NOT NULL DEFAULT 0.0,
        completed INTEGER NOT NULL DEFAULT 0
    );

    CREATE TABLE IF NOT EXISTS lyrics (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        song_id INTEGER NOT NULL UNIQUE REFERENCES songs(id) ON DELETE CASCADE,
        lyrics_text TEXT NOT NULL,
        synced INTEGER NOT NULL DEFAULT 0,
        provider TEXT,
        updated_at TEXT NOT NULL
    );

    CREATE TABLE IF NOT EXISTS reports (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        reporter_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
        song_id INTEGER NOT NULL REFERENCES songs(id) ON DELETE CASCADE,
        reason TEXT NOT NULL,
        description TEXT,
        status TEXT NOT NULL DEFAULT 'PENDING',
        created_at TEXT NOT NULL,
        resolved_at TEXT
    );
    "#;

    sqlx::raw_sql(schema).execute(pool).await?;
    Ok(())
}

/// Pure Rust PCM WAV audio synthesizer so seeded sample songs actually play cleanly
pub fn generate_synthesized_wav(duration_sec: f64, freq: f64) -> Vec<u8> {
    let sample_rate: u32 = 22050;
    let num_samples = (sample_rate as f64 * duration_sec) as usize;
    let data_size = (num_samples * 2) as u32;
    let mut buf = Vec::with_capacity(44 + data_size as usize);

    // RIFF header
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&(36 + data_size).to_le_bytes());
    buf.extend_from_slice(b"WAVE");
    // fmt chunk
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes()); // PCM chunk size
    buf.extend_from_slice(&1u16.to_le_bytes()); // PCM format
    buf.extend_from_slice(&1u16.to_le_bytes()); // Mono
    buf.extend_from_slice(&sample_rate.to_le_bytes());
    buf.extend_from_slice(&(sample_rate * 2).to_le_bytes()); // byte rate
    buf.extend_from_slice(&2u16.to_le_bytes()); // block align
    buf.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    // data chunk
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_size.to_le_bytes());

    for i in 0..num_samples {
        let t = i as f64 / sample_rate as f64;
        let decay = (1.0 - (t / duration_sec) * 0.7).max(0.1);
        let sample = 0.5 * (2.0 * PI * freq * t).sin() + 0.25 * (2.0 * PI * (freq * 1.5) * t).sin();
        let val = (sample * decay * 32767.0 * 0.5).clamp(-32767.0, 32767.0) as i16;
        buf.extend_from_slice(&val.to_le_bytes());
    }

    buf
}

pub async fn seed_database(pool: &SqlitePool, storage: &LocalStorage) -> Result<(), String> {
    let existing: Option<i64> = sqlx::query_scalar("SELECT id FROM songs LIMIT 1")
        .fetch_optional(pool)
        .await
        .map_err(|e| e.to_string())?;
    if existing.is_some() {
        return Ok(());
    }

    let now = Utc::now();
    let now_str = now.to_rfc3339();

    let listener_hash = hash_password("DemoPassword123!").map_err(|e| e.detail)?;
    let artist_hash = hash_password("DemoArtist123!").map_err(|e| e.detail)?;
    let admin_hash = hash_password("DemoAdmin123!").map_err(|e| e.detail)?;

    let listener_id: i64 = sqlx::query_scalar(
        "INSERT INTO users (username, email, password_hash, display_name, role, is_active, created_at) VALUES (?, ?, ?, ?, 'USER', 1, ?) RETURNING id"
    )
    .bind("demo_listener")
    .bind("listener@mymusic.dev")
    .bind(&listener_hash)
    .bind("Demo Listener")
    .bind(&now_str)
    .fetch_one(pool)
    .await
    .map_err(|e| e.to_string())?;

    let artist_user_id: i64 = sqlx::query_scalar(
        "INSERT INTO users (username, email, password_hash, display_name, role, is_active, created_at) VALUES (?, ?, ?, ?, 'ARTIST', 1, ?) RETURNING id"
    )
    .bind("demo_artist")
    .bind("artist@mymusic.dev")
    .bind(&artist_hash)
    .bind("Komorebi Studio")
    .bind(&now_str)
    .fetch_one(pool)
    .await
    .map_err(|e| e.to_string())?;

    let _admin_id: i64 = sqlx::query_scalar(
        "INSERT INTO users (username, email, password_hash, display_name, role, is_active, created_at) VALUES (?, ?, ?, ?, 'ADMIN', 1, ?) RETURNING id"
    )
    .bind("demo_admin")
    .bind("admin@mymusic.dev")
    .bind(&admin_hash)
    .bind("Platform Admin")
    .bind(&now_str)
    .fetch_one(pool)
    .await
    .map_err(|e| e.to_string())?;

    // Artists
    let artists_seed = [
        (
            Some(artist_user_id),
            "Komorebi Strings",
            "Neoclassical and acoustic ensemble blending solo cello, acoustic guitar, and organic soundscapes.",
            mymusic_core::generate_album_cover_svg("Komorebi Strings", "Neoclassical", "Strings"),
        ),
        (
            None,
            "Neon Horizon",
            "Synthesizer composer crafting 80s retrowave, outrun aesthetics, and cybernetic night drives.",
            mymusic_core::generate_album_cover_svg("Neon Horizon", "Synthwave", "Horizon"),
        ),
        (
            None,
            "Luna Sol",
            "Indie-folk singer-songwriter fusing warm tape saturation with acoustic fingerpicking.",
            mymusic_core::generate_album_cover_svg("Luna Sol", "Indie Folk", "Daylight"),
        ),
    ];

    let mut artist_ids = Vec::new();
    for (uid, name, bio, img) in &artists_seed {
        let aid: i64 = sqlx::query_scalar(
            "INSERT INTO artists (user_id, name, bio, image_url, created_at) VALUES (?, ?, ?, ?, ?) RETURNING id",
        )
        .bind(uid)
        .bind(name)
        .bind(bio)
        .bind(img)
        .bind(&now_str)
        .fetch_one(pool)
        .await
        .map_err(|e| e.to_string())?;
        artist_ids.push(aid);
    }

    // Albums (5 Albums)
    let albums_seed = [
        (0usize, "Whispering Pines", "Organic acoustic pieces recorded in a mountain cabin.", 2024, 200),
        (0usize, "Echoes of Dawn", "Minimal cello and piano meditations for the quiet hours.", 2025, 80),
        (1usize, "Midnight Circuit", "High-energy analog synths, gated reverbs, and highway basslines.", 2024, 150),
        (1usize, "Retrograde Dreams", "Chilled chillwave and nostalgic electronic reveries.", 2025, 30),
        (2usize, "Velvet Daylight", "Intimate folk recordings captured on vintage reel-to-reel tape.", 2025, 15),
    ];

    let mut album_ids = Vec::new();
    let mut album_covers = Vec::new();
    for (a_idx, title, desc, year, days_ago) in &albums_seed {
        let artist_id = artist_ids[*a_idx];
        let artist_name = artists_seed[*a_idx].1;
        let cover = mymusic_core::generate_album_cover_svg(title, artist_name, title);
        let rel_date = (now - Duration::days(*days_ago)).to_rfc3339();
        let al_id: i64 = sqlx::query_scalar(
            "INSERT INTO albums (artist_id, title, description, cover_url, release_date, year, created_at) VALUES (?, ?, ?, ?, ?, ?, ?) RETURNING id"
        )
        .bind(artist_id)
        .bind(title)
        .bind(desc)
        .bind(&cover)
        .bind(&rel_date)
        .bind(year)
        .bind(&now_str)
        .fetch_one(pool)
        .await
        .map_err(|e| e.to_string())?;
        album_ids.push((al_id, artist_id));
        album_covers.push(cover);
    }

    // 15 Playable Tracks (some download_allowed=false for permission gate testing)
    let tracks_seed: [(&str, usize, i32, &str, f64, bool); 15] = [
        ("Morning Mist Over Cedar", 0, 1, "Acoustic", 220.0, true),
        ("Sunlight Through Needles", 0, 2, "Acoustic", 261.63, true),
        ("Canyon Echo", 0, 3, "Acoustic", 293.66, false),
        ("Stillness at First Light", 1, 1, "Neoclassical", 329.63, true),
        ("Paper Lanterns", 1, 2, "Neoclassical", 349.23, true),
        ("Dawn Horizon", 1, 3, "Neoclassical", 392.0, false),
        ("Neon Overdrive", 2, 1, "Synthwave", 440.0, true),
        ("Laser Highway", 2, 2, "Synthwave", 493.88, true),
        ("Chrome Horizon", 2, 3, "Synthwave", 523.25, false),
        ("Cassette Memories", 3, 1, "Chillwave", 587.33, true),
        ("Starlight Drift", 3, 2, "Chillwave", 659.25, true),
        ("Analog Rain", 3, 3, "Electronic", 311.13, true),
        ("Golden Hour Tape", 4, 1, "Indie Folk", 277.18, true),
        ("Paper Moon Café", 4, 2, "Indie Folk", 369.99, true),
        ("Velvet Dusk", 4, 3, "Indie Folk", 415.30, false),
    ];

    let mut song_ids = Vec::new();
    for (idx, (title, al_idx, trk_num, genre, freq, dl_allowed)) in tracks_seed.iter().enumerate() {
        let (album_id, artist_id) = album_ids[*al_idx];
        let audio_key = format!("audio/seed/track_{}.wav", idx + 1);
        let wav_bytes = generate_synthesized_wav(4.0, *freq);
        let file_size = wav_bytes.len() as i64;
        storage.upload(&audio_key, &wav_bytes)?;

        let cover = &album_covers[*al_idx];
        let sid: i64 = sqlx::query_scalar(
            r#"
            INSERT INTO songs (
                artist_id, album_id, title, duration, track_number, disc_number,
                audio_key, cover_url, genre, release_date, download_allowed,
                codec, bitrate, sample_rate, channels, bit_depth, file_size_bytes, created_at
            ) VALUES (?, ?, ?, 4.0, ?, 1, ?, ?, ?, ?, ?, 'WAV', 352, 22050, 1, 16, ?, ?)
            RETURNING id
            "#,
        )
        .bind(artist_id)
        .bind(album_id)
        .bind(title)
        .bind(trk_num)
        .bind(&audio_key)
        .bind(cover)
        .bind(genre)
        .bind(&now_str)
        .bind(if *dl_allowed { 1 } else { 0 })
        .bind(file_size)
        .bind(&now_str)
        .fetch_one(pool)
        .await
        .map_err(|e| e.to_string())?;
        song_ids.push(sid);
    }

    // Seed sample playlist + favorite + lyrics
    let pl_id: i64 = sqlx::query_scalar(
        "INSERT INTO playlists (user_id, name, description, is_public, created_at, updated_at) VALUES (?, 'Late Night Focus', 'Curated lossless instrumental and ambient favorites.', 1, ?, ?) RETURNING id"
    )
    .bind(listener_id)
    .bind(&now_str)
    .bind(&now_str)
    .fetch_one(pool)
    .await
    .map_err(|e| e.to_string())?;

    for (pos, sid) in song_ids.iter().take(4).enumerate() {
        sqlx::query("INSERT INTO playlist_songs (playlist_id, song_id, position) VALUES (?, ?, ?)")
            .bind(pl_id)
            .bind(sid)
            .bind(pos as i32)
            .execute(pool)
            .await
            .map_err(|e| e.to_string())?;
    }

    sqlx::query("INSERT INTO favorites (user_id, song_id, created_at) VALUES (?, ?, ?)")
        .bind(listener_id)
        .bind(song_ids[0])
        .bind(&now_str)
        .execute(pool)
        .await
        .map_err(|e| e.to_string())?;

    // Sample synced LRC lyrics on track 1
    let sample_lrc = "[00:00.20] Morning mist drifts over cedar trees\n[00:01.60] Warm acoustic strings riding on the breeze\n[00:03.00] Pure lossless rust audio resonating clear";
    sqlx::query("INSERT INTO lyrics (song_id, lyrics_text, synced, provider, updated_at) VALUES (?, ?, 1, 'MyMusic Studio', ?)")
        .bind(song_ids[0])
        .bind(sample_lrc)
        .bind(&now_str)
        .execute(pool)
        .await
        .map_err(|e| e.to_string())?;

    // Touch Row trait cleanly
    let _ = sqlx::query("SELECT COUNT(*) as c FROM songs")
        .fetch_one(pool)
        .await
        .map(|r| r.get::<i64, _>(0));

    Ok(())
}
