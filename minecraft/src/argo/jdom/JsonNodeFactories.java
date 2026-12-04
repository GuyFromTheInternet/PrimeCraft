package argo.jdom;

import java.util.Arrays;
import java.util.Map;

public final class JsonNodeFactories {
    private JsonNodeFactories() {
    }

    public static JsonNode aJsonNull() {
        return JsonConstants.NULL;
    }

    public static JsonNode aJsonTrue() {
        return JsonConstants.TRUE;
    }

    public static JsonNode aJsonFalse() {
        return JsonConstants.FALSE;
    }

    public static JsonStringNode aJsonString(String value) {
        return new JsonStringNode(value);
    }

    public static JsonNode aJsonNumber(String value) {
        return new JsonNumberNode(value);
    }

    public static JsonRootNode aJsonArray(Iterable<JsonNode> elements) {
        return new JsonArray(elements);
    }

    public static JsonRootNode aJsonArray(JsonNode... nodes) {
        return aJsonArray(Arrays.asList(nodes));
    }

    public static JsonRootNode aJsonObject(Map<JsonStringNode, JsonNode> fields) {
        return new JsonObject(fields);
    }
}
