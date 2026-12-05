package net.minecraft.client.renderer.gpu;

/** A stack of matrices whose top is the current transform; push saves it, pop returns to what was saved. */
public final class MatrixStack {
    private final Matrix4f[] stack;
    private int depth;
    private final String name;
    /** Raised whenever the current matrix may have changed, so that shaders know to fetch it again. */
    int version;

    MatrixStack(String name, int capacity) {
        this.name = name;
        this.stack = new Matrix4f[capacity];
        for (int i = 0; i < capacity; i++) {
            this.stack[i] = new Matrix4f();
        }
    }

    /** The current matrix. Code that changes it in place must call {@link #changed()}. */
    public Matrix4f current() {
        return this.stack[this.depth];
    }

    public void changed() {
        this.version++;
    }

    public void push() {
        if (this.depth + 1 >= this.stack.length) {
            throw new IllegalStateException("The " + this.name + " matrix stack is full (" + this.stack.length + " deep)");
        }

        this.stack[this.depth + 1].set(this.stack[this.depth]);
        this.depth++;
    }

    public void pop() {
        if (this.depth == 0) {
            throw new IllegalStateException("Popped more " + this.name + " matrices than were pushed");
        }

        this.depth--;
        this.version++;
    }

    int depth() {
        return this.depth;
    }
}
