package com.mymusic.player;

import android.Manifest;
import android.content.ContentResolver;
import android.content.ContentUris;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.res.AssetFileDescriptor;
import android.database.Cursor;
import android.net.Uri;
import android.os.Build;
import android.provider.MediaStore;
import android.provider.Settings;

import androidx.core.app.ActivityCompat;
import androidx.core.content.ContextCompat;

import com.getcapacitor.JSArray;
import com.getcapacitor.JSObject;
import com.getcapacitor.PermissionState;
import com.getcapacitor.Plugin;
import com.getcapacitor.PluginCall;
import com.getcapacitor.PluginMethod;
import com.getcapacitor.annotation.CapacitorPlugin;
import com.getcapacitor.annotation.Permission;
import com.getcapacitor.annotation.PermissionCallback;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.net.URLEncoder;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Set;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.atomic.AtomicBoolean;

@CapacitorPlugin(
    name = "LocalMusic",
    permissions = {
        @Permission(strings = { Manifest.permission.READ_MEDIA_AUDIO }, alias = "mediaAudio"),
        @Permission(strings = { Manifest.permission.READ_EXTERNAL_STORAGE }, alias = "legacyStorage")
    }
)
public class LocalMusicPlugin extends Plugin {

    private static final long MIN_MUSIC_DURATION_MS = 10_000L;
    private static final long AUTO_RESUME_THROTTLE_MS = 5_000L;
    private static final long ANDROID_SONG_ID_OFFSET = 900_000_000L;
    private static final String CACHE_FILENAME = "local_library_cache.json";

    private final ExecutorService scanExecutor = Executors.newSingleThreadExecutor();
    private final AtomicBoolean isScanning = new AtomicBoolean(false);
    private volatile long lastScanFinishedMs = 0L;

    @Override
    public void load() {
        super.load();
        // Hydrate stream metadata lookup immediately from cached tracks on cold start
        scanExecutor.execute(() -> {
            List<JSONObject> cached = readCacheFromDisk();
            for (JSONObject obj : cached) {
                registerMetaFromJson(obj);
            }
        });
    }

    @Override
    protected void handleOnResume() {
        super.handleOnResume();
        if (!hasAudioPermission()) {
            return;
        }
        long now = System.currentTimeMillis();
        if (now - lastScanFinishedMs < AUTO_RESUME_THROTTLE_MS) {
            return;
        }
        runBackgroundScan(null, false);
    }

    @Override
    protected void handleOnDestroy() {
        super.handleOnDestroy();
        scanExecutor.shutdownNow();
    }

    private String requiredPermissionAlias() {
        return Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU ? "mediaAudio" : "legacyStorage";
    }

    private String requiredManifestPermission() {
        return Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU
            ? Manifest.permission.READ_MEDIA_AUDIO
            : Manifest.permission.READ_EXTERNAL_STORAGE;
    }

    private boolean hasAudioPermission() {
        return ContextCompat.checkSelfPermission(getContext(), requiredManifestPermission())
            == PackageManager.PERMISSION_GRANTED;
    }

    private JSObject buildPermissionPayload() {
        boolean granted = hasAudioPermission();
        String alias = requiredPermissionAlias();
        String perm = requiredManifestPermission();
        PermissionState capState = getPermissionState(alias);
        boolean shouldShowRationale = false;
        if (!granted && getActivity() != null) {
            shouldShowRationale = ActivityCompat.shouldShowRequestPermissionRationale(getActivity(), perm);
        }

        String stateStr;
        if (granted) {
            stateStr = "granted";
        } else if (capState == PermissionState.DENIED) {
            stateStr = "denied";
        } else if (capState == PermissionState.PROMPT_WITH_RATIONALE || shouldShowRationale) {
            stateStr = "prompt-with-rationale";
        } else {
            stateStr = "prompt";
        }

        JSObject res = new JSObject();
        res.put("granted", granted);
        res.put("state", stateStr);
        res.put("shouldShowRationale", shouldShowRationale);
        res.put("sdkInt", Build.VERSION.SDK_INT);
        return res;
    }

    @PluginMethod
    public void checkAudioPermission(PluginCall call) {
        call.resolve(buildPermissionPayload());
    }

    @PluginMethod
    public void requestAudioPermission(PluginCall call) {
        if (hasAudioPermission()) {
            call.resolve(buildPermissionPayload());
            return;
        }
        requestPermissionForAlias(requiredPermissionAlias(), call, "audioPermissionCallback");
    }

    @PermissionCallback
    private void audioPermissionCallback(PluginCall call) {
        if (call == null) {
            return;
        }
        call.resolve(buildPermissionPayload());
    }

    @PluginMethod
    public void openAppSettings(PluginCall call) {
        try {
            Intent intent = new Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS);
            Uri uri = Uri.fromParts("package", getContext().getPackageName(), null);
            intent.setData(uri);
            intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            getContext().startActivity(intent);
            call.resolve();
        } catch (Exception e) {
            call.reject("Unable to open app settings: " + e.getMessage());
        }
    }

    @PluginMethod
    public void getCachedTracks(PluginCall call) {
        scanExecutor.execute(() -> {
            List<JSONObject> cached = readCacheFromDisk();
            JSArray arr = new JSArray();
            for (JSONObject item : cached) {
                registerMetaFromJson(item);
                arr.put(item);
            }
            JSObject out = new JSObject();
            out.put("tracks", arr);
            out.put("count", arr.length());
            out.put("fromCache", true);
            call.resolve(out);
        });
    }

    @PluginMethod
    public void scanLibrary(PluginCall call) {
        boolean force = Boolean.TRUE.equals(call.getBoolean("force", false));
        if (!hasAudioPermission()) {
            JSObject err = buildPermissionPayload();
            err.put("tracks", new JSArray());
            err.put("count", 0);
            err.put("permissionRequired", true);
            call.resolve(err);
            return;
        }
        runBackgroundScan(call, force);
    }

    private void runBackgroundScan(PluginCall call, boolean force) {
        if (!force && !isScanning.compareAndSet(false, true)) {
            if (call != null) {
                List<JSONObject> cached = readCacheFromDisk();
                JSObject out = toScanResponse(cached, true);
                call.resolve(out);
            }
            return;
        }
        if (force) {
            isScanning.set(true);
        }

        JSObject startEvt = new JSObject();
        startEvt.put("scanning", true);
        notifyListeners("scanStarted", startEvt);

        scanExecutor.execute(() -> {
            try {
                List<JSONObject> scanned = queryMediaStoreAudio();
                writeCacheToDisk(scanned);
                lastScanFinishedMs = System.currentTimeMillis();

                JSObject payload = toScanResponse(scanned, false);
                notifyListeners("libraryUpdated", payload);

                if (call != null) {
                    call.resolve(payload);
                }
            } catch (Exception e) {
                JSObject errEvt = new JSObject();
                errEvt.put("scanning", false);
                errEvt.put("error", e.getMessage() != null ? e.getMessage() : "Scan failed");
                notifyListeners("scanFailed", errEvt);

                if (call != null) {
                    call.reject("MediaStore scan failed: " + e.getMessage(), e);
                }
            } finally {
                isScanning.set(false);
            }
        });
    }

    private JSObject toScanResponse(List<JSONObject> tracks, boolean cached) {
        JSArray arr = new JSArray();
        for (JSONObject obj : tracks) {
            arr.put(obj);
        }
        JSObject out = new JSObject();
        out.put("tracks", arr);
        out.put("count", arr.length());
        out.put("fromCache", cached);
        out.put("scanning", false);
        out.put("granted", true);
        return out;
    }

    private List<JSONObject> queryMediaStoreAudio() {
        ContentResolver cr = getContext().getContentResolver();
        List<String> proj = new ArrayList<>();
        proj.add(MediaStore.Audio.Media._ID);
        proj.add(MediaStore.Audio.Media.TITLE);
        proj.add(MediaStore.Audio.Media.ARTIST);
        proj.add(MediaStore.Audio.Media.ALBUM);
        proj.add(MediaStore.Audio.Media.DURATION);
        proj.add(MediaStore.Audio.Media.DATA);
        proj.add(MediaStore.Audio.Media.ALBUM_ID);
        proj.add(MediaStore.Audio.Media.DATE_ADDED);
        proj.add(MediaStore.Audio.Media.SIZE);
        proj.add(MediaStore.Audio.Media.DISPLAY_NAME);
        proj.add(MediaStore.Audio.Media.MIME_TYPE);
        proj.add(MediaStore.Audio.Media.TRACK);
        proj.add(MediaStore.Audio.Media.IS_MUSIC);
        proj.add(MediaStore.Audio.Media.IS_RINGTONE);
        proj.add(MediaStore.Audio.Media.IS_NOTIFICATION);
        proj.add(MediaStore.Audio.Media.IS_ALARM);
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            proj.add(MediaStore.Audio.Media.RELATIVE_PATH);
        }

        String selection = MediaStore.Audio.Media.IS_MUSIC + " != 0 AND " + MediaStore.Audio.Media.DURATION + " >= ?";
        String[] selectionArgs = new String[] { String.valueOf(MIN_MUSIC_DURATION_MS) };
        String sortOrder = MediaStore.Audio.Media.DATE_ADDED + " DESC";

        List<JSONObject> result = new ArrayList<>();
        Set<Long> seenMediaIds = new HashSet<>();
        Set<String> seenSignatures = new HashSet<>();

        LocalMediaStreamHandler.clearTrackMeta();

        try (Cursor cursor = cr.query(
            MediaStore.Audio.Media.EXTERNAL_CONTENT_URI,
            proj.toArray(new String[0]),
            selection,
            selectionArgs,
            sortOrder
        )) {
            if (cursor == null) {
                return result;
            }

            int idxId = cursor.getColumnIndexOrThrow(MediaStore.Audio.Media._ID);
            int idxTitle = cursor.getColumnIndex(MediaStore.Audio.Media.TITLE);
            int idxArtist = cursor.getColumnIndex(MediaStore.Audio.Media.ARTIST);
            int idxAlbum = cursor.getColumnIndex(MediaStore.Audio.Media.ALBUM);
            int idxDuration = cursor.getColumnIndex(MediaStore.Audio.Media.DURATION);
            int idxData = cursor.getColumnIndex(MediaStore.Audio.Media.DATA);
            int idxAlbumId = cursor.getColumnIndex(MediaStore.Audio.Media.ALBUM_ID);
            int idxDateAdded = cursor.getColumnIndex(MediaStore.Audio.Media.DATE_ADDED);
            int idxSize = cursor.getColumnIndex(MediaStore.Audio.Media.SIZE);
            int idxDisplayName = cursor.getColumnIndex(MediaStore.Audio.Media.DISPLAY_NAME);
            int idxMime = cursor.getColumnIndex(MediaStore.Audio.Media.MIME_TYPE);
            int idxTrack = cursor.getColumnIndex(MediaStore.Audio.Media.TRACK);
            int idxRingtone = cursor.getColumnIndex(MediaStore.Audio.Media.IS_RINGTONE);
            int idxNotif = cursor.getColumnIndex(MediaStore.Audio.Media.IS_NOTIFICATION);
            int idxAlarm = cursor.getColumnIndex(MediaStore.Audio.Media.IS_ALARM);
            int idxRelPath = Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q
                ? cursor.getColumnIndex(MediaStore.Audio.Media.RELATIVE_PATH)
                : -1;

            while (cursor.moveToNext()) {
                long mediaId = cursor.getLong(idxId);
                if (!seenMediaIds.add(mediaId)) {
                    continue;
                }

                if (idxRingtone >= 0 && cursor.getInt(idxRingtone) != 0) continue;
                if (idxNotif >= 0 && cursor.getInt(idxNotif) != 0) continue;
                if (idxAlarm >= 0 && cursor.getInt(idxAlarm) != 0) continue;

                long durationMs = idxDuration >= 0 ? cursor.getLong(idxDuration) : 0L;
                if (durationMs < MIN_MUSIC_DURATION_MS) {
                    continue;
                }

                String dataPath = idxData >= 0 ? safeStr(cursor.getString(idxData)) : "";
                String relPath = idxRelPath >= 0 ? safeStr(cursor.getString(idxRelPath)) : "";
                if (isExcludedFolder(dataPath) || isExcludedFolder(relPath)) {
                    continue;
                }

                String displayName = idxDisplayName >= 0 ? safeStr(cursor.getString(idxDisplayName)) : "";
                String mimeType = idxMime >= 0 ? safeStr(cursor.getString(idxMime)) : "";
                if (!isSupportedFormat(displayName, dataPath, mimeType)) {
                    continue;
                }

                Uri contentUri = ContentUris.withAppendedId(MediaStore.Audio.Media.EXTERNAL_CONTENT_URI, mediaId);
                long sizeBytes = idxSize >= 0 ? Math.max(0L, cursor.getLong(idxSize)) : 0L;

                // Prune phantom MediaStore entries whose underlying files no longer exist on disk
                if (!trackFileExists(cr, contentUri, dataPath)) {
                    continue;
                }

                String title = cleanMetadataValue(idxTitle >= 0 ? cursor.getString(idxTitle) : null, stripExtension(displayName));
                String artist = cleanMetadataValue(idxArtist >= 0 ? cursor.getString(idxArtist) : null, "Unknown Artist");
                String album = cleanMetadataValue(idxAlbum >= 0 ? cursor.getString(idxAlbum) : null, "Single / Device Music");
                long albumId = idxAlbumId >= 0 ? Math.max(0L, cursor.getLong(idxAlbumId)) : 0L;
                long dateAdded = idxDateAdded >= 0 ? Math.max(0L, cursor.getLong(idxDateAdded)) : 0L;

                // Deduplicate identical audio entries (same path or same title+artist+size)
                String dedupKey = !dataPath.isEmpty()
                    ? "p:" + dataPath.toLowerCase(Locale.US)
                    : "m:" + title.toLowerCase(Locale.US) + "|" + artist.toLowerCase(Locale.US) + "|" + sizeBytes;
                if (!seenSignatures.add(dedupKey)) {
                    continue;
                }

                int rawTrack = idxTrack >= 0 ? cursor.getInt(idxTrack) : 0;
                Integer trackNum = rawTrack > 0 ? (rawTrack % 1000) : null;
                Integer discNum = rawTrack >= 1000 ? (rawTrack / 1000) : 1;

                String codec = detectCodecLabel(displayName, dataPath, mimeType);
                String safeMime = !mimeType.isEmpty() ? mimeType : codecToMime(codec);
                String streamUrl = "https://localhost" + LocalMediaStreamHandler.AUDIO_PATH_PREFIX + mediaId;
                String coverUrl = "https://localhost" + LocalMediaStreamHandler.ART_PATH_PREFIX
                    + mediaId + "/" + albumId
                    + "?title=" + urlEncode(title)
                    + "&artist=" + urlEncode(artist);
                String albumArtUri = albumId > 0
                    ? "content://media/external/audio/albumart/" + albumId
                    : "";

                LocalMediaStreamHandler.putTrackMeta(
                    mediaId,
                    new LocalMediaStreamHandler.TrackStreamMeta(title, artist, safeMime, sizeBytes, albumId)
                );

                JSONObject item = new JSONObject();
                try {
                    item.put("mediaId", mediaId);
                    item.put("songId", ANDROID_SONG_ID_OFFSET + mediaId);
                    item.put("title", title);
                    item.put("artist", artist);
                    item.put("album", album);
                    item.put("duration", durationMs / 1000.0);
                    item.put("trackNumber", trackNum != null ? trackNum : JSONObject.NULL);
                    item.put("discNumber", discNum);
                    item.put("albumId", albumId);
                    item.put("dateAdded", dateAdded);
                    item.put("sizeBytes", sizeBytes);
                    item.put("displayName", displayName);
                    item.put("mimeType", safeMime);
                    item.put("codec", codec);
                    item.put("contentUri", contentUri.toString());
                    item.put("albumArtUri", albumArtUri);
                    item.put("streamUrl", streamUrl);
                    item.put("coverUrl", coverUrl);
                    result.add(item);
                } catch (Exception ignored) {}
            }
        }

        return result;
    }

    private void registerMetaFromJson(JSONObject obj) {
        long mediaId = obj.optLong("mediaId", -1L);
        if (mediaId <= 0) {
            return;
        }
        String title = obj.optString("title", "Audio Track");
        String artist = obj.optString("artist", "Device Library");
        String mime = obj.optString("mimeType", "audio/mpeg");
        long size = obj.optLong("sizeBytes", 0L);
        long albumId = obj.optLong("albumId", 0L);
        LocalMediaStreamHandler.putTrackMeta(
            mediaId,
            new LocalMediaStreamHandler.TrackStreamMeta(title, artist, mime, size, albumId)
        );
    }

    private static boolean trackFileExists(ContentResolver cr, Uri contentUri, String dataPath) {
        if (dataPath != null && !dataPath.isEmpty()) {
            File f = new File(dataPath);
            if (f.exists()) {
                return f.isFile() && f.length() > 0;
            }
        }
        try (AssetFileDescriptor afd = cr.openAssetFileDescriptor(contentUri, "r")) {
            return afd != null && afd.getLength() != 0;
        } catch (Exception e) {
            return false;
        }
    }

    private static boolean isExcludedFolder(String path) {
        if (path == null || path.isEmpty()) {
            return false;
        }
        String lower = path.toLowerCase(Locale.US).replace('\\', '/');
        return lower.contains("/ringtones")
            || lower.contains("/notifications")
            || lower.contains("/alarms");
    }

    private static boolean isSupportedFormat(String displayName, String dataPath, String mimeType) {
        String name = (!displayName.isEmpty() ? displayName : dataPath).toLowerCase(Locale.US);
        if (name.endsWith(".mp3")
            || name.endsWith(".flac")
            || name.endsWith(".m4a")
            || name.endsWith(".wav")
            || name.endsWith(".ogg")
            || name.endsWith(".opus")) {
            return true;
        }
        String mime = mimeType.toLowerCase(Locale.US);
        return mime.equals("audio/mpeg")
            || mime.equals("audio/mp3")
            || mime.equals("audio/flac")
            || mime.equals("audio/x-flac")
            || mime.equals("audio/mp4")
            || mime.equals("audio/m4a")
            || mime.equals("audio/x-m4a")
            || mime.equals("audio/aac")
            || mime.equals("audio/wav")
            || mime.equals("audio/x-wav")
            || mime.equals("audio/ogg")
            || mime.equals("audio/opus");
    }

    private static String detectCodecLabel(String displayName, String dataPath, String mimeType) {
        String name = (!displayName.isEmpty() ? displayName : dataPath).toLowerCase(Locale.US);
        if (name.endsWith(".flac")) return "FLAC";
        if (name.endsWith(".wav")) return "WAV";
        if (name.endsWith(".m4a") || name.endsWith(".aac")) return "M4A";
        if (name.endsWith(".opus")) return "OPUS";
        if (name.endsWith(".ogg")) return "OGG";
        if (name.endsWith(".mp3")) return "MP3";
        String m = mimeType.toLowerCase(Locale.US);
        if (m.contains("flac")) return "FLAC";
        if (m.contains("wav")) return "WAV";
        if (m.contains("mp4") || m.contains("m4a") || m.contains("aac")) return "M4A";
        if (m.contains("opus")) return "OPUS";
        if (m.contains("ogg")) return "OGG";
        return "MP3";
    }

    private static String codecToMime(String codec) {
        switch (codec) {
            case "FLAC": return "audio/flac";
            case "WAV": return "audio/wav";
            case "M4A": return "audio/mp4";
            case "OPUS": return "audio/opus";
            case "OGG": return "audio/ogg";
            default: return "audio/mpeg";
        }
    }

    private static String cleanMetadataValue(String raw, String fallback) {
        if (raw == null) {
            return fallback;
        }
        String t = raw.trim();
        if (t.isEmpty() || "<unknown>".equalsIgnoreCase(t) || "unknown".equalsIgnoreCase(t)) {
            return fallback;
        }
        return t;
    }

    private static String stripExtension(String name) {
        if (name == null || name.isEmpty()) {
            return "Audio Track";
        }
        int dot = name.lastIndexOf('.');
        return dot > 0 ? name.substring(0, dot) : name;
    }

    private static String safeStr(String s) {
        return s == null ? "" : s;
    }

    private static String urlEncode(String s) {
        try {
            return URLEncoder.encode(s, StandardCharsets.UTF_8.name());
        } catch (Exception e) {
            return "";
        }
    }

    private List<JSONObject> readCacheFromDisk() {
        List<JSONObject> list = new ArrayList<>();
        File file = new File(getContext().getFilesDir(), CACHE_FILENAME);
        if (!file.exists()) {
            return list;
        }
        try (FileInputStream fis = new FileInputStream(file);
             ByteArrayOutputStream baos = new ByteArrayOutputStream()) {
            byte[] buf = new byte[8192];
            int n;
            while ((n = fis.read(buf)) != -1) {
                baos.write(buf, 0, n);
            }
            JSONArray arr = new JSONArray(baos.toString(StandardCharsets.UTF_8.name()));
            for (int i = 0; i < arr.length(); i++) {
                JSONObject obj = arr.optJSONObject(i);
                if (obj != null) {
                    list.add(obj);
                }
            }
        } catch (Exception ignored) {}
        return list;
    }

    private void writeCacheToDisk(List<JSONObject> items) {
        File file = new File(getContext().getFilesDir(), CACHE_FILENAME);
        JSONArray arr = new JSONArray();
        for (JSONObject item : items) {
            arr.put(item);
        }
        try (FileOutputStream fos = new FileOutputStream(file, false)) {
            fos.write(arr.toString().getBytes(StandardCharsets.UTF_8));
        } catch (Exception ignored) {}
    }
}
