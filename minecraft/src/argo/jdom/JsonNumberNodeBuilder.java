package argo.jdom;

final class JsonNumberNodeBuilder implements JsonNodeBuilder {
    private final JsonNode node;

    JsonNumberNodeBuilder(String value) {
        this.node = JsonNodeFactories.aJsonNumber(value);
    }

    public JsonNode build() {
        return this.node;
    }
}
