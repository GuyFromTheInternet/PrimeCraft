package argo.jdom;

import java.util.List;
import java.util.Map;

public abstract class JsonNode {
    JsonNode() {
    }

    public abstract JsonNodeType getType();

    public abstract String getText();

    public abstract Map<JsonStringNode, JsonNode> getFields();

    public abstract List<JsonNode> getElements();

    public final String getStringValue(Object... pathElements) {
        return this.wrapExceptionsFor(JsonNodeSelectors.aStringNode(pathElements), this, pathElements);
    }

    public final List<JsonNode> getArrayNode(Object... pathElements) {
        return this.wrapExceptionsFor(JsonNodeSelectors.anArrayNode(pathElements), this, pathElements);
    }

    private <T, V extends JsonNode> T wrapExceptionsFor(JsonNodeSelector<V, T> value, V node, Object[] pathElements) {
        try {
            return value.getValue(node);
        } catch (JsonNodeDoesNotMatchChainedJsonNodeSelectorException e) {
            throw JsonNodeDoesNotMatchPathElementsException.jsonNodeDoesNotMatchPathElementsException(e, pathElements, JsonNodeFactories.aJsonArray(node));
        }
    }
}
