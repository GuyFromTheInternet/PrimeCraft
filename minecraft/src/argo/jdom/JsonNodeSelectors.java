package argo.jdom;

import java.util.Arrays;
import java.util.List;
import java.util.Map;

public final class JsonNodeSelectors {
    private JsonNodeSelectors() {
    }

    public static JsonNodeSelector<JsonNode, String> aStringNode(Object... pathElements) {
        return chainOn(pathElements, new JsonNodeSelector<>(new LeafFunctor<JsonNode, String>() {
            public boolean matchesNode(JsonNode jsonNode) {
                return JsonNodeType.STRING == jsonNode.getType();
            }

            public String shortForm() {
                return "A short form string";
            }

            public String typeSafeApplyTo(JsonNode jsonNode) {
                return jsonNode.getText();
            }

            public String toString() {
                return "a value that is a string";
            }
        }));
    }

    public static JsonNodeSelector<JsonNode, List<JsonNode>> anArrayNode(Object... pathElements) {
        return chainOn(pathElements, new JsonNodeSelector<>(new LeafFunctor<JsonNode, List<JsonNode>>() {
            public boolean matchesNode(JsonNode jsonNode) {
                return JsonNodeType.ARRAY == jsonNode.getType();
            }

            public String shortForm() {
                return "A short form array";
            }

            public List<JsonNode> typeSafeApplyTo(JsonNode jsonNode) {
                return jsonNode.getElements();
            }

            public String toString() {
                return "an array";
            }
        }));
    }

    public static JsonNodeSelector<JsonNode, Map<JsonStringNode, JsonNode>> anObjectNode(Object... pathElements) {
        return chainOn(pathElements, new JsonNodeSelector<>(new LeafFunctor<JsonNode, Map<JsonStringNode, JsonNode>>() {
            public boolean matchesNode(JsonNode jsonNode) {
                return JsonNodeType.OBJECT == jsonNode.getType();
            }

            public String shortForm() {
                return "A short form object";
            }

            public Map<JsonStringNode, JsonNode> typeSafeApplyTo(JsonNode jsonNode) {
                return jsonNode.getFields();
            }

            public String toString() {
                return "an object";
            }
        }));
    }

    public static JsonNodeSelector<Map<JsonStringNode, JsonNode>, JsonNode> aField(String fieldName) {
        return aField(JsonNodeFactories.aJsonString(fieldName));
    }

    public static JsonNodeSelector<Map<JsonStringNode, JsonNode>, JsonNode> aField(final JsonStringNode fieldName) {
        return new JsonNodeSelector<>(new LeafFunctor<Map<JsonStringNode, JsonNode>, JsonNode>() {
            public boolean matchesNode(Map<JsonStringNode, JsonNode> map) {
                return map.containsKey(fieldName);
            }

            public String shortForm() {
                return "\"" + fieldName.getText() + "\"";
            }

            public JsonNode typeSafeApplyTo(Map<JsonStringNode, JsonNode> map) {
                return map.get(fieldName);
            }

            public String toString() {
                return "a field called [\"" + fieldName.getText() + "\"]";
            }
        });
    }

    public static JsonNodeSelector<JsonNode, JsonNode> anObjectNodeWithField(String fieldName) {
        return anObjectNode().with(aField(fieldName));
    }

    public static JsonNodeSelector<List<JsonNode>, JsonNode> anElement(final int index) {
        return new JsonNodeSelector<>(new LeafFunctor<List<JsonNode>, JsonNode>() {
            public boolean matchesNode(List<JsonNode> jsonNode) {
                return jsonNode.size() > index;
            }

            public String shortForm() {
                return Integer.toString(index);
            }

            public JsonNode typeSafeApplyTo(List<JsonNode> jsonNode) {
                return jsonNode.get(index);
            }

            public String toString() {
                return "an element at index [" + index + "]";
            }
        });
    }

    public static JsonNodeSelector<JsonNode, JsonNode> anArrayNodeWithElement(int index) {
        return anArrayNode().with(anElement(index));
    }

    private static <T> JsonNodeSelector<JsonNode, T> chainOn(Object[] pathElements, JsonNodeSelector<JsonNode, T> parentSelector) {
        JsonNodeSelector result = parentSelector;

        for (int i = pathElements.length - 1; i >= 0; i--) {
            if (pathElements[i] instanceof Integer) {
                result = chainedJsonNodeSelector(anArrayNodeWithElement((Integer)pathElements[i]), result);
            } else {
                if (!(pathElements[i] instanceof String)) {
                    throw new IllegalArgumentException(
                        "Element ["
                            + pathElements[i]
                            + "] of path elements"
                            + " ["
                            + Arrays.toString(pathElements)
                            + "] was of illegal type ["
                            + pathElements[i].getClass().getCanonicalName()
                            + "]; only Integer and String are valid."
                    );
                }

                result = chainedJsonNodeSelector(anObjectNodeWithField((String)pathElements[i]), result);
            }
        }

        return result;
    }

    private static <T, U, V> JsonNodeSelector<T, V> chainedJsonNodeSelector(JsonNodeSelector<T, U> parent, JsonNodeSelector<U, V> child) {
        return new JsonNodeSelector<>(new ChainedFunctor<>(parent, child));
    }
}
