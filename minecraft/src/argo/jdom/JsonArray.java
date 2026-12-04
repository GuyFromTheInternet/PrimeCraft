package argo.jdom;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;

final class JsonArray extends JsonRootNode {
    private final List<JsonNode> elements;

    JsonArray(Iterable<JsonNode> elements) {
        this.elements = asList(elements);
    }

    public JsonNodeType getType() {
        return JsonNodeType.ARRAY;
    }

    public List<JsonNode> getElements() {
        return new ArrayList<>(this.elements);
    }

    public String getText() {
        throw new IllegalStateException("Attempt to get text on a JsonNode without text.");
    }

    public Map<JsonStringNode, JsonNode> getFields() {
        throw new IllegalStateException("Attempt to get fields on a JsonNode without fields.");
    }

    public boolean equals(Object that) {
        if (this == that) {
            return true;
        } else if (that != null && this.getClass() == that.getClass()) {
            JsonArray thatJsonArray = (JsonArray)that;
            return this.elements.equals(thatJsonArray.elements);
        } else {
            return false;
        }
    }

    public int hashCode() {
        return this.elements.hashCode();
    }

    public String toString() {
        return "JsonArray elements:[" + this.elements + "]";
    }

    private static List<JsonNode> asList(final Iterable<JsonNode> elements) {
        return new ArrayList<JsonNode>() {
            {
                for (JsonNode element : elements) {
                    this.add(element);
                }
            }
        };
    }
}
