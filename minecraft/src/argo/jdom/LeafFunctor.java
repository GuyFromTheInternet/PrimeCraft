package argo.jdom;

abstract class LeafFunctor<T, V> implements Functor<T, V> {
    public final V applyTo(T jsonNode) {
        if (!this.matchesNode(jsonNode)) {
            throw JsonNodeDoesNotMatchChainedJsonNodeSelectorException.createJsonNodeDoesNotMatchJsonNodeSelectorException(this);
        } else {
            return this.typeSafeApplyTo(jsonNode);
        }
    }

    protected abstract V typeSafeApplyTo(T jsonNode);
}
