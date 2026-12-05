package net.minecraft.client;

import java.awt.image.BufferedImage;
import java.io.File;
import java.nio.Buffer;
import java.nio.ByteBuffer;
import java.text.DateFormat;
import java.text.SimpleDateFormat;
import java.util.Date;
import javax.imageio.ImageIO;
import net.minecraft.locale.I18n;
import org.lwjgl.BufferUtils;
import org.lwjgl.opengl.GL11C;

public class Screenshot {
    private static DateFormat df = new SimpleDateFormat("yyyy-MM-dd_HH.mm.ss");
    private static ByteBuffer pixels;
    private static byte[] buffer;
    private static int[] pixelBuffer;

    public static String grab(File workDir, int width, int height) {
        try {
            File picDir = new File(workDir, "screenshots");
            picDir.mkdir();
            if (pixels == null || pixels.capacity() < width * height) {
                pixels = BufferUtils.createByteBuffer(width * height * 3);
            }

            if (pixelBuffer == null || pixelBuffer.length < width * height * 3) {
                buffer = new byte[width * height * 3];
                pixelBuffer = new int[width * height];
            }

            GL11C.glPixelStorei(3333, 1);
            GL11C.glPixelStorei(3317, 1);
            ((Buffer)pixels).clear();
            GL11C.glReadPixels(0, 0, width, height, 6407, 5121, pixels);
            ((Buffer)pixels).clear();
            String picName = "" + df.format(new Date());
            int count = 1;

            File file;
            while ((file = new File(picDir, picName + (count == 1 ? "" : "_" + count) + ".png")).exists()) {
                count++;
            }

            pixels.get(buffer);

            for (int x = 0; x < width; x++) {
                for (int y = 0; y < height; y++) {
                    int i = x + (height - y - 1) * width;
                    int r = buffer[i * 3 + 0] & 255;
                    int g = buffer[i * 3 + 1] & 255;
                    int b = buffer[i * 3 + 2] & 255;
                    int col = 0xFF000000 | r << 16 | g << 8 | b;
                    pixelBuffer[x + y * width] = col;
                }
            }

            BufferedImage image = new BufferedImage(width, height, 1);
            image.setRGB(0, 0, width, height, pixelBuffer, 0, width);
            ImageIO.write(image, "png", file);
            return I18n.get("screenshot.success", file.getName());
        } catch (Exception e) {
            e.printStackTrace();
            return I18n.get("screenshot.failure", e);
        }
    }
}
