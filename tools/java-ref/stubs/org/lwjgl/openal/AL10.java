package org.lwjgl.openal;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/**
 * A stand-in for LWJGL's OpenAL binding, for tools/java-ref/SoundRef.java only. It goes on the classpath before the
 * game's classes, so the real SoundEngine runs without a sound device and every OpenAL call it makes is written down.
 *
 * Only the calls SoundEngine makes on the paths SoundRef drives are here. The constants have OpenAL's values; javac
 * inlined them into SoundEngine already, so they are here only to name the parameters in the trace.
 */
public final class AL10 {
    public static final int AL_FALSE = 0;
    public static final int AL_TRUE = 1;
    public static final int AL_SOURCE_RELATIVE = 0x202;
    public static final int AL_PITCH = 0x1003;
    public static final int AL_POSITION = 0x1004;
    public static final int AL_BUFFER = 0x1009;
    public static final int AL_GAIN = 0x100A;
    public static final int AL_ORIENTATION = 0x100F;
    public static final int AL_SOURCE_STATE = 0x1010;
    public static final int AL_INITIAL = 0x1011;
    public static final int AL_PLAYING = 0x1012;
    public static final int AL_STOPPED = 0x1014;
    public static final int AL_REFERENCE_DISTANCE = 0x1020;
    public static final int AL_ROLLOFF_FACTOR = 0x1021;
    public static final int AL_MAX_DISTANCE = 0x1023;

    /** Every call made, in order, as text. SoundRef takes and clears it after each operation. */
    public static final List<String> CALLS = new ArrayList<>();
    /** Each source's state. A source that was never played is AL_INITIAL. */
    public static final Map<Integer, Integer> STATE = new HashMap<>();

    private AL10() {
    }

    private static String name(int param) {
        switch (param) {
            case AL_SOURCE_RELATIVE: return "relative";
            case AL_PITCH: return "pitch";
            case AL_POSITION: return "position";
            case AL_BUFFER: return "buffer";
            case AL_GAIN: return "gain";
            case AL_ORIENTATION: return "orientation";
            case AL_REFERENCE_DISTANCE: return "reference";
            case AL_ROLLOFF_FACTOR: return "rolloff";
            case AL_MAX_DISTANCE: return "max";
            default: return "0x" + Integer.toHexString(param);
        }
    }

    private static String hex(float v) {
        return Integer.toHexString(Float.floatToRawIntBits(v));
    }

    public static void alSourcef(int source, int param, float value) {
        CALLS.add("sourcef " + source + " " + name(param) + " " + hex(value));
    }

    public static void alSourcei(int source, int param, int value) {
        CALLS.add("sourcei " + source + " " + name(param) + " " + value);
    }

    public static void alSource3f(int source, int param, float x, float y, float z) {
        CALLS.add("source3f " + source + " " + name(param) + " " + hex(x) + " " + hex(y) + " " + hex(z));
    }

    public static void alSourcePlay(int source) {
        STATE.put(source, AL_PLAYING);
        CALLS.add("play " + source);
    }

    public static void alSourceStop(int source) {
        if (STATE.getOrDefault(source, AL_INITIAL) != AL_INITIAL) {
            STATE.put(source, AL_STOPPED);
        }
        CALLS.add("stop " + source);
    }

    public static int alGetSourcei(int source, int param) {
        if (param != AL_SOURCE_STATE) {
            throw new IllegalArgumentException("SoundRef's AL10 stub only answers AL_SOURCE_STATE, not " + name(param));
        }
        return STATE.getOrDefault(source, AL_INITIAL);
    }

    public static void alListener3f(int param, float x, float y, float z) {
        CALLS.add("listener3f " + name(param) + " " + hex(x) + " " + hex(y) + " " + hex(z));
    }

    public static void alListenerfv(int param, float[] values) {
        StringBuilder s = new StringBuilder("listenerfv ").append(name(param));
        for (float v : values) {
            s.append(' ').append(hex(v));
        }
        CALLS.add(s.toString());
    }
}
