package argo.jdom;

final class ChainedFunctor<T, U, V> implements Functor<T, V> {
    private final JsonNodeSelector<T, U> parentJsonNodeSelector;
    private final JsonNodeSelector<U, V> childJsonNodeSelector;

    ChainedFunctor(JsonNodeSelector<T, U> parentJsonNodeSelector, JsonNodeSelector<U, V> childJsonNodeSelector) {
        this.parentJsonNodeSelector = parentJsonNodeSelector;
        this.childJsonNodeSelector = childJsonNodeSelector;
    }

    public boolean matchesNode(T jsonNode) {
        return this.parentJsonNodeSelector.matches(jsonNode) && this.childJsonNodeSelector.matches(this.parentJsonNodeSelector.getValue(jsonNode));
    }

    public V applyTo(T jsonNode) {
        Object parent;
        try {
            parent = this.parentJsonNodeSelector.getValue(jsonNode);
        } catch (JsonNodeDoesNotMatchChainedJsonNodeSelectorException e) {
            throw JsonNodeDoesNotMatchChainedJsonNodeSelectorException.createUnchainedJsonNodeDoesNotMatchJsonNodeSelectorException(
                e, this.parentJsonNodeSelector
            );
        }

        try {
            return this.childJsonNodeSelector.getValue((U)parent);
        } catch (JsonNodeDoesNotMatchChainedJsonNodeSelectorException e) {
            throw JsonNodeDoesNotMatchChainedJsonNodeSelectorException.createChainedJsonNodeDoesNotMatchJsonNodeSelectorException(
                e, this.parentJsonNodeSelector
            );
        }
    }

    public String shortForm() {
        return this.childJsonNodeSelector.shortForm();
    }

    public String toString() {
        return this.parentJsonNodeSelector.toString() + ", with " + this.childJsonNodeSelector.toString();
    }
}
