package argo.jdom;

import java.util.HashMap;
import java.util.LinkedList;
import java.util.List;

public final class JsonObjectNodeBuilder implements JsonNodeBuilder<JsonRootNode> {
    private final List<JsonFieldBuilder> fieldBuilders = new LinkedList<>();

    JsonObjectNodeBuilder() {
    }

    public JsonObjectNodeBuilder withFieldBuilder(JsonFieldBuilder jsonFieldBuilder) {
        this.fieldBuilders.add(jsonFieldBuilder);
        return this;
    }

    public JsonRootNode build() {
        return JsonNodeFactories.aJsonObject(new HashMap<JsonStringNode, JsonNode>() {
            {
                for (JsonFieldBuilder fieldBuilder : JsonObjectNodeBuilder.this.fieldBuilders) {
                    this.put(fieldBuilder.buildKey(), fieldBuilder.buildValue());
                }
            }
        });
    }
}
