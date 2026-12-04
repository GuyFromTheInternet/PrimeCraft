package net.minecraft.client.harness;

import java.io.File;
import java.io.IOException;
import java.io.PrintWriter;
import java.nio.charset.StandardCharsets;
import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.Date;
import java.util.List;

/**
 * Runs the --script files one after another through the "run" command, echoing their output to the console, then
 * writes report.txt to the output directory and (unless --keep-open) quits with exit code 0 if everything passed
 * and 1 if anything failed.
 */
final class ScriptRunner extends Thread {
    private final TestHarness harness;

    ScriptRunner(TestHarness harness) {
        super("Harness script runner");
        this.harness = harness;
        this.setDaemon(true);
    }

    public void run() {
        List<String> report = new ArrayList<>();
        report.add("Harness run " + new SimpleDateFormat("yyyy-MM-dd HH:mm:ss").format(new Date()));
        boolean allPassed = true;
        try {
            for (File script : this.harness.config.scripts) {
                String path = script.getAbsolutePath();
                System.out.println("[harness] running " + path);
                Reply reply = this.harness.submit("run \"" + path.replace("\\", "\\\\").replace("\"", "\\\"") + "\"", line -> System.out.println("  " + line));
                String result = reply.isOk() ? "PASS" : reply.getStatus() == Reply.Status.FAIL ? "FAIL" : "ERROR";
                System.out.println("[harness] " + result + " " + path + (reply.isOk() ? "" : ": " + reply.getMessage()));
                report.add(result + " " + path + (reply.isOk() ? "" : ": " + reply.getMessage()));
                for (String line : reply.getLines()) {
                    if (line.startsWith("FAILED") || line.startsWith("ERROR") || line.startsWith("  FAILED") || line.startsWith("  ERROR")) {
                        report.add("    " + line.trim());
                    }
                }

                allPassed &= reply.isOk();
                if (!reply.isOk() && this.harness.config.failFast) {
                    break;
                }
            }
        } catch (InterruptedException e) {
            return;
        }

        report.add(allPassed ? "ALL PASSED" : "SOME FAILED");
        File reportFile = new File(this.harness.config.outDir, "report.txt");
        reportFile.getParentFile().mkdirs();
        try (PrintWriter w = new PrintWriter(reportFile, StandardCharsets.UTF_8.name())) {
            for (String line : report) {
                w.println(line);
            }
        } catch (IOException e) {
            System.out.println("[harness] could not write " + reportFile + ": " + e);
        }

        System.out.println("[harness] " + (allPassed ? "ALL PASSED" : "SOME FAILED") + "; report: " + reportFile);
        if (!this.harness.config.keepOpen) {
            try {
                this.harness.submit("quit " + (allPassed ? 0 : 1), null);
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
            }
        }
    }
}
