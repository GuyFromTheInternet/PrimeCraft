package argo.jdom;

final class JsonNullNodeBuilder implements JsonNodeBuilder {
    public JsonNode build() {
        return JsonNodeFactories.aJsonNull();
    }
}
