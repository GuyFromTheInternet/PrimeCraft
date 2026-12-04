package argo.jdom;

public final class JsonStringNodeBuilder implements JsonNodeBuilder {
    private final String value;

    JsonStringNodeBuilder(String value) {
        this.value = value;
    }

    public JsonStringNode build() {
        return JsonNodeFactories.aJsonString(this.value);
    }
}
