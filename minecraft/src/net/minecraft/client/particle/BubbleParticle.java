package net.minecraft.client.particle;

import net.minecraft.world.level.Level;
import net.minecraft.world.level.material.Material;
import util.Mth;

public class BubbleParticle extends Particle {
    public BubbleParticle(Level level, double x, double y, double z, double xa, double ya, double za) {
        super(level, x, y, z, xa, ya, za);
        this.rCol = 1.0F;
        this.gCol = 1.0F;
        this.bCol = 1.0F;
        this.sprite = ParticleSprites.bubble;
        this.setSize(0.02F, 0.02F);
        this.size = this.size * (this.random.nextFloat() * 0.6F + 0.2F);
        this.xd = xa * 0.2F + (float)(Math.random() * 2.0 - 1.0) * 0.02F;
        this.yd = ya * 0.2F + (float)(Math.random() * 2.0 - 1.0) * 0.02F;
        this.zd = za * 0.2F + (float)(Math.random() * 2.0 - 1.0) * 0.02F;
        this.lifetime = (int)(8.0 / (Math.random() * 0.8 + 0.2));
        // It bursts: quickly.
        this.endTicks = 2;
    }

    public void tick() {
        this.xo = this.x;
        this.yo = this.y;
        this.zo = this.z;
        this.yd += 0.002;
        this.move(this.xd, this.yd, this.zd);
        this.xd *= 0.85F;
        this.yd *= 0.85F;
        this.zd *= 0.85F;
        if (this.level.getMaterial(Mth.floor(this.x), Mth.floor(this.y), Mth.floor(this.z)) != Material.water) {
            this.remove();
        }

        if (this.lifetime-- <= 0) {
            this.remove();
        }
    }
}
