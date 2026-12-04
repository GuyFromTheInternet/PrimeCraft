package net.minecraft.client.harness;

import com.mojang.nbt.ByteArrayTag;
import com.mojang.nbt.ByteTag;
import com.mojang.nbt.CompoundTag;
import com.mojang.nbt.DoubleTag;
import com.mojang.nbt.FloatTag;
import com.mojang.nbt.IntTag;
import com.mojang.nbt.ListTag;
import com.mojang.nbt.LongTag;
import com.mojang.nbt.ShortTag;
import com.mojang.nbt.StringTag;
import com.mojang.nbt.Tag;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.Locale;
import java.util.regex.Pattern;

/**
 * NBT as text, in the familiar {Key:value,...} form: 1b 2s 3 4L 5.0f 6.0d, "strings", [lists] and [B;1b,2b] byte arrays.
 * Numbers without a suffix are ints, or doubles when they have a decimal point.
 */
public final class Snbt {
    private static final Pattern NUMBER = Pattern.compile("[-+]?(?:\\d+\\.?\\d*|\\.\\d+)(?:[eE][-+]?\\d+)?[bBsSlLfFdD]?");
    private static final Pattern BARE_KEY = Pattern.compile("[A-Za-z0-9_.+\\-]+");

    private Snbt() {
    }

    public static CompoundTag parseCompound(String text) {
        Parser p = new Parser(text);
        Tag tag = p.value();
        p.skipSpace();
        if (p.pos != text.length()) {
            throw p.error("unexpected text after the end");
        }

        if (!(tag instanceof CompoundTag)) {
            throw new HarnessException("Expected {...} NBT, got " + text);
        }

        return (CompoundTag)tag;
    }

    public static Tag parse(String text) {
        Parser p = new Parser(text);
        Tag tag = p.value();
        p.skipSpace();
        if (p.pos != text.length()) {
            throw p.error("unexpected text after the end");
        }

        return tag;
    }

    public static String write(Tag tag) {
        StringBuilder sb = new StringBuilder();
        write(tag, sb);
        return sb.toString();
    }

    private static void write(Tag tag, StringBuilder sb) {
        if (tag instanceof CompoundTag) {
            List<Tag> children = new ArrayList<>(((CompoundTag)tag).getAllTags());
            Collections.sort(children, (a, b) -> a.getName().compareTo(b.getName()));
            sb.append('{');
            for (int i = 0; i < children.size(); i++) {
                if (i > 0) {
                    sb.append(',');
                }

                Tag child = children.get(i);
                String key = child.getName();
                if (BARE_KEY.matcher(key).matches()) {
                    sb.append(key);
                } else {
                    quote(key, sb);
                }

                sb.append(':');
                write(child, sb);
            }

            sb.append('}');
        } else if (tag instanceof ListTag) {
            ListTag<?> list = (ListTag<?>)tag;
            sb.append('[');
            for (int i = 0; i < list.size(); i++) {
                if (i > 0) {
                    sb.append(',');
                }

                write(list.get(i), sb);
            }

            sb.append(']');
        } else if (tag instanceof ByteArrayTag) {
            byte[] data = ((ByteArrayTag)tag).data;
            sb.append("[B;");
            for (int i = 0; i < data.length; i++) {
                if (i > 0) {
                    sb.append(',');
                }

                sb.append(data[i]).append('b');
            }

            sb.append(']');
        } else if (tag instanceof ByteTag) {
            sb.append(((ByteTag)tag).data).append('b');
        } else if (tag instanceof ShortTag) {
            sb.append(((ShortTag)tag).data).append('s');
        } else if (tag instanceof IntTag) {
            sb.append(((IntTag)tag).data);
        } else if (tag instanceof LongTag) {
            sb.append(((LongTag)tag).data).append('L');
        } else if (tag instanceof FloatTag) {
            sb.append(((FloatTag)tag).data).append('f');
        } else if (tag instanceof DoubleTag) {
            sb.append(((DoubleTag)tag).data).append('d');
        } else if (tag instanceof StringTag) {
            quote(((StringTag)tag).data, sb);
        } else {
            sb.append("<?").append(tag.getClass().getSimpleName()).append('>');
        }
    }

    private static void quote(String s, StringBuilder sb) {
        sb.append('"');
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            if (c == '"' || c == '\\') {
                sb.append('\\');
            }

            sb.append(c);
        }

        sb.append('"');
    }

    /**
     * Copies every tag of patch into target. Compounds merge recursively; anything else replaces what was there.
     * A number given where the target holds a different number type (5 where Health is a short) takes the target's
     * type, and so do the elements of a list replacing a list, so the game reads them back as it expects.
     */
    public static void merge(CompoundTag target, CompoundTag patch) {
        for (Tag tag : new ArrayList<>(patch.getAllTags())) {
            String name = tag.getName();
            Tag existing = target.get(name);
            if (existing instanceof CompoundTag && tag instanceof CompoundTag) {
                merge((CompoundTag)existing, (CompoundTag)tag);
            } else if (existing != null) {
                target.put(name, coerce(tag, existing));
            } else {
                target.put(name, tag);
            }
        }
    }

    private static Tag coerce(Tag value, Tag like) {
        if (isNumber(value) && isNumber(like) && value.getId() != like.getId()) {
            return number(like.getId(), toDouble(value), toLong(value));
        }

        if (value instanceof ListTag && like instanceof ListTag) {
            ListTag<?> list = (ListTag<?>)value;
            byte type = ((ListTag<?>)like).getElementType();
            if (list.size() > 0 && type >= 1 && type <= 6) {
                ListTag<Tag> out = new ListTag<>();
                for (int i = 0; i < list.size(); i++) {
                    Tag element = list.get(i);
                    out.add(isNumber(element) ? number(type, toDouble(element), toLong(element)) : element);
                }

                return out;
            }
        }

        return value;
    }

    private static boolean isNumber(Tag t) {
        return t instanceof ByteTag || t instanceof ShortTag || t instanceof IntTag || t instanceof LongTag || t instanceof FloatTag || t instanceof DoubleTag;
    }

    static double toDouble(Tag t) {
        if (t instanceof ByteTag) {
            return ((ByteTag)t).data;
        } else if (t instanceof ShortTag) {
            return ((ShortTag)t).data;
        } else if (t instanceof IntTag) {
            return ((IntTag)t).data;
        } else if (t instanceof LongTag) {
            return ((LongTag)t).data;
        } else if (t instanceof FloatTag) {
            return ((FloatTag)t).data;
        } else if (t instanceof DoubleTag) {
            return ((DoubleTag)t).data;
        }

        throw new HarnessException("Not a number: " + write(t));
    }

    private static long toLong(Tag t) {
        return t instanceof LongTag ? ((LongTag)t).data : (long)toDouble(t);
    }

    private static Tag number(byte type, double d, long l) {
        switch (type) {
            case 1:
                return new ByteTag((byte)l);
            case 2:
                return new ShortTag((short)l);
            case 3:
                return new IntTag((int)l);
            case 4:
                return new LongTag(l);
            case 5:
                return new FloatTag((float)d);
            default:
                return new DoubleTag(d);
        }
    }

    /** Follows a path such as Items[0].id or Pos[1] from a compound; null if any step is missing. */
    public static Tag path(CompoundTag root, String path) {
        Tag current = root;
        int i = 0;
        while (i < path.length() && current != null) {
            char c = path.charAt(i);
            if (c == '.') {
                i++;
            } else if (c == '[') {
                int end = path.indexOf(']', i);
                if (end < 0 || !(current instanceof ListTag)) {
                    return null;
                }

                int index = Integer.parseInt(path.substring(i + 1, end).trim());
                ListTag<?> list = (ListTag<?>)current;
                current = index >= 0 && index < list.size() ? list.get(index) : null;
                i = end + 1;
            } else {
                int end = i;
                while (end < path.length() && path.charAt(end) != '.' && path.charAt(end) != '[') {
                    end++;
                }

                if (!(current instanceof CompoundTag)) {
                    return null;
                }

                current = ((CompoundTag)current).get(path.substring(i, end));
                i = end;
            }
        }

        return current;
    }

    /** Whether a tag matches a value written as SNBT; numbers compare by value whatever their types. */
    public static boolean matches(Tag actual, String expected) {
        if (actual == null) {
            return false;
        }

        if (isNumber(actual)) {
            try {
                Tag want = parse(expected);
                if (isNumber(want)) {
                    return Math.abs(toDouble(want) - toDouble(actual)) < 1.0E-6 * Math.max(1.0, Math.abs(toDouble(want)));
                }
            } catch (HarnessException e) {
                return false;
            }
        }

        if (actual instanceof StringTag) {
            String s = expected;
            if (s.length() >= 2 && (s.startsWith("\"") && s.endsWith("\"") || s.startsWith("'") && s.endsWith("'"))) {
                s = s.substring(1, s.length() - 1);
            }

            return ((StringTag)actual).data.equals(s);
        }

        return write(actual).equals(write(parse(expected)));
    }

    private static final class Parser {
        final String s;
        int pos;

        Parser(String s) {
            this.s = s;
        }

        HarnessException error(String problem) {
            return new HarnessException("Bad NBT at character " + (this.pos + 1) + " (" + problem + "): " + this.s);
        }

        void skipSpace() {
            while (this.pos < this.s.length() && Character.isWhitespace(this.s.charAt(this.pos))) {
                this.pos++;
            }
        }

        char peek() {
            this.skipSpace();
            if (this.pos >= this.s.length()) {
                throw this.error("unexpected end");
            }

            return this.s.charAt(this.pos);
        }

        void expect(char c) {
            if (this.peek() != c) {
                throw this.error("expected '" + c + "'");
            }

            this.pos++;
        }

        Tag value() {
            char c = this.peek();
            if (c == '{') {
                return this.compound();
            } else if (c == '[') {
                return this.list();
            } else if (c == '"' || c == '\'') {
                return new StringTag(this.quoted());
            } else {
                return this.scalar(this.bare());
            }
        }

        CompoundTag compound() {
            this.expect('{');
            CompoundTag tag = new CompoundTag();
            if (this.peek() == '}') {
                this.pos++;
                return tag;
            }

            while (true) {
                char c = this.peek();
                String key = c == '"' || c == '\'' ? this.quoted() : this.bare();
                if (key.isEmpty()) {
                    throw this.error("expected a key");
                }

                this.expect(':');
                tag.put(key, this.value());
                char next = this.peek();
                this.pos++;
                if (next == '}') {
                    return tag;
                }

                if (next != ',') {
                    this.pos--;
                    throw this.error("expected ',' or '}'");
                }
            }
        }

        Tag list() {
            this.expect('[');
            if (this.s.startsWith("B;", this.pos)) {
                this.pos += 2;
                List<Byte> bytes = new ArrayList<>();
                if (this.peek() != ']') {
                    while (true) {
                        String b = this.bare();
                        if (b.endsWith("b") || b.endsWith("B")) {
                            b = b.substring(0, b.length() - 1);
                        }

                        try {
                            bytes.add((byte)Integer.parseInt(b));
                        } catch (NumberFormatException e) {
                            throw this.error("bad byte " + b);
                        }

                        if (this.peek() == ',') {
                            this.pos++;
                        } else {
                            break;
                        }
                    }
                }

                this.expect(']');
                byte[] data = new byte[bytes.size()];
                for (int i = 0; i < data.length; i++) {
                    data[i] = bytes.get(i);
                }

                return new ByteArrayTag(data);
            }

            ListTag<Tag> list = new ListTag<>();
            if (this.peek() == ']') {
                this.pos++;
                return list;
            }

            while (true) {
                Tag element = this.value();
                if (list.size() > 0 && list.get(0).getId() != element.getId()) {
                    throw this.error("list elements must all be the same type");
                }

                list.add(element);
                char next = this.peek();
                this.pos++;
                if (next == ']') {
                    return list;
                }

                if (next != ',') {
                    this.pos--;
                    throw this.error("expected ',' or ']'");
                }
            }
        }

        String quoted() {
            char q = this.s.charAt(this.pos++);
            StringBuilder sb = new StringBuilder();
            while (this.pos < this.s.length()) {
                char c = this.s.charAt(this.pos++);
                if (c == '\\' && this.pos < this.s.length()) {
                    sb.append(this.s.charAt(this.pos++));
                } else if (c == q) {
                    return sb.toString();
                } else {
                    sb.append(c);
                }
            }

            throw this.error("unterminated string");
        }

        String bare() {
            this.skipSpace();
            int start = this.pos;
            while (this.pos < this.s.length()) {
                char c = this.s.charAt(this.pos);
                if (Character.isLetterOrDigit(c) || c == '_' || c == '-' || c == '.' || c == '+') {
                    this.pos++;
                } else {
                    break;
                }
            }

            return this.s.substring(start, this.pos);
        }

        Tag scalar(String text) {
            if (text.isEmpty()) {
                throw this.error("expected a value");
            }

            if (text.equalsIgnoreCase("true")) {
                return new ByteTag((byte)1);
            }

            if (text.equalsIgnoreCase("false")) {
                return new ByteTag((byte)0);
            }

            if (NUMBER.matcher(text).matches()) {
                char suffix = Character.toLowerCase(text.charAt(text.length() - 1));
                String digits = Character.isLetter(suffix) ? text.substring(0, text.length() - 1) : text;
                try {
                    switch (suffix) {
                        case 'b':
                            return new ByteTag((byte)Long.parseLong(digits));
                        case 's':
                            return new ShortTag((short)Long.parseLong(digits));
                        case 'l':
                            return new LongTag(Long.parseLong(digits));
                        case 'f':
                            return new FloatTag(Float.parseFloat(digits));
                        case 'd':
                            return new DoubleTag(Double.parseDouble(digits));
                        default:
                            if (digits.contains(".") || digits.toLowerCase(Locale.ROOT).contains("e")) {
                                return new DoubleTag(Double.parseDouble(digits));
                            }

                            long l = Long.parseLong(digits);
                            return l == (int)l ? new IntTag((int)l) : new LongTag(l);
                    }
                } catch (NumberFormatException e) {
                    throw this.error("bad number " + text);
                }
            }

            return new StringTag(text);
        }
    }
}
