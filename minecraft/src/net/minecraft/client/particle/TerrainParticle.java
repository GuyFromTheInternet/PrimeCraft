package net.minecraft.client.particle;

import net.minecraft.client.renderer.Tesselator;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.tile.Tile;

public class TerrainParticle extends Particle {
    private Tile tile;
    private int face = 0;

    public TerrainParticle(Level level, double x, double y, double z, double xa, double ya, double za, Tile tile, int face, int data) {
        super(level, x, y, z, xa, ya, za);
        this.tile = tile;
        this.sprite = tile.getTexture(0, data);
        this.gravity = tile.gravity;
        this.rCol = this.gCol = this.bCol = 0.6F;
        this.size /= 2.0F;
        this.face = face;
    }

    public TerrainParticle init(int x, int y, int z) {
        if (this.tile == Tile.grass) {
            return this;
        }

        int col = this.tile.getColor(this.level, x, y, z);
        this.rCol *= (col >> 16 & 0xFF) / 255.0F;
        this.gCol *= (col >> 8 & 0xFF) / 255.0F;
        this.bCol *= (col & 0xFF) / 255.0F;
        return this;
    }

    public int getParticleTexture() {
        return 1;
    }

    public void render(Tesselator t, float a, float xa, float ya, float za, float xa2, float za2) {
        // A random quarter of the block texture: 4 of its 16 texels each way, at offset (uo, vo) quarters.
        float u0 = this.sprite.getU(this.uo * 4.0F);
        float u1 = this.sprite.getU(this.uo * 4.0F + 3.996F);
        float v0 = this.sprite.getV(this.vo * 4.0F);
        float v1 = this.sprite.getV(this.vo * 4.0F + 3.996F);
        float r = 0.1F * this.size;
        float x = (float)(this.xo + (this.x - this.xo) * a - xOff);
        float y = (float)(this.yo + (this.y - this.yo) * a - yOff);
        float z = (float)(this.zo + (this.z - this.zo) * a - zOff);
        float br = this.getBrightness(a);
        t.color(br * this.rCol, br * this.gCol, br * this.bCol);
        t.vertexUV(x - xa * r - xa2 * r, y - ya * r, z - za * r - za2 * r, u0, v1);
        t.vertexUV(x - xa * r + xa2 * r, y + ya * r, z - za * r + za2 * r, u0, v0);
        t.vertexUV(x + xa * r + xa2 * r, y + ya * r, z + za * r + za2 * r, u1, v0);
        t.vertexUV(x + xa * r - xa2 * r, y - ya * r, z + za * r - za2 * r, u1, v1);
    }
}
