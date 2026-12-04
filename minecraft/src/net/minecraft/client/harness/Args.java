package net.minecraft.client.harness;

import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * The arguments of one command line.
 *
 * <p>Tokens are separated by spaces. "Quoted strings" keep their spaces, and {...} or [...] (SNBT) stay one token
 * however many spaces they contain. $name is replaced by a harness variable anywhere in a token ($$ is a literal $).
 * Coordinates may be written ~ or ~n, relative to the harness origin.
 */
public final class Args {
    private static final Pattern VARIABLE = Pattern.compile("\\$(\\$|[A-Za-z_][A-Za-z0-9_]*)");
    private final TestHarness harness;
    private final List<String> tokens = new ArrayList<>();
    private final List<Boolean> literal = new ArrayList<>();
    private int pos = 0;
    private String usage = "";

    private Args(TestHarness harness) {
        this.harness = harness;
    }

    public static Args parse(String line, TestHarness harness) {
        Args args = new Args(harness);
        int i = 0;
        int n = line.length();
        while (i < n) {
            char c = line.charAt(i);
            if (Character.isWhitespace(c)) {
                i++;
                continue;
            }

            StringBuilder sb = new StringBuilder();
            if (c == '"' || c == '\'') {
                i++;
                while (i < n) {
                    char d = line.charAt(i++);
                    if (d == '\\' && i < n) {
                        sb.append(line.charAt(i++));
                    } else if (d == c) {
                        break;
                    } else {
                        sb.append(d);
                    }
                }

                args.add(sb.toString(), true);
                continue;
            }

            int depth = 0;
            char quote = 0;
            while (i < n) {
                char d = line.charAt(i);
                if (quote != 0) {
                    sb.append(d);
                    i++;
                    if (d == '\\' && i < n) {
                        sb.append(line.charAt(i++));
                    } else if (d == quote) {
                        quote = 0;
                    }

                    continue;
                }

                if (d == '"' || d == '\'') {
                    quote = d;
                } else if (d == '{' || d == '[') {
                    depth++;
                } else if (d == '}' || d == ']') {
                    depth--;
                } else if (Character.isWhitespace(d) && depth <= 0) {
                    break;
                }

                sb.append(d);
                i++;
            }

            args.add(sb.toString(), false);
        }

        return args;
    }

    private void add(String token, boolean isLiteral) {
        this.tokens.add(this.substitute(token));
        this.literal.add(isLiteral);
    }

    private String substitute(String token) {
        if (token.indexOf('$') < 0) {
            return token;
        }

        Matcher m = VARIABLE.matcher(token);
        StringBuffer sb = new StringBuffer();
        while (m.find()) {
            String name = m.group(1);
            String value = name.equals("$") ? "$" : this.harness.getVariable(name);
            if (value == null) {
                throw new HarnessException("Unknown variable $" + name);
            }

            m.appendReplacement(sb, Matcher.quoteReplacement(value));
        }

        m.appendTail(sb);
        return sb.toString();
    }

    void setUsage(String usage) {
        this.usage = usage;
    }

    public HarnessException usageError(String problem) {
        return new HarnessException(problem + (this.usage.isEmpty() ? "" : "; usage: " + this.usage));
    }

    public boolean hasNext() {
        return this.pos < this.tokens.size();
    }

    public int remaining() {
        return this.tokens.size() - this.pos;
    }

    public String peek() {
        return this.hasNext() ? this.tokens.get(this.pos) : null;
    }

    public String next(String what) {
        if (!this.hasNext()) {
            throw this.usageError("missing " + what);
        }

        return this.tokens.get(this.pos++);
    }

    public String nextOr(String fallback) {
        return this.hasNext() ? this.tokens.get(this.pos++) : fallback;
    }

    /** Consumes the next token if it equals word (any case). */
    public boolean accept(String word) {
        if (this.hasNext() && this.tokens.get(this.pos).equalsIgnoreCase(word)) {
            this.pos++;
            return true;
        }

        return false;
    }

    public int nextInt(String what) {
        String s = this.next(what);
        try {
            return Integer.parseInt(s);
        } catch (NumberFormatException e) {
            throw this.usageError(what + " must be a whole number, not '" + s + "'");
        }
    }

    public double nextDouble(String what) {
        String s = this.next(what);
        try {
            return Double.parseDouble(s);
        } catch (NumberFormatException e) {
            throw this.usageError(what + " must be a number, not '" + s + "'");
        }
    }

    public float nextFloat(String what) {
        return (float)this.nextDouble(what);
    }

    public boolean nextBool(String what) {
        return parseBool(this.next(what), what);
    }

    public HarnessException bad(String what, String value) {
        return this.usageError("bad " + what + " '" + value + "'");
    }

    public boolean parseBool(String s, String what) {
        switch (s.toLowerCase(Locale.ROOT)) {
            case "on":
            case "true":
            case "yes":
            case "1":
                return true;
            case "off":
            case "false":
            case "no":
            case "0":
                return false;
            default:
                throw this.usageError(what + " must be on or off, not '" + s + "'");
        }
    }

    /** A coordinate along axis 0 (x), 1 (y) or 2 (z); ~ and ~n are relative to the harness origin. */
    public double nextCoord(int axis) {
        String name = "xyz".charAt(axis) + "";
        String s = this.next(name);
        double base = 0.0;
        if (s.startsWith("~")) {
            base = this.harness.getOrigin()[axis];
            s = s.substring(1);
            if (s.isEmpty()) {
                return base;
            }
        }

        try {
            return base + Double.parseDouble(s);
        } catch (NumberFormatException e) {
            throw this.usageError(name + " must be a number or ~offset, not '" + s + "'");
        }
    }

    public int nextBlockCoord(int axis) {
        return (int)Math.floor(this.nextCoord(axis));
    }

    public int[] nextBlockPos() {
        return new int[]{this.nextBlockCoord(0), this.nextBlockCoord(1), this.nextBlockCoord(2)};
    }

    public double[] nextPos() {
        return new double[]{this.nextCoord(0), this.nextCoord(1), this.nextCoord(2)};
    }

    /** Removes a bare word anywhere among the remaining arguments; true if it was there. */
    public boolean flag(String name) {
        for (int i = this.pos; i < this.tokens.size(); i++) {
            if (!this.literal.get(i) && this.tokens.get(i).equalsIgnoreCase(name)) {
                this.tokens.remove(i);
                this.literal.remove(i);
                return true;
            }
        }

        return false;
    }

    /** Removes a key=value argument anywhere among the remaining arguments and returns the value, or null. */
    public String option(String key) {
        String prefix = key.toLowerCase(Locale.ROOT) + "=";
        for (int i = this.pos; i < this.tokens.size(); i++) {
            String token = this.tokens.get(i);
            if (!this.literal.get(i) && token.toLowerCase(Locale.ROOT).startsWith(prefix)) {
                this.tokens.remove(i);
                this.literal.remove(i);
                String value = token.substring(prefix.length());
                if (value.length() >= 2 && (value.startsWith("\"") && value.endsWith("\"") || value.startsWith("'") && value.endsWith("'"))) {
                    value = value.substring(1, value.length() - 1);
                }

                return value;
            }
        }

        return null;
    }

    public int optionInt(String key, int fallback) {
        String value = this.option(key);
        if (value == null) {
            return fallback;
        }

        try {
            return Integer.parseInt(value);
        } catch (NumberFormatException e) {
            throw this.usageError(key + " must be a whole number, not '" + value + "'");
        }
    }

    public double optionDouble(String key, double fallback) {
        String value = this.option(key);
        if (value == null) {
            return fallback;
        }

        try {
            return Double.parseDouble(value);
        } catch (NumberFormatException e) {
            throw this.usageError(key + " must be a number, not '" + value + "'");
        }
    }

    /** All remaining arguments joined by single spaces. */
    public String rest() {
        StringBuilder sb = new StringBuilder();
        while (this.hasNext()) {
            if (sb.length() > 0) {
                sb.append(' ');
            }

            sb.append(this.tokens.get(this.pos++));
        }

        return sb.toString();
    }

    /** Fails if arguments are left over, so typos do not pass silently. */
    public void end() {
        if (this.hasNext()) {
            throw this.usageError("unexpected argument '" + this.peek() + "'");
        }
    }
}
