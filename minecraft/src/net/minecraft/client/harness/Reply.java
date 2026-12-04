package net.minecraft.client.harness;

import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

/** The output of one command: text lines and a final status. Written on the game thread only. */
public final class Reply {
    public enum Status {
        OK,
        FAIL,
        ERROR
    }

    /** Receives each line as it is written, for streaming to a socket or the console. */
    public interface Sink {
        void line(String line);
    }

    private final List<String> lines = new ArrayList<>();
    private final Sink sink;
    private Status status = Status.OK;
    private String message;

    public Reply(Sink sink) {
        this.sink = sink;
    }

    public void line(String line) {
        for (String part : line.split("\n", -1)) {
            this.lines.add(part);
            if (this.sink != null) {
                this.sink.line(part);
            }
        }
    }

    public void printf(String format, Object... args) {
        this.line(String.format(Locale.ROOT, format, args));
    }

    /** Marks the command as a failed check. An error already recorded wins. */
    public void fail(String message) {
        if (this.status != Status.ERROR) {
            this.status = Status.FAIL;
            this.message = message;
        }
    }

    /** Marks the command as unable to run. */
    public void error(String message) {
        this.status = Status.ERROR;
        this.message = message;
    }

    public Status getStatus() {
        return this.status;
    }

    public boolean isOk() {
        return this.status == Status.OK;
    }

    public String getMessage() {
        return this.message;
    }

    public List<String> getLines() {
        return this.lines;
    }

    /** The terminator line of the socket protocol: "<<< ok", "<<< fail: ..." or "<<< error: ...". */
    public String terminator() {
        switch (this.status) {
            case FAIL:
                return "<<< fail: " + this.message;
            case ERROR:
                return "<<< error: " + this.message;
            default:
                return "<<< ok";
        }
    }
}
