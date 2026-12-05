package net.minecraft.client.model;

import net.minecraft.client.renderer.Tesselator;
import net.minecraft.client.renderer.gpu.Mesh;
import net.minecraft.client.renderer.gpu.RenderSystem;

public class Cube {
    private Vertex[] vertices;
    private Polygon[] polygons;
    private int xTexOffs;
    private int yTexOffs;
    public float x;
    public float y;
    public float z;
    public float xRot;
    public float yRot;
    public float zRot;
    private boolean compiled = false;
    /** The box built once and kept on the graphics card, as the display list was. */
    private final Mesh mesh = new Mesh();
    public boolean mirror = false;
    public boolean visible = true;
    public boolean neverRender = false;

    public Cube(int xTexOffs, int yTexOffs) {
        this.xTexOffs = xTexOffs;
        this.yTexOffs = yTexOffs;
    }

    public void addBox(float x0, float y0, float z0, int w, int h, int d) {
        this.addBox(x0, y0, z0, w, h, d, 0.0F);
    }

    public void addBox(float x0, float y0, float z0, int w, int h, int d, float g) {
        this.vertices = new Vertex[8];
        this.polygons = new Polygon[6];
        float x1 = x0 + w;
        float y1 = y0 + h;
        float z1 = z0 + d;
        x0 -= g;
        y0 -= g;
        z0 -= g;
        x1 += g;
        y1 += g;
        z1 += g;
        if (this.mirror) {
            float tmp = x1;
            x1 = x0;
            x0 = tmp;
        }

        Vertex u0 = new Vertex(x0, y0, z0, 0.0F, 0.0F);
        Vertex u1 = new Vertex(x1, y0, z0, 0.0F, 8.0F);
        Vertex u2 = new Vertex(x1, y1, z0, 8.0F, 8.0F);
        Vertex u3 = new Vertex(x0, y1, z0, 8.0F, 0.0F);
        Vertex l0 = new Vertex(x0, y0, z1, 0.0F, 0.0F);
        Vertex l1 = new Vertex(x1, y0, z1, 0.0F, 8.0F);
        Vertex l2 = new Vertex(x1, y1, z1, 8.0F, 8.0F);
        Vertex l3 = new Vertex(x0, y1, z1, 8.0F, 0.0F);
        this.vertices[0] = u0;
        this.vertices[1] = u1;
        this.vertices[2] = u2;
        this.vertices[3] = u3;
        this.vertices[4] = l0;
        this.vertices[5] = l1;
        this.vertices[6] = l2;
        this.vertices[7] = l3;
        this.polygons[0] = new Polygon(new Vertex[]{l1, u1, u2, l2}, this.xTexOffs + d + w, this.yTexOffs + d, this.xTexOffs + d + w + d, this.yTexOffs + d + h);
        this.polygons[1] = new Polygon(new Vertex[]{u0, l0, l3, u3}, this.xTexOffs + 0, this.yTexOffs + d, this.xTexOffs + d, this.yTexOffs + d + h);
        this.polygons[2] = new Polygon(new Vertex[]{l1, l0, u0, u1}, this.xTexOffs + d, this.yTexOffs + 0, this.xTexOffs + d + w, this.yTexOffs + d);
        this.polygons[3] = new Polygon(new Vertex[]{u2, u3, l3, l2}, this.xTexOffs + d + w, this.yTexOffs + 0, this.xTexOffs + d + w + w, this.yTexOffs + d);
        this.polygons[4] = new Polygon(new Vertex[]{u1, u0, u3, u2}, this.xTexOffs + d, this.yTexOffs + d, this.xTexOffs + d + w, this.yTexOffs + d + h);
        this.polygons[5] = new Polygon(
            new Vertex[]{l0, l1, l2, l3}, this.xTexOffs + d + w + d, this.yTexOffs + d, this.xTexOffs + d + w + d + w, this.yTexOffs + d + h
        );
        if (this.mirror) {
            for (int i = 0; i < this.polygons.length; i++) {
                this.polygons[i].mirror();
            }
        }
    }

    public void setPos(float x, float y, float z) {
        this.x = x;
        this.y = y;
        this.z = z;
    }

    public void render(float scale) {
        if (!this.neverRender) {
            if (this.visible) {
                if (!this.compiled) {
                    this.compile(scale);
                }

                if (this.xRot != 0.0F || this.yRot != 0.0F || this.zRot != 0.0F) {
                    RenderSystem.pushMatrix();
                    RenderSystem.translate(this.x * scale, this.y * scale, this.z * scale);
                    if (this.zRot != 0.0F) {
                        RenderSystem.rotate(this.zRot * (180.0F / (float)Math.PI), 0.0F, 0.0F, 1.0F);
                    }

                    if (this.yRot != 0.0F) {
                        RenderSystem.rotate(this.yRot * (180.0F / (float)Math.PI), 0.0F, 1.0F, 0.0F);
                    }

                    if (this.xRot != 0.0F) {
                        RenderSystem.rotate(this.xRot * (180.0F / (float)Math.PI), 1.0F, 0.0F, 0.0F);
                    }

                    this.mesh.draw();
                    RenderSystem.popMatrix();
                } else if (this.x == 0.0F && this.y == 0.0F && this.z == 0.0F) {
                    this.mesh.draw();
                } else {
                    // Kept and put back whole rather than moved there and back: the way back is not exact in floats, and
                    // the overlays drawn over a mob after it (hurt, a creeper's flash) are drawn only where they meet it
                    // at exactly the same depth.
                    RenderSystem.pushMatrix();
                    RenderSystem.translate(this.x * scale, this.y * scale, this.z * scale);
                    this.mesh.draw();
                    RenderSystem.popMatrix();
                }
            }
        }
    }

    public void renderRollable(float scale) {
        if (!this.neverRender) {
            if (this.visible) {
                if (!this.compiled) {
                    this.compile(scale);
                }

                RenderSystem.pushMatrix();
                RenderSystem.translate(this.x * scale, this.y * scale, this.z * scale);
                if (this.yRot != 0.0F) {
                    RenderSystem.rotate(this.yRot * (180.0F / (float)Math.PI), 0.0F, 1.0F, 0.0F);
                }

                if (this.xRot != 0.0F) {
                    RenderSystem.rotate(this.xRot * (180.0F / (float)Math.PI), 1.0F, 0.0F, 0.0F);
                }

                if (this.zRot != 0.0F) {
                    RenderSystem.rotate(this.zRot * (180.0F / (float)Math.PI), 0.0F, 0.0F, 1.0F);
                }

                this.mesh.draw();
                RenderSystem.popMatrix();
            }
        }
    }

    public void translateTo(float scale) {
        if (!this.neverRender) {
            if (this.visible) {
                if (!this.compiled) {
                    this.compile(scale);
                }

                if (this.xRot != 0.0F || this.yRot != 0.0F || this.zRot != 0.0F) {
                    RenderSystem.translate(this.x * scale, this.y * scale, this.z * scale);
                    if (this.zRot != 0.0F) {
                        RenderSystem.rotate(this.zRot * (180.0F / (float)Math.PI), 0.0F, 0.0F, 1.0F);
                    }

                    if (this.yRot != 0.0F) {
                        RenderSystem.rotate(this.yRot * (180.0F / (float)Math.PI), 0.0F, 1.0F, 0.0F);
                    }

                    if (this.xRot != 0.0F) {
                        RenderSystem.rotate(this.xRot * (180.0F / (float)Math.PI), 1.0F, 0.0F, 0.0F);
                    }
                } else if (this.x != 0.0F || this.y != 0.0F || this.z != 0.0F) {
                    RenderSystem.translate(this.x * scale, this.y * scale, this.z * scale);
                }
            }
        }
    }

    private void compile(float scale) {
        Tesselator t = Tesselator.instance;
        t.begin();

        for (int i = 0; i < this.polygons.length; i++) {
            this.polygons[i].addTo(t, scale);
        }

        t.end(this.mesh);
        this.compiled = true;
    }
}
