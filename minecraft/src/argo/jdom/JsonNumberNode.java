package argo.jdom;

import java.util.List;
import java.util.Map;
import java.util.regex.Pattern;

final class JsonNumberNode extends JsonNode {
    private static final Pattern PATTERN = Pattern.compile("(-?)(0|([1-9]([0-9]*)))(\\.[0-9]+)?((e|E)(\\+|-)?[0-9]+)?");
    private final String value;

    JsonNumberNode(String value) {
        if (value == null) {
            throw new NullPointerException("Attempt to construct a JsonNumber with a null value.");
        }

        if (!PATTERN.matcher(value).matches()) {
            throw new IllegalArgumentException(
                "Attempt to construct a JsonNumber with a String [" + value + "] that does not match the JSON number specification."
            );
        }

        this.value = value;
    }

    public JsonNodeType getType() {
        return JsonNodeType.NUMBER;
    }

    public String getText() {
        return this.value;
    }

    public Map getFields() {
        throw new IllegalStateException("Attempt to get fields on a JsonNode without fields.");
    }

    public List getElements() {
        throw new IllegalStateException("Attempt to get elements on a JsonNode without elements.");
    }

    public boolean equals(Object that) {
        if (this == that) {
            return true;
        } else if (that != null && this.getClass() == that.getClass()) {
            JsonNumberNode thatJsonNumberNode = (JsonNumberNode)that;
            return this.value.equals(thatJsonNumberNode.value);
        } else {
            return false;
        }
    }

    public int hashCode() {
        return this.value.hashCode();
    }

    public String toString() {
        return "JsonNumberNode value:[" + this.value + "]";
    }
}
