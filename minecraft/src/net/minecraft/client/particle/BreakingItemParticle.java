package net.minecraft.client.particle;

import net.minecraft.client.renderer.Tesselator;
import net.minecraft.world.item.Item;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.tile.Tile;

public class BreakingItemParticle extends Particle {
    public BreakingItemParticle(Level level, double x, double y, double z, Item item) {
        super(level, x, y, z, 0.0, 0.0, 0.0);
        this.sprite = item.getIcon(0);
        this.rCol = this.gCol = this.bCol = 1.0F;
        this.gravity = Tile.snow.gravity;
        this.size /= 2.0F;
        // A piece of what the item is made of, as big as it is drawn (see TerrainParticle#weigh): a snowball of snow
        // packed hard, which does not bounce; a slimeball of slime, about as dense as water and springy as rubber; the
        // rest firm, as wood or bone.
        float side = 0.2F * this.size;
        this.chunkOf(item == Item.snowBall ? 350.0F : item == Item.slimeBall ? 1100.0F : 1000.0F, side);
        this.bounce = item == Item.snowBall ? 0.02F : item == Item.slimeBall ? 0.7F : 0.3F;
        this.endTicks = 4;
    }

    public int getParticleTexture() {
        return 2;
    }

    public void render(Tesselator t, float a, float xa, float ya, float za, float xa2, float za2) {
        // A random quarter of the item texture each way.
        float u0 = this.sprite.getU(this.uo * 4.0F);
        float u1 = this.sprite.getU(this.uo * 4.0F + 3.996F);
        float v0 = this.sprite.getV(this.vo * 4.0F);
        float v1 = this.sprite.getV(this.vo * 4.0F + 3.996F);
        float r = 0.1F * this.size * this.shrink(a);
        float x = (float)(this.xo + (this.x - this.xo) * a - xOff);
        float y = (float)(this.yo + (this.y - this.yo) * a - yOff);
        float z = (float)(this.zo + (this.z - this.zo) * a - zOff);
        this.useLight(t, a);
        t.color(this.rCol, this.gCol, this.bCol);
        t.vertexUV(x - xa * r - xa2 * r, y - ya * r, z - za * r - za2 * r, u0, v1);
        t.vertexUV(x - xa * r + xa2 * r, y + ya * r, z - za * r + za2 * r, u0, v0);
        t.vertexUV(x + xa * r + xa2 * r, y + ya * r, z + za * r + za2 * r, u1, v0);
        t.vertexUV(x + xa * r - xa2 * r, y - ya * r, z + za * r - za2 * r, u1, v1);
    }
}
