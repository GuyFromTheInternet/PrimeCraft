package net.minecraft.client.harness;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.TreeMap;

/** Every harness command by name, with usage and help text. */
public final class CommandRegistry {
    public static final class Entry {
        public final String name;
        public final String group;
        public final String usage;
        public final String help;
        final HarnessCommand command;

        Entry(String name, String group, String usage, String help, HarnessCommand command) {
            this.name = name;
            this.group = group;
            this.usage = usage;
            this.help = help;
            this.command = command;
        }
    }

    private final Map<String, Entry> byName = new TreeMap<>();
    private final Map<String, List<Entry>> byGroup = new LinkedHashMap<>();
    private String group = "general";

    /** Commands registered after this call are listed under the given heading by "help". */
    public void group(String group) {
        this.group = group;
    }

    /** Registers a command; names may list aliases separated by '|', the first being the main name. */
    public void add(String names, String usage, String help, HarnessCommand command) {
        String[] parts = names.split("\\|");
        Entry entry = new Entry(parts[0], this.group, parts[0] + (usage.isEmpty() ? "" : " " + usage), help, command);
        for (String name : parts) {
            if (this.byName.put(name.toLowerCase(Locale.ROOT), entry) != null) {
                throw new IllegalStateException("Duplicate harness command " + name);
            }
        }

        this.byGroup.computeIfAbsent(this.group, g -> new ArrayList<>()).add(entry);
    }

    public Entry get(String name) {
        return this.byName.get(name.toLowerCase(Locale.ROOT));
    }

    public Map<String, List<Entry>> groups() {
        return this.byGroup;
    }

    /** Parses and runs one command line on the game thread. */
    public HarnessCommand.Pending execute(TestHarness harness, String line, Reply out) throws Exception {
        Args args = Args.parse(line, harness);
        if (!args.hasNext()) {
            return null;
        }

        String name = args.next("command");
        Entry entry = this.get(name);
        if (entry == null) {
            throw new HarnessException("Unknown command '" + name + "'; 'help' lists them");
        }

        args.setUsage(entry.usage);
        return entry.command.run(harness, args, out);
    }
}
