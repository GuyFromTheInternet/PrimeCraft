package net.minecraft.client.sound;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.URL;
import java.nio.ByteBuffer;
import java.nio.IntBuffer;
import java.nio.ShortBuffer;
import javax.sound.sampled.AudioFormat;
import javax.sound.sampled.AudioInputStream;
import javax.sound.sampled.AudioSystem;
import org.lwjgl.openal.AL10;
import org.lwjgl.stb.STBVorbis;
import org.lwjgl.system.MemoryStack;
import org.lwjgl.system.MemoryUtil;
import org.lwjgl.system.libc.LibCStdlib;

/**
 * Reads the game's sound files: Ogg Vorbis (.ogg), the same in b1.7.3's lightly scrambled form (.mus), and plain PCM
 * WAVE (.wav). Short sounds decode whole into an OpenAL buffer; music and records stream through {@link AudioStream}.
 */
final class AudioFiles {
    private AudioFiles() {
    }

    /** The file's bytes, unscrambled if it is a .mus file. */
    static byte[] read(URL url) throws IOException {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        try (InputStream in = url.openStream()) {
            byte[] chunk = new byte[65536];
            int n;
            while ((n = in.read(chunk)) > 0) {
                out.write(chunk, 0, n);
            }
        }

        byte[] bytes = out.toByteArray();
        String name = url.getPath();
        name = name.substring(name.lastIndexOf('/') + 1);
        if (name.toLowerCase(java.util.Locale.ROOT).endsWith(".mus")) {
            unscramble(bytes, name.hashCode());
        }

        return bytes;
    }

    /**
     * Undoes the scrambling of b1.7.3's .mus music: each byte is XORed with a running key seeded from the file name's
     * hash, and the key then advances by the byte it produced.
     */
    private static void unscramble(byte[] bytes, int seed) {
        for (int i = 0; i < bytes.length; i++) {
            byte value = (byte)(bytes[i] ^ seed >> 8);
            bytes[i] = value;
            seed = seed * 498729871 + 85731 * value;
        }
    }

    static boolean isVorbis(URL url) {
        String path = url.getPath().toLowerCase(java.util.Locale.ROOT);
        return path.endsWith(".ogg") || path.endsWith(".mus");
    }

    /** Decodes a whole file into a new OpenAL buffer; 0 if the file cannot be read or decoded. */
    static int loadBuffer(URL url) {
        try {
            byte[] bytes = read(url);
            return isVorbis(url) ? decodeVorbis(bytes, url) : decodeWave(bytes, url);
        } catch (IOException e) {
            System.out.println("Cannot read sound " + url + ": " + e);
            return 0;
        }
    }

    private static int decodeVorbis(byte[] bytes, URL url) {
        ByteBuffer data = MemoryUtil.memAlloc(bytes.length);
        try (MemoryStack stack = MemoryStack.stackPush()) {
            data.put(bytes).flip();
            IntBuffer channels = stack.mallocInt(1);
            IntBuffer rate = stack.mallocInt(1);
            ShortBuffer pcm = STBVorbis.stb_vorbis_decode_memory(data, channels, rate);
            if (pcm == null) {
                System.out.println("Cannot decode sound " + url);
                return 0;
            }

            try {
                int buffer = AL10.alGenBuffers();
                AL10.alBufferData(buffer, channels.get(0) == 1 ? AL10.AL_FORMAT_MONO16 : AL10.AL_FORMAT_STEREO16, pcm, rate.get(0));
                return buffer;
            } finally {
                LibCStdlib.free(pcm);
            }
        } finally {
            MemoryUtil.memFree(data);
        }
    }

    private static int decodeWave(byte[] bytes, URL url) {
        try (AudioInputStream in = AudioSystem.getAudioInputStream(new java.io.ByteArrayInputStream(bytes))) {
            AudioFormat format = in.getFormat();
            AudioFormat pcm16 = new AudioFormat(
                AudioFormat.Encoding.PCM_SIGNED, format.getSampleRate(), 16, format.getChannels(), format.getChannels() * 2, format.getSampleRate(), false
            );
            AudioInputStream converted = AudioSystem.getAudioInputStream(pcm16, in);
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            byte[] chunk = new byte[16384];
            int n;
            while ((n = converted.read(chunk)) > 0) {
                out.write(chunk, 0, n);
            }

            byte[] samples = out.toByteArray();
            ByteBuffer data = MemoryUtil.memAlloc(samples.length);
            try {
                data.put(samples).flip();
                int buffer = AL10.alGenBuffers();
                AL10.alBufferData(buffer, format.getChannels() == 1 ? AL10.AL_FORMAT_MONO16 : AL10.AL_FORMAT_STEREO16, data, (int)format.getSampleRate());
                return buffer;
            } finally {
                MemoryUtil.memFree(data);
            }
        } catch (Exception e) {
            System.out.println("Cannot decode sound " + url + ": " + e);
            return 0;
        }
    }
}
