package net.minecraft.client.harness;

import java.awt.BorderLayout;
import java.awt.Canvas;
import java.awt.Dimension;
import java.awt.Frame;
import java.awt.event.WindowAdapter;
import java.awt.event.WindowEvent;
import net.minecraft.client.CrashReport;
import net.minecraft.client.Minecraft;
import net.minecraft.client.User;

/**
 * Starts the game under the test harness: no window by default (it renders offscreen), a fresh flat world, and
 * commands taken from scripts and from a local socket. See {@link HarnessConfig#USAGE} and the "help" command.
 */
public class HarnessMain {
    public static void main(String[] args) {
        final HarnessConfig config;
        try {
            config = HarnessConfig.parse(args);
        } catch (IllegalArgumentException e) {
            if (!e.getMessage().isEmpty()) {
                System.err.println(e.getMessage());
                System.err.println();
            }

            System.err.println(HarnessConfig.USAGE);
            System.exit(e.getMessage().isEmpty() ? 0 : 64);
            return;
        }

        config.gameDir = config.gameDir.getAbsoluteFile();
        config.outDir = config.outDir.getAbsoluteFile();
        if (!config.gameDir.isDirectory() && !config.gameDir.mkdirs()) {
            System.err.println("Cannot create " + config.gameDir);
            System.exit(1);
        }

        // Every run starts from the game's default options, so that one run's 'option' changes cannot alter the next run's pictures.
        java.io.File options = new java.io.File(config.gameDir, "options.txt");
        if (!config.keepOptions && options.exists() && !options.delete()) {
            System.err.println("Cannot delete " + options + " to start from the default options");
            System.exit(1);
        }

        Minecraft.setWorkingDirectory(config.gameDir);
        final Frame frame = new Frame("Minecraft test harness");
        final Canvas canvas = new Canvas();
        frame.setLayout(new BorderLayout());
        frame.add(canvas, "Center");
        if (config.visible) {
            canvas.setPreferredSize(new Dimension(config.width, config.height));
        } else {
            // The window only hosts the OpenGL context; it is never shown and everything is drawn offscreen.
            canvas.setPreferredSize(new Dimension(64, 64));
            frame.setUndecorated(true);
            frame.setFocusableWindowState(false);
        }

        frame.pack();
        final Minecraft minecraft = new Minecraft(frame, canvas, null, config.width, config.height, false) {
            public void onCrash(CrashReport report) {
                System.out.println("[harness] CRASH: " + report.title);
                report.e.printStackTrace(System.out);
                if (this.harness != null) {
                    this.harness.abort("the game crashed: " + report.title + ": " + report.e);
                }

                System.out.flush();
                System.exit(2);
            }
        };
        minecraft.serverDomain = "www.minecraft.net";
        minecraft.user = new User(config.userName, "-");
        minecraft.harness = new TestHarness(minecraft, config, frame, canvas);
        final Thread thread = new Thread(minecraft, "Minecraft main thread");
        if (config.visible) {
            frame.setLocationRelativeTo(null);
            frame.addWindowListener(new WindowAdapter() {
                public void windowClosing(WindowEvent e) {
                    minecraft.stop();
                }
            });
            frame.setVisible(true);
        }

        if (config.timeoutSeconds > 0) {
            Thread watchdog = new Thread("Harness watchdog") {
                public void run() {
                    try {
                        Thread.sleep(config.timeoutSeconds * 1000L);
                    } catch (InterruptedException e) {
                        return;
                    }

                    System.out.println("[harness] TIMEOUT after " + config.timeoutSeconds + "s");
                    minecraft.harness.abort("timed out");
                    System.out.flush();
                    Runtime.getRuntime().halt(3);
                }
            };
            watchdog.setDaemon(true);
            watchdog.start();
        }

        thread.start();
    }
}
