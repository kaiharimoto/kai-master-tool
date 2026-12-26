package rs.neue.preview;

import android.media.Image;
import android.media.MediaCodec;
import android.media.MediaCodecInfo;
import android.media.MediaCodecList;
import android.media.MediaFormat;
import android.media.MediaMuxer;
import android.os.Build;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.util.ArrayList;
import java.util.List;

/**
 * A take's video made by the device's own H.264 encoder, with its AAC for the sound, in an MP4 ({@code PhoneEncoder} in Kotlin).
 * It has a thread of its own, which comes to Rust for each picture, its Y, U and V in one array, and each piece of the sound
 * ({@link Rust#nextOfVideo}); each is stamped with its own moment, so the video's time is the take's however long a picture took
 * to draw. What was encoded before both tracks are known is held, and written as the file begins. The file itself is Rust's to
 * delete when nothing comes of it.
 */
final class TakeVideo extends Thread {
    private static final String VIDEO = MediaFormat.MIMETYPE_VIDEO_AVC;
    private static final String SOUND = MediaFormat.MIMETYPE_AUDIO_AAC;
    private static final int FLEXIBLE = MediaCodecInfo.CodecCapabilities.COLOR_FormatYUV420Flexible;
    @SuppressWarnings("deprecation")
    private static final int SEMI_PLANAR = MediaCodecInfo.CodecCapabilities.COLOR_FormatYUV420SemiPlanar;

    /** How long one look at an encoder lasts, in microseconds, and how many in a row may find nothing: ten seconds of them. */
    private static final long LOOK = 10_000L;
    private static final int LOOKS = 1_000;

    /** What {@link Rust#nextOfVideo} says beside a count of the sound's bytes ({@code phone.rs}'s {@code Piece::number}). */
    private static final int NOTHING = 0;
    private static final int PICTURE = -1;
    private static final int END = -2;

    private static final class Held {
        final boolean picture;
        final byte[] bytes;
        final long at;
        final int flags;

        Held(boolean picture, byte[] bytes, long at, int flags) {
            this.picture = picture;
            this.bytes = bytes;
            this.at = at;
            this.flags = flags;
        }
    }

    private final long number;
    private final String path;
    private final int width;
    private final int height;
    private final int fps;
    private final int bitrate;
    private final int rate;
    private final int channels;
    private final int soundBitrate;

    private MediaCodec video;
    /** Null where the take has no sound. */
    private MediaCodec sound;
    private MediaMuxer muxer;
    private final MediaCodec.BufferInfo info = new MediaCodec.BufferInfo();
    private final List<Held> held = new ArrayList<>();
    private int videoTrack = -1;
    private int soundTrack = -1;
    private boolean begun;
    private boolean videoEnded;
    private boolean soundEnded;
    private long pictures;
    /** Samples of each channel so far. */
    private long samples;

    /** {@code asked}: what, the number, the width, the height, a second's pictures, the bitrate, and the sound's rate, channels and bitrate. */
    TakeVideo(long number, String path, String[] asked) {
        super("a take's encoder");
        this.number = number;
        this.path = path;
        width = Integer.parseInt(asked[2]);
        height = Integer.parseInt(asked[3]);
        fps = Integer.parseInt(asked[4]);
        bitrate = Integer.parseInt(asked[5]);
        rate = Integer.parseInt(asked[6]);
        channels = Integer.parseInt(asked[7]);
        soundBitrate = Integer.parseInt(asked[8]);
    }

    @Override
    public void run() {
        int ended;
        String why = "";
        try {
            open();
            ended = encode() ? Takes.DONE : Takes.RELEASED;
        } catch (Exception | OutOfMemoryError e) {
            ended = Takes.FAILED;
            why = words(e);
            Say.line(Takes.TAG, "video " + number + " stopped: " + e);
        }
        release();
        // Told once its file is let go of: Rust deletes one that is no video.
        Takes.tell(number, ended, 0, why);
        Say.line(Takes.TAG, "video " + number + " ended: " + pictures + " pictures " + why);
    }

    /**
     * Why there is no video, for the person: never the name of an exception. Android's encoder gives up with one that says nothing, or a number,
     * where a call to it takes seconds on a busy phone; asked again, it goes on (B1245).
     */
    private static String words(Throwable e) {
        String said = Takes.words(e);
        if (e instanceof MediaCodec.CodecException || e instanceof IllegalStateException && said == null) {
            return "The phone's encoder stopped. Render it again.";
        }
        return said != null ? said : "Something went wrong while the video was made. Render it again.";
    }

    // ---- opened --------------------------------------------------------------------------------------------------------

    /** The device's encoders that take such pictures, its hardware's first. */
    private static List<MediaCodecInfo> encoders() {
        List<MediaCodecInfo> hardware = new ArrayList<>();
        List<MediaCodecInfo> others = new ArrayList<>();
        for (MediaCodecInfo info : new MediaCodecList(MediaCodecList.REGULAR_CODECS).getCodecInfos()) {
            if (!info.isEncoder() || !takes(info)) {
                continue;
            }
            (Build.VERSION.SDK_INT >= 29 && info.isHardwareAccelerated() ? hardware : others).add(info);
        }
        hardware.addAll(others);
        return hardware;
    }

    private static boolean takes(MediaCodecInfo info) {
        try {
            for (String type : info.getSupportedTypes()) {
                if (VIDEO.equalsIgnoreCase(type)) {
                    for (int format : info.getCapabilitiesForType(VIDEO).colorFormats) {
                        if (format == FLEXIBLE) {
                            return true;
                        }
                    }
                }
            }
        } catch (RuntimeException e) {
            Say.line(Takes.TAG, info.getName() + " does not say what it takes: " + e);
        }
        return false;
    }

    /** The size a video is made at here: the one asked for where an encoder makes it, else the largest it does. */
    static int[] size(int width, int height) {
        int[] wanted = {Math.max(width / 2 * 2, 2), Math.max(height / 2 * 2, 2)};
        List<MediaCodecInfo> all = encoders();
        for (int[] size : new int[][] {wanted, {1280, 720}, {960, 540}, {640, 360}}) {
            for (MediaCodecInfo info : all) {
                try {
                    if (info.getCapabilitiesForType(VIDEO).getVideoCapabilities().isSizeSupported(size[0], size[1])) {
                        return size;
                    }
                } catch (RuntimeException e) {
                    Say.line(Takes.TAG, info.getName() + " does not say how large: " + e);
                }
            }
        }
        return wanted;
    }

    private MediaFormat videoFormat() {
        MediaFormat format = MediaFormat.createVideoFormat(VIDEO, width, height);
        format.setInteger(MediaFormat.KEY_COLOR_FORMAT, FLEXIBLE);
        format.setInteger(MediaFormat.KEY_BIT_RATE, bitrate);
        format.setInteger(MediaFormat.KEY_FRAME_RATE, fps);
        format.setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, 2);
        // What Rust makes the pictures in, written into the stream, so a player reads the colours as they were.
        format.setInteger(MediaFormat.KEY_COLOR_STANDARD, MediaFormat.COLOR_STANDARD_BT709);
        format.setInteger(MediaFormat.KEY_COLOR_RANGE, MediaFormat.COLOR_RANGE_LIMITED);
        format.setInteger(MediaFormat.KEY_COLOR_TRANSFER, MediaFormat.COLOR_TRANSFER_SDR_VIDEO);
        return format;
    }

    private MediaFormat soundFormat() {
        MediaFormat format = MediaFormat.createAudioFormat(SOUND, rate, channels);
        format.setInteger(MediaFormat.KEY_AAC_PROFILE, MediaCodecInfo.CodecProfileLevel.AACObjectLC);
        format.setInteger(MediaFormat.KEY_BIT_RATE, soundBitrate);
        format.setInteger(MediaFormat.KEY_MAX_INPUT_SIZE, 16_384);
        return format;
    }

    private void open() throws IOException {
        StringBuilder tried = new StringBuilder();
        String named = null;
        for (MediaCodecInfo info : encoders()) {
            MediaCodec codec = null;
            try {
                codec = MediaCodec.createByCodecName(info.getName());
                codec.configure(videoFormat(), null, null, MediaCodec.CONFIGURE_FLAG_ENCODE);
                codec.start();
                video = codec;
                named = info.getName();
                break;
            } catch (IOException | RuntimeException e) {
                Say.line(Takes.TAG, info.getName() + " would not start: " + e);
                String why = Takes.why(e);
                tried.append(tried.length() == 0 ? "" : "; ").append(info.getName()).append(" (")
                        .append(why, 0, Math.min(why.length(), 80)).append(")");
                if (codec != null) {
                    codec.release();
                }
            }
        }
        if (video == null) {
            throw new IOException(tried.length() == 0 ? "This device has no H.264 encoder"
                    : "No H.264 encoder would start: " + tried);
        }
        soundEnded = channels == 0;
        if (channels > 0) {
            try {
                sound = MediaCodec.createEncoderByType(SOUND);
                sound.configure(soundFormat(), null, null, MediaCodec.CONFIGURE_FLAG_ENCODE);
                sound.start();
            } catch (IOException | RuntimeException e) {
                Say.line(Takes.TAG, "the sound's encoder would not start: " + e);
                throw new IOException("The sound's encoder would not start: " + Takes.why(e), e);
            }
        }
        muxer = new MediaMuxer(path, MediaMuxer.OutputFormat.MUXER_OUTPUT_MPEG_4);
        Say.line(Takes.TAG, "video " + number + " is written by " + named + ", " + width + " by " + height);
        Takes.tell(number, Takes.OPEN, 0, named);
    }

    // ---- encoded -------------------------------------------------------------------------------------------------------

    /** Every picture and piece of the sound, to the end; false when it is let go of before. */
    private boolean encode() throws IOException {
        byte[] piece = new byte[width * height * 3 / 2];
        while (true) {
            int next = Rust.nextOfVideo(number, piece);
            if (next == PICTURE) {
                picture(piece);
            } else if (next > NOTHING) {
                sound(piece, next);
            } else if (next == END) {
                finish();
                return true;
            } else if (next != NOTHING) {
                return false;
            }
            drainBoth(false);
        }
    }

    private void picture(byte[] planes) throws IOException {
        int index = room(video);
        long at = pictures * 1_000_000L / fps;
        Image image = video.getInputImage(index);
        if (image != null) {
            write(image, planes);
        } else {
            packed(video.getInputBuffer(index), planes);
        }
        video.queueInputBuffer(index, 0, planes.length, at, 0);
        pictures++;
    }

    private void sound(byte[] piece, int bytes) throws IOException {
        int from = 0;
        while (sound != null && from < bytes) {
            int index = room(sound);
            ByteBuffer buffer = sound.getInputBuffer(index);
            buffer.clear();
            int frame = 2 * channels;
            int some = Math.min(bytes - from, buffer.remaining() / frame * frame);
            // The samples come as the encoder reads them, the low byte first.
            buffer.order(ByteOrder.LITTLE_ENDIAN).put(piece, from, some);
            sound.queueInputBuffer(index, 0, some, samples * 1_000_000L / rate, 0);
            samples += some / frame;
            from += some;
            drainBoth(false);
        }
    }

    private void finish() throws IOException {
        video.queueInputBuffer(room(video), 0, 0, pictures * 1_000_000L / fps, MediaCodec.BUFFER_FLAG_END_OF_STREAM);
        if (sound != null) {
            sound.queueInputBuffer(room(sound), 0, 0, samples * 1_000_000L / rate, MediaCodec.BUFFER_FLAG_END_OF_STREAM);
        }
        drain(video, true, true);
        if (sound != null) {
            drain(sound, false, true);
        }
        if (!begun) {
            // A sound that never said its format leaves the pictures alone in the file.
            if (videoTrack < 0) {
                throw new IOException("the encoder made no pictures");
            }
            begin();
        }
        muxer.stop();
    }

    /** Where the next goes in: what is made is taken out while there is no room, since it may wait for that. */
    private int room(MediaCodec codec) throws IOException {
        for (int looks = 0; looks < LOOKS; looks++) {
            int index = codec.dequeueInputBuffer(LOOK);
            if (index >= 0) {
                return index;
            }
            drainBoth(false);
        }
        throw new IOException("the encoder stopped taking " + (codec == video ? "pictures" : "sound"));
    }

    private void drainBoth(boolean toEnd) throws IOException {
        drain(video, true, toEnd);
        if (sound != null) {
            drain(sound, false, toEnd);
        }
    }

    /** What {@code codec} has made, written or held; {@code toEnd}, until its end. */
    private void drain(MediaCodec codec, boolean picture, boolean toEnd) throws IOException {
        int looks = 0;
        while (!(picture ? videoEnded : soundEnded)) {
            int index = codec.dequeueOutputBuffer(info, toEnd ? LOOK : 0);
            if (index == MediaCodec.INFO_TRY_AGAIN_LATER) {
                if (!toEnd) {
                    return;
                }
                if (++looks >= LOOKS) {
                    throw new IOException("the encoder did not finish");
                }
            } else if (index == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED) {
                if (begun) {
                    throw new IOException("the encoder changed its format after the file began");
                }
                int track = muxer.addTrack(codec.getOutputFormat());
                if (picture) {
                    videoTrack = track;
                } else {
                    soundTrack = track;
                }
                if (videoTrack >= 0 && (sound == null || soundTrack >= 0)) {
                    begin();
                }
            } else if (index >= 0) {
                looks = 0;
                ByteBuffer made = codec.getOutputBuffer(index);
                boolean about = (info.flags & MediaCodec.BUFFER_FLAG_CODEC_CONFIG) != 0;
                if (made != null && !about && info.size > 0) {
                    put(picture, made);
                }
                boolean last = (info.flags & MediaCodec.BUFFER_FLAG_END_OF_STREAM) != 0;
                codec.releaseOutputBuffer(index, false);
                if (last && picture) {
                    videoEnded = true;
                } else if (last) {
                    soundEnded = true;
                }
            }
        }
    }

    private void put(boolean picture, ByteBuffer made) {
        made.position(info.offset);
        made.limit(info.offset + info.size);
        if (begun) {
            muxer.writeSampleData(picture ? videoTrack : soundTrack, made, info);
        } else {
            byte[] bytes = new byte[info.size];
            made.get(bytes);
            held.add(new Held(picture, bytes, info.presentationTimeUs, info.flags));
        }
    }

    private void begin() {
        muxer.start();
        begun = true;
        MediaCodec.BufferInfo each = new MediaCodec.BufferInfo();
        for (Held one : held) {
            int track = one.picture ? videoTrack : soundTrack;
            if (track >= 0) {
                each.set(0, one.bytes.length, one.at, one.flags);
                muxer.writeSampleData(track, ByteBuffer.wrap(one.bytes), each);
            }
        }
        held.clear();
    }

    // ---- a picture as the encoder takes it -------------------------------------------------------------------------------

    private void write(Image image, byte[] planes) throws IOException {
        Image.Plane[] into = image.getPlanes();
        if (into.length < 3) {
            throw new IOException("the encoder's picture has " + into.length + " planes");
        }
        int whole = width * height;
        plane(into[0], planes, 0, width, height);
        plane(into[1], planes, whole, width / 2, height / 2);
        plane(into[2], planes, whole + whole / 4, width / 2, height / 2);
    }

    private static void plane(Image.Plane into, byte[] planes, int from, int wide, int high) {
        ByteBuffer buffer = into.getBuffer();
        int row = into.getRowStride();
        int step = into.getPixelStride();
        for (int y = 0; y < high; y++) {
            if (step == 1) {
                buffer.position(y * row);
                buffer.put(planes, from + y * wide, wide);
            } else {
                for (int x = 0; x < wide; x++) {
                    buffer.put(y * row + x * step, planes[from + y * wide + x]);
                }
            }
        }
    }

    /** Where an encoder gives no picture to write into: its buffer, packed as its format says. */
    private void packed(ByteBuffer buffer, byte[] planes) throws IOException {
        if (buffer == null) {
            throw new IOException("the encoder gave no room for a picture");
        }
        int format = video.getInputFormat().getInteger(MediaFormat.KEY_COLOR_FORMAT);
        buffer.clear();
        if (format == SEMI_PLANAR) {
            int whole = width * height;
            buffer.put(planes, 0, whole);
            for (int i = 0; i < whole / 4; i++) {
                buffer.put(planes[whole + i]);
                buffer.put(planes[whole + whole / 4 + i]);
            }
        } else {
            buffer.put(planes);
        }
    }

    // ---- let go of -----------------------------------------------------------------------------------------------------

    private void release() {
        for (MediaCodec codec : new MediaCodec[] {video, sound}) {
            if (codec != null) {
                quietly(codec::stop);
                quietly(codec::release);
            }
        }
        if (muxer != null) {
            quietly(muxer::release);
        }
    }

    private static void quietly(Runnable work) {
        try {
            work.run();
        } catch (RuntimeException e) {
            Say.line(Takes.TAG, "let go of already: " + e);
        }
    }
}
