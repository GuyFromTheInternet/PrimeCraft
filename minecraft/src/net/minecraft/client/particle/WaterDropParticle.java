package net.minecraft.client.particle;

import net.minecraft.client.renderer.Tesselator;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.tile.LiquidTile;
import util.Mth;

public class WaterDropParticle extends Particle {
    /** Which of the {@link ParticleSprites#SPLASH} frames this drop shows. */
    protected int splashFrame;

    public WaterDropParticle(Level level, double x, double y, double z) {
        super(level, x, y, z, 0.0, 0.0, 0.0);
        this.xd *= 0.3F;
        this.yd = (float)Math.random() * 0.2F + 0.1F;
        this.zd *= 0.3F;
        this.rCol = 1.0F;
        this.gCol = 1.0F;
        this.bCol = 1.0F;
        this.splashFrame = this.random.nextInt(4);
        this.sprite = ParticleSprites.SPLASH[this.splashFrame];
        this.setSize(0.01F, 0.01F);
        this.gravity = 0.06F;
        this.lifetime = (int)(8.0 / (Math.random() * 0.8 + 0.2));
        // The drops a splash throws up, a millimetre and a half across: the air slows them (Particle#drift).
        this.ballOf(1000.0F, 0.0015F);
        // Gone into the water or the ground quickly.
        this.endTicks = 2;
    }

    public void render(Tesselator t, float a, float xa, float ya, float za, float xa2, float za2) {
        super.render(t, a, xa, ya, za, xa2, za2);
    }

    public void tick() {
        this.xo = this.x;
        this.yo = this.y;
        this.zo = this.z;
        this.yd = this.yd - this.gravity;
        // It wets what it lands on, which holds it as it spreads (Particle#moveTouching), and soon soaks it up.
        this.moveTouching();
        if (this.lifetime-- <= 0) {
            this.remove();
        }

        if (this.onGround && Math.random() < 0.5) {
            this.remove();
        }

        Material m = this.level.getMaterial(Mth.floor(this.x), Mth.floor(this.y), Mth.floor(this.z));
        if (m.isLiquid() || m.isSolid()) {
            double y0 = Mth.floor(this.y) + 1 - LiquidTile.getHeight(this.level.getData(Mth.floor(this.x), Mth.floor(this.y), Mth.floor(this.z)));
            if (this.y < y0) {
                this.remove();
            }
        }
    }
}
