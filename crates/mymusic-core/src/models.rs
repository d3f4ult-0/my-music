use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "UPPERCASE")]
pub enum UserRole {
    #[default]
    USER,
    ARTIST,
    ADMIN,
}

impl UserRole {
    pub fn as_str(&self) -> &'static str {
        match self {
            UserRole::USER => "USER",
            UserRole::ARTIST => "ARTIST",
            UserRole::ADMIN => "ADMIN",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_uppercase().as_str() {
            "ADMIN" => UserRole::ADMIN,
            "ARTIST" => UserRole::ARTIST,
            _ => UserRole::USER,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "UPPERCASE")]
pub enum ReportReason {
    COPYRIGHT,
    INAPPROPRIATE,
    SPAM,
    #[serde(rename = "INCORRECT_METADATA")]
    IncorrectMetadata,
    #[default]
    OTHER,
}

impl ReportReason {
    pub fn as_str(&self) -> &'static str {
        match self {
            ReportReason::COPYRIGHT => "COPYRIGHT",
            ReportReason::INAPPROPRIATE => "INAPPROPRIATE",
            ReportReason::SPAM => "SPAM",
            ReportReason::IncorrectMetadata => "INCORRECT_METADATA",
            ReportReason::OTHER => "OTHER",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "UPPERCASE")]
pub enum ReportStatus {
    #[default]
    PENDING,
    RESOLVED,
    DISMISSED,
}

impl ReportStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            ReportStatus::PENDING => "PENDING",
            ReportStatus::RESOLVED => "RESOLVED",
            ReportStatus::DISMISSED => "DISMISSED",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_uppercase().as_str() {
            "RESOLVED" => ReportStatus::RESOLVED,
            "DISMISSED" => ReportStatus::DISMISSED,
            _ => ReportStatus::PENDING,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UserProfile {
    pub id: i64,
    pub username: String,
    pub email: String,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
    pub role: UserRole,
    pub is_active: bool,
    pub created_at: String,
    #[serde(default)]
    pub artist_id: Option<i64>,
    #[serde(default)]
    pub artist_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArtistBasic {
    pub id: i64,
    pub name: String,
    #[serde(default)]
    pub image_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AlbumBasic {
    pub id: i64,
    pub title: String,
    #[serde(default)]
    pub cover_url: Option<String>,
    #[serde(default)]
    pub release_date: Option<String>,
    #[serde(default)]
    pub year: Option<i32>,
    pub artist_id: i64,
    #[serde(default)]
    pub artist_name: Option<String>,
    #[serde(default)]
    pub track_count: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Song {
    pub id: i64,
    pub title: String,
    #[serde(default)]
    pub description: Option<String>,
    pub duration: f64,
    #[serde(default)]
    pub track_number: Option<i32>,
    #[serde(default)]
    pub disc_number: Option<i32>,
    pub audio_key: String,
    #[serde(default)]
    pub cover_url: Option<String>,
    #[serde(default)]
    pub genre: Option<String>,
    #[serde(default)]
    pub release_date: Option<String>,
    #[serde(default = "default_true")]
    pub download_allowed: bool,
    #[serde(default)]
    pub stream_url: Option<String>,
    #[serde(default)]
    pub peer_origin: Option<String>,
    #[serde(default)]
    pub artist: Option<ArtistBasic>,
    #[serde(default)]
    pub album_id: Option<i64>,
    #[serde(default)]
    pub album_title: Option<String>,
    #[serde(default)]
    pub is_favorite: bool,
    #[serde(default)]
    pub codec: Option<String>,
    #[serde(default)]
    pub bitrate: Option<i32>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AlbumDetail {
    pub id: i64,
    pub title: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub cover_url: Option<String>,
    #[serde(default)]
    pub release_date: Option<String>,
    #[serde(default)]
    pub year: Option<i32>,
    pub artist: ArtistBasic,
    #[serde(default)]
    pub tracks: Vec<Song>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArtistDetail {
    pub id: i64,
    pub name: String,
    #[serde(default)]
    pub bio: Option<String>,
    #[serde(default)]
    pub image_url: Option<String>,
    #[serde(default)]
    pub follower_count: i64,
    #[serde(default)]
    pub is_following: bool,
    #[serde(default)]
    pub albums: Vec<AlbumBasic>,
    #[serde(default)]
    pub popular_songs: Vec<Song>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlaylistBasic {
    pub id: i64,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub cover_url: Option<String>,
    pub is_public: bool,
    pub user_id: i64,
    #[serde(default)]
    pub owner_name: Option<String>,
    #[serde(default)]
    pub track_count: i64,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlaylistDetail {
    pub id: i64,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub cover_url: Option<String>,
    pub is_public: bool,
    pub user_id: i64,
    #[serde(default)]
    pub owner_name: Option<String>,
    #[serde(default)]
    pub track_count: i64,
    pub created_at: String,
    #[serde(default)]
    pub songs: Vec<Song>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ListeningHistoryItem {
    pub id: i64,
    pub song: Song,
    pub played_at: String,
    pub progress_seconds: f64,
    pub completed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct SearchResult {
    #[serde(default)]
    pub songs: Vec<Song>,
    #[serde(default)]
    pub albums: Vec<AlbumBasic>,
    #[serde(default)]
    pub artists: Vec<ArtistBasic>,
    #[serde(default)]
    pub playlists: Vec<PlaylistBasic>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct HomeFeed {
    pub greeting: String,
    #[serde(default)]
    pub recently_played: Vec<Song>,
    #[serde(default)]
    pub favorites: Vec<Song>,
    #[serde(default)]
    pub new_releases: Vec<AlbumBasic>,
    #[serde(default)]
    pub popular_songs: Vec<Song>,
    #[serde(default)]
    pub featured_artists: Vec<ArtistBasic>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OfflineTrack {
    pub id: i64,
    pub song: Song,
    pub downloaded_at: String,
    #[serde(default)]
    pub size_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PeerNodeInfo {
    pub peer_id: String,
    pub device_name: String,
    pub local_ip: String,
    pub port: u16,
    pub track_count: i64,
    pub album_count: i64,
    pub artist_count: i64,
    pub version: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConnectedPeer {
    pub peer_url: String,
    pub name: String,
    pub peer_id: String,
    pub device_name: String,
    pub track_count: i64,
    #[serde(default)]
    pub album_count: Option<i64>,
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PeerListResponse {
    pub local_node: String,
    pub local_ip: String,
    pub peers: Vec<ConnectedPeer>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PeerManifestProxyResponse {
    pub peer_url: String,
    pub tracks: Vec<Song>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SystemStats {
    pub users: i64,
    pub artists: i64,
    pub albums: i64,
    pub songs: i64,
    pub pending_reports: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReportItem {
    pub id: i64,
    pub song_id: i64,
    pub song_title: String,
    pub reporter_id: i64,
    pub reporter_username: String,
    pub reason: String,
    #[serde(default)]
    pub description: Option<String>,
    pub status: ReportStatus,
    pub created_at: String,
    #[serde(default)]
    pub resolved_at: Option<String>,
}

// --- Request & Auth DTOs ---

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserRegisterRequest {
    pub username: String,
    pub email: String,
    pub password: String,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub role: UserRole,
    #[serde(default)]
    pub artist_name: Option<String>,
    #[serde(default)]
    pub bio: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserLoginRequest {
    pub username_or_email: String,
    pub password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenResponse {
    pub access_token: String,
    pub refresh_token: String,
    pub token_type: String,
    pub user: UserProfile,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RefreshTokenRequest {
    pub refresh_token: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RefreshTokenResponse {
    pub access_token: String,
    pub token_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaylistCreateRequest {
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default = "default_true")]
    pub is_public: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaylistUpdateRequest {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub is_public: Option<bool>,
    #[serde(default)]
    pub cover_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaylistAddSongRequest {
    pub song_id: i64,
    #[serde(default)]
    pub position: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaylistReorderRequest {
    pub song_ids: Vec<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListeningHistoryCreateRequest {
    pub song_id: i64,
    pub progress_seconds: f64,
    pub duration: f64,
    #[serde(default)]
    pub completed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReportCreateRequest {
    pub song_id: i64,
    pub reason: ReportReason,
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectPeerRequest {
    pub peer_url: String,
    #[serde(default)]
    pub name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DisconnectPeerRequest {
    pub peer_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DirectoryScanRequest {
    pub directory_path: String,
    #[serde(default = "default_true")]
    pub download_allowed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchImportError {
    pub file: String,
    pub error: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchImportSummary {
    pub total_processed: usize,
    pub imported_songs: Vec<Song>,
    pub created_albums: usize,
    pub failed_files: Vec<BatchImportError>,
}
