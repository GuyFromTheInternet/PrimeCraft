package argo.jdom;

import java.util.HashMap;
import java.util.List;
import java.util.Map;

final class JsonObject extends JsonRootNode {
    private final Map<JsonStringNode, JsonNode> fields;

    JsonObject(Map<JsonStringNode, JsonNode> fields) {
        this.fields = new HashMap<>(fields);
    }

    public Map<JsonStringNode, JsonNode> getFields() {
        return new HashMap<>(this.fields);
    }

    public JsonNodeType getType() {
        return JsonNodeType.OBJECT;
    }

    public String getText() {
        throw new IllegalStateException("Attempt to get text on a JsonNode without text.");
    }

    public List<JsonNode> getElements() {
        throw new IllegalStateException("Attempt to get elements on a JsonNode without elements.");
    }

    public boolean equals(Object that) {
        if (this == that) {
            return true;
        } else if (that != null && this.getClass() == that.getClass()) {
            JsonObject thatJsonObject = (JsonObject)that;
            return this.fields.equals(thatJsonObject.fields);
        } else {
            return false;
        }
    }

    public int hashCode() {
        return this.fields.hashCode();
    }

    public String toString() {
        return "JsonObject fields:[" + this.fields + "]";
    }
}
