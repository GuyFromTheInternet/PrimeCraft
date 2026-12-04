package argo.jdom;

final class JsonTrueNodeBuilder implements JsonNodeBuilder {
    public JsonNode build() {
        return JsonNodeFactories.aJsonTrue();
    }
}
