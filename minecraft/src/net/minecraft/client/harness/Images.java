package net.minecraft.client.harness;

import java.awt.image.BufferedImage;
import java.io.File;
import java.io.IOException;
import java.nio.ByteBuffer;
import javax.imageio.ImageIO;
import org.lwjgl.BufferUtils;
import org.lwjgl.opengl.GL11C;

/** Reading the rendered frame back from OpenGL, and saving and comparing images. */
final class Images {
    private Images() {
    }

    /** The current read buffer (the offscreen target, or the window's back buffer) as an image, top row first. */
    static BufferedImage readFrame(int width, int height) {
        ByteBuffer pixels = BufferUtils.createByteBuffer(width * height * 4);
        GL11C.glPixelStorei(GL11C.GL_PACK_ALIGNMENT, 1);
        GL11C.glReadPixels(0, 0, width, height, GL11C.GL_RGBA, GL11C.GL_UNSIGNED_BYTE, pixels);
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

    /**
     * How bright the image is on average in a box (x, y, width, height, kept inside the image), or all over with none:
     * the mean of each pixel's luma, 0.2126 red + 0.7152 green + 0.0722 blue, from 0 to 255.
     */
    static double brightness(BufferedImage image, int[] box) {
        int x0 = 0;
        int y0 = 0;
        int x1 = image.getWidth();
        int y1 = image.getHeight();
        if (box != null) {
            x0 = Math.max(0, Math.min(box[0], image.getWidth() - 1));
            y0 = Math.max(0, Math.min(box[1], image.getHeight() - 1));
            x1 = Math.max(x0 + 1, Math.min(box[0] + box[2], image.getWidth()));
            y1 = Math.max(y0 + 1, Math.min(box[1] + box[3], image.getHeight()));
        }

        double sum = 0.0;
        for (int y = y0; y < y1; y++) {
            for (int x = x0; x < x1; x++) {
                int rgb = image.getRGB(x, y);
                sum += 0.2126 * (rgb >> 16 & 0xFF) + 0.7152 * (rgb >> 8 & 0xFF) + 0.0722 * (rgb & 0xFF);
            }
        }

        return sum / ((double)(x1 - x0) * (y1 - y0));
    }

    static final class Difference {
        int differing;
        int total;
        int maxDelta;
        /**
         * The biggest patch of differing pixels that touch (sides or corners), in pixels, and one pixel of it: a missing
         * face or a wrong light shows as a patch, while two ways of drawing the same thing differ in scattered pixels.
         */
        int largestPatch;
        int patchX = -1;
        int patchY = -1;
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

        findLargestPatch(d, w, h);
        return d;
    }

    /** Measures the biggest patch of differing pixels (red in the diff image), touching by sides or corners. */
    private static void findLargestPatch(Difference d, int w, int h) {
        if (d.differing == 0) {
            return;
        }

        boolean[] differs = new boolean[w * h];
        for (int y = 0; y < h; y++) {
            for (int x = 0; x < w; x++) {
                differs[y * w + x] = d.diffImage.getRGB(x, y) == (0xFF2020 | 0xFF000000);
            }
        }

        int[] stack = new int[w * h];
        for (int start = 0; start < w * h; start++) {
            if (!differs[start]) {
                continue;
            }

            int size = 0;
            int top = 0;
            stack[top++] = start;
            differs[start] = false;
            while (top > 0) {
                int p = stack[--top];
                size++;
                int px = p % w;
                int py = p / w;
                for (int dy = -1; dy <= 1; dy++) {
                    for (int dx = -1; dx <= 1; dx++) {
                        int nx = px + dx;
                        int ny = py + dy;
                        if (nx >= 0 && ny >= 0 && nx < w && ny < h && differs[ny * w + nx]) {
                            differs[ny * w + nx] = false;
                            stack[top++] = ny * w + nx;
                        }
                    }
                }
            }

            if (size > d.largestPatch) {
                d.largestPatch = size;
                d.patchX = start % w;
                d.patchY = start / w;
            }
        }
    }
}
