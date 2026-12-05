package net.minecraft.client.model;

import net.minecraft.client.renderer.Tesselator;
import net.minecraft.world.phys.Vec3;

public class Polygon {
    public Vertex[] vertices;
    public int vertexCount = 0;
    private boolean flipNormal = false;

    public Polygon(Vertex[] vertices) {
        this.vertices = vertices;
        this.vertexCount = vertices.length;
    }

    public Polygon(Vertex[] vertices, int u0, int v0, int u1, int v1) {
        this(vertices);
        float us = 0.0015625F;
        float vs = 0.003125F;
        vertices[0] = vertices[0].remap(u1 / 64.0F - us, v0 / 32.0F + vs);
        vertices[1] = vertices[1].remap(u0 / 64.0F + us, v0 / 32.0F + vs);
        vertices[2] = vertices[2].remap(u0 / 64.0F + us, v1 / 32.0F - vs);
        vertices[3] = vertices[3].remap(u1 / 64.0F - us, v1 / 32.0F - vs);
    }

    public void mirror() {
        Vertex[] newVertices = new Vertex[this.vertices.length];

        for (int i = 0; i < this.vertices.length; i++) {
            newVertices[i] = this.vertices[this.vertices.length - i - 1];
        }

        this.vertices = newVertices;
    }

    /** Adds the polygon to the quads being built, with its normal: see {@link Cube}. */
    public void addTo(Tesselator t, float scale) {
        Vec3 v0 = this.vertices[1].pos.vectorTo(this.vertices[0].pos);
        Vec3 v1 = this.vertices[1].pos.vectorTo(this.vertices[2].pos);
        Vec3 n = v1.cross(v0).normalize();
        if (this.flipNormal) {
            t.normal(-((float)n.x), -((float)n.y), -((float)n.z));
        } else {
            t.normal((float)n.x, (float)n.y, (float)n.z);
        }

        for (int i = 0; i < 4; i++) {
            Vertex v = this.vertices[i];
            t.vertexUV((float)v.pos.x * scale, (float)v.pos.y * scale, (float)v.pos.z * scale, v.u, v.v);
        }
    }
}
