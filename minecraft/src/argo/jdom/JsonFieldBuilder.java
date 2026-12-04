package argo.jdom;

final class JsonFieldBuilder {
    private JsonNodeBuilder nameBuilder;
    private JsonNodeBuilder valueBuilder;

    private JsonFieldBuilder() {
    }

    static JsonFieldBuilder aJsonFieldBuilder() {
        return new JsonFieldBuilder();
    }

    JsonFieldBuilder withKey(JsonNodeBuilder jsonStringNode) {
        this.nameBuilder = jsonStringNode;
        return this;
    }

    JsonFieldBuilder withValue(JsonNodeBuilder jsonNodeBuilder) {
        this.valueBuilder = jsonNodeBuilder;
        return this;
    }

    JsonStringNode buildKey() {
        return (JsonStringNode)this.nameBuilder.build();
    }

    JsonNode buildValue() {
        return this.valueBuilder.build();
    }
}
