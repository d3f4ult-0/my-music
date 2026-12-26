package com.mymusic.player;

import android.content.ContentResolver;
import android.content.ContentUris;
import android.content.Context;
import android.content.res.AssetFileDescriptor;
import android.graphics.Bitmap;
import android.media.MediaMetadataRetriever;
import android.net.Uri;
import android.os.Build;
import android.provider.MediaStore;
import android.util.Size;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.FileInputStream;
import java.io.FilterInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;

public final class LocalMediaStreamHandler {

    public static final String AUDIO_PATH_PREFIX = "/__local_audio__/";
    public static final String ART_PATH_PREFIX = "/__local_art__/";

    private static final String[] SVG_PALETTE = new String[] {
        "#1DB954", "#3B82F6", "#A855F7", "#EC4899", "#F59E0B", "#06B6D4", "#EF4444", "#10B981"
    };

    private static final ConcurrentHashMap<Long, TrackStreamMeta> TRACK_META = new ConcurrentHashMap<>();

    public static final class TrackStreamMeta {
        public final String title;
        public final String artist;
        public final String mimeType;
        public final long sizeBytes;
        public final long albumId;

        public TrackStreamMeta(String title, String artist, String mimeType, long sizeBytes, long albumId) {
            this.title = title;
            this.artist = artist;
            this.mimeType = mimeType;
            this.sizeBytes = sizeBytes;
            this.albumId = albumId;
        }
    }

    private LocalMediaStreamHandler() {}

    public static void putTrackMeta(long mediaId, TrackStreamMeta meta) {
        TRACK_META.put(mediaId, meta);
    }

    public static void clearTrackMeta() {
        TRACK_META.clear();
    }

    public static WebResourceResponse handle(Context context, WebResourceRequest request) {
        if (request == null || request.getUrl() == null) {
            return null;
        }
        String path = request.getUrl().getPath();
        if (path == null) {
            return null;
        }
        if (path.startsWith(AUDIO_PATH_PREFIX)) {
            return handleAudioStream(context, request, path);
        }
        if (path.startsWith(ART_PATH_PREFIX)) {
            return handleAlbumArt(context, request.getUrl(), path);
        }
        return null;
    }

    private static WebResourceResponse handleAudioStream(Context context, WebResourceRequest request, String path) {
        long mediaId;
        try {
            String rawId = path.substring(AUDIO_PATH_PREFIX.length()).split("/")[0];
            mediaId = Long.parseLong(rawId);
        } catch (Exception e) {
            return textError(400, "Invalid media ID");
        }

        Uri contentUri = ContentUris.withAppendedId(MediaStore.Audio.Media.EXTERNAL_CONTENT_URI, mediaId);
        ContentResolver cr = context.getContentResolver();
        TrackStreamMeta meta = TRACK_META.get(mediaId);
        String mimeType = resolveAudioMime(cr, contentUri, meta);

        Map<String, String> baseHeaders = corsHeaders();
        if ("OPTIONS".equalsIgnoreCase(request.getMethod())) {
            baseHeaders.put("Access-Control-Allow-Methods", "GET, HEAD, OPTIONS");
            baseHeaders.put("Access-Control-Allow-Headers", "Range, Content-Type");
            return new WebResourceResponse("text/plain", "utf-8", 204, "No Content", baseHeaders, new ByteArrayInputStream(new byte[0]));
        }

        AssetFileDescriptor afd = null;
        try {
            afd = cr.openAssetFileDescriptor(contentUri, "r");
            if (afd == null) {
                return textError(404, "Audio file unavailable");
            }

            long totalLength = afd.getLength();
            if (totalLength <= 0 && meta != null && meta.sizeBytes > 0) {
                totalLength = meta.sizeBytes;
            }

            String rangeHeader = getHeaderIgnoreCase(request.getRequestHeaders(), "Range");
            if (totalLength <= 0) {
                InputStream direct = afd.createInputStream();
                InputStream wrapped = new AfdOwnedInputStream(direct, afd, Long.MAX_VALUE);
                baseHeaders.put("Accept-Ranges", "bytes");
                return new WebResourceResponse(mimeType, null, 200, "OK", baseHeaders, wrapped);
            }

            long start = 0;
            long end = totalLength - 1;
            boolean hasRange = false;

            if (rangeHeader != null && rangeHeader.trim().toLowerCase(Locale.US).startsWith("bytes=")) {
                hasRange = true;
                String spec = rangeHeader.trim().substring(6).split(",")[0].trim();
                int dash = spec.indexOf('-');
                if (dash == 0) {
                    long suffix = parseLongOrDefault(spec.substring(1), 0);
                    if (suffix > 0) {
                        start = Math.max(0, totalLength - suffix);
                    }
                } else if (dash > 0) {
                    start = Math.max(0, parseLongOrDefault(spec.substring(0, dash), 0));
                    if (dash + 1 < spec.length()) {
                        long parsedEnd = parseLongOrDefault(spec.substring(dash + 1), totalLength - 1);
                        end = Math.min(totalLength - 1, Math.max(start, parsedEnd));
                    }
                }
            }

            if (start >= totalLength) {
                closeQuietly(afd);
                baseHeaders.put("Content-Range", "bytes */" + totalLength);
                return new WebResourceResponse("text/plain", "utf-8", 416, "Range Not Satisfiable", baseHeaders, new ByteArrayInputStream(new byte[0]));
            }

            long chunkLen = (end - start) + 1;
            FileInputStream fis = afd.createInputStream();
            seekStream(fis, Math.max(0, afd.getStartOffset()), start);

            InputStream bounded = new AfdOwnedInputStream(fis, afd, chunkLen);
            baseHeaders.put("Accept-Ranges", "bytes");
            baseHeaders.put("Content-Length", String.valueOf(chunkLen));

            if (hasRange) {
                baseHeaders.put("Content-Range", "bytes " + start + "-" + end + "/" + totalLength);
                return new WebResourceResponse(mimeType, null, 206, "Partial Content", baseHeaders, bounded);
            }
            return new WebResourceResponse(mimeType, null, 200, "OK", baseHeaders, bounded);
        } catch (SecurityException se) {
            closeQuietly(afd);
            return textError(403, "Storage permission required");
        } catch (Exception e) {
            closeQuietly(afd);
            return textError(404, "Failed opening track stream");
        }
    }

    private static WebResourceResponse handleAlbumArt(Context context, Uri url, String path) {
        long mediaId = -1;
        long albumId = -1;
        try {
            String rest = path.substring(ART_PATH_PREFIX.length());
            String[] parts = rest.split("/");
            if (parts.length >= 1 && !parts[0].isEmpty()) {
                mediaId = Long.parseLong(parts[0]);
            }
            if (parts.length >= 2 && !parts[1].isEmpty()) {
                albumId = Long.parseLong(parts[1]);
            }
        } catch (Exception ignored) {}

        ContentResolver cr = context.getContentResolver();
        TrackStreamMeta meta = mediaId > 0 ? TRACK_META.get(mediaId) : null;
        if (albumId <= 0 && meta != null) {
            albumId = meta.albumId;
        }

        // 1. Android 10+ Scoped Storage thumbnail lookup
        if (mediaId > 0 && Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            Uri audioUri = ContentUris.withAppendedId(MediaStore.Audio.Media.EXTERNAL_CONTENT_URI, mediaId);
            try {
                Bitmap bmp = cr.loadThumbnail(audioUri, new Size(512, 512), null);
                if (bmp != null) {
                    ByteArrayOutputStream baos = new ByteArrayOutputStream();
                    bmp.compress(Bitmap.CompressFormat.JPEG, 88, baos);
                    bmp.recycle();
                    byte[] bytes = baos.toByteArray();
                    if (bytes.length > 0) {
                        return imageResponse("image/jpeg", bytes);
                    }
                }
            } catch (Exception ignored) {}
        }

        // 2. Embedded artwork via MediaMetadataRetriever (works cleanly on Android 7-15)
        if (mediaId > 0) {
            Uri audioUri = ContentUris.withAppendedId(MediaStore.Audio.Media.EXTERNAL_CONTENT_URI, mediaId);
            MediaMetadataRetriever mmr = new MediaMetadataRetriever();
            try {
                mmr.setDataSource(context, audioUri);
                byte[] embedded = mmr.getEmbeddedPicture();
                if (embedded != null && embedded.length > 0) {
                    return imageResponse(detectImageMime(embedded), embedded);
                }
            } catch (Exception ignored) {
            } finally {
                try {
                    mmr.release();
                } catch (Exception ignored) {}
            }
        }

        // 3. Legacy MediaStore album art URI fallback (API <= 28 or cached OEM MediaStore)
        if (albumId > 0) {
            Uri artUri = ContentUris.withAppendedId(Uri.parse("content://media/external/audio/albumart"), albumId);
            try (InputStream is = cr.openInputStream(artUri)) {
                if (is != null) {
                    byte[] raw = readAllBytesLimited(is, 8 * 1024 * 1024);
                    if (raw.length > 0) {
                        return imageResponse(detectImageMime(raw), raw);
                    }
                }
            } catch (Exception ignored) {}
        }

        // 4. Deterministic SVG cover fallback (never app icon)
        String title = url.getQueryParameter("title");
        String artist = url.getQueryParameter("artist");
        if ((title == null || title.isEmpty()) && meta != null) {
            title = meta.title;
        }
        if ((artist == null || artist.isEmpty()) && meta != null) {
            artist = meta.artist;
        }
        byte[] svg = buildDeterministicSvg(
            title != null && !title.isEmpty() ? title : "Audio Track",
            artist != null && !artist.isEmpty() ? artist : "Device Library"
        );
        return imageResponse("image/svg+xml", svg);
    }

    private static WebResourceResponse imageResponse(String mime, byte[] data) {
        Map<String, String> headers = corsHeaders();
        headers.put("Cache-Control", "public, max-age=86400");
        headers.put("Content-Length", String.valueOf(data.length));
        return new WebResourceResponse(mime, null, 200, "OK", headers, new ByteArrayInputStream(data));
    }

    private static String detectImageMime(byte[] data) {
        if (data.length >= 4 && data[0] == (byte) 0x89 && data[1] == 0x50 && data[2] == 0x4E && data[3] == 0x47) {
            return "image/png";
        }
        if (data.length >= 4 && data[0] == 0x52 && data[1] == 0x49 && data[2] == 0x46 && data[3] == 0x46) {
            return "image/webp";
        }
        return "image/jpeg";
    }

    private static byte[] buildDeterministicSvg(String title, String artist) {
        String key = (title + "|" + artist).toLowerCase(Locale.US);
        int hash = Math.abs(key.hashCode());
        String accent = SVG_PALETTE[hash % SVG_PALETTE.length];
        String initial = title.trim().isEmpty() ? "M" : title.trim().substring(0, 1).toUpperCase(Locale.US);
        String safeInitial = xmlEscape(initial);
        String safeTitle = xmlEscape(title.length() > 26 ? title.substring(0, 26) : title);
        String safeArtist = xmlEscape(artist.length() > 28 ? artist.substring(0, 28) : artist);

        String svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 400 400\">"
            + "<defs><linearGradient id=\"g\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\">"
            + "<stop offset=\"0%\" stop-color=\"" + accent + "\"/>"
            + "<stop offset=\"100%\" stop-color=\"#111318\"/></linearGradient></defs>"
            + "<rect width=\"400\" height=\"400\" fill=\"url(#g)\"/>"
            + "<circle cx=\"200\" cy=\"170\" r=\"74\" fill=\"rgba(0,0,0,0.28)\" stroke=\"rgba(255,255,255,0.22)\" stroke-width=\"3\"/>"
            + "<text x=\"200\" y=\"192\" text-anchor=\"middle\" fill=\"#ffffff\" font-family=\"sans-serif\" font-size=\"64\" font-weight=\"800\">" + safeInitial + "</text>"
            + "<text x=\"200\" y=\"305\" text-anchor=\"middle\" fill=\"#ffffff\" font-family=\"sans-serif\" font-size=\"20\" font-weight=\"700\">" + safeTitle + "</text>"
            + "<text x=\"200\" y=\"334\" text-anchor=\"middle\" fill=\"rgba(255,255,255,0.75)\" font-family=\"sans-serif\" font-size=\"15\">" + safeArtist + "</text>"
            + "</svg>";
        return svg.getBytes(StandardCharsets.UTF_8);
    }

    private static String xmlEscape(String s) {
        return s.replace("&", "&amp;")
            .replace("<", "&lt;")
            .replace(">", "&gt;")
            .replace("\"", "&quot;")
            .replace("'", "&apos;");
    }

    private static String resolveAudioMime(ContentResolver cr, Uri uri, TrackStreamMeta meta) {
        if (meta != null && meta.mimeType != null && meta.mimeType.startsWith("audio/")) {
            return meta.mimeType;
        }
        try {
            String resolved = cr.getType(uri);
            if (resolved != null && !resolved.isEmpty()) {
                return resolved;
            }
        } catch (Exception ignored) {}
        return "audio/mpeg";
    }

    private static void seekStream(FileInputStream fis, long afdStartOffset, long skipBytes) throws IOException {
        if (skipBytes <= 0) {
            return;
        }
        try {
            fis.getChannel().position(afdStartOffset + skipBytes);
            return;
        } catch (IOException ignored) {}

        long remaining = skipBytes;
        byte[] discard = new byte[8192];
        while (remaining > 0) {
            long skipped = fis.skip(remaining);
            if (skipped > 0) {
                remaining -= skipped;
            } else {
                int r = fis.read(discard, 0, (int) Math.min(discard.length, remaining));
                if (r < 0) {
                    break;
                }
                remaining -= r;
            }
        }
    }

    private static byte[] readAllBytesLimited(InputStream is, int maxBytes) throws IOException {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        byte[] buf = new byte[8192];
        int total = 0;
        int n;
        while ((n = is.read(buf)) != -1) {
            total += n;
            if (total > maxBytes) {
                break;
            }
            out.write(buf, 0, n);
        }
        return out.toByteArray();
    }

    private static Map<String, String> corsHeaders() {
        Map<String, String> h = new HashMap<>();
        h.put("Access-Control-Allow-Origin", "*");
        h.put("Cache-Control", "no-cache");
        return h;
    }

    private static String getHeaderIgnoreCase(Map<String, String> headers, String key) {
        if (headers == null) {
            return null;
        }
        for (Map.Entry<String, String> entry : headers.entrySet()) {
            if (entry.getKey() != null && entry.getKey().equalsIgnoreCase(key)) {
                return entry.getValue();
            }
        }
        return null;
    }

    private static long parseLongOrDefault(String raw, long fallback) {
        try {
            return Long.parseLong(raw.trim());
        } catch (Exception e) {
            return fallback;
        }
    }

    private static WebResourceResponse textError(int status, String msg) {
        Map<String, String> h = corsHeaders();
        byte[] bytes = msg.getBytes(StandardCharsets.UTF_8);
        return new WebResourceResponse("text/plain", "utf-8", status, msg, h, new ByteArrayInputStream(bytes));
    }

    private static void closeQuietly(AssetFileDescriptor afd) {
        if (afd != null) {
            try {
                afd.close();
            } catch (IOException ignored) {}
        }
    }

    private static final class AfdOwnedInputStream extends FilterInputStream {
        private final AssetFileDescriptor afd;
        private long remaining;

        AfdOwnedInputStream(InputStream in, AssetFileDescriptor afd, long maxBytes) {
            super(in);
            this.afd = afd;
            this.remaining = maxBytes;
        }

        @Override
        public int read() throws IOException {
            if (remaining <= 0) {
                return -1;
            }
            int b = super.read();
            if (b != -1) {
                remaining--;
            }
            return b;
        }

        @Override
        public int read(byte[] b, int off, int len) throws IOException {
            if (remaining <= 0) {
                return -1;
            }
            int allowed = (int) Math.min(len, remaining);
            int n = super.read(b, off, allowed);
            if (n > 0) {
                remaining -= n;
            }
            return n;
        }

        @Override
        public void close() throws IOException {
            try {
                super.close();
            } finally {
                closeQuietly(afd);
            }
        }
    }
}
