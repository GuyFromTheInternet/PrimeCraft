package net.minecraft.client.gui;

import java.awt.image.BufferedImage;
import java.io.IOException;
import javax.imageio.ImageIO;
import net.minecraft.SharedConstants;
import net.minecraft.client.Options;
import net.minecraft.client.renderer.Tesselator;
import net.minecraft.client.renderer.Textures;
import net.minecraft.client.renderer.gpu.RenderSystem;

public class Font {
    /**
     * A second page of glyphs under the main 16 x 16 sheet: {@code .png} has 8 x 8 glyphs, 16 to a row, and
     * {@code .txt} lists their characters in the same order (see {@link SharedConstants#extraLetters}).
     */
    public static final String EXTRA_PAGE = "/font/cyrillic";
    /** Glyphs of the main sheet come first; the extra page's start at this index. */
    private static final int EXTRA_FIRST = 256;
    private int[] charWidths;
    /** For every char, the glyph that draws it, or -1. */
    private final short[] glyphOf = new short[65536];
    private int glyphCount;
    public int fontTexture = 0;
    /** The glyphs' top left corners on the texture, and one texel's size across and down. */
    private int[] glyphX;
    private int[] glyphY;
    private float texelU;
    private float texelV;
    /** The colours of the sixteen colour codes, then the same darkened for shadows, as 0xRRGGBB. */
    private final int[] codeColors = new int[32];

    public Font(Options options, String name, Textures textures) {
        BufferedImage sheet;
        BufferedImage extra;
        try {
            sheet = ImageIO.read(Textures.class.getResourceAsStream(name));
            java.io.InputStream in = Textures.class.getResourceAsStream(EXTRA_PAGE + ".png");
            extra = in == null ? null : ImageIO.read(in);
        } catch (IOException e) {
            throw new RuntimeException(e);
        }

        // Both pages go into one texture, the extra page under the main sheet; its height is kept a power of two.
        int extraRows = extra == null ? 0 : Math.min(extra.getHeight() / 8, SharedConstants.extraLetters.length() / 16 + 1);
        this.glyphCount = EXTRA_FIRST + extraRows * 16;
        int texHeight = 128;
        while (texHeight < 128 + extraRows * 8) {
            texHeight *= 2;
        }

        BufferedImage img = new BufferedImage(128, texHeight, BufferedImage.TYPE_INT_ARGB);
        java.awt.Graphics graphics = img.getGraphics();
        graphics.drawImage(sheet, 0, 0, 128, 128, null);
        if (extra != null) {
            graphics.drawImage(extra, 0, 128, null);
        }

        graphics.dispose();
        java.util.Arrays.fill(this.glyphOf, (short)-1);
        for (int i = 0; i < SharedConstants.fontLetters.length(); i++) {
            this.glyphOf[SharedConstants.fontLetters.charAt(i)] = (short)(i + 32);
        }

        for (int i = 0; i < SharedConstants.extraLetters.length() && i < extraRows * 16; i++) {
            char c = SharedConstants.extraLetters.charAt(i);
            if (this.glyphOf[c] < 0) {
                this.glyphOf[c] = (short)(EXTRA_FIRST + i);
            }
        }

        this.charWidths = new int[this.glyphCount];
        int w = img.getWidth();
        int h = img.getHeight();
        int[] rawPixels = new int[w * h];
        img.getRGB(0, 0, w, h, rawPixels, 0, w);

        for (int i = 0; i < this.glyphCount; i++) {
            int page = i < EXTRA_FIRST ? 0 : 128;
            int cell = i < EXTRA_FIRST ? i : i - EXTRA_FIRST;
            int xt = cell % 16;
            int yt = cell / 16;

            int x;
            for (x = 7; x >= 0; x--) {
                int xPixel = xt * 8 + x;
                boolean emptyColumn = true;

                for (int y = 0; y < 8 && emptyColumn; y++) {
                    int yPixel = (page + yt * 8 + y) * w;
                    int pixel = rawPixels[xPixel + yPixel] & 0xFF;
                    if (pixel > 0) {
                        emptyColumn = false;
                    }
                }

                if (!emptyColumn) {
                    break;
                }
            }

            if (i == 32) {
                x = 2;
            }

            this.charWidths[i] = x + 2;
        }

        this.fontTexture = textures.getTexture(img);
        this.texelU = 1.0F / 128.0F;
        this.texelV = 1.0F / texHeight;
        this.glyphX = new int[this.glyphCount];
        this.glyphY = new int[this.glyphCount];

        for (int i = 0; i < this.glyphCount; i++) {
            int cell = i < EXTRA_FIRST ? i : i - EXTRA_FIRST;
            this.glyphX[i] = cell % 16 * 8;
            this.glyphY[i] = cell / 16 * 8 + (i < EXTRA_FIRST ? 0 : 128);
        }

        for (int i = 0; i < 32; i++) {
            int br = (i >> 3 & 1) * 85;
            int r = (i >> 2 & 1) * 170 + br;
            int g = (i >> 1 & 1) * 170 + br;
            int b = (i >> 0 & 1) * 170 + br;
            if (i == 6) {
                r += 85;
            }

            boolean darken = i >= 16;
            if (options.anaglyph3d) {
                int cr = (r * 30 + g * 59 + b * 11) / 100;
                int cg = (r * 30 + g * 70) / 100;
                int cb = (r * 30 + b * 70) / 100;
                r = cr;
                g = cg;
                b = cb;
            }

            if (darken) {
                r /= 4;
                g /= 4;
                b /= 4;
            }

            this.codeColors[i] = r << 16 | g << 8 | b;
        }
    }

    public void drawShadow(String str, int x, int y, int color) {
        this.draw(str, x + 1, y + 1, color, true);
        this.draw(str, x, y, color);
    }

    public void draw(String str, int x, int y, int color) {
        this.draw(str, x, y, color, false);
    }

    public void draw(String str, int x, int y, int color, boolean darken) {
        if (str != null) {
            if (darken) {
                int oldAlpha = color & 0xFF000000;
                color = (color & 16579836) >> 2;
                color += oldAlpha;
            }

            RenderSystem.bindTexture(this.fontTexture);
            float r = (color >> 16 & 0xFF) / 255.0F;
            float g = (color >> 8 & 0xFF) / 255.0F;
            float b = (color & 0xFF) / 255.0F;
            float a = (color >> 24 & 0xFF) / 255.0F;
            if (a == 0.0F) {
                a = 1.0F;
            }

            Tesselator t = Tesselator.instance;
            t.begin();
            t.color(r, g, b, a);
            float cx = x;
            // Each glyph is a quad a hair under 8 pixels square, so it never picks up its neighbour on the sheet.
            float s = 7.99F;

            for (int i = 0; i < str.length(); i++) {
                for (; str.length() > i + 1 && str.charAt(i) == 167; i += 2) {
                    int cc = "0123456789abcdef".indexOf(Character.toLowerCase(str.charAt(i + 1)));
                    if (cc < 0 || cc > 15) {
                        cc = 15;
                    }

                    int code = this.codeColors[cc + (darken ? 16 : 0)];
                    r = (code >> 16 & 0xFF) / 255.0F;
                    g = (code >> 8 & 0xFF) / 255.0F;
                    b = (code & 0xFF) / 255.0F;
                    t.color(r, g, b, a);
                }

                if (i < str.length()) {
                    int ch = this.glyphOf[str.charAt(i)];
                    if (ch >= 0) {
                        float u0 = this.glyphX[ch] * this.texelU;
                        float v0 = this.glyphY[ch] * this.texelV;
                        float u1 = (this.glyphX[ch] + s) * this.texelU;
                        float v1 = (this.glyphY[ch] + s) * this.texelV;
                        t.vertexUV(cx, y + s, 0.0, u0, v1);
                        t.vertexUV(cx + s, y + s, 0.0, u1, v1);
                        t.vertexUV(cx + s, y, 0.0, u1, v0);
                        t.vertexUV(cx, y, 0.0, u0, v0);
                        cx += this.charWidths[ch];
                    }
                }
            }

            t.end();
            // The colour the text ended in stays current, as it did when colour codes set it.
            RenderSystem.color(r, g, b, a);
        }
    }

    public int width(String str) {
        if (str == null) {
            return 0;
        }

        int len = 0;

        for (int i = 0; i < str.length(); i++) {
            if (str.charAt(i) == 167) {
                i++;
            } else {
                int ch = this.glyphOf[str.charAt(i)];
                if (ch >= 0) {
                    len += this.charWidths[ch];
                }
            }
        }

        return len;
    }

    public void drawWordWrap(String s, int x, int h, int w, int color) {
        String[] lines = s.split("\n");
        if (lines.length > 1) {
            for (int i = 0; i < lines.length; i++) {
                this.drawWordWrap(lines[i], x, h, w, color);
                h += this.getWordWrapHeight(lines[i], w);
            }
        } else {
            String[] words = s.split(" ");
            int pos = 0;

            while (pos < words.length) {
                String str = words[pos++] + " ";

                while (pos < words.length && this.width(str + words[pos]) < w) {
                    str = str + words[pos++] + " ";
                }

                while (this.width(str) > w) {
                    int n = 0;

                    while (this.width(str.substring(0, n + 1)) <= w) {
                        n++;
                    }

                    if (str.substring(0, n).trim().length() > 0) {
                        this.draw(str.substring(0, n), x, h, color);
                        h += 8;
                    }

                    str = str.substring(n);
                }

                if (str.trim().length() > 0) {
                    this.draw(str, x, h, color);
                    h += 8;
                }
            }
        }
    }

    public int getWordWrapHeight(String s, int w) {
        String[] lines = s.split("\n");
        if (lines.length > 1) {
            int h = 0;

            for (int i = 0; i < lines.length; i++) {
                h += this.getWordWrapHeight(lines[i], w);
            }

            return h;
        } else {
            String[] words = s.split(" ");
            int pos = 0;
            int h = 0;

            while (pos < words.length) {
                String str = words[pos++] + " ";

                while (pos < words.length && this.width(str + words[pos]) < w) {
                    str = str + words[pos++] + " ";
                }

                while (this.width(str) > w) {
                    int n = 0;

                    while (this.width(str.substring(0, n + 1)) <= w) {
                        n++;
                    }

                    if (str.substring(0, n).trim().length() > 0) {
                        h += 8;
                    }

                    str = str.substring(n);
                }

                if (str.trim().length() > 0) {
                    h += 8;
                }
            }

            if (h < 8) {
                h += 8;
            }

            return h;
        }
    }
}
