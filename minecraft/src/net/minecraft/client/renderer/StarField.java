package net.minecraft.client.renderer;

import java.nio.ByteBuffer;
import java.util.concurrent.CompletableFuture;
import net.minecraft.client.MemoryTracker;
import net.minecraft.client.renderer.gpu.FullscreenPass;
import net.minecraft.client.renderer.gpu.Matrix4f;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.client.renderer.gpu.Shader;
import org.lwjgl.opengl.GL46C;

/**
 * The night sky ({@link StarCatalogue}) on the graphics card. First the Milky Way's glow, worked out over the screen
 * from its map ({@code sky/milky_way.fsh}), with the zodiacal light and the airglow; then the deep sky's galaxies,
 * clusters and nebulae, each a picture laid on the sky where it is ({@code sky/deep_sky.vsh}, {@code sky/deep_sky.fsh});
 * then the stars and the Milky Way's grain, one point each, drawn by {@code sky/stars.vsh} and {@code sky/stars.fsh} as
 * sprites of whole pixels: the faint ones a single pixel, the bright ones a sparkling cross. The pixels are the sky's own, as big on every screen as on one 540 lines high, so the sky
 * looks alike at any resolution, and the glow is made of the same pixels. A star's pixels are not held to the screen's:
 * they are spread over the screen pixels they cover, so the field glides as one as it turns rather than each star hopping
 * from pixel to pixel in its own time.
 *
 * <p>The sky turns round once a day, as the sun does, but not at the sun's even pace: it turns {@link #NIGHT_PACE} as
 * fast in the dark, and makes up the rest by day, when no star is out ({@link #starTurn}), so the stars drift slowly
 * over a night of the same length. A little further each day, it comes round to the same place at the same hour after
 * a year of {@link #YEAR_DAYS} days, so the nights go through all the constellations. The moon keeps to the sun's pace,
 * and so passes across the stars in the night. The catalogue takes a moment to read and work out, so that is done on
 * another thread as the game starts; until it is ready (long before the first night, normally) no stars are drawn.
 */
public final class StarField {
    /** The days the stars take to come round to the same place at the same time of night: twelve of the moon's months. */
    public static final int YEAR_DAYS = 96;
    /** How fast the stars turn while they are out, against the sun. */
    private static final double NIGHT_PACE = 0.25;
    /** The steps of the day {@link #TURN} is worked out at. */
    private static final int STEPS = 1024;
    /** How far round the stars are, in whole turns, at each step through the day from noon: see {@link #starTurn}. */
    private static final float[] TURN = turnThroughTheDay();
    /** Bytes per star: its direction (three floats), colour and brightness (four bytes) and look (four bytes, see StarCatalogue.add). */
    private static final int STRIDE = 20;
    /**
     * Floats per deep sky object: its middle, east and north in the catalogue's frame, with the picture's half-width
     * (on the plane touching the sky there), its gain and layer, and how faint it is (as a star's, see StarCatalogue).
     */
    private static final int DEEP_FLOATS = 16;
    private CompletableFuture<StarCatalogue> catalogue = CompletableFuture.supplyAsync(StarCatalogue::new);
    private Shader shader;
    private Shader glowShader;
    private int buffer;
    private int vertexArray;
    private int map;
    private int count;
    private Shader deepShader;
    private int deepArray;
    private int smallPictures;
    private int largePictures;
    private int smallDrawn;
    private int largeDrawn;
    /** The galaxy's frame in the catalogue's, by rows: towards its centre, towards longitude 90 degrees, its north pole. */
    private final float[] galaxy = new float[9];
    private final float[] year = new float[9];
    private final float[] day = new float[9];
    private final float[] starDay = new float[9];
    private final float[] galactic = new float[9];
    private final Matrix4f inverse = new Matrix4f();
    /** The deep sky's names, for {@link #findDeepSky}, read when first asked for. */
    private static DeepSkyCatalogue names;

    private void upload() {
        StarCatalogue stars = this.catalogue.join();
        this.count = stars.count;
        ByteBuffer data = MemoryTracker.createByteBuffer(this.count * STRIDE);

        for (int i = 0; i < this.count; i++) {
            data.putFloat(stars.directions[i * 3]);
            data.putFloat(stars.directions[i * 3 + 1]);
            data.putFloat(stars.directions[i * 3 + 2]);
            data.put(stars.colors, i * 4, 4);
            data.put(stars.looks, i * 4, 4);
        }

        data.flip();
        this.buffer = GL46C.glCreateBuffers();
        GL46C.glNamedBufferStorage(this.buffer, data, 0);
        int vao = GL46C.glCreateVertexArrays();
        GL46C.glVertexArrayVertexBuffer(vao, 0, this.buffer, 0L, STRIDE);
        GL46C.glEnableVertexArrayAttrib(vao, 0);
        GL46C.glVertexArrayAttribFormat(vao, 0, 3, GL46C.GL_FLOAT, false, 0);
        GL46C.glVertexArrayAttribBinding(vao, 0, 0);
        GL46C.glEnableVertexArrayAttrib(vao, 1);
        GL46C.glVertexArrayAttribFormat(vao, 1, 4, GL46C.GL_UNSIGNED_BYTE, true, 12);
        GL46C.glVertexArrayAttribBinding(vao, 1, 0);
        GL46C.glEnableVertexArrayAttrib(vao, 2);
        GL46C.glVertexArrayAttribIFormat(vao, 2, 4, GL46C.GL_UNSIGNED_BYTE, 16);
        GL46C.glVertexArrayAttribBinding(vao, 2, 0);
        this.vertexArray = vao;
        this.shader = Shader.load("stars", "sky/stars.vsh", null, "sky/stars.fsh");

        // The map is stored on the sRGB curve, so the graphics card reads it back as the light it holds.
        ByteBuffer pixels = MemoryTracker.createByteBuffer(stars.milkyWay.length);
        pixels.put(stars.milkyWay).flip();
        this.map = GL46C.glCreateTextures(GL46C.GL_TEXTURE_2D);
        GL46C.glTextureStorage2D(this.map, 1, GL46C.GL_SRGB8, StarCatalogue.MAP_WIDTH, StarCatalogue.MAP_HEIGHT);
        GL46C.glPixelStorei(GL46C.GL_UNPACK_ALIGNMENT, 1);
        GL46C.glTextureSubImage2D(this.map, 0, 0, 0, StarCatalogue.MAP_WIDTH, StarCatalogue.MAP_HEIGHT, GL46C.GL_RGB, GL46C.GL_UNSIGNED_BYTE, pixels);
        GL46C.glPixelStorei(GL46C.GL_UNPACK_ALIGNMENT, 4);
        GL46C.glTextureParameteri(this.map, GL46C.GL_TEXTURE_MIN_FILTER, GL46C.GL_LINEAR);
        GL46C.glTextureParameteri(this.map, GL46C.GL_TEXTURE_MAG_FILTER, GL46C.GL_LINEAR);
        GL46C.glTextureParameteri(this.map, GL46C.GL_TEXTURE_WRAP_S, GL46C.GL_REPEAT);
        GL46C.glTextureParameteri(this.map, GL46C.GL_TEXTURE_WRAP_T, GL46C.GL_CLAMP_TO_EDGE);
        this.glowShader = Shader.load("milky_way", "post/fullscreen.vsh", null, "sky/milky_way.fsh");

        for (int k = 0; k < 3; k++) {
            this.galaxy[k] = (float)stars.centre[k];
            this.galaxy[3 + k] = (float)stars.side[k];
            this.galaxy[6 + k] = (float)stars.pole[k];
        }

        this.uploadDeepSky(stars.deepSky);
        this.catalogue = null;
    }

    /** The deep sky's objects that have pictures, the small pictures' first, and the pictures as two texture arrays. */
    private void uploadDeepSky(DeepSkyCatalogue deep) {
        java.util.List<DeepSkyCatalogue.Thing> drawn = new java.util.ArrayList<>();
        for (DeepSkyCatalogue.Thing t : deep.things) {
            if (t.sheet == 0) {
                drawn.add(t);
            }
        }

        this.smallDrawn = drawn.size();
        for (DeepSkyCatalogue.Thing t : deep.things) {
            if (t.sheet == 1) {
                drawn.add(t);
            }
        }

        this.largeDrawn = drawn.size() - this.smallDrawn;
        ByteBuffer data = MemoryTracker.createByteBuffer(Math.max(1, drawn.size()) * DEEP_FLOATS * 4);
        double[] centre = new double[3];
        double[] ways = new double[6];
        for (DeepSkyCatalogue.Thing t : drawn) {
            StarCatalogue.equatorial(t.rightAscension / 15.0, t.declination, centre);
            StarCatalogue.eastAndNorth(t.rightAscension / 15.0, t.declination, ways);
            data.putFloat((float)centre[0]).putFloat((float)centre[1]).putFloat((float)centre[2]);
            data.putFloat((float)Math.toRadians(t.tile * 0.5));
            data.putFloat((float)ways[0]).putFloat((float)ways[1]).putFloat((float)ways[2]);
            data.putFloat(t.gain);
            data.putFloat((float)ways[3]).putFloat((float)ways[4]).putFloat((float)ways[5]);
            data.putFloat(t.index);
            data.putFloat(Math.max(0.0F, Math.min((t.magnitude + 1.5F) / 8.0F, 1.0F)));
            data.putFloat(0.0F).putFloat(0.0F).putFloat(0.0F);
        }

        data.flip();
        int buffer = GL46C.glCreateBuffers();
        GL46C.glNamedBufferStorage(buffer, data, 0);
        int vao = GL46C.glCreateVertexArrays();
        GL46C.glVertexArrayVertexBuffer(vao, 0, buffer, 0L, DEEP_FLOATS * 4);
        GL46C.glVertexArrayBindingDivisor(vao, 0, 1);
        for (int i = 0; i < 4; i++) {
            GL46C.glEnableVertexArrayAttrib(vao, i);
            GL46C.glVertexArrayAttribFormat(vao, i, 4, GL46C.GL_FLOAT, false, i * 16);
            GL46C.glVertexArrayAttribBinding(vao, i, 0);
        }

        this.deepArray = vao;
        this.smallPictures = pictures(deep.small, DeepSkyCatalogue.SMALL, deep.smallCount);
        this.largePictures = pictures(deep.large, DeepSkyCatalogue.LARGE, deep.largeCount);
        this.deepShader = Shader.load("deep_sky", "sky/deep_sky.vsh", null, "sky/deep_sky.fsh");
    }

    /**
     * A texture array of pictures size pixels square, stored on the sRGB curve so the graphics card reads back the
     * light they hold, with every smaller size worked out down to one pixel: the sky's pixel takes the mean of the part
     * of a picture it covers. Outside a picture is black. 0 if there are none.
     */
    private static int pictures(byte[] pixels, int size, int count) {
        if (count == 0) {
            return 0;
        }

        int levels = 1 + Integer.numberOfTrailingZeros(size);
        int texture = GL46C.glCreateTextures(GL46C.GL_TEXTURE_2D_ARRAY);
        GL46C.glTextureStorage3D(texture, levels, GL46C.GL_SRGB8, size, size, count);
        ByteBuffer data = MemoryTracker.createByteBuffer(pixels.length);
        data.put(pixels).flip();
        GL46C.glPixelStorei(GL46C.GL_UNPACK_ALIGNMENT, 1);
        GL46C.glTextureSubImage3D(texture, 0, 0, 0, 0, size, size, count, GL46C.GL_RGB, GL46C.GL_UNSIGNED_BYTE, data);
        GL46C.glPixelStorei(GL46C.GL_UNPACK_ALIGNMENT, 4);
        GL46C.glGenerateTextureMipmap(texture);
        GL46C.glTextureParameteri(texture, GL46C.GL_TEXTURE_MIN_FILTER, GL46C.GL_LINEAR_MIPMAP_LINEAR);
        GL46C.glTextureParameteri(texture, GL46C.GL_TEXTURE_MAG_FILTER, GL46C.GL_LINEAR);
        GL46C.glTextureParameteri(texture, GL46C.GL_TEXTURE_WRAP_S, GL46C.GL_CLAMP_TO_BORDER);
        GL46C.glTextureParameteri(texture, GL46C.GL_TEXTURE_WRAP_T, GL46C.GL_CLAMP_TO_BORDER);
        return texture;
    }

    /**
     * Draws the Milky Way and the stars, added onto the sky. viewProjection takes directions from the camera (times
     * 100) to the screen; turn is how far the sky has turned with the time of day, in degrees; moonReach is the moon's
     * half-width as a direction, inside which the sky is hidden behind it.
     */
    void render(Matrix4f viewProjection, float turn, Atmosphere atm, float moonReach, boolean anaglyph, int screenHeight) {
        if (this.shader == null) {
            if (!this.catalogue.isDone()) {
                return;
            }

            this.upload();
        }

        rotationX(atm.starDrift, this.year);
        rotationX(turn, this.day);
        rotationX(starTurn(turn), this.starDay);
        float pixel = Math.max(1.0F, Math.round(screenHeight / 540.0F));
        float moonWash = 0.35F * atm.moonLight * atm.night;

        Shader glow = this.glowShader;
        glow.use();
        this.inverse.set(viewProjection).invert();
        this.galacticFromWorld();
        glow.setMat4("uInverseViewProjection", this.inverse);
        glow.setMat3("uGalactic", this.galactic);
        glow.setMat3("uDay", this.day);
        glow.setVec4("uSky", atm.stars, moonWash, moonReach, atm.time);
        glow.setFloat("uPixel", pixel);
        glow.setFloat("uStrength", StarCatalogue.MILKY_WAY * (1.0F - StarCatalogue.GRAIN));
        glow.setInt("uAnaglyph", anaglyph ? 1 : 0);
        RenderSystem.bindTexture(this.map);
        FullscreenPass.draw();

        Shader deep = this.deepShader;
        deep.use();
        deep.setMat4("uViewProjection", viewProjection);
        deep.setMat4("uInverseViewProjection", this.inverse);
        deep.setMat3("uYear", this.year);
        deep.setMat3("uStars", this.starDay);
        deep.setMat3("uDay", this.day);
        deep.setVec4("uSky", atm.stars, moonWash, moonReach, atm.time);
        deep.setFloat("uPixel", pixel);
        deep.setInt("uAnaglyph", anaglyph ? 1 : 0);
        RenderSystem.bindVertexArray(this.deepArray);
        if (this.smallDrawn > 0) {
            deep.setFloat("uSize", DeepSkyCatalogue.SMALL);
            RenderSystem.bindTexture(this.smallPictures);
            GL46C.glDrawArraysInstancedBaseInstance(GL46C.GL_TRIANGLE_STRIP, 0, 4, this.smallDrawn, 0);
        }

        if (this.largeDrawn > 0) {
            deep.setFloat("uSize", DeepSkyCatalogue.LARGE);
            RenderSystem.bindTexture(this.largePictures);
            GL46C.glDrawArraysInstancedBaseInstance(GL46C.GL_TRIANGLE_STRIP, 0, 4, this.largeDrawn, this.smallDrawn);
        }

        Shader s = this.shader;
        s.use();
        s.setMat4("uViewProjection", viewProjection);
        s.setMat3("uYear", this.year);
        s.setMat3("uStars", this.starDay);
        s.setMat3("uDay", this.day);
        s.setVec4("uSky", atm.stars, moonWash, moonReach, atm.time);
        s.setFloat("uPixel", pixel);
        s.setInt("uAnaglyph", anaglyph ? 1 : 0);
        RenderSystem.bindVertexArray(this.vertexArray);
        GL46C.glDrawArrays(GL46C.GL_POINTS, 0, this.count);
    }

    /**
     * How far the stars have turned, in degrees, when the sun has turned so far with the time of day (0 at noon, 180 at
     * midnight). Both go once round a day, and are level at noon and at midnight, but the stars go at
     * {@link #NIGHT_PACE} of the sun's pace while the sky is dark enough for them, which they make up while it is light.
     */
    static float starTurn(float sunTurn) {
        float td = sunTurn / 360.0F;
        td -= (float)Math.floor(td);
        float at = td * STEPS;
        int i = Math.min((int)at, STEPS - 1);
        float f = at - i;
        return (TURN[i] + (TURN[i + 1] - TURN[i]) * f) * 360.0F;
    }

    /**
     * Works out {@link #TURN}: the stars' pace through the day against the sun's, NIGHT_PACE while the sun is low
     * enough for the first stars to be out (Atmosphere lets them out below a height of 0.125), quicker by day, going
     * over smoothly in the afternoon and the morning while the sky is still bright, and as much quicker as it takes for
     * the stars to go once round in the day.
     */
    private static float[] turnThroughTheDay() {
        double[] light = new double[STEPS + 1];
        double sum = 0.0;
        for (int i = 0; i <= STEPS; i++) {
            double height = Math.cos(i * Math.PI * 2.0 / STEPS);
            double t = Math.max(0.0, Math.min(1.0, (height - 0.15) / 0.35));
            light[i] = t * t * (3.0 - 2.0 * t);
            sum += i == 0 || i == STEPS ? light[i] * 0.5 : light[i];
        }

        double dayPace = (1.0 - NIGHT_PACE) / (sum / STEPS);
        float[] turn = new float[STEPS + 1];
        double done = 0.0;
        for (int i = 1; i <= STEPS; i++) {
            double before = NIGHT_PACE + dayPace * light[i - 1];
            double after = NIGHT_PACE + dayPace * light[i];
            done += (before + after) * 0.5 / STEPS;
            turn[i] = (float)done;
        }

        // Exactly once round, whatever the sums came to.
        for (int i = 1; i <= STEPS; i++) {
            turn[i] /= (float)done;
        }

        return turn;
    }

    /**
     * Works out {@link #galactic}, which takes directions round the camera to galactic ones. The stars stand at
     * starDay * year * (their direction in the catalogue), so the catalogue's frame is turned back by both, and then
     * the galaxy's frame is read off it.
     */
    private void galacticFromWorld() {
        for (int r = 0; r < 3; r++) {
            for (int c = 0; c < 3; c++) {
                // (galaxy * (starDay * year)^T)[r][c]: the galaxy's row r against row c of starDay * year.
                float sum = 0.0F;
                for (int k = 0; k < 3; k++) {
                    float dayYear = 0.0F;
                    for (int m = 0; m < 3; m++) {
                        dayYear += this.starDay[m * 3 + c] * this.year[k * 3 + m];
                    }

                    sum += this.galaxy[r * 3 + k] * dayYear;
                }

                this.galactic[c * 3 + r] = sum;
            }
        }
    }

    /**
     * Where a place among the stars (right ascension and declination, in degrees) is in the sky round the camera, when
     * the sun has turned so far with the time of day (degrees, 0 at noon) and the stars so far beyond it through the
     * year (Atmosphere.starDrift): x, y (up) and z of a unit vector, as the stars are drawn.
     */
    public static double[] skyDirection(double rightAscension, double declination, float sunTurn, float starDrift) {
        double[] v = new double[3];
        StarCatalogue.equatorial(rightAscension / 15.0, declination, v);
        // About x by the year's drift, then by the stars' turn through the day (see rotationX).
        double a = Math.toRadians(starDrift);
        double y = v[1] * Math.cos(a) - v[2] * Math.sin(a);
        double z = v[1] * Math.sin(a) + v[2] * Math.cos(a);
        double b = Math.toRadians(starTurn(sunTurn));
        return new double[]{v[0], y * Math.cos(b) - z * Math.sin(b), y * Math.sin(b) + z * Math.cos(b)};
    }

    /**
     * Finds a deep sky object by any of its names ("M31", "NGC 224", "Andromeda Galaxy"): its label, kind, right
     * ascension and declination (degrees), length (degrees) and magnitude; null if there is none of that name.
     */
    public static Object[] findDeepSky(String name) {
        DeepSkyCatalogue.Thing t;
        try {
            if (names == null) {
                names = new DeepSkyCatalogue(false);
            }

            t = names.find(name);
        } catch (java.io.IOException e) {
            throw new RuntimeException("Could not read the deep sky's data", e);
        }

        return t == null ? null : new Object[]{t.label, DeepSkyCatalogue.KINDS[Math.max(0, t.kind)], (double)t.rightAscension, (double)t.declination, (double)t.major, (double)t.magnitude, t.sheet >= 0};
    }

    /** A rotation about x by an angle in degrees, as nine floats by columns: the way the sky turns. */
    private static void rotationX(float degrees, float[] out) {
        double a = Math.toRadians(degrees);
        float c = (float)Math.cos(a);
        float s = (float)Math.sin(a);
        out[0] = 1.0F;
        out[1] = 0.0F;
        out[2] = 0.0F;
        out[3] = 0.0F;
        out[4] = c;
        out[5] = s;
        out[6] = 0.0F;
        out[7] = -s;
        out[8] = c;
    }
}
