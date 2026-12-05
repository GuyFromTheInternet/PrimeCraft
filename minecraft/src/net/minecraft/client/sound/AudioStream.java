package net.minecraft.client.sound;

import java.io.IOException;
import java.net.URL;
import java.nio.ByteBuffer;
import java.nio.IntBuffer;
import java.nio.ShortBuffer;
import org.lwjgl.openal.AL10;
import org.lwjgl.stb.STBVorbis;
import org.lwjgl.stb.STBVorbisInfo;
import org.lwjgl.system.MemoryStack;
import org.lwjgl.system.MemoryUtil;

/**
 * A long Ogg Vorbis sound, music or a record, played from memory while it decodes: the compressed file stays in
 * memory and a few short OpenAL buffers take turns holding the decoded sound. {@link #pump()} refills the buffers
 * the source has finished with; the sound engine calls it from its streaming thread.
 */
final class AudioStream {
    private static final int BUFFERS = 4;
    /** Sample frames per buffer: about a fifth of a second at 44.1 kHz. */
    private static final int FRAMES = 8192;
    private final int source;
    private final int[] buffers = new int[BUFFERS];
    private final ByteBuffer file;
    private final long decoder;
    private final int channels;
    private final int sampleRate;
    private final ShortBuffer pcm;
    private boolean ended;
    private boolean closed;

    private AudioStream(int source, ByteBuffer file, long decoder, int channels, int sampleRate) {
        this.source = source;
        this.file = file;
        this.decoder = decoder;
        this.channels = channels;
        this.sampleRate = sampleRate;
        this.pcm = MemoryUtil.memAllocShort(FRAMES * channels);
        AL10.alGenBuffers(this.buffers);
    }

    /** Opens a stream on its own new OpenAL source; null if the file cannot be read as Ogg Vorbis. */
    static AudioStream open(URL url) {
        if (!AudioFiles.isVorbis(url)) {
            System.out.println("Cannot stream " + url + ": only Ogg Vorbis streams");
            return null;
        }

        byte[] bytes;
        try {
            bytes = AudioFiles.read(url);
        } catch (IOException e) {
            System.out.println("Cannot read sound " + url + ": " + e);
            return null;
        }

        ByteBuffer file = MemoryUtil.memAlloc(bytes.length);
        file.put(bytes).flip();
        long decoder;
        int channels;
        int rate;
        try (MemoryStack stack = MemoryStack.stackPush()) {
            IntBuffer error = stack.mallocInt(1);
            decoder = STBVorbis.stb_vorbis_open_memory(file, error, null);
            if (decoder == MemoryUtil.NULL) {
                System.out.println("Cannot decode sound " + url + " (stb_vorbis error " + error.get(0) + ")");
                MemoryUtil.memFree(file);
                return null;
            }

            STBVorbisInfo info = STBVorbisInfo.malloc(stack);
            STBVorbis.stb_vorbis_get_info(decoder, info);
            channels = info.channels();
            rate = info.sample_rate();
        }

        return new AudioStream(AL10.alGenSources(), file, decoder, channels, rate);
    }

    int source() {
        return this.source;
    }

    /** Fills the buffers and starts playing. */
    synchronized void play() {
        for (int buffer : this.buffers) {
            if (!this.fill(buffer)) {
                break;
            }

            AL10.alSourceQueueBuffers(this.source, buffer);
        }

        AL10.alSourcePlay(this.source);
    }

    /** Refills the buffers the source has played; restarts it if it ran dry while sound was still to come. */
    synchronized void pump() {
        if (this.closed) {
            return;
        }

        int processed = AL10.alGetSourcei(this.source, AL10.AL_BUFFERS_PROCESSED);
        while (processed-- > 0) {
            int buffer = AL10.alSourceUnqueueBuffers(this.source);
            if (this.fill(buffer)) {
                AL10.alSourceQueueBuffers(this.source, buffer);
            }
        }

        if (!this.ended && AL10.alGetSourcei(this.source, AL10.AL_SOURCE_STATE) != AL10.AL_PLAYING
            && AL10.alGetSourcei(this.source, AL10.AL_BUFFERS_QUEUED) > 0) {
            AL10.alSourcePlay(this.source);
        }
    }

    private boolean fill(int buffer) {
        if (this.ended) {
            return false;
        }

        this.pcm.clear();
        int frames = STBVorbis.stb_vorbis_get_samples_short_interleaved(this.decoder, this.channels, this.pcm);
        if (frames <= 0) {
            this.ended = true;
            return false;
        }

        this.pcm.limit(frames * this.channels);
        AL10.alBufferData(buffer, this.channels == 1 ? AL10.AL_FORMAT_MONO16 : AL10.AL_FORMAT_STEREO16, this.pcm, this.sampleRate);
        return true;
    }

    /** Whether sound is still coming: false once the file has played out or the stream was stopped. */
    synchronized boolean isPlaying() {
        if (this.closed) {
            return false;
        }

        return !this.ended || AL10.alGetSourcei(this.source, AL10.AL_SOURCE_STATE) == AL10.AL_PLAYING;
    }

    /** Stops the sound and frees everything it held. */
    synchronized void close() {
        if (this.closed) {
            return;
        }

        this.closed = true;
        AL10.alSourceStop(this.source);
        AL10.alSourcei(this.source, AL10.AL_BUFFER, 0);
        AL10.alDeleteSources(this.source);
        AL10.alDeleteBuffers(this.buffers);
        STBVorbis.stb_vorbis_close(this.decoder);
        MemoryUtil.memFree(this.file);
        MemoryUtil.memFree(this.pcm);
    }
}
