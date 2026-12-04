package net.minecraft.client.harness;

import java.io.File;
import java.util.List;

/** Runs the lines of a script one by one on the game thread, each waiting for the previous to finish. */
final class ScriptPending implements HarnessCommand.Pending {
    static final class Line {
        final File file;
        final int number;
        final String text;

        Line(File file, int number, String text) {
            this.file = file;
            this.number = number;
            this.text = text;
        }

        String where() {
            return this.file.getName() + ":" + this.number;
        }
    }

    private final File script;
    private final List<Line> lines;
    private final boolean failFast;
    private int index;
    private Line line;
    private Reply lineReply;
    private HarnessCommand.Pending sub;
    private int passed;
    private int failed;
    private final long startedAt = System.currentTimeMillis();

    ScriptPending(File script, List<Line> lines, boolean failFast) {
        this.script = script;
        this.lines = lines;
        this.failFast = failFast;
    }

    public boolean poll(TestHarness h, final Reply out) {
        long deadline = System.nanoTime() + 20000000L;
        boolean polled = false;
        while (true) {
            if (this.sub != null) {
                if (polled) {
                    return false;
                }

                polled = true;
                boolean done;
                try {
                    done = this.withScriptDir(() -> this.sub.poll(h, this.lineReply));
                } catch (Throwable t) {
                    TestHarness.reportThrowable(this.lineReply, t);
                    done = true;
                }

                if (!done) {
                    return false;
                }

                this.sub = null;
                this.finishLine(out);
            }

            if (this.index >= this.lines.size()) {
                long seconds = (System.currentTimeMillis() - this.startedAt) / 1000L;
                out.printf("%s: %d passed, %d failed (%ds)", this.script.getName(), this.passed, this.failed, seconds);
                if (this.failed > 0) {
                    out.fail(this.failed + " of " + (this.passed + this.failed) + " commands failed in " + this.script.getName());
                }

                return true;
            }

            if (System.nanoTime() > deadline) {
                return false;
            }

            this.line = this.lines.get(this.index++);
            out.line("> " + this.line.text);
            this.lineReply = new Reply(text -> out.line("  " + text));
            try {
                this.sub = this.withScriptDir(() -> h.commands.execute(h, this.line.text, this.lineReply));
            } catch (Throwable t) {
                TestHarness.reportThrowable(this.lineReply, t);
                this.sub = null;
            }

            if (this.sub == null) {
                this.finishLine(out);
            } else {
                // Like top-level commands, a waiting line is first polled after the next frame.
                return false;
            }
        }
    }

    private interface Body<T> {
        T run() throws Exception;
    }

    private <T> T withScriptDir(Body<T> body) throws Exception {
        File previous = MetaCommands.currentScriptDir;
        MetaCommands.currentScriptDir = this.line.file.getParentFile();
        try {
            return body.run();
        } finally {
            MetaCommands.currentScriptDir = previous;
        }
    }

    private void finishLine(Reply out) {
        if (this.lineReply.isOk()) {
            this.passed++;
            return;
        }

        this.failed++;
        String kind = this.lineReply.getStatus() == Reply.Status.FAIL ? "FAILED" : "ERROR";
        out.line("  " + kind + " (" + this.line.where() + "): " + this.lineReply.getMessage());
        if (this.failFast) {
            this.index = this.lines.size();
        }
    }

    public boolean busy() {
        return this.sub == null || this.sub.busy();
    }
}
