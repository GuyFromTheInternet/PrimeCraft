package argo.jdom;

final class JsonFalseNodeBuilder implements JsonNodeBuilder {
    public JsonNode build() {
        return JsonNodeFactories.aJsonFalse();
    }
}
