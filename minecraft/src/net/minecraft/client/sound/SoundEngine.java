package net.minecraft.client.sound;

import java.io.File;
import java.net.URL;
import java.nio.IntBuffer;
import java.util.HashMap;
import java.util.Map;
import java.util.Random;
import net.minecraft.client.Options;
import net.minecraft.world.entity.Mob;
import org.lwjgl.openal.AL10;
import org.lwjgl.openal.AL11;
import org.lwjgl.openal.AL;
import org.lwjgl.openal.ALC10;
import org.lwjgl.openal.ALC;
import org.lwjgl.openal.ALCCapabilities;
import org.lwjgl.system.MemoryUtil;
import util.Mth;

/**
 * The game's sound, played with OpenAL (through LWJGL 3).
 *
 * <p>Effects decode once into OpenAL buffers and play on a fixed set of sources, a new sound taking over the source
 * that has been playing longest when all are busy (sounds louder than full volume are never cut off that way). They
 * fade out linearly with distance, reaching silence 16 blocks away or further for loud sounds, as b1.7.3's sound
 * system had them. Music and records stream from memory, fed by a background thread so that they keep playing while
 * the game is busy, such as when it generates a world.
 */
public class SoundEngine {
    private static final int SOURCES = 28;
    private SoundRepository sounds = new SoundRepository();
    private SoundRepository streamingSounds = new SoundRepository();
    private SoundRepository songs = new SoundRepository();
    private Options options;
    private boolean loaded = false;
    private long device;
    private long context;
    private final int[] sources = new int[SOURCES];
    private final boolean[] important = new boolean[SOURCES];
    private final long[] startedAt = new long[SOURCES];
    private long playCount;
    private final Map<URL, Integer> buffers = new HashMap<>();
    /** The background music, not placed in the world. */
    private volatile AudioStream music;
    /** A record playing in a jukebox, placed where the jukebox is. */
    private volatile AudioStream record;
    private Thread feeder;
    private Random random = new Random();
    private int noMusicDelay = this.random.nextInt(12000);

    public void init(Options options) {
        this.streamingSounds.trimDigits = false;
        this.options = options;
        if (!this.loaded && (options == null || options.sound != 0.0F || options.music != 0.0F)) {
            this.open();
        }
    }

    /** Opens the default audio device. Without one the game stays silent rather than failing. */
    private void open() {
        this.loaded = true;
        try {
            this.device = ALC10.alcOpenDevice((java.nio.ByteBuffer)null);
            if (this.device == MemoryUtil.NULL) {
                System.out.println("No audio device; the game will be silent");
                return;
            }

            ALCCapabilities alc = ALC.createCapabilities(this.device);
            this.context = ALC10.alcCreateContext(this.device, (IntBuffer)null);
            ALC10.alcMakeContextCurrent(this.context);
            AL.createCapabilities(alc);
            AL10.alDistanceModel(AL11.AL_LINEAR_DISTANCE_CLAMPED);
            AL10.alGenSources(this.sources);
            this.feeder = new Thread("Sound streaming") {
                public void run() {
                    SoundEngine.this.feed();
                }
            };
            this.feeder.setDaemon(true);
            this.feeder.start();
        } catch (Throwable e) {
            e.printStackTrace();
            System.out.println("Could not start OpenAL; the game will be silent");
            this.context = MemoryUtil.NULL;
        }
    }

    private boolean ready() {
        return this.loaded && this.context != MemoryUtil.NULL;
    }

    /** Keeps the streams supplied with decoded sound, a few times a second. */
    private void feed() {
        while (this.ready()) {
            AudioStream m = this.music;
            if (m != null) {
                m.pump();
            }

            AudioStream r = this.record;
            if (r != null) {
                r.pump();
            }

            try {
                Thread.sleep(50L);
            } catch (InterruptedException e) {
                return;
            }
        }
    }

    public void updateOptions() {
        if (!this.loaded && (this.options.sound != 0.0F || this.options.music != 0.0F)) {
            this.open();
        }

        if (this.ready() && this.music != null) {
            if (this.options.music == 0.0F) {
                this.stopMusic();
            } else {
                AL10.alSourcef(this.music.source(), AL10.AL_GAIN, this.options.music);
            }
        }
    }

    public void destroy() {
        if (!this.ready()) {
            return;
        }

        long ctx = this.context;
        this.context = MemoryUtil.NULL;
        if (this.feeder != null) {
            this.feeder.interrupt();
            try {
                this.feeder.join(1000L);
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
            }
        }

        this.stopMusic();
        this.stopRecord();
        for (int source : this.sources) {
            AL10.alSourceStop(source);
        }

        AL10.alDeleteSources(this.sources);
        for (int buffer : this.buffers.values()) {
            if (buffer != 0) {
                AL10.alDeleteBuffers(buffer);
            }
        }

        this.buffers.clear();
        ALC10.alcMakeContextCurrent(MemoryUtil.NULL);
        ALC10.alcDestroyContext(ctx);
        ALC10.alcCloseDevice(this.device);
    }

    public void add(String name, File file) {
        this.sounds.add(name, file);
    }

    public void addStreaming(String name, File file) {
        this.streamingSounds.add(name, file);
    }

    public void addMusic(String name, File file) {
        this.songs.add(name, file);
    }

    public void playMusicTick() {
        if (this.ready() && this.options.music != 0.0F) {
            boolean musicPlaying = this.music != null && this.music.isPlaying();
            boolean recordPlaying = this.record != null && this.record.isPlaying();
            if (!musicPlaying && !recordPlaying) {
                if (this.noMusicDelay > 0) {
                    this.noMusicDelay--;
                    return;
                }

                Sound song = this.songs.any();
                if (song != null) {
                    this.noMusicDelay = this.random.nextInt(12000) + 12000;
                    this.stopMusic();
                    AudioStream stream = AudioStream.open(song.url);
                    if (stream != null) {
                        int source = stream.source();
                        AL10.alSourcei(source, AL10.AL_SOURCE_RELATIVE, AL10.AL_TRUE);
                        AL10.alSource3f(source, AL10.AL_POSITION, 0.0F, 0.0F, 0.0F);
                        AL10.alSourcef(source, AL10.AL_ROLLOFF_FACTOR, 0.0F);
                        AL10.alSourcef(source, AL10.AL_GAIN, this.options.music);
                        stream.play();
                        this.music = stream;
                    }
                }
            }
        }
    }

    public void update(Mob player, float a) {
        if (this.ready() && this.options.sound != 0.0F) {
            if (player != null) {
                float yRot = player.yRotO + (player.yRot - player.yRotO) * a;
                double x = player.xo + (player.x - player.xo) * a;
                double y = player.yo + (player.y - player.yo) * a;
                double z = player.zo + (player.z - player.zo) * a;
                float yCos = Mth.cos(-yRot * (float) (Math.PI / 180.0) - (float) Math.PI);
                float ySin = Mth.sin(-yRot * (float) (Math.PI / 180.0) - (float) Math.PI);
                AL10.alListener3f(AL10.AL_POSITION, (float)x, (float)y, (float)z);
                AL10.alListenerfv(AL10.AL_ORIENTATION, new float[]{-ySin, 0.0F, -yCos, 0.0F, 1.0F, 0.0F});
            }
        }
    }

    public void playStreaming(String name, float x, float y, float z, float volume, float pitch) {
        if (this.ready() && this.options.sound != 0.0F) {
            this.stopRecord();
            if (name != null) {
                Sound sound = this.streamingSounds.get(name);
                if (sound != null && volume > 0.0F) {
                    this.stopMusic();
                    AudioStream stream = AudioStream.open(sound.url);
                    if (stream != null) {
                        int source = stream.source();
                        this.placeInWorld(source, x, y, z, 64.0F);
                        AL10.alSourcef(source, AL10.AL_GAIN, 0.5F * this.options.sound);
                        stream.play();
                        this.record = stream;
                    }
                }
            }
        }
    }

    public void play(String name, float x, float y, float z, float volume, float pitch) {
        if (this.ready() && this.options.sound != 0.0F) {
            Sound sound = this.sounds.get(name);
            if (sound != null && volume > 0.0F) {
                float dist = 16.0F;
                if (volume > 1.0F) {
                    dist *= volume;
                }

                int source = this.takeSource(volume > 1.0F, sound);
                if (source != 0) {
                    this.placeInWorld(source, x, y, z, dist);
                    AL10.alSourcef(source, AL10.AL_PITCH, pitch);
                    AL10.alSourcef(source, AL10.AL_GAIN, Math.min(volume, 1.0F) * this.options.sound);
                    AL10.alSourcePlay(source);
                }
            }
        }
    }

    public void playUI(String name, float volume, float pitch) {
        if (this.ready() && this.options.sound != 0.0F) {
            Sound sound = this.sounds.get(name);
            if (sound != null) {
                int source = this.takeSource(false, sound);
                if (source != 0) {
                    AL10.alSourcei(source, AL10.AL_SOURCE_RELATIVE, AL10.AL_TRUE);
                    AL10.alSource3f(source, AL10.AL_POSITION, 0.0F, 0.0F, 0.0F);
                    AL10.alSourcef(source, AL10.AL_ROLLOFF_FACTOR, 0.0F);
                    AL10.alSourcef(source, AL10.AL_PITCH, pitch);
                    AL10.alSourcef(source, AL10.AL_GAIN, Math.min(volume, 1.0F) * 0.25F * this.options.sound);
                    AL10.alSourcePlay(source);
                }
            }
        }
    }

    /** Puts a source at a point in the world, fading linearly to silence {@code range} blocks away. */
    private void placeInWorld(int source, float x, float y, float z, float range) {
        AL10.alSourcei(source, AL10.AL_SOURCE_RELATIVE, AL10.AL_FALSE);
        AL10.alSource3f(source, AL10.AL_POSITION, x, y, z);
        AL10.alSourcef(source, AL10.AL_REFERENCE_DISTANCE, 0.0F);
        AL10.alSourcef(source, AL10.AL_MAX_DISTANCE, range);
        AL10.alSourcef(source, AL10.AL_ROLLOFF_FACTOR, 1.0F);
    }

    /**
     * A source loaded with the sound, ready to place and play: an idle one if there is one, otherwise the one playing
     * longest that is not important. 0 if the sound cannot be loaded or every source is busy with important sounds.
     */
    private int takeSource(boolean importantSound, Sound sound) {
        Integer buffer = this.buffers.get(sound.url);
        if (buffer == null) {
            buffer = AudioFiles.loadBuffer(sound.url);
            this.buffers.put(sound.url, buffer);
        }

        if (buffer == 0) {
            return 0;
        }

        int chosen = -1;
        for (int i = 0; i < SOURCES; i++) {
            if (AL10.alGetSourcei(this.sources[i], AL10.AL_SOURCE_STATE) != AL10.AL_PLAYING) {
                chosen = i;
                break;
            }
        }

        if (chosen < 0) {
            for (int i = 0; i < SOURCES; i++) {
                if (!this.important[i] && (chosen < 0 || this.startedAt[i] < this.startedAt[chosen])) {
                    chosen = i;
                }
            }
        }

        if (chosen < 0) {
            return 0;
        }

        int source = this.sources[chosen];
        AL10.alSourceStop(source);
        AL10.alSourcei(source, AL10.AL_BUFFER, buffer);
        this.important[chosen] = importantSound;
        this.startedAt[chosen] = ++this.playCount;
        return source;
    }

    private void stopMusic() {
        AudioStream m = this.music;
        this.music = null;
        if (m != null) {
            m.close();
        }
    }

    private void stopRecord() {
        AudioStream r = this.record;
        this.record = null;
        if (r != null) {
            r.close();
        }
    }
}
