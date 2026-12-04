package net.minecraft.client.harness;

import java.awt.image.BufferedImage;
import java.io.File;
import java.io.IOException;
import java.nio.ByteBuffer;
import javax.imageio.ImageIO;
import org.lwjgl.BufferUtils;
import org.lwjgl.opengl.GL11;

/** Reading the rendered frame back from OpenGL, and saving and comparing images. */
final class Images {
    private Images() {
    }

    /** The current read buffer (the offscreen target, or the window's back buffer) as an image, top row first. */
    static BufferedImage readFrame(int width, int height) {
        ByteBuffer pixels = BufferUtils.createByteBuffer(width * height * 4);
        GL11.glPixelStorei(GL11.GL_PACK_ALIGNMENT, 1);
        GL11.glReadPixels(0, 0, width, height, GL11.GL_RGBA, GL11.GL_UNSIGNED_BYTE, pixels);
        int[] argb = new int[width * height];
        for (int y = 0; y < height; y++) {
            int row = (height - 1 - y) * width;
            for (int x = 0; x < width; x++) {
                int i = (row + x) * 4;
                argb[y * width + x] = 0xFF000000 | (pixels.get(i) & 0xFF) << 16 | (pixels.get(i + 1) & 0xFF) << 8 | pixels.get(i + 2) & 0xFF;
            }
        }

        BufferedImage image = new BufferedImage(width, height, BufferedImage.TYPE_INT_RGB);
        image.setRGB(0, 0, width, height, argb, 0, width);
        return image;
    }

    static void save(BufferedImage image, File file) throws IOException {
        File parent = file.getParentFile();
        if (parent != null && !parent.isDirectory() && !parent.mkdirs()) {
            throw new IOException("Cannot create " + parent);
        }

        if (!ImageIO.write(image, "png", file)) {
            throw new IOException("No PNG writer");
        }
    }

    static BufferedImage load(File file) throws IOException {
        BufferedImage image = ImageIO.read(file);
        if (image == null) {
            throw new IOException("Not an image: " + file);
        }

        return image;
    }

    static BufferedImage crop(BufferedImage image, int x, int y, int w, int h) {
        x = Math.max(0, Math.min(x, image.getWidth() - 1));
        y = Math.max(0, Math.min(y, image.getHeight() - 1));
        w = Math.max(1, Math.min(w, image.getWidth() - x));
        h = Math.max(1, Math.min(h, image.getHeight() - y));
        BufferedImage out = new BufferedImage(w, h, BufferedImage.TYPE_INT_RGB);
        out.setRGB(0, 0, w, h, image.getRGB(x, y, w, h, null, 0, w), 0, w);
        return out;
    }

    /** Enlarges by a whole factor without smoothing, so single texels stay sharp. */
    static BufferedImage scale(BufferedImage image, int factor) {
        if (factor <= 1) {
            return image;
        }

        int w = image.getWidth();
        int h = image.getHeight();
        BufferedImage out = new BufferedImage(w * factor, h * factor, BufferedImage.TYPE_INT_RGB);
        for (int y = 0; y < h * factor; y++) {
            for (int x = 0; x < w * factor; x++) {
                out.setRGB(x, y, image.getRGB(x / factor, y / factor));
            }
        }

        return out;
    }

    static final class Difference {
        int differing;
        int total;
        int maxDelta;
        BufferedImage diffImage;

        double percent() {
            return this.total == 0 ? 0.0 : this.differing * 100.0 / this.total;
        }
    }

    /**
     * Compares two images of the same size. A pixel differs when any channel differs by more than tolerance.
     * The diff image shows matching pixels as dim grey and differing ones in red.
     */
    static Difference compare(BufferedImage a, BufferedImage b, int tolerance) {
        if (a.getWidth() != b.getWidth() || a.getHeight() != b.getHeight()) {
            throw new HarnessException(
                "Images differ in size: " + a.getWidth() + "x" + a.getHeight() + " vs " + b.getWidth() + "x" + b.getHeight()
            );
        }

        Difference d = new Difference();
        int w = a.getWidth();
        int h = a.getHeight();
        d.total = w * h;
        d.diffImage = new BufferedImage(w, h, BufferedImage.TYPE_INT_RGB);
        for (int y = 0; y < h; y++) {
            for (int x = 0; x < w; x++) {
                int pa = a.getRGB(x, y);
                int pb = b.getRGB(x, y);
                int delta = Math.max(
                    Math.abs((pa >> 16 & 0xFF) - (pb >> 16 & 0xFF)), Math.max(Math.abs((pa >> 8 & 0xFF) - (pb >> 8 & 0xFF)), Math.abs((pa & 0xFF) - (pb & 0xFF)))
                );
                d.maxDelta = Math.max(d.maxDelta, delta);
                if (delta > tolerance) {
                    d.differing++;
                    d.diffImage.setRGB(x, y, 0xFF2020);
                } else {
                    int grey = ((pa >> 16 & 0xFF) + (pa >> 8 & 0xFF) + (pa & 0xFF)) / 3 / 3 + 20;
                    d.diffImage.setRGB(x, y, grey << 16 | grey << 8 | grey);
                }
            }
        }

        return d;
    }
}
