package net.minecraft.client.harness;

/** One harness command. Runs on the game thread between frames. */
public interface HarnessCommand {
    /**
     * Runs the command. Returns null when it is complete, or a Pending that the harness polls after each later frame
     * until it reports completion; no other command runs in between.
     */
    Pending run(TestHarness harness, Args args, Reply out) throws Exception;

    /** The unfinished part of a command that has to wait for ticks, frames or the renderer. */
    interface Pending {
        /** Called on the game thread after each rendered frame. Returns true when the command is complete. */
        boolean poll(TestHarness harness, Reply out) throws Exception;

        /** Whether the game should render as fast as it can while this waits, rather than at the idle frame rate. */
        default boolean busy() {
            return false;
        }
    }
}
