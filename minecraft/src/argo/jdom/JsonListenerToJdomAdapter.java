package argo.jdom;

import argo.saj.JsonListener;
import java.util.Stack;

final class JsonListenerToJdomAdapter implements JsonListener {
    private final Stack<JsonListenerToJdomAdapter.NodeContainer> stack = new Stack<>();
    private JsonNodeBuilder<JsonRootNode> root;

    JsonRootNode getDocument() {
        return this.root.build();
    }

    public void startDocument() {
    }

    public void endDocument() {
    }

    public void startArray() {
        final JsonArrayNodeBuilder arrayBuilder = JsonNodeBuilders.anArrayBuilder();
        this.addRootNode(arrayBuilder);
        this.stack.push(new JsonListenerToJdomAdapter.NodeContainer() {
            public void addNode(JsonNodeBuilder jsonNodeBuilder) {
                arrayBuilder.withElement(jsonNodeBuilder);
            }

            public void addField(JsonFieldBuilder jsonFieldBuilder) {
                throw new RuntimeException("Coding failure in Argo:  Attempt to add a field to an array.");
            }
        });
    }

    public void endArray() {
        this.stack.pop();
    }

    public void startObject() {
        final JsonObjectNodeBuilder objectNodeBuilder = JsonNodeBuilders.anObjectBuilder();
        this.addRootNode(objectNodeBuilder);
        this.stack.push(new JsonListenerToJdomAdapter.NodeContainer() {
            public void addNode(JsonNodeBuilder jsonNodeBuilder) {
                throw new RuntimeException("Coding failure in Argo:  Attempt to add a node to an object.");
            }

            public void addField(JsonFieldBuilder jsonFieldBuilder) {
                objectNodeBuilder.withFieldBuilder(jsonFieldBuilder);
            }
        });
    }

    public void endObject() {
        this.stack.pop();
    }

    public void startField(String name) {
        final JsonFieldBuilder fieldBuilder = JsonFieldBuilder.aJsonFieldBuilder().withKey(JsonNodeBuilders.aStringBuilder(name));
        this.stack.peek().addField(fieldBuilder);
        this.stack.push(new JsonListenerToJdomAdapter.NodeContainer() {
            public void addNode(JsonNodeBuilder jsonNodeBuilder) {
                fieldBuilder.withValue(jsonNodeBuilder);
            }

            public void addField(JsonFieldBuilder jsonFieldBuilder) {
                throw new RuntimeException("Coding failure in Argo:  Attempt to add a field to a field.");
            }
        });
    }

    public void endField() {
        this.stack.pop();
    }

    public void numberValue(String value) {
        this.addValue(JsonNodeBuilders.aNumberBuilder(value));
    }

    public void trueValue() {
        this.addValue(JsonNodeBuilders.aTrueBuilder());
    }

    public void stringValue(String value) {
        this.addValue(JsonNodeBuilders.aStringBuilder(value));
    }

    public void falseValue() {
        this.addValue(JsonNodeBuilders.aFalseBuilder());
    }

    public void nullValue() {
        this.addValue(JsonNodeBuilders.aNullBuilder());
    }

    private void addRootNode(JsonNodeBuilder<JsonRootNode> rootNodeBuilder) {
        if (this.root == null) {
            this.root = rootNodeBuilder;
        } else {
            this.addValue(rootNodeBuilder);
        }
    }

    private void addValue(JsonNodeBuilder nodeBuilder) {
        this.stack.peek().addNode(nodeBuilder);
    }

    interface NodeContainer {
        void addNode(JsonNodeBuilder jsonNodeBuilder);

        void addField(JsonFieldBuilder jsonFieldBuilder);
    }
}
