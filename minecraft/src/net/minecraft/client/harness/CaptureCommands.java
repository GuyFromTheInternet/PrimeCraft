package net.minecraft.client.harness;

import java.awt.image.BufferedImage;
import java.io.File;
import java.io.IOException;
import java.util.Locale;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.level.Level;

/** Screenshots of what the game draws, and comparing images. */
final class CaptureCommands {
    /** How long one frame may spend catching up on lighting and chunk rebuilds while settling. */
    private static final long SETTLE_BUDGET_NANOS = 40000000L;
    /** Settled means this many frames in a row with no queued lighting and no unbuilt chunk in view. */
    private static final int CLEAN_FRAMES = 2;

    private CaptureCommands() {
    }

    /**
     * Waits, frame by frame, until the view is complete: lighting is up to date and every chunk in view is built
     * (helping both along instead of waiting for the game's trickle). Gives up after a number of frames.
     */
    static class Settle implements HarnessCommand.Pending {
        private final int maxFrames;
        private int frames;
        private int cleanFrames;
        boolean timedOut;

        Settle(int maxFrames) {
            this.maxFrames = maxFrames;
        }

        /** True once settled or given up; the frame drawn just before this call is then the one to keep. */
        boolean step(TestHarness h) {
            Level level = h.mc.level;
            if (level == null) {
                // A menu without a world has nothing to wait for beyond being drawn once.
                return ++this.frames >= 1;
            }

            this.frames++;
            h.mc.gameRenderer.settleView();
            long deadline = System.nanoTime() + SETTLE_BUDGET_NANOS;
            while (level.updateLights() && System.nanoTime() < deadline) {
            }

            int lights = level.getPendingLightUpdates();
            int dirty = h.mc.levelRenderer.countDirtyChunks(true);
            if (lights == 0 && dirty == 0) {
                if (++this.cleanFrames >= CLEAN_FRAMES) {
                    return true;
                }
            } else {
                this.cleanFrames = 0;
                Mob camera = h.mc.cameraTargetPlayer;
                if (dirty > 0 && camera != null) {
                    h.mc.levelRenderer.rebuildVisibleDirtyChunks(camera, deadline);
                }
            }

            if (this.frames >= this.maxFrames) {
                this.timedOut = true;
                return true;
            }

            return false;
        }

        public boolean poll(TestHarness h, Reply out) throws Exception {
            if (!this.step(h)) {
                return false;
            }

            this.report(h, out);
            return true;
        }

        void report(TestHarness h, Reply out) {
            if (this.timedOut) {
                out.printf(
                    "warning: still not settled after %d frames (%d light updates queued, %d chunks in view unbuilt); continuing anyway",
                    this.frames,
                    h.mc.level != null ? h.mc.level.getPendingLightUpdates() : 0,
                    h.mc.levelRenderer.countDirtyChunks(true)
                );
            }
        }

        public boolean busy() {
            return true;
        }
    }

    static void register(CommandRegistry r) {
        r.group("capture");
        r.add("screenshot|shot",
            "[name] [nohud] [nosettle] [crop=<x>,<y>,<w>,<h>] [scale=<n>] [frames=<max>]",
            "Save what the game draws as <out>/<name>.png (default shot-NNN). The world holds still while the view settles (lighting "
                + "and every chunk in view built), so the picture is complete and shows the moment it was asked for. 'nohud' hides the HUD and hand for this shot; crop= is in pixels; scale= enlarges "
                + "without smoothing. The path goes into $shot.",
            (h, a, out) -> {
                boolean noHud = a.flag("nohud");
                boolean noSettle = a.flag("nosettle");
                String crop = a.option("crop");
                int scale = a.optionInt("scale", 1);
                int maxFrames = a.optionInt("frames", 600);
                String name = a.hasNext() ? a.next("name") : String.format(Locale.ROOT, "shot-%03d", h.screenshots + 1);
                a.end();
                final File file = h.outputFile(name, ".png");
                final int[] cropBox = crop != null ? parseBox(a, crop) : null;
                if (scale < 1 || scale > 16) {
                    throw a.bad("scale (1 to 16)", Integer.toString(scale));
                }

                final boolean hudWasHidden = h.mc.options.hideGui;
                if (noHud) {
                    h.mc.options.hideGui = true;
                }

                // Hold the world still while the view settles, so the shot shows the moment it was asked for.
                final boolean wasFrozen = h.worldFrozen;
                h.worldFrozen = true;

                final Settle settle = new Settle(noSettle ? 1 : maxFrames) {
                    boolean step(TestHarness hh) {
                        // Without settling, still take the next frame, so the shot shows this command's own effects.
                        return noSettle || super.step(hh);
                    }
                };
                final int factor = scale;
                return new HarnessCommand.Pending() {
                    public boolean poll(TestHarness hh, Reply o) throws IOException {
                        if (!settle.step(hh)) {
                            return false;
                        }

                        try {
                            settle.report(hh, o);
                            BufferedImage image = hh.readFrame();
                            if (cropBox != null) {
                                image = Images.crop(image, cropBox[0], cropBox[1], cropBox[2], cropBox[3]);
                            }

                            image = Images.scale(image, factor);
                            Images.save(image, file);
                            hh.lastImage = image;
                            hh.lastImageFile = file;
                            hh.screenshots++;
                            hh.setVariable("shot", file.getAbsolutePath());
                            o.printf("saved %s (%dx%d)", file.getAbsolutePath(), image.getWidth(), image.getHeight());
                        } finally {
                            if (noHud) {
                                hh.mc.options.hideGui = hudWasHidden;
                            }

                            hh.worldFrozen = wasFrozen;
                        }

                        return true;
                    }

                    public boolean busy() {
                        return true;
                    }
                };
            });
        r.add("settle", "[max-frames]",
            "Wait until lighting is done and every chunk in view is built (as 'screenshot' does first), e.g. before reading 'pixel @frame'.",
            (h, a, out) -> {
                int maxFrames = a.hasNext() ? a.nextInt("max-frames") : 600;
                a.end();
                return new Settle(maxFrames);
            });
        r.add("compare", "<image> <reference> [tolerance=<0-255>] [diff=<name>]",
            "Compare two images pixel by pixel and report how much differs. Images are names in the output folder or paths; "
                + "@last is the last screenshot and @frame the frame just drawn. diff= saves a picture with the differences in red.",
            (h, a, out) -> {
                int tolerance = a.optionInt("tolerance", 0);
                String diffName = a.option("diff");
                BufferedImage first = image(h, a.next("image"));
                BufferedImage second = image(h, a.next("reference"));
                a.end();
                Images.Difference d = Images.compare(first, second, tolerance);
                reportDifference(h, d, diffName, out);
                return null;
            });
        r.add("pixel", "<x> <y> [image]", "The colour of one pixel (in pixels from the top left) of the last screenshot, or of @frame or another image.",
            (h, a, out) -> {
                int x = a.nextInt("x");
                int y = a.nextInt("y");
                BufferedImage image = image(h, a.hasNext() ? a.next("image") : "@last");
                a.end();
                int rgb = pixel(image, x, y);
                out.printf("pixel %d %d: #%06X (red %d, green %d, blue %d)", x, y, rgb, rgb >> 16 & 0xFF, rgb >> 8 & 0xFF, rgb & 0xFF);
                return null;
            });
    }

    static int pixel(BufferedImage image, int x, int y) {
        if (x < 0 || y < 0 || x >= image.getWidth() || y >= image.getHeight()) {
            throw new HarnessException("Pixel " + x + " " + y + " is outside the " + image.getWidth() + "x" + image.getHeight() + " image");
        }

        return image.getRGB(x, y) & 0xFFFFFF;
    }

    static void reportDifference(TestHarness h, Images.Difference d, String diffName, Reply out) throws IOException {
        out.printf("%d of %d pixels differ (%.3f%%), largest channel difference %d", d.differing, d.total, d.percent(), d.maxDelta);
        if (diffName != null) {
            File file = h.outputFile(diffName, ".png");
            Images.save(d.diffImage, file);
            out.line("differences drawn in " + file.getAbsolutePath());
        }
    }

    /** An image by reference: @last (the last screenshot), @frame (the frame just drawn), or a file. */
    static BufferedImage image(TestHarness h, String ref) throws IOException {
        if (ref.equalsIgnoreCase("@last")) {
            if (h.lastImage == null) {
                throw new HarnessException("No screenshot has been taken yet");
            }

            return h.lastImage;
        }

        if (ref.equalsIgnoreCase("@frame")) {
            return h.readFrame();
        }

        File file = h.inputFile(ref);
        if (!file.isFile()) {
            throw new HarnessException("No image at " + file.getAbsolutePath());
        }

        return Images.load(file);
    }

    private static int[] parseBox(Args a, String s) {
        String[] parts = s.split(",");
        if (parts.length != 4) {
            throw a.bad("crop box x,y,width,height", s);
        }

        int[] box = new int[4];
        for (int i = 0; i < 4; i++) {
            try {
                box[i] = Integer.parseInt(parts[i].trim());
            } catch (NumberFormatException e) {
                throw a.bad("crop box x,y,width,height", s);
            }
        }

        if (box[2] < 1 || box[3] < 1) {
            throw a.bad("crop box with a positive width and height", s);
        }

        return box;
    }
}
