package argo.jdom;

import java.util.List;
import java.util.Map;

public final class JsonStringNode extends JsonNode implements Comparable<JsonStringNode> {
    private final String value;

    JsonStringNode(String value) {
        if (value == null) {
            throw new NullPointerException("Attempt to construct a JsonString with a null value.");
        }

        this.value = value;
    }

    public JsonNodeType getType() {
        return JsonNodeType.STRING;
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
            JsonStringNode thatJsonTextNode = (JsonStringNode)that;
            return this.value.equals(thatJsonTextNode.value);
        } else {
            return false;
        }
    }

    public int hashCode() {
        return this.value.hashCode();
    }

    public String toString() {
        return "JsonStringNode value:[" + this.value + "]";
    }

    public int compareTo(JsonStringNode that) {
        return this.value.compareTo(that.value);
    }
}
