package argo.jdom;

public final class JsonNodeBuilders {
    private JsonNodeBuilders() {
    }

    public static JsonNodeBuilder<JsonNode> aNullBuilder() {
        return new JsonNullNodeBuilder();
    }

    public static JsonNodeBuilder<JsonNode> aTrueBuilder() {
        return new JsonTrueNodeBuilder();
    }

    public static JsonNodeBuilder<JsonNode> aFalseBuilder() {
        return new JsonFalseNodeBuilder();
    }

    public static JsonNodeBuilder<JsonNode> aNumberBuilder(String value) {
        return new JsonNumberNodeBuilder(value);
    }

    public static JsonStringNodeBuilder aStringBuilder(String value) {
        return new JsonStringNodeBuilder(value);
    }

    public static JsonObjectNodeBuilder anObjectBuilder() {
        return new JsonObjectNodeBuilder();
    }

    public static JsonArrayNodeBuilder anArrayBuilder() {
        return new JsonArrayNodeBuilder();
    }
}
