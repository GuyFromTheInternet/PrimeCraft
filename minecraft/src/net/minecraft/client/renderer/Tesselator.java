package net.minecraft.client.renderer;

import java.nio.Buffer;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import net.minecraft.client.renderer.gpu.Mesh;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.client.renderer.gpu.VertexLayout;
import org.lwjgl.system.MemoryUtil;

/**
 * Builds geometry a vertex at a time, then draws it ({@link #end()}) or keeps it on the graphics card in a {@link Mesh}
 * ({@link #end(Mesh)}). Vertices are written in the {@link VertexLayout}; a texture coordinate, colour, normal or light
 * holds for the vertices after it until another is given, and one never given at all during a {@link #begin()} leaves
 * that attribute to the draw's current state in {@link RenderSystem}.
 *
 * <p>The buffer grows as it needs to, so a whole section of the world fits in one mesh.
 */
public class Tesselator {
    private static final boolean LITTLE_ENDIAN = ByteOrder.nativeOrder() == ByteOrder.LITTLE_ENDIAN;
    public static final Tesselator instance = new Tesselator(65536);
    private ByteBuffer buffer;
    private long address;
    /** Room in the buffer, in vertices. */
    private int capacity;
    private int vertices = 0;
    private float u;
    private float v;
    private int col = -1;
    private boolean hasColor = false;
    private boolean hasTexture = false;
    private boolean hasNormal = false;
    /** Whether vertices carry their own light: see {@link #tex2(int)}. */
    private boolean hasTex2 = false;
    private int tex2;
    private boolean noColor = false;
    private int mode;
    private double xo;
    private double yo;
    private double zo;
    private int normal;
    private boolean tesselating = false;

    private Tesselator(int capacity) {
        this.capacity = capacity;
        this.buffer = MemoryUtil.memAlloc(capacity * VertexLayout.STRIDE);
        this.address = MemoryUtil.memAddress(this.buffer);
    }

    /**
     * A tesselator of its own, for building geometry on another thread than the game's, which only ever {@link #endBuilt()}
     * (no drawing, which only the game thread may do). Give its memory back with {@link #free()}.
     */
    public Tesselator() {
        this(16384);
    }

    /** Gives back this tesselator's memory; it cannot be used afterwards. Never for {@link #instance}. */
    public void free() {
        if (this == instance) {
            throw new IllegalStateException("The shared tesselator is never freed");
        }

        MemoryUtil.memFree(this.buffer);
        this.buffer = null;
        this.address = 0L;
        this.capacity = 0;
    }

    /**
     * Ends building without drawing, and hands over a copy of what was built, in native memory of its own (see
     * {@link Built}); null if nothing was built. Touches no OpenGL state, so any thread may call it on a tesselator of
     * its own.
     */
    public Built endBuilt() {
        this.finish();
        Built built = null;
        if (this.vertices > 0) {
            long bytes = (long)this.vertices * VertexLayout.STRIDE;
            ByteBuffer copy = MemoryUtil.memAlloc((int)bytes);
            MemoryUtil.memCopy(this.address, MemoryUtil.memAddress(copy), bytes);
            built = new Built(copy, this.vertices, this.mode, this.attributes());
        }

        this.clear();
        return built;
    }

    /** How many vertices have been built since {@link #begin()}. */
    public int vertexCount() {
        return this.vertices;
    }

    /**
     * Throws away whatever was begun, after building failed part of the way, so that the next {@link #begin()} starts
     * clean; does nothing if nothing was begun.
     */
    public void abandon() {
        this.tesselating = false;
        this.clear();
        this.offset(0.0, 0.0, 0.0);
    }

    /**
     * Geometry built by {@link #endBuilt()}: vertices in {@link VertexLayout}, how many, how they are drawn and which of
     * the optional attributes they carry (VertexLayout's HAS_ bits). Its memory is its own until {@link #free()}.
     */
    public static final class Built {
        public ByteBuffer data;
        public final int vertexCount;
        public final int mode;
        public final int attributes;

        Built(ByteBuffer data, int vertexCount, int mode, int attributes) {
            this.data = data;
            this.vertexCount = vertexCount;
            this.mode = mode;
            this.attributes = attributes;
        }

        /** Gives the vertices' memory back; safe to call more than once. */
        public void free() {
            if (this.data != null) {
                MemoryUtil.memFree(this.data);
                this.data = null;
            }
        }
    }

    /** Draws what was built with the current state, and starts afresh. */
    public void end() {
        this.finish();
        if (this.vertices > 0) {
            RenderSystem.draw(this.mode, this.prepareBuffer(), this.vertices, this.attributes());
        }

        this.clear();
    }

    /** Puts what was built into a mesh in place of what it held (nothing, if nothing was built), and starts afresh. */
    public void end(Mesh mesh) {
        this.finish();
        mesh.upload(this.prepareBuffer(), this.vertices, this.mode, this.attributes());
        this.clear();
    }

    private void finish() {
        if (!this.tesselating) {
            throw new IllegalStateException("Not tesselating!");
        }

        this.tesselating = false;
    }

    private ByteBuffer prepareBuffer() {
        ((Buffer)this.buffer).position(0);
        ((Buffer)this.buffer).limit(this.vertices * VertexLayout.STRIDE);
        return this.buffer;
    }

    private int attributes() {
        int attributes = 0;
        if (this.hasTexture) {
            attributes |= VertexLayout.HAS_UV;
        }

        if (this.hasColor) {
            attributes |= VertexLayout.HAS_COLOR;
        }

        if (this.hasNormal) {
            attributes |= VertexLayout.HAS_NORMAL;
        }

        if (this.hasTex2) {
            attributes |= VertexLayout.HAS_LIGHT;
        }

        return attributes;
    }

    private void clear() {
        this.vertices = 0;
        ((Buffer)this.buffer).clear();
    }

    public void begin() {
        this.begin(RenderSystem.QUADS);
    }

    /** Starts building, in a drawing mode from {@link RenderSystem}: quads, triangles, lines and strips and fans of them. */
    public void begin(int mode) {
        if (this.tesselating) {
            throw new IllegalStateException("Already tesselating!");
        }

        this.tesselating = true;
        this.clear();
        this.mode = mode;
        this.hasNormal = false;
        this.hasColor = false;
        this.hasTexture = false;
        this.hasTex2 = false;
        this.noColor = false;
        this.col = -1;
        this.u = 0.0F;
        this.v = 0.0F;
        this.normal = 0;
        this.tex2 = RenderSystem.FULL_BRIGHT;
    }

    /**
     * The light the next vertices are drawn with, as a {@link net.minecraft.world.level.LightColor}, plus 256 times a
     * glow of 0 to 15 for a surface that shines by itself. Without it they take the light set for the whole draw, see
     * {@link RenderSystem#setLight(int)}.
     */
    public void tex2(int light) {
        this.hasTex2 = true;
        this.tex2 = light;
    }

    public void tex(double u, double v) {
        this.hasTexture = true;
        this.u = (float)u;
        this.v = (float)v;
    }

    public void color(float r, float g, float b) {
        this.color((int)(r * 255.0F), (int)(g * 255.0F), (int)(b * 255.0F));
    }

    public void color(float r, float g, float b, float a) {
        this.color((int)(r * 255.0F), (int)(g * 255.0F), (int)(b * 255.0F), (int)(a * 255.0F));
    }

    public void color(int r, int g, int b) {
        this.color(r, g, b, 255);
    }

    public void color(int r, int g, int b, int a) {
        if (!this.noColor) {
            r = r < 0 ? 0 : (r > 255 ? 255 : r);
            g = g < 0 ? 0 : (g > 255 ? 255 : g);
            b = b < 0 ? 0 : (b > 255 ? 255 : b);
            a = a < 0 ? 0 : (a > 255 ? 255 : a);
            this.hasColor = true;
            // Red first in memory, whichever way round the machine stores an int.
            if (LITTLE_ENDIAN) {
                this.col = a << 24 | b << 16 | g << 8 | r;
            } else {
                this.col = r << 24 | g << 16 | b << 8 | a;
            }
        }
    }

    public void vertexUV(double x, double y, double z, double u, double v) {
        this.tex(u, v);
        this.vertex(x, y, z);
    }

    public void vertex(double x, double y, double z) {
        if (this.vertices == this.capacity) {
            this.grow();
        }

        long at = this.address + (long)this.vertices * VertexLayout.STRIDE;
        MemoryUtil.memPutFloat(at, (float)(x + this.xo));
        MemoryUtil.memPutFloat(at + 4L, (float)(y + this.yo));
        MemoryUtil.memPutFloat(at + 8L, (float)(z + this.zo));
        MemoryUtil.memPutFloat(at + 12L, this.u);
        MemoryUtil.memPutFloat(at + 16L, this.v);
        MemoryUtil.memPutInt(at + 20L, this.col);
        MemoryUtil.memPutInt(at + 24L, this.normal);
        MemoryUtil.memPutInt(at + 28L, LITTLE_ENDIAN ? this.tex2 : this.tex2 << 16 | this.tex2 >>> 16);
        this.vertices++;
    }

    private void grow() {
        this.capacity *= 2;
        this.buffer = MemoryUtil.memRealloc(this.buffer, this.capacity * VertexLayout.STRIDE);
        this.address = MemoryUtil.memAddress(this.buffer);
    }

    public void color(int c) {
        int r = c >> 16 & 0xFF;
        int g = c >> 8 & 0xFF;
        int b = c & 0xFF;
        this.color(r, g, b);
    }

    public void color(int c, int alpha) {
        int r = c >> 16 & 0xFF;
        int g = c >> 8 & 0xFF;
        int b = c & 0xFF;
        this.color(r, g, b, alpha);
    }

    /** Ignores colours given until the next {@link #begin()}: the draw's current colour holds. */
    public void noColor() {
        this.noColor = true;
    }

    /** The normal of the next vertices, a unit vector; zero means lit from all round (see the world's light). */
    public void normal(float x, float y, float z) {
        this.hasNormal = true;
        int xx = (int)(x * 127.0F) & 0xFF;
        int yy = (int)(y * 127.0F) & 0xFF;
        int zz = (int)(z * 127.0F) & 0xFF;
        this.normal = LITTLE_ENDIAN ? xx | yy << 8 | zz << 16 : xx << 24 | yy << 16 | zz << 8;
    }

    public void offset(double xo, double yo, double zo) {
        this.xo = xo;
        this.yo = yo;
        this.zo = zo;
    }

    public void addOffset(float x, float y, float z) {
        this.xo += x;
        this.yo += y;
        this.zo += z;
    }
}
