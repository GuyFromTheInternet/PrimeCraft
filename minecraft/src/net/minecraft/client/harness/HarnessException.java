package net.minecraft.client.harness;

/** A command could not run as written: bad arguments, unknown names, nothing loaded. Reported to the caller as an error. */
public class HarnessException extends RuntimeException {
    public HarnessException(String message) {
        super(message);
    }
}
